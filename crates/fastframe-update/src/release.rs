//! GitHub release listings and the names of release assets.

use std::io::Read;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::detect::{Kind, Platform, Unsupported};
use crate::stage::LIMIT;
use crate::transport::{Source, Transport, fetch};
use crate::{MacTarget, UpdateConfig, version};

/// A newer release than the running app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// The version number, without a leading `v`.
    pub version: String,
    /// The release page, with every download and the release notes.
    pub url: String,
    /// When the release was published, as the listing says it (RFC 3339 in
    /// UTC on GitHub). `None` when the listing doesn't say, as an app's own
    /// older feed may not.
    pub published_at: Option<String>,
}

const JSON: &str = "application/vnd.github+json";
/// The largest release listing or checksum file accepted.
pub(crate) const MANIFEST_LIMIT: u64 = 1024 * 1024;

#[derive(Deserialize)]
struct Latest {
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    tag_name: String,
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
}

/// Releases per page of the release list, GitHub's maximum.
const PER_PAGE: u32 = 100;
/// Pages of the release list read at most: the newest 300 releases. GitHub
/// lists the newest first, so a newer release is on the first page unless
/// hundreds were published since.
const MAX_PAGES: u32 = 3;
/// The largest page of the release list accepted. A full page carries every
/// release's notes and asset details and can exceed `MANIFEST_LIMIT`.
const LIST_LIMIT: u64 = 16 * 1024 * 1024;

#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
}

/// The newest release, when it is newer than the running app.
pub(crate) fn newer(
    config: &UpdateConfig,
    transport: &dyn Transport,
    source: &Source,
) -> Result<Option<Release>> {
    if config.prerelease_channel() {
        return newest_listed(config, transport, source);
    }
    let mut body = Vec::new();
    fetch(transport, source, config, &source.latest(config), JSON)?
        .take(MANIFEST_LIMIT + 1)
        .read_to_end(&mut body)
        .context("Could not read the release listing")?;
    ensure!(
        body.len() as u64 <= MANIFEST_LIMIT,
        "The release listing is too large"
    );
    let latest: Latest = serde_json::from_slice(&body).context("Unexpected release listing")?;
    if latest.draft || latest.prerelease {
        return Ok(None);
    }
    let version = latest.tag_name.trim_start_matches('v').to_owned();
    Ok(
        version::is_newer(&version, config.current_version).then_some(Release {
            version,
            url: latest.html_url,
            published_at: latest.published_at,
        }),
    )
}

/// The pre-release channel: the highest published version above the
/// running pre-release, stable or not, from the release list. Drafts and
/// tags that are not `v` and a safe semantic version are skipped.
fn newest_listed(
    config: &UpdateConfig,
    transport: &dyn Transport,
    source: &Source,
) -> Result<Option<Release>> {
    let current = version::Semver::parse(config.current_version)
        .context("The current version is not a semantic version")?;
    let mut best: Option<Release> = None;
    for page in 1..=MAX_PAGES {
        let Some(url) = source.releases(config, page, PER_PAGE) else {
            break;
        };
        let mut body = Vec::new();
        fetch(transport, source, config, &url, JSON)?
            .take(LIST_LIMIT + 1)
            .read_to_end(&mut body)
            .context("Could not read the release list")?;
        ensure!(
            body.len() as u64 <= LIST_LIMIT,
            "The release list is too large"
        );
        let listed: Vec<Listed> =
            serde_json::from_slice(&body).context("Unexpected release list")?;
        for release in &listed {
            let Some(tag) = release.tag_name.strip_prefix('v') else {
                continue;
            };
            let Some(candidate) = version::Semver::parse(tag) else {
                continue;
            };
            let best_so_far = best
                .as_ref()
                .and_then(|best| version::Semver::parse(&best.version));
            if !release.draft
                && candidate > current
                && best_so_far.is_none_or(|best| candidate > best)
            {
                best = Some(Release {
                    version: tag.to_owned(),
                    url: release.html_url.clone(),
                    published_at: release.published_at.clone(),
                });
            }
        }
        if listed.len() < PER_PAGE as usize {
            break;
        }
    }
    Ok(best)
}

/// Every published release this build's channel accepts, older ones too,
/// newest version first: the pre-release channel takes stable and pre-release
/// versions, a stable build stable ones. Drafts and tags that are not `v` and
/// a safe semantic version are skipped.
pub(crate) fn published(
    config: &UpdateConfig,
    transport: &dyn Transport,
    source: &Source,
) -> Result<Vec<Release>> {
    let mut found: Vec<Release> = Vec::new();
    for page in 1..=MAX_PAGES {
        let Some(url) = source.releases(config, page, PER_PAGE) else {
            break;
        };
        let body = read_metadata(transport, source, config, &url, LIST_LIMIT)?;
        let listed: Vec<Listed> =
            serde_json::from_slice(&body).context("Unexpected release list")?;
        for release in &listed {
            let Some(tag) = release.tag_name.strip_prefix('v') else {
                continue;
            };
            if release.draft
                || version::Semver::parse(tag).is_none()
                || !config.accepts_version(tag)
                || (release.prerelease && !config.prerelease_channel())
                || found.iter().any(|known| known.version == tag)
            {
                continue;
            }
            found.push(Release {
                version: tag.to_owned(),
                url: release.html_url.clone(),
                published_at: release.published_at.clone(),
            });
        }
        if listed.len() < PER_PAGE as usize {
            break;
        }
    }
    found.sort_by(|a, b| {
        version::Semver::parse(&b.version).cmp(&version::Semver::parse(&a.version))
    });
    Ok(found)
}

#[derive(Deserialize)]
pub(crate) struct Metadata {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    pub(crate) assets: Vec<Asset>,
}

#[derive(Deserialize)]
pub(crate) struct Asset {
    pub(crate) name: String,
    pub(crate) browser_download_url: String,
    pub(crate) size: u64,
}

/// The release's metadata, checked to be the published release of
/// `version`: stable, unless this build is on the pre-release channel, where
/// GitHub's pre-release flag is allowed (the version itself was already
/// checked).
pub(crate) fn metadata(
    config: &UpdateConfig,
    transport: &dyn Transport,
    source: &Source,
    version: &str,
) -> Result<Metadata> {
    // Feed lists already carry assets for each version. latest.json can
    // describe the stable release while this client chose a prerelease.
    let metadata: Metadata = if !source.is_github() && config.prerelease_channel() {
        let url = source
            .releases(config, 1, PER_PAGE)
            .context("The feed has no release list")?;
        let body = read_metadata(transport, source, config, &url, LIST_LIMIT)?;
        let entries: Vec<Metadata> =
            serde_json::from_slice(&body).context("Unexpected release list")?;
        let mut matches = entries
            .into_iter()
            .filter(|entry| entry.tag_name == format!("v{version}"));
        let selected = matches
            .next()
            .context("The release changed. Check for updates again.")?;
        ensure!(
            matches.next().is_none(),
            "The release list has duplicate versions"
        );
        selected
    } else {
        let body = read_metadata(
            transport,
            source,
            config,
            &source.release(config, version),
            MANIFEST_LIMIT,
        )?;
        serde_json::from_slice(&body).context("Unexpected release metadata")?
    };
    ensure!(
        !metadata.draft
            && (!metadata.prerelease || config.prerelease_channel())
            && metadata.tag_name == format!("v{version}"),
        "The release changed. Check for updates again."
    );
    Ok(metadata)
}

fn read_metadata(
    transport: &dyn Transport,
    source: &Source,
    config: &UpdateConfig,
    url: &str,
    limit: u64,
) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    fetch(transport, source, config, url, JSON)?
        .take(limit + 1)
        .read_to_end(&mut body)?;
    ensure!(
        body.len() as u64 <= limit,
        "The release metadata is too large"
    );
    Ok(body)
}

impl Metadata {
    /// The one asset called `name`, with a plausible size.
    pub(crate) fn asset(&self, name: &str) -> Result<&Asset> {
        let matches: Vec<_> = self
            .assets
            .iter()
            .filter(|asset| asset.name == name)
            .collect();
        ensure!(
            matches.len() == 1,
            "The release has no unique {name} download"
        );
        let asset = matches[0];
        ensure!(
            asset.size > 0 && asset.size <= LIMIT,
            "Invalid update download size"
        );
        Ok(asset)
    }
}

/// Every target [`target`] answers.
pub(crate) const TARGETS: [&str; 6] = [
    "x86_64-pc-windows-msvc",
    "aarch64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "macos-universal",
    "macos-arm64",
];

/// The target part of release asset names for this operating system and
/// processor, given which macOS build the app publishes.
pub(crate) fn target(
    platform: Platform,
    arch: &str,
    mac: MacTarget,
) -> Result<&'static str, Unsupported> {
    Ok(match (platform, arch, mac) {
        (Platform::Windows, "x86_64", _) => "x86_64-pc-windows-msvc",
        (Platform::Windows, "aarch64", _) => "aarch64-pc-windows-msvc",
        (Platform::Linux, "x86_64", _) => "x86_64-unknown-linux-gnu",
        (Platform::Linux, "aarch64", _) => "aarch64-unknown-linux-gnu",
        (Platform::MacOs, "aarch64" | "x86_64", MacTarget::Universal) => "macos-universal",
        (Platform::MacOs, "aarch64", MacTarget::Arm64Only) => "macos-arm64",
        _ => return Err(Unsupported::Platform),
    })
}

/// The asset name without its extension: [`UpdateConfig::asset_stem`]'s,
/// or `<slug>-v<version>-<target>`.
#[cfg(test)]
pub(crate) fn stem(config: &UpdateConfig, version: &str, target: &str) -> String {
    stems(config, version, target).remove(0)
}

/// [`UpdateConfig::asset_stem`]'s name for `version`, when it is bound to
/// that version (see [`bound_stem`]). A name that isn't (one built from the
/// running copy's own version, say) would keep naming the same files for
/// every later release, letting a release pass off an older signed download
/// as its own, so it's dropped and only the earlier names are looked for.
fn configured(config: &UpdateConfig, version: &str, target: &str) -> Option<String> {
    config
        .asset_stem
        .and_then(|name| bound_stem(name, version, target))
}

/// Stands in for the version to see where a name puts it. A valid version
/// no release uses, so a name fixed at a real version never carries it.
const PROBE_VERSION: &str = "0.0.0-fastframe.probe";

/// `name(version, target)`, when it is bound to the whole of `version`: the
/// name given [`PROBE_VERSION`] carries it, and putting `version` in its
/// place gives the same name. A name fixed at one version is never bound,
/// even when that version merely starts with the one asked for
/// (`ZapFast-0.17.0-rc.1-...` is not a name for `0.17.0`), nor is one that
/// keeps only part of the version.
pub(crate) fn bound_stem(
    name: fn(&str, &str) -> String,
    version: &str,
    target: &str,
) -> Option<String> {
    let probe = name(PROBE_VERSION, target);
    let stem = name(version, target);
    (probe.contains(PROBE_VERSION) && probe.replace(PROBE_VERSION, version) == stem).then_some(stem)
}

/// `<slug>-v<version>-<target>`: the folder inside a portable archive,
/// whatever the archive itself is called.
pub(crate) fn folder(config: &UpdateConfig, version: &str, target: &str) -> String {
    format!("{}-v{version}-{target}", config.slug)
}

/// The asset to download for this kind of installation, for the release
/// `version` and the [`target`].
#[cfg(test)]
pub(crate) fn asset_name(
    config: &UpdateConfig,
    version: &str,
    target: &str,
    kind: Kind,
    platform: Platform,
) -> String {
    let stem = stem(config, version, target);
    match kind {
        Kind::AppImage => appimage_name(config, version, target),
        Kind::MacBundle => format!("{stem}.dmg"),
        Kind::WindowsInstaller => format!("{stem}-setup.exe"),
        Kind::Portable if platform == Platform::Windows => format!("{stem}.zip"),
        Kind::Portable => format!("{stem}.tar.gz"),
    }
}

/// `<slug>-<version>-<arch>.AppImage`: the name native-packages gives an
/// AppImage, without the `v` and with the processor alone (`x86_64`,
/// `aarch64`) where the other downloads carry the whole target. With
/// [`UpdateConfig::asset_stem`], `<stem>.AppImage` instead.
#[cfg(test)]
pub(crate) fn appimage_name(config: &UpdateConfig, version: &str, target: &str) -> String {
    appimage_names(config, version, target).remove(0)
}

/// The AppImage names a release may use, preferred first: the
/// [`UpdateConfig::asset_stem`] one (when it is bound to `version`), then the
/// earlier pattern.
pub(crate) fn appimage_names(config: &UpdateConfig, version: &str, target: &str) -> Vec<String> {
    let arch = target.split('-').next().unwrap_or(target);
    let name = config.appimage_name.unwrap_or(config.slug);
    let earlier = format!("{name}-{version}-{arch}.AppImage");
    match configured(config, version, target) {
        Some(stem) => vec![format!("{stem}.AppImage"), earlier],
        None => vec![earlier],
    }
}

/// The stems a release may give its downloads, preferred first:
/// [`UpdateConfig::asset_stem`]'s (when it is bound to `version`), then
/// `<slug>-v<version>-<target>`, which
/// releases from before an app renamed its downloads carry.
pub(crate) fn stems(config: &UpdateConfig, version: &str, target: &str) -> Vec<String> {
    let mut stems: Vec<String> = configured(config, version, target).into_iter().collect();
    stems.push(folder(config, version, target));
    stems
}

/// Every name a release may give this kind of copy's download, in the
/// order they're tried: under each [`stems`], a Windows Installer package
/// before the setup program.
pub(crate) fn names(
    config: &UpdateConfig,
    version: &str,
    target: &str,
    kind: Kind,
    platform: Platform,
) -> Vec<String> {
    if kind == Kind::AppImage {
        return appimage_names(config, version, target);
    }
    let mut names = Vec::new();
    for stem in stems(config, version, target) {
        match kind {
            Kind::WindowsInstaller => {
                names.push(msi_name(&stem));
                names.push(format!("{stem}-setup.exe"));
            }
            Kind::MacBundle => names.push(format!("{stem}.dmg")),
            Kind::Portable if platform == Platform::Windows => names.push(format!("{stem}.zip")),
            Kind::Portable | Kind::AppImage => names.push(format!("{stem}.tar.gz")),
        }
    }
    names
}

/// The Windows Installer package a release publishes beside the setup
/// program. A Windows installation updates through it when the release has
/// one.
pub(crate) fn msi_name(stem: &str) -> String {
    format!("{stem}.msi")
}

/// The executable inside a portable archive, and its name once unpacked:
/// [`UpdateConfig::portable_executable`], or the slug.
pub(crate) fn portable_executable(config: &UpdateConfig, platform: Platform) -> String {
    let name = config.portable_executable.unwrap_or(config.slug);
    if platform == Platform::Windows {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

/// The digest `checksums.txt` lists for exactly `name`: one line, 64
/// hexadecimal digits, in `sha256sum` format (`*` binary markers allowed).
pub(crate) fn checksum(text: &str, name: &str) -> Result<String> {
    let mut found = None;
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        if let (Some(digest), Some(file), None) = (fields.next(), fields.next(), fields.next())
            && file.trim_start_matches('*') == name
        {
            ensure!(found.is_none(), "Duplicate checksum for the update");
            ensure!(
                digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()),
                "Invalid update checksum"
            );
            found = Some(digest.to_ascii_lowercase());
        }
    }
    found.context("The release is missing the update checksum")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeTransport;
    use crate::tests::ZAPFAST;

    fn listing(tag: &str) -> String {
        serde_json::json!({
            "tag_name": tag,
            "html_url": format!("https://github.com/crmne/zapfast/releases/tag/{tag}"),
        })
        .to_string()
    }

    const LATEST: &str = "https://api.github.com/repos/crmne/zapfast/releases/latest";

    fn dated(tag: &str, published: &str, prerelease: bool, draft: bool) -> serde_json::Value {
        serde_json::json!({
            "tag_name": tag,
            "html_url": format!("https://github.com/crmne/zapfast/releases/tag/{tag}"),
            "published_at": published,
            "prerelease": prerelease,
            "draft": draft,
            "body": "fields the updater doesn't read are ignored",
        })
    }

    #[test]
    fn a_release_carries_its_publication_date_when_the_listing_says_it() {
        let transport = FakeTransport::default().serve(
            LATEST,
            dated("v0.17.0", "2027-03-05T12:00:00Z", false, false)
                .to_string()
                .as_bytes(),
        );
        let release = newer(&ZAPFAST, &transport, &Source::github())
            .unwrap()
            .unwrap();
        assert_eq!(
            release.published_at.as_deref(),
            Some("2027-03-05T12:00:00Z")
        );
        // Null, as GitHub says for a draft, or absent: not known.
        let transport = FakeTransport::default().serve(
            LATEST,
            br#"{"tag_name":"v0.17.0","html_url":"u","published_at":null}"#,
        );
        let release = newer(&ZAPFAST, &transport, &Source::github())
            .unwrap()
            .unwrap();
        assert_eq!(release.published_at, None);
        // The pre-release channel's list carries it too.
        let channel = UpdateConfig {
            prereleases: crate::Prereleases::WhenRunningPrerelease,
            current_version: "0.17.0-beta.1",
            ..ZAPFAST
        };
        let list =
            serde_json::json!([dated("v0.17.0-beta.2", "2027-01-02T03:04:05Z", true, false)]);
        let transport =
            FakeTransport::default().serve(&format!("{LIST}1"), list.to_string().as_bytes());
        let release = newer(&channel, &transport, &Source::github())
            .unwrap()
            .unwrap();
        assert_eq!(
            release.published_at.as_deref(),
            Some("2027-01-02T03:04:05Z")
        );
    }

    #[test]
    fn every_release_on_the_channel_is_listed_newest_first_older_ones_too() {
        let list = serde_json::json!([
            dated("v0.9.0", "2026-01-01T00:00:00Z", false, false),
            dated("v0.18.0", "2027-03-01T00:00:00Z", false, false),
            dated("v0.18.1-beta.1", "2027-03-02T00:00:00Z", true, false),
            dated("v0.19.0", "2027-03-03T00:00:00Z", false, true),
            dated("nightly", "2027-03-04T00:00:00Z", false, false),
            dated("v0.16.0", "2026-06-01T00:00:00Z", false, false),
        ]);
        let transport =
            FakeTransport::default().serve(&format!("{LIST}1"), list.to_string().as_bytes());
        let versions = |config: &UpdateConfig, transport: &FakeTransport| {
            published(config, transport, &Source::github())
                .unwrap()
                .into_iter()
                .map(|release| release.version)
                .collect::<Vec<_>>()
        };
        // A stable build: stable versions, drafts and other tags left out.
        assert_eq!(
            versions(&ZAPFAST, &transport),
            ["0.18.0", "0.16.0", "0.9.0"]
        );
        let channel = UpdateConfig {
            prereleases: crate::Prereleases::WhenRunningPrerelease,
            current_version: "0.17.0-beta.1",
            ..ZAPFAST
        };
        let transport =
            FakeTransport::default().serve(&format!("{LIST}1"), list.to_string().as_bytes());
        assert_eq!(
            versions(&channel, &transport),
            ["0.18.1-beta.1", "0.18.0", "0.16.0", "0.9.0"]
        );
    }

    #[test]
    fn a_new_field_in_a_listing_never_stops_an_app_reading_it() {
        // What apps already out do with `published_at` from an app's own
        // feed: `Listed` and `Latest` keep what they know and skip the rest.
        let parsed: Listed = serde_json::from_str(
            r#"{"tag_name":"v1.0.0","html_url":"u","draft":false,"prerelease":false,"published_at":"2027-01-01T00:00:00Z","something_new":{"nested":[1]}}"#,
        )
        .unwrap();
        assert_eq!(parsed.tag_name, "v1.0.0");
        let metadata: Metadata = serde_json::from_str(
            r#"{"tag_name":"v1.0.0","draft":false,"prerelease":false,"published_at":"2027-01-01T00:00:00Z","assets":[]}"#,
        )
        .unwrap();
        assert_eq!(metadata.tag_name, "v1.0.0");
    }

    #[test]
    fn a_newer_release_is_announced_against_the_apps_version() {
        let transport = FakeTransport::default().serve(LATEST, listing("v0.17.0").as_bytes());
        assert_eq!(
            newer(&ZAPFAST, &transport, &Source::github()).unwrap(),
            Some(Release {
                version: "0.17.0".into(),
                url: "https://github.com/crmne/zapfast/releases/tag/v0.17.0".into(),
                published_at: None,
            })
        );
        assert_eq!(transport.accepts(), ["application/vnd.github+json"]);
        for tag in ["v0.16.3", "v0.16.0", "v0.18.0-rc1", "nightly"] {
            let transport = FakeTransport::default().serve(LATEST, listing(tag).as_bytes());
            assert_eq!(
                newer(&ZAPFAST, &transport, &Source::github()).unwrap(),
                None,
                "{tag}"
            );
        }
        let older_app = UpdateConfig {
            current_version: "0.17.0-rc1",
            ..ZAPFAST
        };
        let transport = FakeTransport::default().serve(LATEST, listing("v0.17.0").as_bytes());
        assert!(
            newer(&older_app, &transport, &Source::github())
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn feeds_download_the_selected_prerelease_instead_of_latest() {
        for base in ["http://127.0.0.1:4321", "https://updates.example.com/app"] {
            let source = if base.starts_with("http:") {
                Source::local(base).unwrap()
            } else {
                Source::feed(base).unwrap()
            };
            let config = alpha("1.2.0-alpha.1");
            let mut chosen = entry("v1.3.0-alpha.2", false, true);
            chosen["assets"] = serde_json::json!([{
                "name": "chosen.zip", "size": 10,
                "browser_download_url": format!("{base}/chosen.zip")
            }]);
            let page = list(&[entry("v1.2.3", false, false), chosen.clone()]);
            let transport = FakeTransport::default()
                .serve(&format!("{base}/latest.json"), &list(&[]))
                .serve(&format!("{base}/releases.json"), &page);
            let release = newer(&config, &transport, &source).unwrap().unwrap();
            assert_eq!(release.version, "1.3.0-alpha.2");
            let found = metadata(&config, &transport, &source, &release.version).unwrap();
            assert_eq!(found.asset("chosen.zip").unwrap().size, 10);
            // Missing, duplicate and newly withdrawn releases are rejected.
            for entries in [
                vec![],
                vec![chosen.clone(), chosen.clone()],
                vec![entry("v1.3.0-alpha.2", true, true)],
            ] {
                let transport = FakeTransport::default()
                    .serve(&format!("{base}/releases.json"), &list(&entries));
                assert!(metadata(&config, &transport, &source, &release.version).is_err());
            }
        }
    }

    #[test]
    fn a_stable_feed_does_not_offer_drafts_or_prereleases() {
        let source = Source::feed("https://updates.example.com").unwrap();
        for (draft, prerelease) in [(true, false), (false, true)] {
            let body = entry("v1.2.3", draft, prerelease).to_string();
            let transport = FakeTransport::default()
                .serve("https://updates.example.com/latest.json", body.as_bytes());
            assert!(newer(&ZAPFAST, &transport, &source).unwrap().is_none());
        }
    }

    const LIST: &str = "https://api.github.com/repos/crmne/zapfast/releases?per_page=100&page=";

    fn alpha(current: &'static str) -> UpdateConfig {
        UpdateConfig {
            current_version: current,
            prereleases: crate::Prereleases::WhenRunningPrerelease,
            ..ZAPFAST
        }
    }

    fn entry(tag: &str, draft: bool, prerelease: bool) -> serde_json::Value {
        serde_json::json!({
            "tag_name": tag,
            "html_url": format!("https://github.com/crmne/zapfast/releases/tag/{tag}"),
            "draft": draft,
            "prerelease": prerelease,
            "body": "notes",
            "assets": [],
        })
    }

    fn list(entries: &[serde_json::Value]) -> Vec<u8> {
        serde_json::Value::Array(entries.to_vec())
            .to_string()
            .into_bytes()
    }

    fn offered(config: &UpdateConfig, transport: &FakeTransport) -> Option<String> {
        newer(config, transport, &Source::github())
            .unwrap()
            .map(|release| release.version)
    }

    #[test]
    fn a_stable_build_never_reads_the_release_list() {
        let transport = FakeTransport::default()
            .serve(LATEST, listing("v0.3.0").as_bytes())
            .serve(
                &format!("{LIST}1"),
                &list(&[entry("v0.4.0-alpha.1", false, true)]),
            );
        for config in [
            alpha("0.2.0"),
            UpdateConfig {
                current_version: "0.2.0",
                ..ZAPFAST
            },
        ] {
            assert_eq!(offered(&config, &transport).as_deref(), Some("0.3.0"));
        }
        assert!(
            transport
                .requested()
                .iter()
                .all(|url| url.as_str() == LATEST)
        );
        // Without the channel a pre-release build keeps today's rules too.
        let candidate = UpdateConfig {
            current_version: "0.3.0-alpha.4",
            ..ZAPFAST
        };
        let transport = FakeTransport::default().serve(LATEST, listing("v0.3.0").as_bytes());
        assert_eq!(offered(&candidate, &transport).as_deref(), Some("0.3.0"));
    }

    #[test]
    fn a_prerelease_build_is_offered_the_highest_newer_release() {
        let page = list(&[
            entry("v0.3.0-alpha.9", false, true),
            entry("v0.3.0-alpha.10", false, true),
            entry("v0.3.0-alpha.11", true, true),
            entry("v0.2.0", false, false),
            entry("nightly", false, true),
            entry("v0.9.0-alpha/../../x", false, true),
            entry("v0.9.0+build", false, true),
            entry("0.9.0", false, true),
            serde_json::json!({"html_url": "https://github.com/crmne/zapfast"}),
        ]);
        let transport = FakeTransport::default().serve(&format!("{LIST}1"), &page);
        assert_eq!(
            newer(&alpha("0.3.0-alpha.4"), &transport, &Source::github()).unwrap(),
            Some(Release {
                version: "0.3.0-alpha.10".into(),
                url: "https://github.com/crmne/zapfast/releases/tag/v0.3.0-alpha.10".into(),
                published_at: None,
            }),
            "alpha.10 beats alpha.9; the draft alpha.11 and garbage tags are skipped"
        );
        assert_eq!(transport.requested(), [format!("{LIST}1")]);
        assert_eq!(transport.accepts(), ["application/vnd.github+json"]);
        assert_eq!(offered(&alpha("0.3.0-alpha.10"), &transport), None);

        // A stable release beats the pre-releases before it, whatever its
        // GitHub flag says.
        for flagged in [false, true] {
            let page = list(&[
                entry("v0.3.0-alpha.10", false, true),
                entry("v0.3.0", false, flagged),
                entry("v0.3.0-rc.1", false, true),
            ]);
            let transport = FakeTransport::default().serve(&format!("{LIST}1"), &page);
            assert_eq!(
                offered(&alpha("0.3.0-alpha.4"), &transport).as_deref(),
                Some("0.3.0")
            );
        }
        // A newer line's pre-release beats an older stable release.
        let page = list(&[
            entry("v0.3.0", false, false),
            entry("v0.4.0-alpha.1", false, true),
        ]);
        let transport = FakeTransport::default().serve(&format!("{LIST}1"), &page);
        assert_eq!(
            offered(&alpha("0.3.0-alpha.4"), &transport).as_deref(),
            Some("0.4.0-alpha.1")
        );
    }

    #[test]
    fn the_release_list_is_read_page_by_page_up_to_a_bound() {
        let full = |tag: &str| {
            let mut entries = vec![entry("v0.1.0", false, false); 99];
            entries.push(entry(tag, false, true));
            list(&entries)
        };
        let transport = FakeTransport::default()
            .serve(&format!("{LIST}1"), &full("v0.3.0-alpha.5"))
            .serve(
                &format!("{LIST}2"),
                &list(&[entry("v0.3.0-alpha.6", false, true)]),
            )
            .serve(&format!("{LIST}3"), &full("v0.3.0-alpha.7"));
        assert_eq!(
            offered(&alpha("0.3.0-alpha.4"), &transport).as_deref(),
            Some("0.3.0-alpha.6"),
            "a short page is the last one"
        );
        assert_eq!(transport.requested().len(), 2);

        let transport = FakeTransport::default()
            .serve(&format!("{LIST}1"), &full("v0.3.0-alpha.5"))
            .serve(&format!("{LIST}2"), &full("v0.3.0-alpha.6"))
            .serve(&format!("{LIST}3"), &full("v0.3.0-alpha.7"))
            .serve(&format!("{LIST}4"), &full("v0.3.0-alpha.8"));
        assert_eq!(
            offered(&alpha("0.3.0-alpha.4"), &transport).as_deref(),
            Some("0.3.0-alpha.7")
        );
        assert_eq!(transport.requested().len(), 3, "at most three pages");
    }

    #[test]
    fn a_broken_release_list_is_an_error_not_an_update() {
        for body in [&b"not json"[..], b"{}", b"[1]"] {
            let transport = FakeTransport::default().serve(&format!("{LIST}1"), body);
            assert!(
                newer(&alpha("0.3.0-alpha.4"), &transport, &Source::github()).is_err(),
                "{}",
                String::from_utf8_lossy(body)
            );
        }
        // No list at all, as when the repository is private.
        assert!(
            newer(
                &alpha("0.3.0-alpha.4"),
                &FakeTransport::default(),
                &Source::github()
            )
            .is_err()
        );
    }

    #[test]
    fn a_local_feed_serves_one_page_of_releases() {
        let transport = FakeTransport::default().serve(
            "http://127.0.0.1:9/releases.json",
            &list(&[entry("v0.3.0-alpha.5", false, true)]),
        );
        let release = newer(
            &alpha("0.3.0-alpha.4"),
            &transport,
            &Source::local("http://127.0.0.1:9").unwrap(),
        )
        .unwrap();
        assert_eq!(
            release.map(|release| release.version).as_deref(),
            Some("0.3.0-alpha.5")
        );
    }

    #[test]
    fn a_broken_listing_is_an_error_not_an_update() {
        for body in [&b"not json"[..], b"{}", &vec![b' '; 2 * 1024 * 1024]] {
            let transport = FakeTransport::default().serve(LATEST, body);
            assert!(newer(&ZAPFAST, &transport, &Source::github()).is_err());
        }
    }

    #[test]
    fn asset_names_follow_the_release_contract() {
        let target = target(Platform::Linux, "x86_64", MacTarget::Universal).unwrap();
        let stem = stem(&ZAPFAST, "0.17.0", target);
        assert_eq!(stem, "zapfast-v0.17.0-x86_64-unknown-linux-gnu");
        assert_eq!(
            asset_name(&ZAPFAST, "0.17.0", target, Kind::Portable, Platform::Linux),
            "zapfast-v0.17.0-x86_64-unknown-linux-gnu.tar.gz"
        );
        let windows = super::target(Platform::Windows, "aarch64", MacTarget::Universal).unwrap();
        assert_eq!(
            asset_name(
                &ZAPFAST,
                "0.17.0",
                windows,
                Kind::Portable,
                Platform::Windows
            ),
            "zapfast-v0.17.0-aarch64-pc-windows-msvc.zip"
        );
        assert_eq!(
            asset_name(
                &ZAPFAST,
                "0.17.0",
                windows,
                Kind::WindowsInstaller,
                Platform::Windows
            ),
            "zapfast-v0.17.0-aarch64-pc-windows-msvc-setup.exe"
        );
        assert_eq!(
            msi_name(&super::stem(&ZAPFAST, "0.17.0", windows)),
            "zapfast-v0.17.0-aarch64-pc-windows-msvc.msi"
        );
        let mac = super::target(Platform::MacOs, "x86_64", MacTarget::Universal).unwrap();
        assert_eq!(
            asset_name(&ZAPFAST, "0.17.0", mac, Kind::MacBundle, Platform::MacOs),
            "zapfast-v0.17.0-macos-universal.dmg"
        );
        assert_eq!(
            portable_executable(&ZAPFAST, Platform::Windows),
            "zapfast.exe"
        );
        assert_eq!(portable_executable(&ZAPFAST, Platform::Linux), "zapfast");
        assert_eq!(
            super::target(Platform::Linux, "riscv64", MacTarget::Universal),
            Err(Unsupported::Platform)
        );
        assert_eq!(
            super::target(Platform::Other, "x86_64", MacTarget::Universal),
            Err(Unsupported::Platform)
        );
    }

    #[test]
    fn an_apple_silicon_only_app_names_the_arm64_disk_image() {
        for arch in ["aarch64", "x86_64"] {
            assert_eq!(
                target(Platform::MacOs, arch, ZAPFAST.mac_target),
                Ok("macos-universal"),
                "the default is unchanged"
            );
        }
        let target = target(Platform::MacOs, "aarch64", MacTarget::Arm64Only).unwrap();
        let solco = UpdateConfig::new("crmne/solco-releases", "Solco", "solco", "0.5.0-alpha.2");
        assert_eq!(
            asset_name(
                &solco,
                "0.5.0-alpha.3",
                target,
                Kind::MacBundle,
                Platform::MacOs
            ),
            "solco-v0.5.0-alpha.3-macos-arm64.dmg"
        );
        assert_eq!(
            super::target(Platform::MacOs, "x86_64", MacTarget::Arm64Only),
            Err(Unsupported::Platform)
        );
        // Other systems are named as before.
        assert_eq!(
            super::target(Platform::Linux, "aarch64", MacTarget::Arm64Only),
            Ok("aarch64-unknown-linux-gnu")
        );
        assert_eq!(
            super::target(Platform::Windows, "x86_64", MacTarget::Arm64Only),
            Ok("x86_64-pc-windows-msvc")
        );
    }

    #[test]
    fn checksums_must_be_unique_valid_and_for_the_exact_asset() {
        let digest = "a".repeat(64);
        let valid = format!("{digest}  app.zip\n");
        assert_eq!(checksum(&valid, "app.zip").unwrap(), digest);
        assert_eq!(
            checksum(&format!("{digest} *app.zip\n"), "app.zip").unwrap(),
            digest
        );
        assert_eq!(
            checksum(&format!("{}  app.zip\n", "A".repeat(64)), "app.zip").unwrap(),
            digest
        );
        assert!(checksum(&valid, "other.zip").is_err());
        assert!(checksum(&(valid.clone() + &valid), "app.zip").is_err());
        assert!(checksum("invalid app.zip", "app.zip").is_err());
        assert!(checksum(&format!("{}  app.zip\n", "g".repeat(64)), "app.zip").is_err());
        // A correctly signed old manifest cannot authorize another version:
        // the version is part of the exact asset name.
        assert!(
            checksum(
                &format!("{digest} zapfast-v0.8.0-test.zip\n"),
                "zapfast-v0.9.0-test.zip"
            )
            .is_err()
        );
    }

    #[test]
    fn the_native_packages_checksum_fixture_parses() {
        let text = include_str!("../tests/fixtures/zapfast-0.16.3-checksums.txt");
        let digest = checksum(text, "zapfast-v0.16.3-x86_64-unknown-linux-gnu.tar.gz").unwrap();
        assert_eq!(digest.len(), 64);
        assert!(checksum(text, "zapfast-v0.16.3-macos-universal.dmg").is_ok());
    }

    #[test]
    fn spotifasts_published_checksums_name_every_update_asset() {
        const SPOTIFAST: UpdateConfig =
            UpdateConfig::new("crmne/spotifast", "Spotifast", "spotifast", "0.10.0");
        let text = include_str!("../tests/fixtures/spotifast-0.10.1-checksums.txt");
        for (platform, arch, kind) in [
            (Platform::Linux, "x86_64", Kind::Portable),
            (Platform::Linux, "aarch64", Kind::Portable),
            (Platform::Windows, "x86_64", Kind::Portable),
            (Platform::Windows, "aarch64", Kind::WindowsInstaller),
            (Platform::MacOs, "aarch64", Kind::MacBundle),
        ] {
            let target = target(platform, arch, SPOTIFAST.mac_target).unwrap();
            let name = asset_name(&SPOTIFAST, "0.10.1", target, kind, platform);
            assert!(checksum(text, &name).is_ok(), "{name}");
        }
    }

    /// native-packages names AppImages `<name>-<version>-<arch>.AppImage`,
    /// as Spotifast 0.13.3 published them.
    #[test]
    fn appimages_are_named_as_native_packages_names_them() {
        const SPOTIFAST: UpdateConfig =
            UpdateConfig::new("crmne/spotifast", "Spotifast", "spotifast", "0.13.2");
        for (arch, name) in [
            ("x86_64", "spotifast-0.13.3-x86_64.AppImage"),
            ("aarch64", "spotifast-0.13.3-aarch64.AppImage"),
        ] {
            let target = target(Platform::Linux, arch, MacTarget::Universal).unwrap();
            assert_eq!(
                asset_name(
                    &SPOTIFAST,
                    "0.13.3",
                    target,
                    Kind::AppImage,
                    Platform::Linux
                ),
                name
            );
        }
        let target = target(Platform::Linux, "x86_64", MacTarget::Universal).unwrap();
        assert_eq!(
            appimage_name(&SPOTIFAST, "0.14.0-rc.1", target),
            "spotifast-0.14.0-rc.1-x86_64.AppImage"
        );
        // native-packages names it after the package, not the program.
        const DESKTOP: UpdateConfig = UpdateConfig {
            appimage_name: Some("chatwithwork-desktop"),
            ..UpdateConfig::new(
                "crmne/chatwithwork-desktop",
                "Chat with Work",
                "cww-app",
                "0.11.1",
            )
        };
        assert_eq!(
            asset_name(&DESKTOP, "0.12.0", target, Kind::AppImage, Platform::Linux),
            "chatwithwork-desktop-0.12.0-x86_64.AppImage"
        );
        assert_eq!(
            asset_name(&DESKTOP, "0.12.0", target, Kind::Portable, Platform::Linux),
            "cww-app-v0.12.0-x86_64-unknown-linux-gnu.tar.gz"
        );
    }

    const LINUX: &str = "x86_64-unknown-linux-gnu";

    fn named(asset_stem: fn(&str, &str) -> String) -> UpdateConfig {
        UpdateConfig {
            asset_stem: Some(asset_stem),
            ..ZAPFAST
        }
    }

    /// The names looked for in `version`'s release, AppImages included.
    fn looked_for(config: &UpdateConfig, version: &str) -> Vec<String> {
        let mut names = stems(config, version, LINUX);
        names.extend(appimage_names(config, version, LINUX));
        names
    }

    /// Only the names from before `asset_stem`.
    fn earlier(version: &str) -> Vec<String> {
        looked_for(&ZAPFAST, version)
    }

    #[test]
    fn names_built_from_the_version_are_looked_for_in_every_release() {
        let config = named(|version, target| format!("ZapFast-{version}-{target}"));
        for version in ["0.17.0", "0.17.0-rc.1", "1.0.0-beta.2+build.5"] {
            let names = looked_for(&config, version);
            assert_eq!(names[0], format!("ZapFast-{version}-{LINUX}"));
            assert!(names.contains(&format!("ZapFast-{version}-{LINUX}.AppImage")));
            assert_eq!(names.len(), earlier(version).len() + 2, "{names:?}");
        }
    }

    /// A name fixed at a release candidate starts with the final version,
    /// but is no name for the final release.
    #[test]
    fn a_release_candidates_name_is_not_the_final_releases() {
        let config = named(|_, target| format!("ZapFast-0.17.0-rc.1-{target}"));
        assert_eq!(looked_for(&config, "0.17.0"), earlier("0.17.0"));
        assert_eq!(looked_for(&config, "0.17.0-rc.1"), earlier("0.17.0-rc.1"));
    }

    #[test]
    fn a_final_releases_name_is_not_a_release_candidates() {
        let config = named(|_, target| format!("ZapFast-0.17.0-{target}"));
        assert_eq!(looked_for(&config, "0.17.0-rc.1"), earlier("0.17.0-rc.1"));
        assert_eq!(looked_for(&config, "0.17.0"), earlier("0.17.0"));
    }

    /// A name that drops the prerelease would give a candidate and its
    /// final release the same files.
    #[test]
    fn a_name_with_part_of_the_version_is_not_bound_to_it() {
        let config = named(|version, target| {
            let core = version.split(['-', '+']).next().unwrap_or(version);
            format!("ZapFast-{core}-{target}")
        });
        for version in ["0.17.0", "0.17.0-rc.1"] {
            assert_eq!(looked_for(&config, version), earlier(version));
        }
    }
}
