mod editor_release;
mod updater;

use anyhow::{Context as _, Result};
use futures_lite::StreamExt;
use gpui::{App, AppContext as _, AsyncApp, Entity, actions};
use http_client::HttpClient;
use release_channel::{AppVersion, REPOSITORY_URL, ReleaseChannel, display_version};
use semver::Version;
use smol::fs::File;
use smol::{fs, io::AsyncWriteExt};
use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};
pub use updater::{AutoUpdater, UpdateStage, UpdateStatus};
use workspace::Workspace;
pub use zed_actions::auto_update::Check;

const REMOTE_SERVER_CACHE_LIMIT: usize = 5;
actions!(
    auto_update,
    [
        /// Opens the release notes for the current version in a browser.
        ViewReleaseNotes,
    ]
);

#[derive(Clone, Debug)]
struct ReleaseAsset {
    pub version: String,
    pub url: String,
}

pub fn init(restart_arguments: Vec<OsString>, cx: &mut App) -> Entity<AutoUpdater> {
    let updater =
        cx.new(|cx| AutoUpdater::new(paths::data_dir().join("updates"), restart_arguments, cx));
    let shared = updater.clone();
    cx.observe_new(move |workspace: &mut Workspace, _window, _cx| {
        let updater = shared.clone();
        workspace.register_action(move |_, _: &Check, _, cx| {
            updater.update(cx, AutoUpdater::check);
        });
        workspace.register_action(|_, _: &ViewReleaseNotes, _, cx| {
            cx.open_url(&release_notes_url(cx));
        });
    })
    .detach();
    updater
}

fn notes_url(channel: ReleaseChannel, mut version: Version) -> String {
    version.build = semver::BuildMetadata::EMPTY;
    match channel {
        ReleaseChannel::Stable | ReleaseChannel::Preview => {
            let version = display_version(&version.to_string());
            format!("{REPOSITORY_URL}/releases/tag/v{version}")
        }
        ReleaseChannel::Nightly | ReleaseChannel::Dev => format!("{REPOSITORY_URL}/commits/dev/"),
    }
}

pub fn release_notes_url(cx: &App) -> String {
    notes_url(ReleaseChannel::global(cx), AppVersion::global(cx))
}

pub async fn download_remote_server_release(
    release_channel: ReleaseChannel,
    version: Option<Version>,
    os: &str,
    arch: &str,
    set_status: impl Fn(&str, &mut AsyncApp) + Send + 'static,
    cx: &mut AsyncApp,
) -> Result<PathBuf> {
    set_status("Fetching remote server release", cx);
    let version = version.unwrap_or_else(|| cx.update(|cx| AppVersion::global(cx)));
    let release = remote_server_release_asset(version, os, arch)?;

    let servers_dir = paths::remote_servers_dir();
    let channel_dir = servers_dir.join(release_channel.dev_name());
    let platform_dir = channel_dir.join(format!("{}-{}", os, arch));
    let extension = remote_server_archive_extension(os);
    let version_path = platform_dir.join(format!("{}.{extension}", release.version));
    smol::fs::create_dir_all(&platform_dir).await?;

    let client = cx.update(|cx| cx.http_client());

    set_status("Downloading remote server", cx);
    download_remote_server_binary(&version_path, release, client).await?;

    if let Err(error) =
        cleanup_remote_server_cache(&platform_dir, &version_path, REMOTE_SERVER_CACHE_LIMIT).await
    {
        log::warn!(
            "Failed to clean up remote server cache in {:?}: {error:#}",
            platform_dir
        );
    }

    Ok(version_path)
}

pub async fn get_remote_server_release_url(
    _channel: ReleaseChannel,
    version: Option<Version>,
    os: &str,
    arch: &str,
    cx: &mut AsyncApp,
) -> Result<Option<String>> {
    let version = version.unwrap_or_else(|| cx.update(|cx| AppVersion::global(cx)));
    let release = remote_server_release_asset(version, os, arch)?;
    Ok(Some(release.url))
}

fn remote_server_archive_extension(os: &str) -> &'static str {
    if os == "windows" { "zip" } else { "gz" }
}

fn remote_server_release_asset(mut version: Version, os: &str, arch: &str) -> Result<ReleaseAsset> {
    anyhow::ensure!(
        matches!(os, "linux" | "windows") && arch == "x86_64",
        "QMR Zed remote servers are not available for {os}-{arch}"
    );
    version.build = semver::BuildMetadata::EMPTY;
    let extension = remote_server_archive_extension(os);
    let version = version.to_string();
    let public_version = display_version(&version);
    Ok(ReleaseAsset {
        url: format!(
            "{REPOSITORY_URL}/releases/download/v{public_version}/zed-remote-server-{os}-{arch}.{extension}"
        ),
        version,
    })
}

async fn download_remote_server_binary(
    target_path: &Path,
    release: ReleaseAsset,
    client: Arc<dyn HttpClient>,
) -> Result<()> {
    match fs::metadata(target_path).await {
        Ok(metadata) => {
            anyhow::ensure!(metadata.is_file(), "remote server cache path is not a file");
            return Ok(());
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    let cache_dir = target_path
        .parent()
        .context("remote server cache has no parent")?;
    let temp = tempfile::Builder::new().tempfile_in(cache_dir)?;
    let mut temp_file = File::create(&temp).await?;

    log::info!("downloading QMR Zed remote server from {}", release.url);
    let mut response = client.get(&release.url, Default::default(), true).await?;
    anyhow::ensure!(
        response.status().is_success(),
        "failed to download QMR Zed remote server release {} from {}: {:?}",
        release.version,
        release.url,
        response.status()
    );
    let content_length = response
        .headers()
        .get(http_client::http::header::CONTENT_LENGTH)
        .and_then(|length| length.to_str().ok())
        .and_then(|length| length.parse::<u64>().ok());
    let downloaded_length = smol::io::copy(response.body_mut(), &mut temp_file).await?;
    if let Some(content_length) = content_length {
        anyhow::ensure!(
            downloaded_length == content_length,
            "incomplete remote server download: expected {content_length} bytes, received {downloaded_length}"
        );
    }
    temp_file.flush().await?;
    drop(temp_file);
    smol::fs::rename(temp.path(), target_path).await?;

    Ok(())
}

async fn cleanup_remote_server_cache(
    platform_dir: &Path,
    keep_path: &Path,
    limit: usize,
) -> Result<()> {
    if limit == 0 {
        return Ok(());
    }

    let mut entries = smol::fs::read_dir(platform_dir).await?;
    let now = SystemTime::now();
    let mut candidates = Vec::new();

    while let Some(entry) = entries.next().await {
        let entry = entry?;
        let path = entry.path();
        if !matches!(path.extension().and_then(OsStr::to_str), Some("gz" | "zip")) {
            continue;
        }

        let mtime = if path == keep_path {
            now
        } else {
            smol::fs::metadata(&path)
                .await
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH)
        };

        candidates.push((path, mtime));
    }

    if candidates.len() <= limit {
        return Ok(());
    }

    candidates.sort_by(|(path_a, time_a), (path_b, time_b)| {
        time_b.cmp(time_a).then_with(|| path_a.cmp(path_b))
    });

    for (index, (path, _)) in candidates.into_iter().enumerate() {
        if index < limit || path == keep_path {
            continue;
        }

        if let Err(error) = smol::fs::remove_file(&path).await {
            log::warn!(
                "Failed to remove old remote server archive {:?}: {}",
                path,
                error
            );
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use http_client::{FakeHttpClient, Response};
    use std::{
        ffi::OsString,
        sync::{
            Arc,
            atomic::{self, AtomicBool},
        },
        time::Duration,
    };
    use tempfile::tempdir;

    #[ctor::ctor(unsafe)]
    fn init_logger() {
        zlog::init_test();
    }

    use super::*;

    #[test]
    fn release_notes_use_fork_tags_without_build_metadata() {
        for (channel, version) in [
            (ReleaseChannel::Stable, "2026.12.14"),
            (ReleaseChannel::Preview, "2026.12.13-pre.3"),
        ] {
            assert_eq!(
                notes_url(channel, format!("{version}+build.42").parse().unwrap()),
                format!("https://github.com/trash-maker-2027/Qmr-Zed/releases/tag/v{version}")
            );
        }
        for channel in [ReleaseChannel::Dev, ReleaseChannel::Nightly] {
            assert_eq!(
                notes_url(channel, Version::new(0, 0, 0)),
                "https://github.com/trash-maker-2027/Qmr-Zed/commits/dev/"
            );
        }
    }

    #[test]
    fn preview_notes_and_downloads_use_the_same_tag_and_keep_semver_cache_keys() -> Result<()> {
        for (package, tag) in [
            ("2026.12.19-pre.1", "v2026.12.19pre1"),
            ("2027.1.2-pre.12", "v2027.1.2pre12"),
            ("2026.12.13-pre.3", "v2026.12.13-pre.3"),
        ] {
            let version: Version = format!("{package}+preview.42.abc").parse()?;
            assert_eq!(
                notes_url(ReleaseChannel::Preview, version.clone()),
                format!("{REPOSITORY_URL}/releases/tag/{tag}")
            );
            for (os, extension) in [("linux", "gz"), ("windows", "zip")] {
                let release = remote_server_release_asset(version.clone(), os, "x86_64")?;
                assert_eq!(release.version, package);
                assert_eq!(
                    release.url,
                    format!(
                        "{REPOSITORY_URL}/releases/download/{tag}/zed-remote-server-{os}-x86_64.{extension}"
                    )
                );
            }
        }
        Ok(())
    }

    #[test]
    fn test_remote_server_release_assets() {
        for (os, extension) in [("linux", "gz"), ("windows", "zip")] {
            for version in ["2026.10.13", "2026.10.13-qmr.2"] {
                let release = remote_server_release_asset(
                    format!("{version}+stable.123.abcdef").parse().unwrap(),
                    os,
                    "x86_64",
                )
                .unwrap();
                assert_eq!(release.version, version);
                assert_eq!(
                    release.url,
                    format!(
                        "https://github.com/trash-maker-2027/Qmr-Zed/releases/download/v{version}/zed-remote-server-{os}-x86_64.{extension}"
                    )
                );
            }
        }
        for (os, arch) in [
            ("linux", "aarch64"),
            ("windows", "aarch64"),
            ("macos", "x86_64"),
            ("macos", "aarch64"),
            ("freebsd", "x86_64"),
            ("linux", "armv7"),
        ] {
            assert!(remote_server_release_asset(Version::new(2026, 10, 13), os, arch).is_err());
        }
    }

    #[gpui::test]
    async fn test_remote_server_release_url_uses_current_version(cx: &mut TestAppContext) {
        cx.update(|cx| {
            release_channel::init_test(
                "2026.10.13-qmr.2+nightly.123.abcdef".parse().unwrap(),
                ReleaseChannel::Nightly,
                cx,
            );
        });
        let url = get_remote_server_release_url(
            ReleaseChannel::Nightly,
            None,
            "linux",
            "x86_64",
            &mut cx.to_async(),
        )
        .await
        .unwrap();
        assert_eq!(
            url.as_deref(),
            Some(
                "https://github.com/trash-maker-2027/Qmr-Zed/releases/download/v2026.10.13-qmr.2/zed-remote-server-linux-x86_64.gz"
            )
        );
    }

    #[gpui::test]
    async fn test_remote_server_download_reuses_complete_cache(cx: &mut TestAppContext) {
        cx.background_executor.allow_parking();
        for os in ["linux", "windows"] {
            let release =
                remote_server_release_asset(Version::new(2026, 10, 13), os, "x86_64").unwrap();
            let requested_url = release.url.clone();
            let requested = Arc::new(AtomicBool::new(false));
            let client = FakeHttpClient::create({
                let requested = requested.clone();
                move |request| {
                    assert_eq!(request.uri().to_string(), requested_url);
                    assert!(!requested.swap(true, atomic::Ordering::SeqCst));
                    async move {
                        Ok(Response::builder()
                            .status(200)
                            .header(http_client::http::header::CONTENT_LENGTH, "14")
                            .body("<fake-server>!".into())
                            .unwrap())
                    }
                }
            });
            let temp_dir = tempdir().unwrap();
            let target_path = temp_dir.path().join(format!(
                "{}.{}",
                release.version,
                remote_server_archive_extension(os)
            ));
            download_remote_server_binary(&target_path, release.clone(), client.clone())
                .await
                .unwrap();
            download_remote_server_binary(&target_path, release, client)
                .await
                .unwrap();
            assert!(requested.load(atomic::Ordering::SeqCst));
            assert_eq!(
                fs::read_to_string(&target_path).await.unwrap(),
                "<fake-server>!"
            );
            assert_eq!(std::fs::read_dir(temp_dir.path()).unwrap().count(), 1);
        }
    }

    #[gpui::test]
    async fn test_remote_server_download_failure_does_not_populate_cache(cx: &mut TestAppContext) {
        cx.background_executor.allow_parking();
        for status in [404, 200] {
            let client = FakeHttpClient::create(move |_request| async move {
                Ok(Response::builder()
                    .status(status)
                    .header(http_client::http::header::CONTENT_LENGTH, "100")
                    .body("incomplete".into())
                    .unwrap())
            });
            let temp_dir = tempdir().unwrap();
            let target_path = temp_dir.path().join("2026.10.13.gz");
            let release =
                remote_server_release_asset(Version::new(2026, 10, 13), "linux", "x86_64").unwrap();
            let error = download_remote_server_binary(&target_path, release, client)
                .await
                .unwrap_err();
            if status == 404 {
                assert!(error.to_string().contains("404"));
                assert!(error.to_string().contains("trash-maker-2027/Qmr-Zed"));
            } else {
                assert!(
                    error
                        .to_string()
                        .contains("incomplete remote server download")
                );
            }
            assert!(!target_path.exists());
            assert_eq!(std::fs::read_dir(temp_dir.path()).unwrap().count(), 0);
        }
    }

    #[gpui::test]
    async fn test_remote_server_cache_cleanup_handles_zip(cx: &mut TestAppContext) {
        cx.background_executor.allow_parking();
        let temp_dir = tempdir().unwrap();
        for (index, name) in ["old.gz", "keep.zip", "older.zip", "newest.zip"]
            .into_iter()
            .enumerate()
        {
            let file = std::fs::File::create(temp_dir.path().join(name)).unwrap();
            file.set_times(
                std::fs::FileTimes::new()
                    .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(index as u64)),
            )
            .unwrap();
        }
        fs::write(temp_dir.path().join("notes.txt"), "keep")
            .await
            .unwrap();
        cleanup_remote_server_cache(temp_dir.path(), &temp_dir.path().join("keep.zip"), 2)
            .await
            .unwrap();
        let mut remaining = std::fs::read_dir(temp_dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        remaining.sort();
        assert_eq!(
            remaining,
            ["keep.zip", "newest.zip", "notes.txt"].map(OsString::from)
        );
    }
}
