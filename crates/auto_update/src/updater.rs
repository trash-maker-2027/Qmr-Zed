use crate::editor_release::{DownloadedUpdate, EditorRelease, package_name};
use anyhow::Result;
use gpui::{App, AppContext as _, Context, Task};
use release_channel::{AppVersion, ReleaseChannel, display_version};
use semver::Version;
use settings::{RegisterSetting, Settings, SettingsContent, SettingsStore, UpdateChannel};
use std::{env::consts, path::PathBuf, time::Duration};
use util::ResultExt as _;

const POLL_INTERVAL: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Copy, PartialEq, Eq, RegisterSetting)]
struct UpdateSettings {
    enabled: bool,
    channel: UpdateChannel,
}

impl Settings for UpdateSettings {
    fn from_settings(content: &SettingsContent) -> Self {
        Self {
            enabled: content.auto_update.unwrap_or_default(),
            channel: content.update_channel.unwrap_or_default(),
        }
    }
}

#[derive(Debug)]
pub enum UpdateStage {
    Check,
    Download,
    Install,
}

#[derive(Debug)]
pub enum UpdateStatus {
    Idle,
    Unsupported,
    Checking,
    NoUpdate(Option<EditorRelease>),
    Available(EditorRelease),
    Downloading(EditorRelease),
    Ready(DownloadedUpdate),
    Installing,
    RestartRequired,
    Failed(UpdateStage, String),
}

pub struct AutoUpdater {
    settings: UpdateSettings,
    current: Version,
    cache_dir: PathBuf,
    status: UpdateStatus,
    timer: Option<Task<()>>,
    operation: Option<Task<()>>,
}

impl AutoUpdater {
    pub(crate) fn new(cache_dir: PathBuf, cx: &mut Context<Self>) -> Self {
        let mut current = AppVersion::global(cx);
        current.build = semver::BuildMetadata::EMPTY;
        let mut updater = Self {
            current,
            settings: *UpdateSettings::get_global(cx),
            cache_dir,
            status: UpdateStatus::Idle,
            timer: None,
            operation: None,
        };
        updater.start_polling(cx);
        cx.observe_global::<SettingsStore>(Self::settings_changed)
            .detach();
        updater
    }

    pub fn status(&self) -> &UpdateStatus {
        &self.status
    }

    pub fn channel(&self) -> ReleaseChannel {
        match self.settings.channel {
            UpdateChannel::Preview => ReleaseChannel::Preview,
            UpdateChannel::Stable => ReleaseChannel::Stable,
        }
    }

    pub fn current_version(&self) -> String {
        display_version(&self.current.to_string())
    }

    fn set_status(&mut self, status: UpdateStatus, cx: &mut Context<Self>) {
        self.status = status;
        cx.notify();
    }

    fn settings_changed(&mut self, cx: &mut Context<Self>) {
        let next = *UpdateSettings::get_global(cx);
        if next == self.settings
            || matches!(
                self.status,
                UpdateStatus::Installing | UpdateStatus::RestartRequired
            )
        {
            return;
        }
        // Dropping both tasks cancels the previous channel's in-flight check or download.
        self.timer = None;
        self.operation = None;
        self.settings = next;
        self.set_status(UpdateStatus::Idle, cx);
        self.start_polling(cx);
    }

    fn start_polling(&mut self, cx: &mut Context<Self>) {
        if !self.settings.enabled || package_name(consts::OS, consts::ARCH).is_none() {
            return;
        }
        self.timer = Some(cx.spawn(async move |this, cx| {
            loop {
                if this
                    .update(cx, |updater, cx| updater.poll(false, cx))
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(POLL_INTERVAL).await;
            }
        }));
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        self.poll(true, cx);
    }

    fn poll(&mut self, manual: bool, cx: &mut Context<Self>) {
        let Some(package) = package_name(consts::OS, consts::ARCH) else {
            self.set_status(UpdateStatus::Unsupported, cx);
            return;
        };
        if matches!(
            self.status,
            UpdateStatus::Downloading(_) | UpdateStatus::Installing | UpdateStatus::RestartRequired
        ) {
            if manual {
                cx.notify();
            }
            return;
        }
        // A manual check can join an automatic check without making another request.
        if manual {
            self.set_status(UpdateStatus::Checking, cx);
        }
        if self.operation.is_some() {
            return;
        }

        let client = cx.http_client();
        let channel = self.settings.channel;
        self.operation = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    EditorRelease::latest(client.as_ref(), channel, package).await
                })
                .await;
            this.update(cx, |updater, cx| updater.finish_check(result, cx))
                .log_err();
        }));
    }

    fn finish_check(&mut self, result: Result<Option<EditorRelease>>, cx: &mut Context<Self>) {
        self.operation = None;
        let manual = matches!(self.status, UpdateStatus::Checking);
        match result {
            Err(error) if !manual => log::warn!("QMR Zed update check failed: {error:#}"),
            Err(error) => self.fail(UpdateStage::Check, error, cx),
            Ok(Some(release)) if release.version > self.current => {
                if matches!(&self.status, UpdateStatus::Ready(update) if update.release == release)
                {
                    return;
                }
                if self.settings.enabled {
                    self.start_download(release, cx);
                } else {
                    self.set_status(UpdateStatus::Available(release), cx);
                }
            }
            Ok(latest) if manual => self.set_status(UpdateStatus::NoUpdate(latest), cx),
            Ok(_) => self.set_status(UpdateStatus::Idle, cx),
        }
    }

    pub fn download(&mut self, cx: &mut Context<Self>) {
        if let UpdateStatus::Available(release) = &self.status {
            self.start_download(release.clone(), cx);
        }
    }

    fn start_download(&mut self, release: EditorRelease, cx: &mut Context<Self>) {
        self.set_status(UpdateStatus::Downloading(release.clone()), cx);
        let client = cx.http_client();
        let cache_dir = self.cache_dir.clone();
        self.operation = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(
                    async move { release.download(client.as_ref(), &cache_dir).await },
                )
                .await;
            this.update(cx, |updater, cx| {
                updater.operation = None;
                match result {
                    Ok(update) => updater.set_status(UpdateStatus::Ready(update), cx),
                    Err(error) => updater.fail(UpdateStage::Download, error, cx),
                }
            })
            .log_err();
        }));
    }

    pub fn install(&mut self, cx: &mut Context<Self>) {
        if matches!(self.status, UpdateStatus::RestartRequired) {
            workspace::reload(cx);
            return;
        }
        let UpdateStatus::Ready(update) = &self.status else {
            return;
        };
        let update = update.clone();
        self.set_status(UpdateStatus::Installing, cx);
        self.operation = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn({
                    let update = update.clone();
                    async move { prepare_install(&update).await }
                })
                .await;
            // Verify and unpack before the final save prompts: edits can still be made
            // while that work is running in the background.
            let restart = result.is_ok() && cx.update(workspace::prepare_to_restart).await;
            this.update(cx, |updater, cx| {
                updater.operation = None;
                match result {
                    Ok(install) if restart => restart_to_install(install.restart_path, cx),
                    Ok(install) if cfg!(target_os = "linux") => {
                        // The Linux bundle is already in place, even if restart was cancelled.
                        cx.set_restart_path(install.restart_path);
                        updater.timer = None;
                        updater.set_status(UpdateStatus::RestartRequired, cx);
                    }
                    Ok(_) => {
                        updater.set_status(UpdateStatus::Ready(update), cx);
                        updater.settings_changed(cx);
                    }
                    Err(error) => {
                        updater.fail(UpdateStage::Install, error, cx);
                        updater.settings_changed(cx);
                    }
                }
            })
            .log_err();
        }));
    }

    fn fail(&mut self, stage: UpdateStage, error: anyhow::Error, cx: &mut Context<Self>) {
        log::error!("QMR Zed update failed ({stage:?}): {error:#}");
        self.set_status(UpdateStatus::Failed(stage, format!("{error:#}")), cx);
    }
}

struct PreparedInstall {
    restart_path: PathBuf,
    _package: smol::fs::File,
}

async fn prepare_install(update: &DownloadedUpdate) -> Result<PreparedInstall> {
    let (path, package) = update.open_verified().await?;
    #[cfg(target_os = "linux")]
    let restart_path = install_linux(path, update.release.channel(), paths::home_dir()).await?;
    #[cfg(not(target_os = "linux"))]
    let restart_path = path.to_owned();
    Ok(PreparedInstall {
        restart_path,
        _package: package,
    })
}

#[cfg(target_os = "linux")]
async fn install_linux(
    archive: &std::path::Path,
    channel: ReleaseChannel,
    home: &std::path::Path,
) -> Result<PathBuf> {
    let output = util::command::new_command("/bin/sh")
        .args(["-c", include_str!("../../../script/install.sh")])
        .env("HOME", home)
        .env("QMR_ZED_CHANNEL", channel.dev_name())
        .env("QMR_ZED_BUNDLE_PATH", archive)
        .output()
        .await?;
    anyhow::ensure!(
        output.status.success(),
        "QMR Zed installer: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    // current_exe() can point at a deleted inode after the bundle swap.
    Ok(home
        .join(".local")
        .join(format!("{}.app", channel.url_scheme()))
        .join("libexec/qmrzed-editor"))
}

fn restart_to_install(path: PathBuf, cx: &mut App) {
    // GPUI waits for the editor to exit before launching Setup, releasing its AppMutex.
    #[cfg(target_os = "windows")]
    cx.set_restart_arguments(vec![
        "/SP-".into(),
        "/NORESTART".into(),
        "/NOCLOSEAPPLICATIONS".into(),
        "/NORESTARTAPPLICATIONS".into(),
    ]);
    cx.set_restart_path(path);
    cx.restart();
}

#[cfg(all(
    test,
    target_arch = "x86_64",
    any(target_os = "windows", target_os = "linux")
))]
mod tests {
    use super::*;
    use gpui::{Entity, TestAppContext, UpdateGlobal as _};
    use http_client::{FakeHttpClient, HttpClient, Response};
    use sha2::{Digest, Sha256};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tempfile::TempDir;

    const RELEASES: &str = r#"[
        {"tag_name":"v2027.1.2pre10","prerelease":true,"draft":false,
         "assets":[{"name":"QMRZed-x86_64.exe","size":7},{"name":"zed-linux-x86_64.tar.gz","size":7}]},
        {"tag_name":"v2027.1.2","prerelease":false,"draft":false,
         "assets":[{"name":"QMRZed-x86_64.exe","size":7},{"name":"zed-linux-x86_64.tar.gz","size":7}]}
    ]"#;

    fn configure(enabled: bool, channel: &str, cx: &mut App) {
        SettingsStore::update_global(cx, |store, cx| {
            store
                .set_user_settings(
                    &format!(r#"{{"auto_update":{enabled},"update_channel":"{channel}"}}"#),
                    cx,
                )
                .expect("valid update settings");
        });
    }

    fn init_updater(
        current: &str,
        enabled: bool,
        channel: &str,
        client: Arc<dyn HttpClient>,
        cx: &mut TestAppContext,
    ) -> (Entity<AutoUpdater>, TempDir) {
        let cache = tempfile::tempdir().expect("cache");
        let updater = cx.update(|cx| {
            release_channel::init_test(
                current.parse().expect("version"),
                ReleaseChannel::Stable,
                cx,
            );
            settings::init(cx);
            configure(enabled, channel, cx);
            cx.set_http_client(client);
            cx.new(|cx| AutoUpdater::new(cache.path().to_owned(), cx))
        });
        (updater, cache)
    }

    #[gpui::test]
    fn manual_checks_work_while_disabled_and_do_not_download(cx: &mut TestAppContext) {
        let checks = Arc::new(AtomicUsize::new(0));
        let client = FakeHttpClient::create({
            let checks = checks.clone();
            move |request| {
                assert_eq!(request.uri().host(), Some("api.github.com"));
                checks.fetch_add(1, Ordering::SeqCst);
                async { Ok(Response::new(RELEASES.into())) }
            }
        });
        let (updater, _cache) =
            init_updater("2027.1.2-pre.10+preview.42", false, "stable", client, cx);
        cx.executor().advance_clock(POLL_INTERVAL);
        assert_eq!(checks.load(Ordering::SeqCst), 0);
        updater.update(cx, |updater, cx| {
            updater.check(cx);
            updater.check(cx);
        });
        cx.run_until_parked();
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        updater.read_with(cx, |updater, _| {
            assert!(matches!(updater.status(), UpdateStatus::Available(release) if release.display_version() == "2027.1.2"));
        });
        cx.update(|cx| configure(false, "pre", cx));
        cx.run_until_parked();
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        updater.update(cx, AutoUpdater::check);
        cx.run_until_parked();
        updater.read_with(cx, |updater, _| {
            assert_eq!(updater.channel(), ReleaseChannel::Preview);
            assert!(
                matches!(updater.status(), UpdateStatus::NoUpdate(Some(release))
                if release.display_version() == "2027.1.2pre10")
            );
        });
    }

    #[gpui::test]
    fn polls_on_startup_and_settings_changes_but_never_downgrades(cx: &mut TestAppContext) {
        let checks = Arc::new(AtomicUsize::new(0));
        let client = FakeHttpClient::create({
            let checks = checks.clone();
            move |request| {
                assert_eq!(request.uri().host(), Some("api.github.com"));
                checks.fetch_add(1, Ordering::SeqCst);
                async { Ok(Response::new(RELEASES.into())) }
            }
        });
        let (updater, _cache) = init_updater("2027.1.2+stable.42", true, "stable", client, cx);
        cx.run_until_parked();
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        cx.executor().advance_clock(POLL_INTERVAL);
        cx.run_until_parked();
        assert_eq!(checks.load(Ordering::SeqCst), 2);
        cx.update(|cx| configure(true, "preview", cx));
        cx.run_until_parked();
        assert_eq!(checks.load(Ordering::SeqCst), 3);
        updater.read_with(cx, |updater, _| {
            assert!(matches!(updater.status(), UpdateStatus::Idle))
        });
        cx.update(|cx| configure(false, "preview", cx));
        cx.executor().advance_clock(POLL_INTERVAL * 2);
        cx.run_until_parked();
        assert_eq!(checks.load(Ordering::SeqCst), 3);
        cx.update(|cx| configure(true, "preview", cx));
        cx.run_until_parked();
        assert_eq!(checks.load(Ordering::SeqCst), 4);
    }

    #[gpui::test]
    fn changing_channel_cancels_an_in_flight_download(cx: &mut TestAppContext) {
        let executor = cx.executor();
        let client = FakeHttpClient::create(move |request| {
            let executor = executor.clone();
            async move {
                if request.uri().host() == Some("api.github.com") {
                    Ok(Response::new(RELEASES.into()))
                } else {
                    assert!(request.uri().path().ends_with("/v2027.1.2/SHA256SUMS.txt"));
                    executor.timer(Duration::from_secs(2)).await;
                    anyhow::bail!("obsolete stable request")
                }
            }
        });
        let (updater, _cache) = init_updater("2027.1.2-pre.10", true, "stable", client, cx);
        cx.run_until_parked();
        updater.read_with(cx, |updater, _| {
            assert!(matches!(updater.status(), UpdateStatus::Downloading(_)))
        });
        cx.update(|cx| configure(true, "preview", cx));
        cx.executor().advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        updater.read_with(cx, |updater, _| {
            assert_eq!(updater.channel(), ReleaseChannel::Preview);
            assert!(matches!(updater.status(), UpdateStatus::Idle));
        });
    }

    #[gpui::test]
    fn a_manual_check_can_join_a_background_check_and_report_errors(cx: &mut TestAppContext) {
        let executor = cx.executor();
        let checks = Arc::new(AtomicUsize::new(0));
        let client = FakeHttpClient::create({
            let checks = checks.clone();
            move |_| {
                let executor = executor.clone();
                checks.fetch_add(1, Ordering::SeqCst);
                async move {
                    executor.timer(Duration::from_secs(2)).await;
                    Ok(Response::builder().status(503).body(Default::default())?)
                }
            }
        });
        let (updater, _cache) = init_updater("2027.1.1", true, "preview", client, cx);
        cx.run_until_parked();
        updater.update(cx, AutoUpdater::check);
        cx.executor().advance_clock(Duration::from_secs(3));
        cx.run_until_parked();
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        updater.read_with(cx, |updater, _| {
            assert!(
                matches!(updater.status(), UpdateStatus::Failed(UpdateStage::Check, error) if error.contains("503"))
            );
        });
    }

    fn preview_client(package: &'static str) -> Arc<dyn HttpClient> {
        FakeHttpClient::create(move |request| async move {
            if request.uri().host() == Some("api.github.com") {
                return Ok(Response::new(RELEASES.into()));
            }
            let path = request.uri().path();
            assert!(
                path.starts_with("/trash-maker-2027/Qmr-Zed/releases/download/v2027.1.2pre10/")
            );
            if path.ends_with("/SHA256SUMS.txt") {
                return Ok(Response::new(
                    format!("{:x}  {package}", Sha256::digest(b"package")).into(),
                ));
            }
            assert!(path.ends_with(package));
            Ok(Response::new("package".into()))
        })
    }

    #[gpui::test]
    async fn automatic_download_waits_for_explicit_install(cx: &mut TestAppContext) {
        cx.background_executor.allow_parking();
        let package = package_name(consts::OS, consts::ARCH).expect("supported platform");
        let mut restart = cx.expect_restart();
        let (updater, cache) = init_updater(
            "2027.1.2-pre.9+preview.2",
            true,
            "preview",
            preview_client(package),
            cx,
        );
        cx.condition(&updater, |updater, _| {
            matches!(
                updater.status(),
                UpdateStatus::Ready(_) | UpdateStatus::Failed(..)
            )
        })
        .await;
        updater.read_with(cx, |updater, _| {
            assert!(
                matches!(updater.status(), UpdateStatus::Ready(_)),
                "{:?}",
                updater.status()
            );
        });
        let path = cache.path().join("preview").join(package);
        assert_eq!(std::fs::read(&path).expect("verified package"), b"package");
        assert_eq!(restart.try_recv(), Ok(None));
        #[cfg(windows)]
        {
            updater.update(cx, AutoUpdater::install);
            let (installer, arguments) = restart.await.expect("restart via installer");
            assert_eq!(installer, Some(path));
            assert!(arguments.contains(&"/NOCLOSEAPPLICATIONS".into()));
            assert!(arguments.contains(&"/NORESTART".into()));
        }
    }

    #[gpui::test]
    async fn manual_download_rejects_a_package_changed_after_notification(cx: &mut TestAppContext) {
        cx.background_executor.allow_parking();
        let package = package_name(consts::OS, consts::ARCH).expect("supported platform");
        let (updater, cache) =
            init_updater("2027.1.1", false, "preview", preview_client(package), cx);
        updater.update(cx, AutoUpdater::check);
        cx.run_until_parked();
        updater.update(cx, AutoUpdater::download);
        cx.condition(&updater, |updater, _| {
            matches!(updater.status(), UpdateStatus::Ready(_))
        })
        .await;
        let path = cache.path().join("preview").join(package);
        std::fs::write(path, b"changed").expect("change cached package");
        let mut restart = cx.expect_restart();
        updater.update(cx, AutoUpdater::install);
        cx.condition(&updater, |updater, _| {
            matches!(
                updater.status(),
                UpdateStatus::Failed(UpdateStage::Install, _)
            )
        })
        .await;
        assert_eq!(restart.try_recv(), Ok(None));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_installs_the_selected_bundle_and_restarts_its_editor() -> Result<()> {
        use std::{fs, os::unix::fs::PermissionsExt as _};

        let directory = tempfile::tempdir()?;
        let home = directory.path().join("Test Home");
        let archive = directory.path().join("verified package.tar.gz");
        for channel in [ReleaseChannel::Stable, ReleaseChannel::Preview] {
            let folder = format!("{}.app", channel.url_scheme());
            let bundle = directory.path().join(&folder);
            for binary in ["bin/qmrzed", "libexec/qmrzed-editor"] {
                let path = bundle.join(binary);
                fs::create_dir_all(path.parent().expect("binary directory"))?;
                fs::write(&path, "#!/bin/sh\nexit 0\n")?;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
            }
            let desktop = bundle.join("share/applications");
            fs::create_dir_all(&desktop)?;
            fs::write(
                desktop.join(format!("{}.desktop", channel.app_id())),
                "Exec=qmrzed %U\n",
            )?;
            let output = smol::block_on(
                util::command::new_command("tar")
                    .arg("-czf")
                    .arg(&archive)
                    .arg("-C")
                    .arg(directory.path())
                    .arg(&folder)
                    .output(),
            )?;
            assert!(output.status.success(), "{output:?}");
            let restart_path = smol::block_on(install_linux(&archive, channel, &home))?;
            assert_eq!(
                restart_path,
                home.join(".local")
                    .join(folder)
                    .join("libexec/qmrzed-editor")
            );
            assert!(restart_path.is_file());
        }
        assert!(home.join(".local/bin/qmrzed").is_file());
        assert!(home.join(".local/bin/qmrzed-preview").is_file());
        Ok(())
    }
}
