//! Downloading and verifying a release into a staging folder.

use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use url::Url;

use crate::detect::{Installation, Kind, Platform};
use crate::host::Host;
use crate::release::{self, MANIFEST_LIMIT, Release};
use crate::stage::{self, Prepared, Staged};
use crate::transport::{Source, Transport, fetch};
use crate::{UpdateConfig, hex, signing};

const BINARY: &str = "application/octet-stream";

/// Everything a download reads from its surroundings.
pub(crate) struct Inputs<'a> {
    pub(crate) config: &'a UpdateConfig,
    pub(crate) transport: &'a dyn Transport,
    pub(crate) source: &'a Source,
    pub(crate) host: &'a dyn Host,
    pub(crate) platform: Platform,
    pub(crate) arch: &'a str,
}

/// The publisher keys the configuration trusts, the first one first.
fn keys(config: &UpdateConfig) -> Result<Vec<[u8; 32]>> {
    config
        .publisher_key
        .into_iter()
        .chain(config.additional_publisher_keys.iter().copied())
        .map(signing::decode_key)
        .collect()
}

/// The release's `checksums.txt` and, with a publisher key, its signature,
/// once that verifies with one of the trusted keys. Nothing in it may be
/// read before this returns.
fn signed_manifest(
    config: &UpdateConfig,
    transport: &dyn Transport,
    source: &Source,
    metadata: &release::Metadata,
    version: &str,
) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
    let keys = keys(config)?;
    let checksums = metadata.asset("checksums.txt")?;
    let signature = (!keys.is_empty())
        .then(|| metadata.asset("checksums.txt.sig"))
        .transpose()?;
    ensure!(
        checksums.size <= MANIFEST_LIMIT && signature.is_none_or(|signature| signature.size == 64),
        "Invalid signed update metadata size"
    );
    for asset in [Some(checksums), signature].into_iter().flatten() {
        let url = Url::parse(&asset.browser_download_url)?;
        ensure!(
            source.owns_asset(config, &url, version, &asset.name),
            "Update asset does not belong to this release"
        );
    }
    // These two bounded files are independent. Fetch them together, but
    // still authorize the manifest before parsing it or staging a package.
    let (manifest, signature_bytes) = std::thread::scope(|scope| -> Result<_> {
        let signature_job = signature.map(|signature| {
            scope.spawn(move || -> Result<_> {
                let mut bytes = Vec::new();
                fetch(
                    transport,
                    source,
                    config,
                    &signature.browser_download_url,
                    BINARY,
                )?
                .take(65)
                .read_to_end(&mut bytes)?;
                Ok(bytes)
            })
        });
        let manifest = (|| -> Result<_> {
            let mut bytes = Vec::new();
            fetch(
                transport,
                source,
                config,
                &checksums.browser_download_url,
                BINARY,
            )?
            .take(MANIFEST_LIMIT + 1)
            .read_to_end(&mut bytes)?;
            ensure!(
                bytes.len() as u64 == checksums.size,
                "Invalid update checksum download size"
            );
            Ok(bytes)
        })();
        let signature_bytes = signature_job
            .map(|job| {
                job.join()
                    .map_err(|_| anyhow::anyhow!("Update signature download worker panicked"))?
            })
            .transpose()?;
        Ok((manifest?, signature_bytes))
    })?;
    let Some(bytes) = signature_bytes else {
        return Ok((manifest, None));
    };
    // Any trusted key will do: during a key rotation releases are signed
    // with one while installs trust both.
    let mut result = signing::verify(&manifest, &bytes, &keys[0]);
    for other in &keys[1..] {
        if result.is_ok() {
            break;
        }
        result = signing::verify(&manifest, &bytes, other);
    }
    result?;
    Ok((manifest, Some(bytes)))
}

/// A release whose `checksums.txt` verified with the publisher key and
/// names a download of its version for this system. What a copy that
/// can't install it may announce, and what [`Updater::installable`]
/// checks a copy's download against.
///
/// [`Updater::installable`]: crate::Updater::installable
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedRelease {
    release: Release,
    files: Vec<String>,
    /// Who verified it: the publisher key and the source, so a release
    /// verified by another updater isn't taken for this one's.
    verifier: Verifier,
}

impl VerifiedRelease {
    /// The release.
    pub fn release(&self) -> &Release {
        &self.release
    }

    #[cfg(test)]
    pub(crate) fn listing(release: Release, files: &[&str], config: &UpdateConfig) -> Self {
        Self {
            release,
            files: files.iter().map(|file| (*file).to_owned()).collect(),
            verifier: Verifier::of(config, &Source::github()),
        }
    }

    /// Whether `config` and `source` are the ones that verified it.
    pub(crate) fn verified_by(&self, config: &UpdateConfig, source: &Source) -> bool {
        self.verifier == Verifier::of(config, source)
    }

    /// Whether the signed `checksums.txt` lists the file `name`.
    pub fn lists(&self, name: &str) -> bool {
        self.files.iter().any(|file| file == name)
    }
}

/// Who verified a release: the repository, the source, and the keys trusted
/// (decoded and sorted, so equivalent spellings and orders match).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Verifier {
    repository: &'static str,
    source: Source,
    keys: Vec<[u8; 32]>,
}

impl Verifier {
    fn of(config: &UpdateConfig, source: &Source) -> Self {
        let mut keys: Vec<[u8; 32]> = trusted(config)
            .into_iter()
            .filter_map(|key| signing::decode_key(key).ok())
            .collect();
        keys.sort_unstable();
        keys.dedup();
        Self {
            repository: config.repository,
            source: source.clone(),
            keys,
        }
    }
}

/// Every key the configuration trusts, the primary one first.
pub(crate) fn trusted(config: &UpdateConfig) -> Vec<&'static str> {
    config
        .publisher_key
        .into_iter()
        .chain(config.additional_publisher_keys.iter().copied())
        .collect()
}

/// The names `checksums.txt` lists with a well-formed digest, once each,
/// by the rules a download checks its file with.
fn signed_files(text: &str) -> Vec<String> {
    let mut names: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            match (fields.next(), fields.next(), fields.next()) {
                (Some(_), Some(file), None) => Some(file.trim_start_matches('*').to_owned()),
                _ => None,
            }
        })
        .collect();
    names.sort();
    names.dedup();
    names.retain(|name| release::checksum(text, name).is_ok());
    names
}

/// Checks `release` without downloading it: its `checksums.txt` must
/// verify with the publisher key and list a file of that version for this
/// system (`<slug>-v<version>-<target>...` or its AppImage).
pub(crate) fn verify(
    config: &UpdateConfig,
    transport: &dyn Transport,
    source: &Source,
    platform: Platform,
    arch: &str,
    release: &Release,
) -> Result<VerifiedRelease> {
    ensure!(
        config.publisher_key.is_some(),
        "Verifying a release needs a publisher key"
    );
    ensure!(
        config.accepts_version(&release.version),
        "Invalid release version"
    );
    let target = release::target(platform, arch, config.mac_target)?;
    let metadata = release::metadata(config, transport, source, &release.version)?;
    let (manifest, _) = signed_manifest(config, transport, source, &metadata, &release.version)?;
    let text = std::str::from_utf8(&manifest).context("Invalid update checksum text")?;
    // The files the release both signs (one well-formed line each, as a
    // download requires) and has attached, as a download finds them.
    let files: Vec<String> = signed_files(text)
        .into_iter()
        .filter(|file| {
            metadata.asset(file).is_ok_and(|asset| {
                Url::parse(&asset.browser_download_url)
                    .is_ok_and(|url| source.owns_asset(config, &url, &release.version, &asset.name))
            })
        })
        .collect();
    let stems = release::stems(config, &release.version, target);
    let appimages = release::appimage_names(config, &release.version, target);
    let ours = files.iter().any(|file| {
        stems.iter().any(|stem| {
            file.starts_with(&format!("{stem}.")) || *file == format!("{stem}-setup.exe")
        }) || appimages.contains(file)
    });
    ensure!(
        ours,
        "The signed checksums list no download of version {} for this system",
        release.version
    );
    Ok(VerifiedRelease {
        release: release.clone(),
        files,
        verifier: Verifier::of(config, source),
    })
}

/// Whether `version`'s release has this processor's AppImage and its
/// (signed, with a publisher key) `checksums.txt` lists it. What a check
/// learns for an AppImage copy, so an app that never calls
/// [`Updater::installable`] still hears "can't update here" from
/// [`Updater::installation`] instead of a failed download.
///
/// [`Updater::installable`]: crate::Updater::installable
/// [`Updater::installation`]: crate::Updater::installation
pub(crate) fn appimage_listed(
    config: &UpdateConfig,
    transport: &dyn Transport,
    source: &Source,
    platform: Platform,
    arch: &str,
    version: &str,
) -> Result<bool> {
    let target = release::target(platform, arch, config.mac_target)?;
    let metadata = release::metadata(config, transport, source, version)?;
    let (manifest, _) = signed_manifest(config, transport, source, &metadata, version)?;
    let text = std::str::from_utf8(&manifest).context("Invalid update checksum text")?;
    // As a download would find it: one attached asset of a plausible size,
    // and one well-formed signed line.
    Ok(release::appimage_names(config, version, target)
        .iter()
        .any(|name| {
            let attached = metadata.asset(name).is_ok_and(|asset| {
                Url::parse(&asset.browser_download_url)
                    .is_ok_and(|url| source.owns_asset(config, &url, version, &asset.name))
            });
            attached && release::checksum(text, name).is_ok()
        }))
}

/// Downloads `release` for `installation` and verifies it. Nothing is
/// written before the checksum file's publisher signature checks out, and
/// a failure removes the staging folder again.
/// The address of `version`'s download for this kind of installation, for a
/// person to open: the package [`download`] would pick from the release's
/// assets. Not verified: the person's system and the release's signature
/// check it when it is installed.
pub(crate) fn link(inputs: &Inputs<'_>, kind: Kind, version: &str) -> Result<String> {
    let Inputs {
        config,
        transport,
        source,
        platform,
        arch,
        ..
    } = *inputs;
    let target = release::target(platform, arch, config.mac_target)?;
    let metadata = release::metadata(config, transport, source, version)?;
    // The first name the release has, for a Windows installer copy the
    // setup program before the package, as before names could change.
    let mut names = release::names(config, version, target, kind, platform);
    if kind == Kind::WindowsInstaller {
        for pair in names.chunks_mut(2) {
            pair.reverse();
        }
    }
    let package = names
        .iter()
        .find_map(|name| metadata.asset(name).ok())
        .with_context(|| format!("The release has no unique {} download", names[0]))?;
    let url = Url::parse(&package.browser_download_url)?;
    ensure!(
        source.owns_asset(config, &url, version, &package.name),
        "Update asset does not belong to this release"
    );
    Ok(package.browser_download_url.clone())
}

pub(crate) fn download(
    inputs: &Inputs<'_>,
    installation: Installation,
    release: &Release,
    mut progress: impl FnMut(u64, u64),
) -> Result<Prepared> {
    let Inputs {
        config,
        transport,
        source,
        host,
        platform,
        arch,
    } = *inputs;
    ensure!(
        config.accepts_version(&release.version),
        "Invalid release version"
    );
    // A bad key fails before anything is fetched.
    keys(config)?;
    let target = release::target(platform, arch, config.mac_target)?;
    let metadata = release::metadata(config, transport, source, &release.version)?;
    // A download the release attaches from outside itself is refused before
    // anything is fetched.
    let candidates = release::names(
        config,
        &release.version,
        target,
        installation.kind,
        platform,
    );
    for asset in metadata
        .assets
        .iter()
        .filter(|asset| candidates.contains(&asset.name))
    {
        let url = Url::parse(&asset.browser_download_url)?;
        ensure!(
            source.owns_asset(config, &url, &release.version, &asset.name),
            "Update asset does not belong to this release"
        );
    }
    // Which download, and whether there is one, only once checksums.txt
    // verifies.
    let (manifest, signature_bytes) =
        signed_manifest(config, transport, source, &metadata, &release.version)?;
    let text = std::str::from_utf8(&manifest).context("Invalid update checksum text")?;
    let signed = signed_files(text);
    // The first name the release both signs and has attached: the
    // configured names before the earlier ones, and a Windows Installer
    // package before the setup program older releases only have.
    let names = release::names(
        config,
        &release.version,
        target,
        installation.kind,
        platform,
    );
    let name = names
        .iter()
        .find(|name| signed.contains(*name) && metadata.asset(name).is_ok())
        .unwrap_or(&names[0])
        .clone();
    // A release that doesn't sign this installation's download (an AppImage
    // left out of checksums.txt), or hasn't attached it, is out, just not
    // installable from here: say so in a way the app can tell from a failed
    // download.
    ensure!(
        signed.contains(&name) && metadata.asset(&name).is_ok(),
        crate::detect::Unsupported::MissingAsset
    );
    let package = metadata.asset(&name)?;
    let url = Url::parse(&package.browser_download_url)?;
    ensure!(
        source.owns_asset(config, &url, &release.version, &package.name),
        "Update asset does not belong to this release"
    );
    let expected = release::checksum(text, &name)?;
    let directory = stage::staging(config, host, &installation)?;
    let result = (|| -> Result<Staged> {
        let archive = directory.join(&name);
        // HTTP readers may return small fragments. Batch their disk writes
        // without retaining the whole package in memory.
        let mut output = BufWriter::with_capacity(256 * 1024, File::create(&archive)?);
        let mut response = fetch(
            transport,
            source,
            config,
            &package.browser_download_url,
            BINARY,
        )?;
        let mut hash = Sha256::new();
        let mut received = 0;
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let count = response.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            received += count as u64;
            ensure!(
                received <= package.size,
                "Update download exceeds its published size"
            );
            hash.update(&buffer[..count]);
            output.write_all(&buffer[..count])?;
            if received % (1024 * 1024) < count as u64 || received == package.size {
                progress(received, package.size);
            }
        }
        output.flush()?;
        output.get_ref().sync_all()?;
        drop(output);
        ensure!(
            received == package.size,
            "The update download was interrupted"
        );
        ensure!(
            hex(&hash.finalize()) == expected,
            "The download couldn't be verified. Try downloading it again."
        );
        let payload = match installation.kind {
            Kind::MacBundle => {
                crate::macos::validate_download(
                    config,
                    host,
                    &archive,
                    &installation,
                    &release.version,
                )?;
                archive
            }
            Kind::WindowsInstaller => archive,
            Kind::AppImage => {
                // The replacement keeps the running AppImage's permissions.
                let permissions = fs::metadata(&installation.executable)?.permissions();
                fs::set_permissions(&archive, permissions)?;
                check_version(config, host, &archive, &release.version, None)?;
                archive
            }
            Kind::Portable => {
                let executable = release::portable_executable(config, platform);
                let payload = directory.join(&executable);
                let folder = release::folder(config, &release.version, target);
                host.extract(&archive, &format!("{folder}/{executable}"), &payload)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&payload, fs::Permissions::from_mode(0o755))?;
                }
                check_version(
                    config,
                    host,
                    &payload,
                    &release.version,
                    installation.executable.parent(),
                )?;
                fs::remove_file(&archive)?;
                payload
            }
        };
        let staged = Staged {
            // An extracted executable has different bytes from its archive.
            // Unchanged packages already have their signed digest verified
            // while streaming; do not read the entire file a second time.
            // Handoff and the helper still rehash before installing it.
            sha256: if installation.kind == Kind::Portable {
                stage::hash(&payload)?
            } else {
                expected
            },
            installation,
            directory: directory.clone(),
            payload,
            version: release.version.clone(),
            published_at: release.published_at.clone(),
        };
        // Kept for a later run that installs it (`Updater::kept`): the
        // signed manifest, so that run can check the package again.
        fs::write(directory.join(stage::MANIFEST), &manifest)?;
        if let Some(bytes) = &signature_bytes {
            fs::write(directory.join(stage::SIGNATURE), bytes)?;
        }
        stage::keep(&staged)?;
        Ok(staged)
    })();
    match result {
        Ok(staged) => Ok(Prepared {
            staged,
            sample: false,
        }),
        Err(error) => {
            stage::discard(host, &directory);
            Err(error)
        }
    }
}

/// The newest update an earlier run downloaded and never installed, checked
/// again: it must sit in an unused staging folder beside `installation`,
/// be for that installation and newer than this version, hash as it did
/// when it was downloaded, and pass the download's checks once more (the
/// publisher signature and the package's listed checksum, or the
/// executable's `--version`). `Ok(None)` when nothing is kept. A kept update
/// that fails is removed, and the error says why.
pub(crate) fn kept(inputs: &Inputs<'_>, installation: &Installation) -> Result<Option<Prepared>> {
    let config = inputs.config;
    let parent = installation
        .root(config)?
        .parent()
        .context("Missing installation directory")?
        .to_path_buf();
    let Ok(entries) = fs::read_dir(&parent) else {
        return Ok(None);
    };
    let mut newest: Option<(String, std::path::PathBuf)> = None;
    for entry in entries.flatten() {
        let directory = entry.path();
        let ours = entry
            .file_name()
            .to_str()
            .is_some_and(|name| stage::is_staging_name(config, name));
        if !ours || !entry.file_type().is_ok_and(|kind| kind.is_dir()) || !stage::unused(&directory)
        {
            continue;
        }
        let Ok(staged) = stage::read_kept(&directory) else {
            continue;
        };
        if !newer_than_running(config, &staged.version) {
            continue;
        }
        let newer = newest.as_ref().is_none_or(|(version, _)| {
            match (
                crate::version::Semver::parse(&staged.version),
                crate::version::Semver::parse(version),
            ) {
                (Some(candidate), Some(best)) => candidate > best,
                _ => false,
            }
        });
        if newer {
            newest = Some((staged.version, directory));
        }
    }
    let Some((_, directory)) = newest else {
        return Ok(None);
    };
    match check_kept(inputs, installation, &directory) {
        Ok(staged) => Ok(Some(Prepared {
            staged,
            sample: false,
        })),
        Err(error) => {
            stage::discard(inputs.host, &directory);
            Err(error)
        }
    }
}

/// Whether `version` is newer than the running app, on the app's channel.
fn newer_than_running(config: &UpdateConfig, version: &str) -> bool {
    if !config.accepts_version(version) {
        return false;
    }
    match (
        crate::version::Semver::parse(version),
        crate::version::Semver::parse(config.current_version),
    ) {
        (Some(candidate), Some(current)) => {
            candidate > current && (config.prerelease_channel() || !candidate.is_prerelease())
        }
        _ => false,
    }
}

fn check_kept(
    inputs: &Inputs<'_>,
    installation: &Installation,
    directory: &Path,
) -> Result<Staged> {
    let Inputs { config, host, .. } = *inputs;
    let staged = stage::read_kept(directory)?;
    staged.check_layout(config, &directory.join(stage::JOB))?;
    ensure!(
        staged.directory == directory,
        "The kept update names another folder"
    );
    ensure!(
        staged.installation == *installation,
        "The kept update is for another installation"
    );
    ensure!(
        newer_than_running(config, &staged.version),
        "The kept update is not newer than this version"
    );
    ensure!(
        stage::hash(&staged.payload)? == staged.sha256,
        "The kept update changed. It will be downloaded again."
    );
    let mut manifest = Vec::new();
    File::open(directory.join(stage::MANIFEST))
        .context("The kept update has no checksum file")?
        .take(MANIFEST_LIMIT + 1)
        .read_to_end(&mut manifest)?;
    ensure!(
        manifest.len() as u64 <= MANIFEST_LIMIT,
        "Invalid kept checksum file"
    );
    let keys = config
        .publisher_key
        .into_iter()
        .chain(config.additional_publisher_keys.iter().copied())
        .map(signing::decode_key)
        .collect::<Result<Vec<_>>>()?;
    if !keys.is_empty() {
        let mut signature = Vec::new();
        File::open(directory.join(stage::SIGNATURE))
            .context("The kept update has no signature")?
            .take(65)
            .read_to_end(&mut signature)?;
        ensure!(
            keys.iter()
                .any(|key| signing::verify(&manifest, &signature, key).is_ok()),
            "The kept update's signature does not verify"
        );
    }
    match staged.installation.kind {
        // The package itself is the payload: its checksum is listed.
        Kind::MacBundle | Kind::WindowsInstaller | Kind::AppImage => {
            let name = staged
                .payload
                .file_name()
                .and_then(|name| name.to_str())
                .context("Invalid kept package name")?;
            let expected = release::checksum(
                std::str::from_utf8(&manifest).context("Invalid update checksum text")?,
                name,
            )?;
            ensure!(
                expected == staged.sha256,
                "The kept update does not match its signed checksum"
            );
            if staged.installation.kind == Kind::AppImage {
                check_version(config, host, &staged.payload, &staged.version, None)?;
            }
        }
        // The unpacked executable: it must still say what it is.
        Kind::Portable => check_version(
            config,
            host,
            &staged.payload,
            &staged.version,
            staged.installation.executable.parent(),
        )?,
    }
    Ok(staged)
}

/// Runs `executable --version` and expects `<slug> <version>`, or a legacy
/// name in place of the slug.
pub(crate) fn check_version(
    config: &UpdateConfig,
    host: &dyn Host,
    executable: &Path,
    version: &str,
    libraries: Option<&Path>,
) -> Result<()> {
    let output = host.version_output(executable, libraries)?;
    ensure!(
        config
            .names()
            .any(|name| output == format!("{name} {version}")),
        "The downloaded app has the wrong version"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeHost, FakeTransport, fixture_key};
    use crate::tests::ZAPFAST;
    use ring::signature::KeyPair;

    const VERSION: &str = "0.17.0";

    /// A release with a package, a checksum file and (optionally) its
    /// signature, served by a fake GitHub.
    struct Fixture {
        package: Vec<u8>,
        listed_digest: Option<String>,
        signed_manifest: Option<String>,
        signature: bool,
        published_size: Option<usize>,
        kind: Kind,
        platform: Platform,
        version: &'static str,
        prerelease: bool,
        arch: &'static str,
        mac_target: crate::MacTarget,
        /// The release has a Windows Installer package beside the setup
        /// program, and the package is the one served.
        msi: bool,
    }

    impl Default for Fixture {
        fn default() -> Self {
            Self {
                package: b"a verified package".to_vec(),
                listed_digest: None,
                signed_manifest: None,
                signature: true,
                published_size: None,
                kind: Kind::Portable,
                platform: Platform::Linux,
                version: VERSION,
                prerelease: false,
                arch: "x86_64",
                mac_target: crate::MacTarget::Universal,
                msi: false,
            }
        }
    }

    fn asset_url(version: &str, name: &str) -> String {
        format!("https://github.com/crmne/zapfast/releases/download/v{version}/{name}")
    }

    impl Fixture {
        fn name(&self) -> String {
            let target = release::target(self.platform, self.arch, self.mac_target).unwrap();
            let stem = release::stem(&ZAPFAST, self.version, target);
            if self.msi {
                release::msi_name(&stem)
            } else {
                release::asset_name(&ZAPFAST, self.version, target, self.kind, self.platform)
            }
        }

        fn transport(&self) -> FakeTransport {
            let name = self.name();
            let asset_url = |name: &str| asset_url(self.version, name);
            let digest = self
                .listed_digest
                .clone()
                .unwrap_or_else(|| hex(&Sha256::digest(&self.package)));
            let manifest = format!(
                "{digest}  {name}\n{}  checksums-other.txt\n",
                "0".repeat(64)
            );
            let signed = self
                .signed_manifest
                .clone()
                .unwrap_or_else(|| manifest.clone());
            let signature = fixture_key().sign(signed.as_bytes());
            let mut assets = vec![
                serde_json::json!({"name": name, "size": self.published_size.unwrap_or(self.package.len()), "browser_download_url": asset_url(&name)}),
                serde_json::json!({"name": "checksums.txt", "size": manifest.len(), "browser_download_url": asset_url("checksums.txt")}),
            ];
            if self.msi {
                // The setup program the same release still ships.
                let setup = name.replace(".msi", "-setup.exe");
                assets.push(serde_json::json!({"name": setup, "size": 1, "browser_download_url": asset_url(&setup)}));
            }
            if self.signature {
                assets.push(serde_json::json!({"name": "checksums.txt.sig", "size": 64, "browser_download_url": asset_url("checksums.txt.sig")}));
            }
            let metadata = serde_json::json!({"tag_name": format!("v{}", self.version), "draft": false, "prerelease": self.prerelease, "assets": assets});
            FakeTransport::default()
                .serve(
                    &format!(
                        "https://api.github.com/repos/crmne/zapfast/releases/tags/v{}",
                        self.version
                    ),
                    metadata.to_string().as_bytes(),
                )
                .redirect(
                    &asset_url(&name),
                    "https://release-assets.githubusercontent.com/package",
                )
                .serve(
                    "https://release-assets.githubusercontent.com/package",
                    &self.package,
                )
                .serve(&asset_url("checksums.txt"), manifest.as_bytes())
                .serve(&asset_url("checksums.txt.sig"), signature.as_ref())
        }
    }

    fn config() -> UpdateConfig {
        let key = crate::testing::fixture_key_hex();
        UpdateConfig {
            publisher_key: Some(key),
            ..ZAPFAST
        }
    }

    fn verify_fixture(fixture: &Fixture, config: &UpdateConfig) -> Result<VerifiedRelease> {
        verify(
            config,
            &fixture.transport(),
            &Source::github(),
            fixture.platform,
            fixture.arch,
            &Release {
                version: fixture.version.into(),
                url: String::new(),
                published_at: None,
            },
        )
    }

    #[test]
    fn an_appimage_the_release_does_not_sign_is_missing_not_failed() {
        // The release publishes only the portable archive.
        let fixture = Fixture::default();
        let folder = tempfile::tempdir().unwrap();
        let error = run(
            &fixture,
            &config(),
            &FakeHost::default(),
            Installation {
                executable: folder.path().join("ZapFast.AppImage"),
                kind: Kind::AppImage,
            },
        )
        .unwrap_err();
        assert_eq!(
            error.downcast_ref::<crate::Unsupported>(),
            Some(&crate::Unsupported::MissingAsset)
        );
    }

    #[test]
    fn a_signed_release_verifies_without_downloading_its_package() {
        let fixture = Fixture::default();
        let transport = fixture.transport();
        let verified = verify(
            &config(),
            &transport,
            &Source::github(),
            Platform::Linux,
            "x86_64",
            &Release {
                version: VERSION.into(),
                url: String::new(),
                published_at: None,
            },
        )
        .unwrap();
        assert!(verified.lists(&fixture.name()));
        // Signed but not attached: not a download.
        assert!(!verified.lists("checksums-other.txt"));
        assert!(!verified.lists("zapfast-0.17.0-x86_64.AppImage"));
        assert_eq!(verified.release().version, VERSION);
        assert!(
            !transport
                .requested()
                .iter()
                .any(|url| url.contains("release-assets")),
            "the package was fetched: {:?}",
            transport.requested()
        );
    }

    #[test]
    fn verifying_refuses_other_keys_changed_manifests_and_other_versions() {
        let mut other = config();
        other.publisher_key = Some("11".repeat(32).leak());
        assert!(verify_fixture(&Fixture::default(), &other).is_err());
        let changed = Fixture {
            signed_manifest: Some("something else".into()),
            ..Fixture::default()
        };
        assert!(verify_fixture(&changed, &config()).is_err());
        let unsigned = Fixture {
            signature: false,
            ..Fixture::default()
        };
        assert!(verify_fixture(&unsigned, &config()).is_err());
        // Without a publisher key there's nothing to verify against.
        assert!(verify_fixture(&Fixture::default(), &ZAPFAST).is_err());
        // checksums.txt must list a download of this version for this system.
        let transport = Fixture::default().transport();
        let error = verify(
            &config(),
            &transport,
            &Source::github(),
            Platform::Windows,
            "x86_64",
            &Release {
                version: VERSION.into(),
                url: String::new(),
                published_at: None,
            },
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("no download"), "{error:#}");
    }

    fn run(
        fixture: &Fixture,
        config: &UpdateConfig,
        host: &FakeHost,
        installation: Installation,
    ) -> Result<Prepared> {
        let transport = fixture.transport();
        download(
            &Inputs {
                config,
                transport: &transport,
                source: &Source::github(),
                host,
                platform: fixture.platform,
                arch: fixture.arch,
            },
            installation,
            &Release {
                version: fixture.version.into(),
                url: String::new(),
                published_at: Some("2027-03-05T12:00:00Z".into()),
            },
            |_, _| {},
        )
    }

    fn find_kept(
        config: &UpdateConfig,
        host: &FakeHost,
        installation: &Installation,
        platform: Platform,
    ) -> Result<Option<Prepared>> {
        kept(
            &Inputs {
                config,
                transport: &FakeTransport::default(),
                source: &Source::github(),
                host,
                platform,
                arch: "x86_64",
            },
            installation,
        )
    }

    fn portable_host() -> FakeHost {
        FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                b"new executable",
            )
            .with_version_output("zapfast 0.17.0")
    }

    /// A record an older version wrote has no date; the update stays usable,
    /// and the app decides what an unknown date means.
    #[test]
    fn a_kept_download_from_before_dates_has_none() {
        let directory = tempfile::tempdir().unwrap();
        let installation = portable(directory.path());
        let host = portable_host();
        let downloaded = run(&Fixture::default(), &config(), &host, installation.clone()).unwrap();
        let folder = downloaded.staged.directory.clone();
        let record = folder.join(stage::KEPT);
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
        value.as_object_mut().unwrap().remove("published_at");
        fs::write(&record, value.to_string()).unwrap();
        let host = portable_host();
        let kept = find_kept(&config(), &host, &installation, Platform::Linux)
            .unwrap()
            .expect("the download is kept");
        assert_eq!(kept.published_at(), None);
    }

    #[test]
    fn a_person_is_given_the_download_for_their_copy() {
        let fixture = Fixture::default();
        let transport = fixture.transport();
        let inputs = Inputs {
            config: &config(),
            transport: &transport,
            source: &Source::github(),
            host: &FakeHost::default(),
            platform: Platform::Linux,
            arch: "x86_64",
        };
        assert_eq!(
            link(&inputs, Kind::Portable, VERSION).unwrap(),
            asset_url(VERSION, &fixture.name())
        );
        // No download for this kind of copy: the app shows the release page.
        assert!(link(&inputs, Kind::AppImage, VERSION).is_err());
        // A Windows installer copy takes the package its release has.
        let fixture = Fixture {
            kind: Kind::WindowsInstaller,
            platform: Platform::Windows,
            msi: true,
            ..Fixture::default()
        };
        let transport = fixture.transport();
        let inputs = Inputs {
            platform: Platform::Windows,
            transport: &transport,
            ..inputs
        };
        assert!(
            link(&inputs, Kind::WindowsInstaller, VERSION)
                .unwrap()
                .ends_with("-setup.exe")
        );
    }

    #[test]
    fn a_download_is_kept_and_checked_again_by_a_later_run() {
        let directory = tempfile::tempdir().unwrap();
        let installation = portable(directory.path());
        let host = portable_host();
        let downloaded = run(&Fixture::default(), &config(), &host, installation.clone()).unwrap();
        let folder = downloaded.staged.directory.clone();
        assert!(folder.join(stage::KEPT).is_file());
        assert!(folder.join(stage::MANIFEST).is_file());
        assert!(folder.join(stage::SIGNATURE).is_file());
        drop(downloaded);
        // A later run: a fresh `Prepared` for the same folder, probed again.
        let host = portable_host();
        let kept = find_kept(&config(), &host, &installation, Platform::Linux)
            .unwrap()
            .expect("the download is kept");
        assert_eq!(kept.version(), "0.17.0");
        assert_eq!(kept.published_at(), Some("2027-03-05T12:00:00Z"));
        assert_eq!(kept.staged.directory, folder);
        assert_eq!(kept.staged.payload, folder.join("zapfast"));
        assert_eq!(host.version_probes(), [folder.join("zapfast")]);
        assert!(stage::unused(&folder), "checking writes no attempt marker");
    }

    #[test]
    fn a_kept_download_is_used_only_while_it_is_unused_and_newer() {
        let directory = tempfile::tempdir().unwrap();
        let installation = portable(directory.path());
        let downloaded = run(
            &Fixture::default(),
            &config(),
            &portable_host(),
            installation.clone(),
        )
        .unwrap();
        let folder = downloaded.staged.directory.clone();
        // Already this version, or newer: nothing to install.
        let current = UpdateConfig {
            current_version: "0.17.0",
            ..config()
        };
        assert!(
            find_kept(&current, &portable_host(), &installation, Platform::Linux)
                .unwrap()
                .is_none()
        );
        // Another installation's folder is not this one's update.
        let elsewhere = tempfile::tempdir().unwrap();
        assert!(
            find_kept(
                &config(),
                &portable_host(),
                &portable(elsewhere.path()),
                Platform::Linux
            )
            .unwrap()
            .is_none()
        );
        // Handed to a helper once: never again.
        fs::write(folder.join(stage::READY), b"").unwrap();
        assert!(
            find_kept(&config(), &portable_host(), &installation, Platform::Linux)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_kept_download_that_changed_is_removed() {
        for tamper in ["payload", "signature", "probe", "record"] {
            let directory = tempfile::tempdir().unwrap();
            let installation = portable(directory.path());
            let downloaded = run(
                &Fixture::default(),
                &config(),
                &portable_host(),
                installation.clone(),
            )
            .unwrap();
            let folder = downloaded.staged.directory.clone();
            let mut host = portable_host();
            match tamper {
                "payload" => fs::write(folder.join("zapfast"), b"something else").unwrap(),
                "signature" => fs::write(folder.join(stage::SIGNATURE), [0; 64]).unwrap(),
                "probe" => host = host.with_version_output("zapfast 0.16.0"),
                _ => {
                    // A record pointing outside its folder.
                    let mut staged = stage::read_kept(&folder).unwrap();
                    staged.payload = directory.path().join("zapfast");
                    fs::write(
                        folder.join(stage::KEPT),
                        serde_json::to_vec(&staged).unwrap(),
                    )
                    .unwrap();
                }
            }
            assert!(
                find_kept(&config(), &host, &installation, Platform::Linux).is_err(),
                "{tamper}"
            );
            assert!(!folder.exists(), "{tamper}: the folder is removed");
            untouched(directory.path());
        }
    }

    #[test]
    fn a_kept_installer_is_checked_against_its_signed_checksum() {
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("zapfast.exe");
        fs::write(&executable, b"the running app").unwrap();
        let installation = Installation {
            executable,
            kind: Kind::WindowsInstaller,
        };
        let fixture = Fixture {
            kind: Kind::WindowsInstaller,
            platform: Platform::Windows,
            package: b"setup program".to_vec(),
            ..Fixture::default()
        };
        let downloaded = run(
            &fixture,
            &config(),
            &FakeHost::default(),
            installation.clone(),
        )
        .unwrap();
        let payload = downloaded.staged.payload.clone();
        let host = FakeHost::default();
        let kept = find_kept(&config(), &host, &installation, Platform::Windows)
            .unwrap()
            .unwrap();
        assert_eq!(kept.staged.payload, payload);
        assert!(host.version_probes().is_empty());
        // A same-hash record for a package the manifest does not list.
        let mut staged = stage::read_kept(&kept.staged.directory).unwrap();
        let renamed = staged.directory.join("zapfast-v0.17.0-other.exe");
        fs::rename(&staged.payload, &renamed).unwrap();
        staged.payload = renamed;
        fs::write(
            staged.directory.join(stage::KEPT),
            serde_json::to_vec(&staged).unwrap(),
        )
        .unwrap();
        assert!(find_kept(&config(), &host, &installation, Platform::Windows).is_err());
    }

    fn portable(directory: &Path) -> Installation {
        let executable = directory.join("zapfast");
        fs::write(&executable, b"the running app").unwrap();
        Installation {
            executable,
            kind: Kind::Portable,
        }
    }

    fn untouched(directory: &Path) {
        assert_eq!(
            fs::read(directory.join("zapfast")).unwrap(),
            b"the running app"
        );
        assert_eq!(
            fs::read_dir(directory).unwrap().count(),
            1,
            "no staging folder is left behind"
        );
    }

    #[test]
    fn checksum_and_signature_downloads_overlap() {
        use crate::transport::{Request, Response};
        use std::sync::{Condvar, Mutex};
        use std::time::Duration;

        struct Coordinated {
            inner: FakeTransport,
            started: Mutex<usize>,
            ready: Condvar,
        }
        impl Transport for Coordinated {
            fn get(&self, request: &Request<'_>) -> Result<Response> {
                if request.url.ends_with("checksums.txt")
                    || request.url.ends_with("checksums.txt.sig")
                {
                    let mut started = self.started.lock().unwrap();
                    *started += 1;
                    self.ready.notify_all();
                    let (started, _) = self
                        .ready
                        .wait_timeout_while(started, Duration::from_secs(2), |started| *started < 2)
                        .unwrap();
                    ensure!(*started == 2, "signed metadata requests did not overlap");
                }
                self.inner.get(request)
            }
        }

        let fixture = Fixture::default();
        let transport = Coordinated {
            inner: fixture.transport(),
            started: Mutex::new(0),
            ready: Condvar::new(),
        };
        let directory = tempfile::tempdir().unwrap();
        let host = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                b"new executable",
            )
            .with_version_output("zapfast 0.17.0");
        download(
            &Inputs {
                config: &config(),
                transport: &transport,
                source: &Source::github(),
                host: &host,
                platform: fixture.platform,
                arch: fixture.arch,
            },
            portable(directory.path()),
            &Release {
                version: VERSION.into(),
                url: String::new(),
                published_at: None,
            },
            |_, _| {},
        )
        .unwrap();
    }

    #[test]
    fn fragmented_packages_flush_the_final_partial_buffer() {
        use crate::transport::{Request, Response};

        struct Fragmented(Box<dyn Read + Send>);
        impl Read for Fragmented {
            fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
                let count = bytes.len().min(1023);
                self.0.read(&mut bytes[..count])
            }
        }
        struct FragmentedTransport(FakeTransport);
        impl Transport for FragmentedTransport {
            fn get(&self, request: &Request<'_>) -> Result<Response> {
                let mut response = self.0.get(request)?;
                response.body = Box::new(Fragmented(response.body));
                Ok(response)
            }
        }

        let fixture = Fixture {
            package: (0..512 * 1024 + 17).map(|i| (i % 251) as u8).collect(),
            kind: Kind::WindowsInstaller,
            platform: Platform::Windows,
            ..Fixture::default()
        };
        let transport = FragmentedTransport(fixture.transport());
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("zapfast.exe");
        fs::write(&executable, b"running app").unwrap();
        let mut reported = (0, 0);
        let prepared = download(
            &Inputs {
                config: &config(),
                transport: &transport,
                source: &Source::github(),
                host: &FakeHost::default(),
                platform: fixture.platform,
                arch: fixture.arch,
            },
            Installation {
                executable,
                kind: fixture.kind,
            },
            &Release {
                version: VERSION.into(),
                url: String::new(),
                published_at: None,
            },
            |received, total| reported = (received, total),
        )
        .unwrap();
        assert_eq!(fs::read(&prepared.staged.payload).unwrap(), fixture.package);
        assert_eq!(
            prepared.staged.sha256,
            hex(&Sha256::digest(&fixture.package))
        );
        assert_eq!(
            reported,
            (fixture.package.len() as u64, fixture.package.len() as u64)
        );
    }

    #[test]
    fn a_downloaded_package_is_rechecked_before_handoff() {
        let fixture = Fixture {
            kind: Kind::WindowsInstaller,
            platform: Platform::Windows,
            ..Fixture::default()
        };
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("zapfast.exe");
        fs::write(&executable, b"running app").unwrap();
        let host = FakeHost::default();
        let prepared = run(
            &fixture,
            &config(),
            &host,
            Installation {
                executable,
                kind: fixture.kind,
            },
        )
        .unwrap();
        assert_eq!(
            prepared.staged.sha256,
            hex(&Sha256::digest(&fixture.package))
        );
        fs::write(&prepared.staged.payload, b"changed since download").unwrap();
        let error = crate::helper::handoff(&config(), &host, prepared, Vec::new()).unwrap_err();
        assert!(
            error.to_string().contains("staged update changed"),
            "{error:#}"
        );
    }

    #[test]
    fn invalid_disk_images_are_rejected_before_mounting() {
        for (listed_digest, signed_manifest, message) in [
            (Some("0".repeat(64)), None, "verified"),
            (None, Some("a different manifest".into()), "signature"),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let app = directory.path().join("ZapFast.app");
            crate::testing::bundle(&app, "zapfast", b"old executable", b"metadata");
            let fixture = Fixture {
                kind: Kind::MacBundle,
                platform: Platform::MacOs,
                listed_digest,
                signed_manifest,
                ..Fixture::default()
            };
            let host = FakeHost::default().with_image(Path::new(&fixture.name()), |_| {
                panic!("an unverified disk image must never be mounted")
            });
            let error = run(
                &fixture,
                &config(),
                &host,
                Installation {
                    executable: app.join("Contents/MacOS/zapfast"),
                    kind: Kind::MacBundle,
                },
            )
            .unwrap_err();
            assert!(error.to_string().contains(message), "{error:#}");
            assert_eq!(
                fs::read(app.join("Contents/MacOS/zapfast")).unwrap(),
                b"old executable"
            );
            assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn a_verified_portable_download_is_unpacked_and_checked() {
        let directory = tempfile::tempdir().unwrap();
        let host = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                b"new executable",
            )
            .with_version_output("zapfast 0.17.0");
        let prepared = run(
            &Fixture::default(),
            &config(),
            &host,
            portable(directory.path()),
        )
        .unwrap();
        let staged = &prepared.staged;
        assert_eq!(prepared.version(), "0.17.0");
        assert_eq!(staged.payload, staged.directory.join("zapfast"));
        assert_eq!(fs::read(&staged.payload).unwrap(), b"new executable");
        assert_eq!(staged.sha256, hex(&Sha256::digest(b"new executable")));
        assert!(
            !staged
                .directory
                .join("zapfast-v0.17.0-x86_64-unknown-linux-gnu.tar.gz")
                .exists(),
            "the archive is removed after unpacking"
        );
        assert_eq!(host.version_probes(), std::slice::from_ref(&staged.payload));
        // It finds the libraries beside the installed copy, which a
        // portable update keeps, not beside itself in the staging folder.
        assert_eq!(
            host.probe_libraries(),
            [Some(directory.path().to_path_buf())]
        );
        assert_eq!(staged.directory.parent(), Some(directory.path()));
    }

    /// An archive with the app as `zapfast-gui` beside a `zapfast`
    /// command-line tool: the app is unpacked, probed and staged; the tool is
    /// never taken, and the probe still expects the slug.
    #[test]
    fn a_named_portable_executable_is_the_one_staged() {
        let directory = tempfile::tempdir().unwrap();
        let config = UpdateConfig {
            portable_executable: Some("zapfast-gui"),
            ..config()
        };
        let executable = directory.path().join("zapfast-gui");
        fs::write(&executable, b"the running app").unwrap();
        fs::write(directory.path().join("zapfast"), b"the running tool").unwrap();
        let host = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                b"new tool",
            )
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast-gui",
                b"new app",
            )
            .with_version_output("zapfast 0.17.0");
        let prepared = run(
            &Fixture::default(),
            &config,
            &host,
            Installation {
                executable,
                kind: Kind::Portable,
            },
        )
        .unwrap();
        let staged = &prepared.staged;
        assert_eq!(staged.payload, staged.directory.join("zapfast-gui"));
        assert_eq!(fs::read(&staged.payload).unwrap(), b"new app");
        assert!(!staged.directory.join("zapfast").exists());
        assert_eq!(host.version_probes(), std::slice::from_ref(&staged.payload));
        assert_eq!(
            fs::read(directory.path().join("zapfast")).unwrap(),
            b"the running tool"
        );
        assert_eq!(
            release::portable_executable(&config, Platform::Windows),
            "zapfast-gui.exe"
        );

        // An archive without the app is refused, not satisfied by the tool.
        let only_tool = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                b"new tool",
            )
            .with_version_output("zapfast 0.17.0");
        let other = tempfile::tempdir().unwrap();
        let executable = other.path().join("zapfast-gui");
        fs::write(&executable, b"the running app").unwrap();
        assert!(
            run(
                &Fixture::default(),
                &config,
                &only_tool,
                Installation {
                    executable,
                    kind: Kind::Portable,
                },
            )
            .is_err()
        );
        assert_eq!(fs::read_dir(other.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_wrong_version_answer_discards_the_download() {
        let directory = tempfile::tempdir().unwrap();
        for answer in ["zapfast 0.16.3", "spotifast 0.17.0", "zapfast 0.17.0 extra"] {
            let host = FakeHost::default()
                .with_archive_entry(
                    "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                    b"new executable",
                )
                .with_version_output(answer);
            let error = run(
                &Fixture::default(),
                &config(),
                &host,
                portable(directory.path()),
            )
            .unwrap_err();
            assert!(error.to_string().contains("wrong version"), "{error:#}");
            untouched(directory.path());
        }
        // A legacy name is a valid answer.
        let host = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                b"new executable",
            )
            .with_version_output("fastsapp 0.17.0");
        run(
            &Fixture::default(),
            &config(),
            &host,
            portable(directory.path()),
        )
        .unwrap();
    }

    #[test]
    fn checksum_and_signature_failures_leave_nothing_behind() {
        let forged = format!(
            "{}  zapfast-v0.17.0-x86_64-unknown-linux-gnu.tar.gz\n",
            "0".repeat(64)
        );
        for (fixture, message) in [
            (
                Fixture {
                    listed_digest: Some("0".repeat(64)),
                    ..Fixture::default()
                },
                "verified",
            ),
            (
                Fixture {
                    published_size: Some(19),
                    ..Fixture::default()
                },
                "interrupted",
            ),
            (
                Fixture {
                    published_size: Some(4),
                    ..Fixture::default()
                },
                "exceeds",
            ),
            (
                Fixture {
                    signed_manifest: Some(forged),
                    ..Fixture::default()
                },
                "signature",
            ),
            (
                Fixture {
                    signature: false,
                    ..Fixture::default()
                },
                "checksums.txt.sig",
            ),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let host = FakeHost::default();
            let transport = fixture.transport();
            let error = download(
                &Inputs {
                    config: &config(),
                    transport: &transport,
                    source: &Source::github(),
                    host: &host,
                    platform: fixture.platform,
                    arch: fixture.arch,
                },
                portable(directory.path()),
                &Release {
                    version: VERSION.into(),
                    url: String::new(),
                    published_at: None,
                },
                |_, _| {},
            )
            .unwrap_err();
            assert!(error.to_string().contains(message), "{message}: {error:#}");
            untouched(directory.path());
            if message == "signature" || message == "checksums.txt.sig" {
                assert!(
                    !transport
                        .requested()
                        .iter()
                        .any(|url| url.contains("release-assets")),
                    "an unauthorized manifest never leads to a package download"
                );
            }
        }
    }

    #[test]
    fn a_signature_from_an_additional_key_is_accepted() {
        let directory = tempfile::tempdir().unwrap();
        let other = ring::signature::Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let other = hex(other.public_key().as_ref());
        let fixture = crate::testing::fixture_key_hex();
        let config = UpdateConfig {
            publisher_key: Some(Box::leak(other.into_boxed_str())),
            additional_publisher_keys: Box::leak(vec![fixture].into_boxed_slice()),
            ..ZAPFAST
        };
        let host = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                b"new executable",
            )
            .with_version_output("zapfast 0.17.0");
        let prepared = run(
            &Fixture::default(),
            &config,
            &host,
            portable(directory.path()),
        )
        .expect("a release signed with a key in rotation is accepted");
        assert_eq!(prepared.version(), "0.17.0");
    }

    #[test]
    fn a_signature_from_another_key_is_refused() {
        let directory = tempfile::tempdir().unwrap();
        let other = ring::signature::Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let key = hex(other.public_key().as_ref());
        let config = UpdateConfig {
            publisher_key: Some(Box::leak(key.into_boxed_str())),
            ..ZAPFAST
        };
        let error = run(
            &Fixture::default(),
            &config,
            &FakeHost::default(),
            portable(directory.path()),
        )
        .unwrap_err();
        assert!(error.to_string().contains("signature"), "{error:#}");
        untouched(directory.path());
    }

    #[test]
    fn without_a_publisher_key_the_checksum_file_alone_is_trusted() {
        let directory = tempfile::tempdir().unwrap();
        let host = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                b"new executable",
            )
            .with_version_output("zapfast 0.17.0");
        let unsigned = UpdateConfig {
            publisher_key: None,
            ..ZAPFAST
        };
        let fixture = Fixture {
            signature: false,
            ..Fixture::default()
        };
        run(&fixture, &unsigned, &host, portable(directory.path())).unwrap();
        let fixture = Fixture {
            listed_digest: Some("0".repeat(64)),
            signature: false,
            ..Fixture::default()
        };
        let other = tempfile::tempdir().unwrap();
        assert!(run(&fixture, &unsigned, &host, portable(other.path())).is_err());
        untouched(other.path());
    }

    #[test]
    fn the_windows_installer_is_staged_as_downloaded() {
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("zapfast.exe");
        fs::write(&executable, b"the running app").unwrap();
        let fixture = Fixture {
            kind: Kind::WindowsInstaller,
            platform: Platform::Windows,
            package: b"setup program".to_vec(),
            ..Fixture::default()
        };
        let host = FakeHost::default();
        let prepared = run(
            &fixture,
            &config(),
            &host,
            Installation {
                executable,
                kind: Kind::WindowsInstaller,
            },
        )
        .unwrap();
        assert!(
            prepared
                .staged
                .payload
                .ends_with("zapfast-v0.17.0-x86_64-pc-windows-msvc-setup.exe")
        );
        assert_eq!(
            fs::read(&prepared.staged.payload).unwrap(),
            b"setup program"
        );
        assert!(host.version_probes().is_empty());
    }

    /// From the release that ships both, a Windows installation updates
    /// through the Windows Installer package, verified the same way.
    #[test]
    fn a_windows_installer_package_is_preferred_to_the_setup_program() {
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("zapfast.exe");
        fs::write(&executable, b"the running app").unwrap();
        let fixture = Fixture {
            kind: Kind::WindowsInstaller,
            platform: Platform::Windows,
            package: b"windows installer package".to_vec(),
            msi: true,
            ..Fixture::default()
        };
        let installation = Installation {
            executable,
            kind: Kind::WindowsInstaller,
        };
        let prepared = run(
            &fixture,
            &config(),
            &FakeHost::default(),
            installation.clone(),
        )
        .unwrap();
        assert!(
            prepared
                .staged
                .payload
                .ends_with("zapfast-v0.17.0-x86_64-pc-windows-msvc.msi")
        );
        assert_eq!(
            fs::read(&prepared.staged.payload).unwrap(),
            b"windows installer package"
        );
        prepared.discard();
        // The package's checksum is checked like any other.
        let fixture = Fixture {
            listed_digest: Some("0".repeat(64)),
            ..fixture
        };
        assert!(run(&fixture, &config(), &FakeHost::default(), installation).is_err());
    }

    #[test]
    fn assets_outside_the_release_are_refused() {
        let directory = tempfile::tempdir().unwrap();
        let fixture = Fixture::default();
        let name = fixture.name();
        let metadata = serde_json::json!({"tag_name": "v0.17.0", "assets": [
            {"name": name, "size": 18, "browser_download_url": "https://github.com/crmne/other/releases/download/v0.17.0/x"},
            {"name": "checksums.txt", "size": 10, "browser_download_url": asset_url(VERSION, "checksums.txt")},
            {"name": "checksums.txt.sig", "size": 64, "browser_download_url": asset_url(VERSION, "checksums.txt.sig")},
        ]});
        let transport = FakeTransport::default().serve(
            "https://api.github.com/repos/crmne/zapfast/releases/tags/v0.17.0",
            metadata.to_string().as_bytes(),
        );
        let error = download(
            &Inputs {
                config: &config(),
                transport: &transport,
                source: &Source::github(),
                host: &FakeHost::default(),
                platform: Platform::Linux,
                arch: "x86_64",
            },
            portable(directory.path()),
            &Release {
                version: VERSION.into(),
                url: String::new(),
                published_at: None,
            },
            |_, _| {},
        )
        .unwrap_err();
        assert!(error.to_string().contains("does not belong"), "{error:#}");
        untouched(directory.path());
    }

    #[test]
    fn a_changed_or_prerelease_tag_is_refused() {
        for metadata in [
            serde_json::json!({"tag_name": "v0.17.1", "assets": []}),
            serde_json::json!({"tag_name": "v0.17.0", "prerelease": true, "assets": []}),
            serde_json::json!({"tag_name": "v0.17.0", "draft": true, "assets": []}),
        ] {
            let transport = FakeTransport::default().serve(
                "https://api.github.com/repos/crmne/zapfast/releases/tags/v0.17.0",
                metadata.to_string().as_bytes(),
            );
            let directory = tempfile::tempdir().unwrap();
            let error = download(
                &Inputs {
                    config: &config(),
                    transport: &transport,
                    source: &Source::github(),
                    host: &FakeHost::default(),
                    platform: Platform::Linux,
                    arch: "x86_64",
                },
                portable(directory.path()),
                &Release {
                    version: VERSION.into(),
                    url: String::new(),
                    published_at: None,
                },
                |_, _| {},
            )
            .unwrap_err();
            assert!(error.to_string().contains("changed"), "{error:#}");
        }
    }

    #[test]
    fn invalid_versions_never_reach_a_request() {
        let transport = FakeTransport::default();
        let directory = tempfile::tempdir().unwrap();
        for version in ["0.17.0-rc1", "../0.17.0", "0.17"] {
            assert!(
                download(
                    &Inputs {
                        config: &config(),
                        transport: &transport,
                        source: &Source::github(),
                        host: &FakeHost::default(),
                        platform: Platform::Linux,
                        arch: "x86_64",
                    },
                    portable(directory.path()),
                    &Release {
                        version: version.into(),
                        url: String::new(),
                        published_at: None,
                    },
                    |_, _| {},
                )
                .is_err()
            );
        }
        assert!(transport.requested().is_empty());
    }

    #[test]
    fn an_apple_silicon_only_release_is_downloaded_as_its_arm64_disk_image() {
        let directory = tempfile::tempdir().unwrap();
        let app = directory.path().join("ZapFast.app");
        crate::testing::bundle(&app, "zapfast", b"old executable", b"old metadata");
        let installation = Installation {
            executable: app.join("Contents/MacOS/zapfast"),
            kind: Kind::MacBundle,
        };
        let config = UpdateConfig {
            mac_target: crate::MacTarget::Arm64Only,
            ..config()
        };
        let fixture = Fixture {
            kind: Kind::MacBundle,
            platform: Platform::MacOs,
            arch: "aarch64",
            mac_target: crate::MacTarget::Arm64Only,
            package: b"disk image".to_vec(),
            ..Fixture::default()
        };
        assert_eq!(fixture.name(), "zapfast-v0.17.0-macos-arm64.dmg");
        let host = FakeHost::default()
            .with_image(Path::new(&fixture.name()), |volume| {
                crate::testing::bundle(
                    &volume.join("ZapFast.app"),
                    "zapfast",
                    b"new executable",
                    b"new metadata",
                );
            })
            .with_any_bundle("me.paolino.fastsapp", "zapfast", "0.17.0")
            .with_version_output("zapfast 0.17.0");
        let transport = fixture.transport();
        let prepared = download(
            &Inputs {
                config: &config,
                transport: &transport,
                source: &Source::github(),
                host: &host,
                platform: Platform::MacOs,
                arch: "aarch64",
            },
            installation.clone(),
            &Release {
                version: VERSION.into(),
                url: String::new(),
                published_at: None,
            },
            |_, _| {},
        )
        .unwrap();
        assert!(
            prepared
                .staged
                .payload
                .ends_with("zapfast-v0.17.0-macos-arm64.dmg")
        );
        assert!(
            transport
                .requested()
                .contains(&asset_url(VERSION, "zapfast-v0.17.0-macos-arm64.dmg"))
        );

        // An x86_64 copy is refused before anything is requested.
        let transport = fixture.transport();
        let error = download(
            &Inputs {
                config: &config,
                transport: &transport,
                source: &Source::github(),
                host: &host,
                platform: Platform::MacOs,
                arch: "x86_64",
            },
            installation,
            &Release {
                version: VERSION.into(),
                url: String::new(),
                published_at: None,
            },
            |_, _| {},
        )
        .unwrap_err();
        assert_eq!(
            error.downcast_ref::<crate::Unsupported>(),
            Some(&crate::Unsupported::Platform)
        );
        assert!(transport.requested().is_empty());
    }

    fn alpha_config(current: &'static str) -> UpdateConfig {
        UpdateConfig {
            current_version: current,
            prereleases: crate::Prereleases::WhenRunningPrerelease,
            ..config()
        }
    }

    #[test]
    fn a_prerelease_downloads_verifies_and_stages_on_the_channel() {
        let directory = tempfile::tempdir().unwrap();
        let host = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.3.0-alpha.10-x86_64-unknown-linux-gnu/zapfast",
                b"new alpha",
            )
            .with_version_output("zapfast 0.3.0-alpha.10");
        let fixture = Fixture {
            version: "0.3.0-alpha.10",
            prerelease: true,
            ..Fixture::default()
        };
        assert_eq!(
            fixture.name(),
            "zapfast-v0.3.0-alpha.10-x86_64-unknown-linux-gnu.tar.gz"
        );
        let prepared = run(
            &fixture,
            &alpha_config("0.3.0-alpha.9"),
            &host,
            portable(directory.path()),
        )
        .unwrap();
        let staged = &prepared.staged;
        assert_eq!(prepared.version(), "0.3.0-alpha.10");
        assert_eq!(staged.payload, staged.directory.join("zapfast"));
        assert_eq!(fs::read(&staged.payload).unwrap(), b"new alpha");
        assert_eq!(host.version_probes(), std::slice::from_ref(&staged.payload));
        staged
            .check_layout(&alpha_config("0.3.0-alpha.9"), &staged.file("handoff.json"))
            .expect("the helper of the alpha that downloaded it accepts the job");
        staged
            .check_layout(
                &alpha_config("0.3.0-alpha.10"),
                &staged.file("handoff.json"),
            )
            .expect("the relaunched alpha accepts its receipt");

        // The probe must name the exact pre-release.
        let other = tempfile::tempdir().unwrap();
        let wrong = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.3.0-alpha.10-x86_64-unknown-linux-gnu/zapfast",
                b"new alpha",
            )
            .with_version_output("zapfast 0.3.0");
        let error = run(
            &fixture,
            &alpha_config("0.3.0-alpha.9"),
            &wrong,
            portable(other.path()),
        )
        .unwrap_err();
        assert!(error.to_string().contains("wrong version"), "{error:#}");
        untouched(other.path());
    }

    #[test]
    fn a_stable_build_never_downloads_a_prerelease() {
        let fixture = Fixture {
            version: "0.3.0-alpha.10",
            prerelease: true,
            ..Fixture::default()
        };
        for config in [
            // Asked for pre-releases, but runs a stable version.
            alpha_config("0.2.0"),
            // Runs a pre-release without asking.
            UpdateConfig {
                current_version: "0.3.0-alpha.9",
                ..config()
            },
        ] {
            let directory = tempfile::tempdir().unwrap();
            let transport = fixture.transport();
            let error = download(
                &Inputs {
                    config: &config,
                    transport: &transport,
                    source: &Source::github(),
                    host: &FakeHost::default(),
                    platform: Platform::Linux,
                    arch: "x86_64",
                },
                portable(directory.path()),
                &Release {
                    version: fixture.version.into(),
                    url: String::new(),
                    published_at: None,
                },
                |_, _| {},
            )
            .unwrap_err();
            assert!(
                error.to_string().contains("Invalid release version"),
                "{error:#}"
            );
            assert!(transport.requested().is_empty());
            untouched(directory.path());
        }
    }

    #[test]
    fn unsafe_prerelease_versions_never_reach_a_request_on_the_channel() {
        let transport = FakeTransport::default();
        let directory = tempfile::tempdir().unwrap();
        for version in [
            "0.3.0-alpha/../../x",
            "0.3.0-alpha\\x",
            "0.3.0-alpha..1",
            "0.3.0-alpha.1+build",
            "0.3.0-alpha 1",
            "../0.3.0",
        ] {
            assert!(
                download(
                    &Inputs {
                        config: &alpha_config("0.3.0-alpha.1"),
                        transport: &transport,
                        source: &Source::github(),
                        host: &FakeHost::default(),
                        platform: Platform::Linux,
                        arch: "x86_64",
                    },
                    portable(directory.path()),
                    &Release {
                        version: version.into(),
                        url: String::new(),
                        published_at: None,
                    },
                    |_, _| {},
                )
                .is_err(),
                "{version}"
            );
        }
        assert!(transport.requested().is_empty());
    }

    #[test]
    fn a_stable_release_flagged_prerelease_is_accepted_only_on_the_channel() {
        let fixture = Fixture {
            prerelease: true,
            ..Fixture::default()
        };
        let host = || {
            FakeHost::default()
                .with_archive_entry(
                    "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                    b"new executable",
                )
                .with_version_output("zapfast 0.17.0")
        };
        let directory = tempfile::tempdir().unwrap();
        run(
            &fixture,
            &alpha_config("0.17.0-alpha.3"),
            &host(),
            portable(directory.path()),
        )
        .unwrap();
        let other = tempfile::tempdir().unwrap();
        let error = run(&fixture, &config(), &host(), portable(other.path())).unwrap_err();
        assert!(error.to_string().contains("changed"), "{error:#}");
    }

    #[test]
    fn progress_is_reported_up_to_the_published_size() {
        let directory = tempfile::tempdir().unwrap();
        let host = FakeHost::default()
            .with_archive_entry(
                "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                b"new executable",
            )
            .with_version_output("zapfast 0.17.0");
        let fixture = Fixture {
            package: vec![7; 3 * 1024 * 1024 + 5],
            ..Fixture::default()
        };
        let transport = fixture.transport();
        let mut reports = Vec::new();
        download(
            &Inputs {
                config: &config(),
                transport: &transport,
                source: &Source::github(),
                host: &host,
                platform: Platform::Linux,
                arch: "x86_64",
            },
            portable(directory.path()),
            &Release {
                version: VERSION.into(),
                url: String::new(),
                published_at: None,
            },
            |received, total| reports.push((received, total)),
        )
        .unwrap();
        let total = fixture.package.len() as u64;
        assert!(reports.len() >= 4, "{reports:?}");
        assert_eq!(reports.last(), Some(&(total, total)));
        assert!(reports.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }

    /// An AppImage downloads as the release's AppImage, verified against
    /// the signed checksums, probed, and staged with the running
    /// AppImage's permissions.
    #[test]
    fn an_appimage_downloads_the_releases_appimage_for_its_processor() {
        for (arch, name) in [
            ("x86_64", "zapfast-0.17.0-x86_64.AppImage"),
            ("aarch64", "zapfast-0.17.0-aarch64.AppImage"),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let executable = directory.path().join("ZapFast.AppImage");
            fs::write(&executable, b"the running appimage").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&executable, fs::Permissions::from_mode(0o750)).unwrap();
            }
            let fixture = Fixture {
                kind: Kind::AppImage,
                arch,
                package: b"new appimage".to_vec(),
                ..Fixture::default()
            };
            assert_eq!(fixture.name(), name);
            let host = FakeHost::default().with_version_output("zapfast 0.17.0");
            let transport = fixture.transport();
            let prepared = download(
                &Inputs {
                    config: &config(),
                    transport: &transport,
                    source: &Source::github(),
                    host: &host,
                    platform: Platform::Linux,
                    arch,
                },
                Installation {
                    executable: executable.clone(),
                    kind: Kind::AppImage,
                },
                &Release {
                    version: VERSION.into(),
                    url: String::new(),
                    published_at: None,
                },
                |_, _| {},
            )
            .unwrap();
            let staged = &prepared.staged;
            assert_eq!(staged.payload, staged.directory.join(name));
            assert_eq!(fs::read(&staged.payload).unwrap(), b"new appimage");
            assert_eq!(staged.sha256, hex(&Sha256::digest(b"new appimage")));
            assert_eq!(host.version_probes(), std::slice::from_ref(&staged.payload));
            assert!(transport.requested().contains(&asset_url(VERSION, name)));
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(
                    fs::metadata(&staged.payload).unwrap().permissions().mode() & 0o777,
                    0o750
                );
            }
            assert_eq!(
                fs::read(&executable).unwrap(),
                b"the running appimage",
                "nothing is replaced before the handoff"
            );
        }
    }

    /// ZapFast after renaming its downloads to names people read.
    fn renamed_config() -> UpdateConfig {
        fn stem(version: &str, target: &str) -> String {
            let system = match target {
                "macos-universal" => "macOS-universal",
                "macos-arm64" => "macOS-arm64",
                "x86_64-pc-windows-msvc" => "Windows-x64",
                "aarch64-pc-windows-msvc" => "Windows-arm64",
                "x86_64-unknown-linux-gnu" => "Linux-x64",
                "aarch64-unknown-linux-gnu" => "Linux-arm64",
                other => other,
            };
            format!("ZapFast-{version}-{system}")
        }
        UpdateConfig {
            asset_stem: Some(stem),
            ..config()
        }
    }

    /// A signed release attaching `names`, each file's contents its name.
    fn release_of(names: &[&str]) -> FakeTransport {
        let manifest: String = names
            .iter()
            .map(|name| format!("{}  {name}\n", hex(&Sha256::digest(name.as_bytes()))))
            .collect();
        let signature = fixture_key().sign(manifest.as_bytes());
        let mut assets: Vec<_> = names
            .iter()
            .map(|name| serde_json::json!({"name": name, "size": name.len(), "browser_download_url": asset_url(VERSION, name)}))
            .collect();
        assets.push(serde_json::json!({"name": "checksums.txt", "size": manifest.len(), "browser_download_url": asset_url(VERSION, "checksums.txt")}));
        assets.push(serde_json::json!({"name": "checksums.txt.sig", "size": 64, "browser_download_url": asset_url(VERSION, "checksums.txt.sig")}));
        let metadata = serde_json::json!({"tag_name": format!("v{VERSION}"), "draft": false, "prerelease": false, "assets": assets});
        let mut transport = FakeTransport::default()
            .serve(
                &format!("https://api.github.com/repos/crmne/zapfast/releases/tags/v{VERSION}"),
                metadata.to_string().as_bytes(),
            )
            .serve(&asset_url(VERSION, "checksums.txt"), manifest.as_bytes())
            .serve(&asset_url(VERSION, "checksums.txt.sig"), signature.as_ref());
        for name in names {
            transport = transport.serve(&asset_url(VERSION, name), name.as_bytes());
        }
        transport
    }

    /// Which file a copy of `kind` downloads from a release of `names`.
    fn downloaded(
        config: &UpdateConfig,
        names: &[&str],
        kind: Kind,
        platform: Platform,
    ) -> Result<String> {
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join(match kind {
            Kind::AppImage => "ZapFast.AppImage",
            _ => "zapfast.exe",
        });
        fs::write(&executable, b"the running app").unwrap();
        let transport = release_of(names);
        let release = Release {
            version: VERSION.into(),
            url: String::new(),
            published_at: None,
        };
        verify(
            config,
            &transport,
            &Source::github(),
            platform,
            "x86_64",
            &release,
        )?;
        let prepared = download(
            &Inputs {
                config,
                transport: &transport,
                source: &Source::github(),
                host: &FakeHost::default()
                    .with_version_output("zapfast 0.17.0")
                    .with_archive_entry(
                        "zapfast-v0.17.0-x86_64-unknown-linux-gnu/zapfast",
                        b"the unpacked app",
                    ),
                platform,
                arch: "x86_64",
            },
            Installation { executable, kind },
            &release,
            |_, _| {},
        )?;
        Ok(String::from_utf8(fs::read(&prepared.staged.payload)?)?)
    }

    const OLD: [&str; 3] = [
        "zapfast-v0.17.0-x86_64-pc-windows-msvc.msi",
        "zapfast-0.17.0-x86_64.AppImage",
        "zapfast-v0.17.0-macos-universal.dmg",
    ];
    const NEW: [&str; 3] = [
        "ZapFast-0.17.0-Windows-x64.msi",
        "ZapFast-0.17.0-Linux-x64.AppImage",
        "ZapFast-0.17.0-macOS-universal.dmg",
    ];

    /// A release that renames its downloads keeps their old names too, for
    /// copies installed before: those take the old names, and copies that
    /// know the new ones take those.
    #[test]
    fn renamed_downloads_are_taken_first_and_old_names_by_old_copies() {
        let both: Vec<&str> = OLD.iter().chain(NEW.iter()).copied().collect();
        for (kind, platform, old, new) in [
            (Kind::WindowsInstaller, Platform::Windows, OLD[0], NEW[0]),
            (Kind::AppImage, Platform::Linux, OLD[1], NEW[1]),
        ] {
            assert_eq!(downloaded(&config(), &both, kind, platform).unwrap(), old);
            assert_eq!(
                downloaded(&renamed_config(), &both, kind, platform).unwrap(),
                new
            );
            // A release with only the new names, after the old ones go.
            assert_eq!(
                downloaded(&renamed_config(), &NEW, kind, platform).unwrap(),
                new
            );
            assert!(downloaded(&config(), &NEW, kind, platform).is_err());
            // And one from before the rename.
            assert_eq!(
                downloaded(&renamed_config(), &OLD, kind, platform).unwrap(),
                old
            );
        }
    }

    #[test]
    fn a_renamed_macs_disk_image_is_verified_and_linked_under_either_name() {
        for (names, wanted) in [(&NEW[..], NEW[2]), (&OLD[..], OLD[2])] {
            let transport = release_of(names);
            let release = Release {
                version: VERSION.into(),
                url: String::new(),
                published_at: None,
            };
            let verified = verify(
                &renamed_config(),
                &transport,
                &Source::github(),
                Platform::MacOs,
                "aarch64",
                &release,
            )
            .unwrap();
            assert!(verified.lists(wanted));
            let inputs = Inputs {
                config: &renamed_config(),
                transport: &transport,
                source: &Source::github(),
                host: &FakeHost::default(),
                platform: Platform::MacOs,
                arch: "aarch64",
            };
            assert_eq!(
                link(&inputs, Kind::MacBundle, VERSION).unwrap(),
                asset_url(VERSION, wanted)
            );
        }
        // A copy that doesn't know the new names finds nothing for its Mac.
        assert!(
            verify(
                &config(),
                &release_of(&NEW),
                &Source::github(),
                Platform::MacOs,
                "aarch64",
                &Release {
                    version: VERSION.into(),
                    url: String::new(),
                    published_at: None,
                },
            )
            .is_err()
        );
    }

    /// A renamed archive still holds the app under the
    /// `<slug>-v<version>-<target>` folder, whatever the archive is called.
    #[test]
    fn a_renamed_portable_archive_unpacks_from_its_usual_folder() {
        for archive in [
            "ZapFast-0.17.0-Linux-x64.tar.gz",
            "zapfast-v0.17.0-x86_64-unknown-linux-gnu.tar.gz",
        ] {
            assert_eq!(
                downloaded(
                    &renamed_config(),
                    &[archive],
                    Kind::Portable,
                    Platform::Linux
                )
                .unwrap(),
                "the unpacked app"
            );
        }
    }

    /// An app whose names come from its own version rather than the one
    /// asked for: every release would carry the same names, so a release
    /// could pass off an older signed download as its own.
    fn stale_config() -> UpdateConfig {
        UpdateConfig {
            asset_stem: Some(|_, target| format!("ZapFast-0.16.3-{target}")),
            ..config()
        }
    }

    const STALE: [&str; 3] = [
        "ZapFast-0.16.3-x86_64-pc-windows-msvc.msi",
        "ZapFast-0.16.3-x86_64-unknown-linux-gnu.AppImage",
        "ZapFast-0.16.3-macos-universal.dmg",
    ];

    /// An app running a release candidate whose names are fixed at that
    /// candidate's version: they start with the final version, but name the
    /// candidate's downloads, not the final release's.
    fn candidate_config() -> UpdateConfig {
        UpdateConfig {
            current_version: "0.17.0-rc.1",
            prereleases: crate::Prereleases::WhenRunningPrerelease,
            asset_stem: Some(|_, target| format!("ZapFast-0.17.0-rc.1-{target}")),
            ..config()
        }
    }

    const CANDIDATE: [&str; 3] = [
        "ZapFast-0.17.0-rc.1-x86_64-pc-windows-msvc.msi",
        "ZapFast-0.17.0-rc.1-x86_64-unknown-linux-gnu.AppImage",
        "ZapFast-0.17.0-rc.1-macos-universal.dmg",
    ];

    /// `config`'s names, signed in release [`VERSION`] as `stale`, are not
    /// verified, linked or downloaded; the usual names are taken instead.
    fn assert_names_ignored(config: &UpdateConfig, stale: &[&str; 3]) {
        let release = Release {
            version: VERSION.into(),
            url: String::new(),
            published_at: None,
        };
        let with_old: Vec<&str> = stale.iter().chain(OLD.iter()).copied().collect();
        for (platform, arch) in [
            (Platform::Windows, "x86_64"),
            (Platform::Linux, "x86_64"),
            (Platform::MacOs, "aarch64"),
        ] {
            assert!(
                verify(
                    config,
                    &release_of(stale),
                    &Source::github(),
                    platform,
                    arch,
                    &release,
                )
                .is_err(),
                "{platform:?}"
            );
        }
        // Downloads take the usual names instead.
        for (kind, platform, old) in [
            (Kind::WindowsInstaller, Platform::Windows, OLD[0]),
            (Kind::AppImage, Platform::Linux, OLD[1]),
        ] {
            assert_eq!(downloaded(config, &with_old, kind, platform).unwrap(), old);
        }
        for (names, wanted) in [(&stale[..], None), (&with_old[..], Some(OLD[2]))] {
            let transport = release_of(names);
            let inputs = Inputs {
                config,
                transport: &transport,
                source: &Source::github(),
                host: &FakeHost::default(),
                platform: Platform::MacOs,
                arch: "aarch64",
            };
            assert_eq!(
                link(&inputs, Kind::MacBundle, VERSION).ok(),
                wanted.map(|name| asset_url(VERSION, name))
            );
            assert_eq!(
                appimage_listed(
                    config,
                    &transport,
                    &Source::github(),
                    Platform::Linux,
                    "x86_64",
                    VERSION,
                )
                .unwrap(),
                wanted.is_some()
            );
        }
    }

    #[test]
    fn names_without_the_version_asked_for_are_ignored() {
        assert!(stale_config().validate().is_err());
        assert_names_ignored(&stale_config(), &STALE);
    }

    /// `ZapFast-0.17.0-rc.1-...` contains `0.17.0`, but is the candidate's
    /// name, so the final 0.17.0 release must not take it as its own.
    #[test]
    fn a_release_candidates_names_are_not_the_final_releases() {
        assert!(candidate_config().validate().is_err());
        assert_names_ignored(&candidate_config(), &CANDIDATE);
    }

    #[test]
    fn an_appimage_that_fails_its_checks_leaves_nothing_behind() {
        for (listed, version) in [
            (Some("0".repeat(64)), "zapfast 0.17.0"),
            (None, "zapfast 0.16.3"),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let executable = directory.path().join("zapfast");
            fs::write(&executable, b"the running app").unwrap();
            let fixture = Fixture {
                kind: Kind::AppImage,
                listed_digest: listed,
                ..Fixture::default()
            };
            let host = FakeHost::default().with_version_output(version);
            assert!(
                run(
                    &fixture,
                    &config(),
                    &host,
                    Installation {
                        executable,
                        kind: Kind::AppImage,
                    },
                )
                .is_err()
            );
            untouched(directory.path());
        }
    }
}
