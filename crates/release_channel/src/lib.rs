//! Provides the QMR Zed app version and release channel.

#![deny(missing_docs)]

use std::{env, str::FromStr, sync::LazyLock};

use gpui::{App, Global};
use semver::Version;

/// Package version shared by the editor, CLI and remote server, including pre-release tags.
pub const EDITOR_VERSION: &str = env!("QMR_ZED_VERSION");

/// Public version used by the UI, release notes and downloads. Keep the original
/// SemVer for comparisons, the server protocol and cache keys.
pub fn display_version(version: &str) -> String {
    let release = version
        .split_once('+')
        .map_or(version, |(release, _)| release);
    // These previews were already published under immutable SemVer tags.
    if matches!(
        release,
        "2026.12.13-pre.1" | "2026.12.13-pre.2" | "2026.12.13-pre.3"
    ) {
        return version.to_owned();
    }
    if let Some((_, prerelease)) = release.split_once('-')
        && let Some(serial) = prerelease.strip_prefix("pre.")
        && serial.parse::<std::num::NonZeroU16>().is_ok()
    {
        return version.replacen("-pre.", "pre", 1);
    }
    version.to_owned()
}

/// Project repository for QMR Zed downloads, feedback and release notes.
pub const REPOSITORY_URL: &str = "https://github.com/trash-maker-2027/Qmr-Zed";

/// stable | dev | nightly | preview
pub static RELEASE_CHANNEL_NAME: LazyLock<String> = LazyLock::new(|| {
    if cfg!(debug_assertions) {
        env::var("ZED_RELEASE_CHANNEL").unwrap_or_else(|_| compile_time_release_channel_name())
    } else {
        compile_time_release_channel_name()
    }
});

/// When a crate in zed is used as a dependency that uses the `crane` nix
/// library, it vendors each crate separately and builds it in isolation, which
/// makes the `include_str!` fail.
///
/// The build script checks for `$ZED_RELEASE_CHANNEL` and emits the `cfg`
#[cfg(__do_not_set_zed_release_channel)]
fn compile_time_release_channel_name() -> String {
    env!("ZED_RELEASE_CHANNEL").trim().to_string()
}

#[cfg(not(__do_not_set_zed_release_channel))]
fn compile_time_release_channel_name() -> String {
    include_str!("../../zed/RELEASE_CHANNEL").trim().to_string()
}

#[doc(hidden)]
pub static RELEASE_CHANNEL: LazyLock<ReleaseChannel> =
    LazyLock::new(|| match ReleaseChannel::from_str(&RELEASE_CHANNEL_NAME) {
        Ok(channel) => channel,
        _ => panic!("invalid release channel {}", *RELEASE_CHANNEL_NAME),
    });

/// The app identifier for the current release channel, Windows only.
#[cfg(target_os = "windows")]
pub fn app_identifier() -> &'static str {
    match *RELEASE_CHANNEL {
        ReleaseChannel::Dev => "QMRZed-Editor-Dev",
        ReleaseChannel::Nightly => "QMRZed-Editor-Nightly",
        ReleaseChannel::Preview => "QMRZed-Editor-Preview",
        ReleaseChannel::Stable => "QMRZed-Editor-Stable",
    }
}

/// The Git commit SHA used to build QMR Zed.
#[derive(Clone, Eq, Debug, PartialEq)]
pub struct AppCommitSha(String);

struct GlobalAppCommitSha(AppCommitSha);

impl Global for GlobalAppCommitSha {}

impl AppCommitSha {
    /// Creates a new [`AppCommitSha`].
    pub fn new(sha: String) -> Self {
        AppCommitSha(sha)
    }

    /// Returns the global [`AppCommitSha`], if one is set.
    pub fn try_global(cx: &App) -> Option<AppCommitSha> {
        cx.try_global::<GlobalAppCommitSha>()
            .map(|sha| sha.0.clone())
    }

    /// Sets the global [`AppCommitSha`].
    pub fn set_global(sha: AppCommitSha, cx: &mut App) {
        cx.set_global(GlobalAppCommitSha(sha))
    }

    /// Returns the full commit SHA.
    pub fn full(&self) -> String {
        self.0.to_string()
    }

    /// Returns the short (7 character) commit SHA.
    pub fn short(&self) -> String {
        self.0.chars().take(7).collect()
    }
}

struct GlobalAppVersion(Version);

impl Global for GlobalAppVersion {}

/// The version of QMR Zed.
pub struct AppVersion;

impl AppVersion {
    /// Load the app version from env.
    pub fn load(
        pkg_version: &str,
        build_id: Option<&str>,
        commit_sha: Option<AppCommitSha>,
    ) -> Version {
        let mut version: Version = if let Ok(from_env) = env::var("ZED_APP_VERSION") {
            from_env.parse().expect("invalid ZED_APP_VERSION")
        } else {
            pkg_version.parse().expect("invalid version in Cargo.toml")
        };
        let mut pre = String::from(RELEASE_CHANNEL.dev_name());

        if let Some(build_id) = build_id {
            pre.push('.');
            pre.push_str(&build_id);
        }

        if let Some(sha) = commit_sha {
            pre.push('.');
            pre.push_str(&sha.0);
        }
        if let Ok(build) = semver::BuildMetadata::new(&pre) {
            version.build = build;
        }

        version
    }

    /// Returns the version with build metadata for display and diagnostics.
    pub fn display(cx: &App) -> String {
        display_version(&Self::global(cx).to_string())
    }

    /// Returns the global version number.
    pub fn global(cx: &App) -> Version {
        if cx.has_global::<GlobalAppVersion>() {
            cx.global::<GlobalAppVersion>().0.clone()
        } else {
            Version::new(0, 0, 0)
        }
    }
}

/// A QMR Zed release channel.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum ReleaseChannel {
    /// The development release channel.
    ///
    /// Used for local debug builds of QMR Zed.
    #[default]
    Dev,

    /// The Nightly release channel.
    Nightly,

    /// The Preview release channel.
    Preview,

    /// The Stable release channel.
    Stable,
}

struct GlobalReleaseChannel(ReleaseChannel);

impl Global for GlobalReleaseChannel {}

/// Initializes the release channel.
pub fn init(app_version: Version, cx: &mut App) {
    cx.set_global(GlobalAppVersion(app_version));
    cx.set_global(GlobalReleaseChannel(*RELEASE_CHANNEL))
}

/// Initializes the release channel for tests that rely on fake release channel.
pub fn init_test(app_version: Version, release_channel: ReleaseChannel, cx: &mut App) {
    cx.set_global(GlobalAppVersion(app_version));
    cx.set_global(GlobalReleaseChannel(release_channel))
}

/// Link to a guide in the fork. Upstream channels describe a different product.
pub fn docs_url(page: &str) -> String {
    format!("{REPOSITORY_URL}/blob/dev/docs/src/{page}")
}

/// Existing projects can still contain local zed:// links. Only QMR schemes
/// are registered with the OS, so installing this fork doesn't take over Zed.
pub fn app_link_path(url: &str) -> Option<&str> {
    let (scheme, path) = url.split_once("://")?;
    (scheme == "zed"
        || ReleaseChannel::ALL
            .iter()
            .any(|channel| scheme == channel.url_scheme()))
    .then_some(path)
}

impl ReleaseChannel {
    /// All release channels.
    pub const ALL: [ReleaseChannel; 4] = [
        ReleaseChannel::Dev,
        ReleaseChannel::Nightly,
        ReleaseChannel::Preview,
        ReleaseChannel::Stable,
    ];

    /// Returns the global [`ReleaseChannel`].
    pub fn global(cx: &App) -> Self {
        cx.global::<GlobalReleaseChannel>().0
    }

    /// Returns the global [`ReleaseChannel`], if one is set.
    pub fn try_global(cx: &App) -> Option<Self> {
        cx.try_global::<GlobalReleaseChannel>()
            .map(|channel| channel.0)
    }

    /// Returns the URL scheme registered for this channel, also used for its Unix CLI shortcut.
    pub fn url_scheme(&self) -> &'static str {
        match self {
            Self::Stable => "qmrzed",
            Self::Preview => "qmrzed-preview",
            Self::Nightly => "qmrzed-nightly",
            Self::Dev => "qmrzed-dev",
        }
    }

    /// Returns the display name for this [`ReleaseChannel`].
    pub fn display_name(&self) -> &'static str {
        match self {
            ReleaseChannel::Dev => "QMR Zed Dev",
            ReleaseChannel::Nightly => "QMR Zed Nightly",
            ReleaseChannel::Preview => "QMR Zed Preview",
            ReleaseChannel::Stable => "QMR Zed",
        }
    }

    /// Returns the programmatic name for this [`ReleaseChannel`].
    pub fn dev_name(&self) -> &'static str {
        match self {
            ReleaseChannel::Dev => "dev",
            ReleaseChannel::Nightly => "nightly",
            ReleaseChannel::Preview => "preview",
            ReleaseChannel::Stable => "stable",
        }
    }

    /// Returns the platform-specific application ID for this release channel.
    pub fn app_id(&self) -> &'static str {
        if cfg!(target_os = "windows") {
            // Must match the AppUserModelID on the Windows installer's shortcuts.
            match self {
                ReleaseChannel::Dev => "Sanstoolow0513.QMRZed.Dev",
                ReleaseChannel::Nightly => "Sanstoolow0513.QMRZed.Nightly",
                ReleaseChannel::Preview => "Sanstoolow0513.QMRZed.Preview",
                ReleaseChannel::Stable => "Sanstoolow0513.QMRZed",
            }
        } else {
            // Used as the Wayland application ID and X11 WM_CLASS.
            // Must also match the macOS bundle identifier.
            match self {
                ReleaseChannel::Dev => "io.github.Sanstoolow0513.QMRZed-Dev",
                ReleaseChannel::Nightly => "io.github.Sanstoolow0513.QMRZed-Nightly",
                ReleaseChannel::Preview => "io.github.Sanstoolow0513.QMRZed-Preview",
                ReleaseChannel::Stable => "io.github.Sanstoolow0513.QMRZed",
            }
        }
    }
}

/// Error indicating that release channel string does not match any known release channel names.
#[derive(Copy, Clone, Debug, Hash, PartialEq)]
pub struct InvalidReleaseChannel;

impl FromStr for ReleaseChannel {
    type Err = InvalidReleaseChannel;

    fn from_str(channel: &str) -> Result<Self, Self::Err> {
        Ok(match channel {
            "dev" => ReleaseChannel::Dev,
            "nightly" => ReleaseChannel::Nightly,
            "preview" => ReleaseChannel::Preview,
            "stable" => ReleaseChannel::Stable,
            _ => return Err(InvalidReleaseChannel),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ReleaseChannel, display_version};

    #[test]
    fn previews_have_a_compact_public_version() {
        for (version, expected) in [
            ("2026.12.19-pre.1", "2026.12.19pre1"),
            (
                "2027.1.2-pre.12+preview.42.abc",
                "2027.1.2pre12+preview.42.abc",
            ),
            ("2028.2.29-pre.65535", "2028.2.29pre65535"),
            ("2026.12.19", "2026.12.19"),
            ("2026.12.19+stable.42", "2026.12.19+stable.42"),
            ("2026.12.13-pre.3", "2026.12.13-pre.3"),
            ("2026.10.13-qmr.2", "2026.10.13-qmr.2"),
            ("2026.12.19-other-pre.1", "2026.12.19-other-pre.1"),
            ("2026.12.19+build-pre.1", "2026.12.19+build-pre.1"),
        ] {
            assert_eq!(display_version(version), expected);
        }
    }

    #[test]
    fn fork_releases_have_separate_url_schemes_and_application_ids() {
        for channel in ReleaseChannel::ALL {
            let scheme = channel.url_scheme();
            assert!(scheme.starts_with("qmrzed"));
            assert_eq!(
                super::app_link_path(&format!("{scheme}://settings")),
                Some("settings")
            );
            assert!(channel.display_name().starts_with("QMR Zed"));
            #[cfg(windows)]
            assert_eq!(
                channel.app_id(),
                match channel {
                    ReleaseChannel::Dev => "Sanstoolow0513.QMRZed.Dev",
                    ReleaseChannel::Nightly => "Sanstoolow0513.QMRZed.Nightly",
                    ReleaseChannel::Preview => "Sanstoolow0513.QMRZed.Preview",
                    ReleaseChannel::Stable => "Sanstoolow0513.QMRZed",
                }
            );
            #[cfg(not(windows))]
            assert!(
                channel
                    .app_id()
                    .starts_with("io.github.Sanstoolow0513.QMRZed")
            );
        }
        #[cfg(target_os = "windows")]
        assert!(super::app_identifier().starts_with("QMRZed-"));
    }

    #[test]
    fn docs_use_the_fork_and_keep_section_links() {
        assert_eq!(
            super::docs_url("linux.md#could-not-start-inotify"),
            "https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/docs/src/linux.md#could-not-start-inotify"
        );
    }
}
