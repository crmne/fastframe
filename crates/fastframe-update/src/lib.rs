//! Self-update from GitHub releases, or from the app's own HTTPS feed, for
//! fastframe apps.
//!
//! The app describes itself once in an [`UpdateConfig`], gives an
//! [`Updater`] its own HTTP client as a [`Transport`], and keeps every
//! decision about when to check, what to show and how to word it:
//!
//! ```no_run
//! use fastframe_update::{Launch, UpdateConfig, Updater};
//!
//! const UPDATES: UpdateConfig = UpdateConfig {
//!     legacy_names: &["fastsapp"],
//!     // In the app: include_str!("../assets/update-public-key.hex")
//!     publisher_key: Some("c2256da754d1d10b855348fdff0070f4e415424ef9237a39276a3c1e55bdbe35"),
//!     ..UpdateConfig::new("crmne/zapfast", "ZapFast", "zapfast", env!("CARGO_PKG_VERSION"))
//! };
//!
//! # struct MyClient;
//! # impl fastframe_update::Transport for MyClient {
//! #     fn get(&self, _: &fastframe_update::Request<'_>) -> anyhow::Result<fastframe_update::Response> {
//! #         unimplemented!()
//! #     }
//! # }
//! fn main() -> anyhow::Result<()> {
//!     // First thing: run the helper when asked to, and take the update flags
//!     // off the command line before the app parses it.
//!     let launch: Launch = fastframe_update::intercept(&UPDATES);
//!     // ... parse `launch.arguments`, show `launch.error` as a toast ...
//!
//!     // On a worker thread, when the app decides to check:
//!     let updater = Updater::new(UPDATES, MyClient);
//!     if let Some(release) = updater.check()? {
//!         if updater.installation().is_ok() {
//!             let prepared = updater.download(&release, |received, total| {
//!                 // report progress
//!             })?;
//!             // After the user chooses to restart:
//!             updater.handoff(prepared, vec!["--verbose".into()])?;
//!             // Now quit the app; the helper waits for it to exit.
//!         }
//!     }
//!
//!     // After the first frame of a relaunched app:
//!     if let Some(receipt) = launch.receipt {
//!         receipt.acknowledge()?;
//!     }
//!     Ok(())
//! }
//! ```
//!
//! # How an update is installed
//!
//! 1. [`Updater::check`] reads the latest GitHub release and compares it with
//!    the version the app passed in [`UpdateConfig::current_version`].
//! 2. [`Updater::installation`] decides whether this copy may replace itself.
//!    Package-manager installs (Flatpak, Snap, apt, dnf, pacman, Nix,
//!    Homebrew, cargo) are refused with an [`Unsupported`] reason, as is any
//!    Linux or Windows copy without a portable or installer marker file.
//!    [`Updater::managed_update`] says which tool updates such a copy and
//!    the command for it, which the app shows (and never runs). An
//!    AppImage the user owns updates itself unless the app turns
//!    [`UpdateConfig::appimage`] off. [`Updater::verify`] checks a
//!    release's signed `checksums.txt` without downloading anything, and
//!    [`Updater::installable`] says whether it has this copy's download, so
//!    a copy that can't install the release still announces only a signed
//!    one.
//! 3. [`Updater::download`] fetches `checksums.txt`, verifies its Ed25519
//!    signature (`checksums.txt.sig`) against the embedded publisher key,
//!    downloads the package into a fresh staging folder beside the app and
//!    checks its SHA-256. It then unpacks the executable and asks it for its
//!    `--version`, or on macOS checks the disk image's bundle identity,
//!    version and code signature.
//! 4. [`Updater::handoff`] copies the running app into the staging folder as
//!    a helper, writes `handoff.json`, and starts the helper with
//!    `--apply-update`. The app then quits.
//! 5. The helper waits for the app to exit, backs it up as `previous`,
//!    replaces it and relaunches it with `--update-receipt`. The new app
//!    calls [`Receipt::acknowledge`] once its window is up, which writes
//!    `started`. If that never happens within a minute, or anything before
//!    fails, the helper restores `previous` and restarts the old app with
//!    `--update-error`.
//!
//! The helper is always a copy of the app that downloaded the update, and
//! the relaunched app reads the receipt it wrote. The file names, flags and
//! JSON shape are therefore a contract between versions; see the crate
//! README and `tests/fixtures`.

#![warn(missing_debug_implementations)]

use std::time::Duration;

mod detect;
mod download;
mod helper;
mod host;
mod macos;
mod managed;
pub mod policy;
mod release;
mod rename;
#[cfg(feature = "reqwest")]
mod reqwest_transport;
mod shortcuts;
mod signing;
mod stage;
mod startup;
mod transport;
mod updater;
mod version;

pub use detect::{Installation, Kind, PackageManager, Unsupported};
pub use download::VerifiedRelease;
pub use managed::{ManagedUpdate, Manager};
pub use release::Release;
#[cfg(feature = "reqwest")]
pub use reqwest_transport::ReqwestTransport;
pub use stage::Prepared;
pub use startup::{Launch, Receipt, intercept};
pub use transport::{Request, Response, Source, Transport};
pub use updater::Updater;
pub use version::is_newer;

/// How often apps check for a newer release: once a day.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// The command-line flag that runs the helper: `app --apply-update <job>`.
pub const APPLY_UPDATE_FLAG: &str = "--apply-update";
/// The flag the helper passes to a successfully replaced app.
pub const UPDATE_RECEIPT_FLAG: &str = "--update-receipt";
/// The flag the helper passes, with a message, to a restored app.
pub const UPDATE_ERROR_FLAG: &str = "--update-error";
/// The flag the helper passes, with the technical reason, to a restored app.
pub const UPDATE_FAILURE_FLAG: &str = "--update-failure";

/// Everything the updater needs to know about the app.
///
/// Build it with [`UpdateConfig::new`] and override the rest with struct
/// update syntax. Every value is `'static`, so it fits in a `const`.
#[derive(Clone, Copy, Debug)]
pub struct UpdateConfig {
    /// The GitHub repository, `owner/name`, for example `crmne/zapfast`.
    /// Not read when releases come from [`Source::local`] or
    /// [`Source::feed`], but it must still be `owner/name`.
    pub repository: &'static str,
    /// The display name, for example `ZapFast`. Used in the user agent and
    /// as the macOS bundle name (`ZapFast.app`).
    pub app_name: &'static str,
    /// The lowercase command name, for example `zapfast`. Release assets
    /// (`zapfast-v1.2.3-<target>.tar.gz`), the executable inside them (unless
    /// [`UpdateConfig::portable_executable`] names another), the staging folder (`.zapfast-update-<random>`), the marker files
    /// (`zapfast-portable.txt`) and the expected `--version` output
    /// (`zapfast 1.2.3`) all derive from it.
    pub slug: &'static str,
    /// The running app's version: pass `env!("CARGO_PKG_VERSION")` from the
    /// app's own crate. Inside this crate that macro would name fastframe's
    /// version instead.
    pub current_version: &'static str,
    /// The app's file inside a portable archive, when it is not the slug:
    /// `<slug>-v<version>-<target>/<name>`, plus `.exe` on Windows. For
    /// archives that ship more than one program, such as TonePush's
    /// `tonepush` command-line tool beside its `tonepush-gui` editor. That
    /// file is unpacked, probed and installed over the running executable,
    /// and a portable copy updates itself only when the running executable
    /// has this name, so a sibling program next to the same marker is never
    /// replaced by it. The `--version` probe still expects
    /// `<slug> <version>`. `None`, the default, means the slug. It changes
    /// nothing for macOS bundles or the Windows installer.
    pub portable_executable: Option<&'static str>,
    /// Names the app shipped under before, for example `fastpotify`. Each
    /// is accepted wherever the slug is: marker files, `--version` output,
    /// staging folders and Homebrew casks.
    pub legacy_names: &'static [&'static str],
    /// Where the Windows installer put the app before it wrote an installer
    /// marker, relative to `%LOCALAPPDATA%`. The default location,
    /// `Programs/<app_name>/<slug>.exe`, is always checked.
    pub legacy_windows_installs: &'static [&'static str],
    /// The macOS bundle's identity.
    pub macos: MacConfig,
    /// The publisher's Ed25519 public key, 64 hexadecimal characters, usually
    /// `include_str!` of a key file. With a key, a release must carry
    /// `checksums.txt.sig`, a raw 64-byte signature over the exact bytes of
    /// `checksums.txt`, or nothing is downloaded. `None` trusts the checksum
    /// file as served by GitHub, which only protects against corruption, and
    /// is refused with the app's own feed ([`Source::feed`]).
    pub publisher_key: Option<&'static str>,
    /// More publisher keys a release may be signed with, for rotating keys:
    /// ship the next key here, keep signing with `publisher_key`, then sign
    /// with the next key once installs trust it. A signature valid under any
    /// of these or `publisher_key` is accepted. Needs `publisher_key`.
    pub additional_publisher_keys: &'static [&'static str],
    /// Whether pre-releases (`0.3.0-alpha.4`) are offered. The default,
    /// [`Prereleases::Never`], reads only GitHub's latest release, which is
    /// never a pre-release.
    pub prereleases: Prereleases,
    /// Which macOS disk image a release carries. The default,
    /// [`MacTarget::Universal`], is `<slug>-v<version>-macos-universal.dmg`.
    pub mac_target: MacTarget,
    /// Whether a Linux AppImage updates itself, on by default. A copy
    /// started from an AppImage (`$APPIMAGE`) that the user owns and can
    /// write to downloads the release's `<name>-<version>-<arch>.AppImage`
    /// ([`UpdateConfig::appimage_name`], `x86_64` or `aarch64`, the name
    /// native-packages gives it), checks it like any other download, and
    /// replaces the AppImage in place. A release whose signed
    /// `checksums.txt` doesn't list that file is not an error:
    /// [`Updater::installable`] answers [`Unsupported::MissingAsset`], and
    /// the app tells people the release is out instead, as it does for
    /// package installs. `false` refuses AppImages with
    /// [`Unsupported::NotPortable`], as before 0.16.
    pub appimage: bool,
    /// The name the release's AppImage starts with, when it isn't the slug:
    /// native-packages names it after the package
    /// (`chatwithwork-desktop-1.2.3-x86_64.AppImage`). `None`, the default,
    /// uses [`UpdateConfig::slug`].
    pub appimage_name: Option<&'static str>,
    /// What the release calls its downloads, when not
    /// `<slug>-v<version>-<target>`: given the version (`1.2.3`) and the
    /// target (`macos-universal`, `x86_64-pc-windows-msvc`,
    /// `aarch64-unknown-linux-gnu`, ...), the file name without its
    /// extension, to which the disk image, the Windows installer, the
    /// archive and the AppImage add theirs (`.dmg`, `.msi`, `-setup.exe`,
    /// `.tar.gz`, `.zip`, `.AppImage`). For names people read, such as
    /// `Chat-with-Work-Desktop-1.2.3-Windows-x64.msi`. It replaces
    /// [`UpdateConfig::appimage_name`]'s pattern too. The folder inside a
    /// portable archive keeps `<slug>-v<version>-<target>`, and the
    /// `--version` probe still expects `<slug> <version>`. Build the name
    /// from the version argument, not the app's own version: the signed
    /// `checksums.txt` lists names, so a name with the version binds the
    /// signature to that release. A name not built from the whole version
    /// it is given is ignored, as if this were `None`: one fixed at
    /// `1.2.3-rc.1` is no name for `1.2.3`, though it starts with it. The earlier
    /// `<slug>-v<version>-<target>` names (and `appimage_name`'s) are still
    /// taken when a release has no file under the new one. Copies installed
    /// before look only for the names their own version computes, so a
    /// release that sets this should also carry its files under the old
    /// names until those copies have updated.
    pub asset_stem: Option<fn(&str, &str) -> String>,
}

/// The macOS build a release publishes, which names its disk image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MacTarget {
    /// One universal disk image for Apple silicon and Intel Macs:
    /// `<slug>-v<version>-macos-universal.dmg`.
    #[default]
    Universal,
    /// Apple silicon only: `<slug>-v<version>-macos-arm64.dmg`. A copy
    /// running as x86_64 is refused with [`Unsupported::Platform`]. That is
    /// the architecture of the running executable: an Intel Mac, or an x86_64
    /// build translated by Rosetta. An arm64 executable only runs on Apple
    /// silicon, so it always receives the update.
    Arm64Only,
}

/// Which releases an app running a pre-release may move to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Prereleases {
    /// Only stable releases, from GitHub's latest release. A release
    /// candidate still hears about its final release.
    #[default]
    Never,
    /// When [`UpdateConfig::current_version`] is itself a pre-release,
    /// every published, non-draft release is considered and the highest
    /// version above the running one by semver precedence is offered,
    /// whether a newer pre-release (`alpha.10` after `alpha.9`) or a stable
    /// release. A stable build behaves as with [`Prereleases::Never`] and is
    /// never offered a pre-release.
    WhenRunningPrerelease,
}

impl UpdateConfig {
    /// A configuration with no legacy names, no macOS identifiers and no
    /// publisher key.
    pub const fn new(
        repository: &'static str,
        app_name: &'static str,
        slug: &'static str,
        current_version: &'static str,
    ) -> Self {
        Self {
            repository,
            app_name,
            slug,
            current_version,
            portable_executable: None,
            legacy_names: &[],
            legacy_windows_installs: &[],
            macos: MacConfig {
                bundle_ids: &[],
                executable_names: &[],
                legacy_bundle_names: &[],
            },
            publisher_key: None,
            additional_publisher_keys: &[],
            prereleases: Prereleases::Never,
            mac_target: MacTarget::Universal,
            appimage: true,
            appimage_name: None,
            asset_stem: None,
        }
    }

    /// Checks the values an app cannot get right by accident: the
    /// repository shape, the slug, the version, and the publisher key. Call
    /// it from a unit test in the app.
    pub fn validate(&self) -> anyhow::Result<()> {
        use anyhow::ensure;
        let valid_name = |name: &str| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        };
        ensure!(
            self.repository
                .split_once('/')
                .is_some_and(|(owner, name)| valid_name(owner) && valid_name(name)),
            "The repository must be owner/name"
        );
        for name in self.names() {
            ensure!(
                valid_name(name) && name == name.to_ascii_lowercase(),
                "Command names must be lowercase: {name}"
            );
        }
        if let Some(name) = self.portable_executable {
            ensure!(
                valid_name(name)
                    && !name.starts_with('.')
                    && !name.to_ascii_lowercase().ends_with(".exe"),
                "The portable executable must be a plain file name without .exe: {name}"
            );
        }
        if let Some(name) = self.appimage_name {
            ensure!(
                valid_name(name) && !name.starts_with('.'),
                "The AppImage name must be a plain file name: {name}"
            );
        }
        if let Some(name) = self.asset_stem {
            let mut stems = Vec::new();
            for target in release::TARGETS {
                let stem = name(self.current_version, target);
                ensure!(
                    valid_name(&stem) && !stem.starts_with('.'),
                    "Asset names must be plain file names: {stem}"
                );
                ensure!(
                    release::bound_stem(name, self.current_version, target).is_some(),
                    "Asset names must be built from the version they are given: {stem}"
                );
                stems.push(stem);
            }
            stems.sort();
            stems.dedup();
            ensure!(
                stems.len() == release::TARGETS.len(),
                "Every target needs an asset name of its own"
            );
        }
        ensure!(
            version::parse(self.current_version).is_some(),
            "The current version must be major.minor.patch"
        );
        ensure!(
            self.prereleases == Prereleases::Never
                || version::Semver::parse(self.current_version).is_some(),
            "With pre-releases on, the current version must be \
             major.minor.patch[-pre.release] in semver's characters"
        );
        if let Some(key) = self.publisher_key {
            signing::decode_key(key)?;
        }
        ensure!(
            self.publisher_key.is_some() || self.additional_publisher_keys.is_empty(),
            "Additional publisher keys need a publisher key"
        );
        for key in self.additional_publisher_keys {
            signing::decode_key(key)?;
        }
        Ok(())
    }

    /// The slug, then each legacy name.
    fn names(&self) -> impl Iterator<Item = &'static str> + Clone {
        std::iter::once(self.slug).chain(self.legacy_names.iter().copied())
    }

    /// Whether this build takes part in the pre-release channel: it asked
    /// for it and is running a pre-release itself.
    fn prerelease_channel(&self) -> bool {
        self.prereleases == Prereleases::WhenRunningPrerelease
            && version::Semver::parse(self.current_version)
                .is_some_and(|version| version.is_prerelease())
    }

    /// Whether `version` may be downloaded, staged and installed: a plain
    /// stable version, or on the pre-release channel any safe semantic
    /// version (see `version::Semver::parse`).
    fn accepts_version(&self, version: &str) -> bool {
        version::is_plain_release(version)
            || (self.prerelease_channel() && version::Semver::parse(version).is_some())
    }

    fn user_agent(&self) -> String {
        format!("{}/{}", self.app_name, self.current_version)
    }
}

/// The macOS bundle's identity, checked before an update is accepted.
#[derive(Clone, Copy, Debug, Default)]
pub struct MacConfig {
    /// Accepted `CFBundleIdentifier` values, for example
    /// `["rocks.spotifast.Spotifast", "me.paolino.fastpotify"]`. An update is
    /// refused when the running bundle or the download has any other.
    pub bundle_ids: &'static [&'static str],
    /// Accepted `CFBundleExecutable` names. Empty means just the slug. A
    /// release may rename the executable only if the running version already
    /// lists the new name.
    pub executable_names: &'static [&'static str],
    /// Bundle names used before, for example `FastsApp.app`. A disk image
    /// may carry either `<app_name>.app` or one of these.
    pub legacy_bundle_names: &'static [&'static str],
}

/// Where an update stands, for the app's interface. The updater itself does
/// not use it; both apps kept this same state, so it lives here.
#[derive(Debug, Default)]
#[non_exhaustive]
pub enum DownloadState {
    /// Nothing downloaded.
    #[default]
    Idle,
    /// Downloading: bytes received of the published size.
    Downloading {
        /// Bytes received so far.
        received: u64,
        /// The published size, or zero before it is known.
        total: u64,
    },
    /// Verified and staged, waiting for the user to restart.
    Ready(Box<Prepared>),
    /// The helper has been started; the app is about to quit.
    Installing,
    /// The download or handoff failed, with a message for the user.
    Failed(String),
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod compat;
#[cfg(test)]
mod testing;

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const ZAPFAST: UpdateConfig = UpdateConfig {
        legacy_names: &["fastsapp"],
        macos: MacConfig {
            bundle_ids: &["me.paolino.fastsapp"],
            executable_names: &[],
            legacy_bundle_names: &["FastsApp.app"],
        },
        publisher_key: Some(include_str!("../tests/fixtures/zapfast-public-key.hex")),
        ..UpdateConfig::new("crmne/zapfast", "ZapFast", "zapfast", "0.16.3")
    };

    #[test]
    fn a_config_checks_its_own_values() {
        ZAPFAST.validate().unwrap();
        UpdateConfig {
            asset_stem: Some(|version, target| format!("ZapFast-{version}-{target}")),
            ..ZAPFAST
        }
        .validate()
        .unwrap();
        UpdateConfig {
            current_version: "0.17.0-rc.1",
            prereleases: Prereleases::WhenRunningPrerelease,
            asset_stem: Some(|version, target| format!("ZapFast-{version}-{target}")),
            ..ZAPFAST
        }
        .validate()
        .unwrap();
        for broken in [
            UpdateConfig {
                repository: "zapfast",
                ..ZAPFAST
            },
            UpdateConfig {
                slug: "ZapFast",
                ..ZAPFAST
            },
            UpdateConfig {
                current_version: "nightly",
                ..ZAPFAST
            },
            UpdateConfig {
                publisher_key: Some("c2256da7"),
                ..ZAPFAST
            },
            UpdateConfig {
                legacy_names: &["../escape"],
                ..ZAPFAST
            },
            UpdateConfig {
                portable_executable: Some("../escape"),
                ..ZAPFAST
            },
            UpdateConfig {
                portable_executable: Some(".."),
                ..ZAPFAST
            },
            UpdateConfig {
                portable_executable: Some("zapfast-gui.exe"),
                ..ZAPFAST
            },
            UpdateConfig {
                portable_executable: Some(""),
                ..ZAPFAST
            },
            UpdateConfig {
                asset_stem: Some(|version, target| format!("../ZapFast-{version}-{target}")),
                ..ZAPFAST
            },
            UpdateConfig {
                asset_stem: Some(|_, target| format!("ZapFast-{target}")),
                ..ZAPFAST
            },
            UpdateConfig {
                asset_stem: Some(|version, _| format!("ZapFast-{version}")),
                ..ZAPFAST
            },
            // Fixed at the running version, so every release would share them.
            UpdateConfig {
                asset_stem: Some(|_, target| format!("ZapFast-0.16.3-{target}")),
                ..ZAPFAST
            },
            UpdateConfig {
                current_version: "0.17.0-rc.1",
                prereleases: Prereleases::WhenRunningPrerelease,
                asset_stem: Some(|_, target| format!("ZapFast-0.17.0-rc.1-{target}")),
                ..ZAPFAST
            },
            // Drops the prerelease, so a candidate shares its final's names.
            UpdateConfig {
                current_version: "0.17.0",
                asset_stem: Some(|version, target| {
                    let core = version.split('-').next().unwrap_or(version);
                    format!("ZapFast-{core}-{target}")
                }),
                ..ZAPFAST
            },
        ] {
            assert!(broken.validate().is_err(), "{broken:?}");
        }
    }

    #[test]
    fn the_prerelease_channel_needs_a_semantic_version() {
        let alpha = UpdateConfig {
            current_version: "0.3.0-alpha.4",
            prereleases: Prereleases::WhenRunningPrerelease,
            ..ZAPFAST
        };
        alpha.validate().unwrap();
        assert!(alpha.prerelease_channel());
        assert!(alpha.accepts_version("0.3.0-alpha.5"));
        assert!(alpha.accepts_version("0.3.0"));
        assert!(!alpha.accepts_version("0.3.0-alpha/../x"));
        // Asked for, but running a stable build: stable versions only.
        let stable = UpdateConfig {
            current_version: "0.3.0",
            ..alpha
        };
        stable.validate().unwrap();
        assert!(!stable.prerelease_channel());
        assert!(!stable.accepts_version("0.4.0-alpha.1"));
        // Not asked for: a release candidate keeps today's rules.
        let candidate = UpdateConfig {
            current_version: "0.3.0-rc1",
            ..ZAPFAST
        };
        candidate.validate().unwrap();
        assert!(!candidate.prerelease_channel());
        assert!(!candidate.accepts_version("0.3.0-rc2"));
        assert!(
            UpdateConfig {
                current_version: "0.3.0-alpha_4",
                ..alpha
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn a_portable_executable_name_is_accepted() {
        UpdateConfig {
            portable_executable: Some("zapfast-gui"),
            ..ZAPFAST
        }
        .validate()
        .unwrap();
    }

    #[test]
    fn the_user_agent_names_the_app_not_the_framework() {
        assert_eq!(ZAPFAST.user_agent(), "ZapFast/0.16.3");
    }
}
