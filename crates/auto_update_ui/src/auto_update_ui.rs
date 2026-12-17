use auto_update::{AutoUpdater, UpdateStage, UpdateStatus, release_notes_url};
use editor::{Editor, MultiBuffer};
use gpui::{App, Entity, Window, actions, prelude::*};
use markdown_preview::markdown_preview_view::{MarkdownPreviewMode, MarkdownPreviewView};
use release_channel::{AppVersion, REPOSITORY_URL, ReleaseChannel};
use ui::prelude::*;
use util::{ResultExt as _, maybe};
use workspace::{
    Workspace,
    notifications::{
        NotificationId, dismiss_app_notification, show_app_notification,
        simple_message_notification::MessageNotification,
    },
    workspace_error::{ErrorAction, ErrorSeverity, WorkspaceError},
};

actions!(
    auto_update,
    [
        /// Opens the release notes for the current version in a new tab.
        ViewReleaseNotesLocally
    ]
);

pub fn init(updater: &Entity<AutoUpdater>, cx: &mut App) {
    cx.observe(updater, show_update_status).detach();
    cx.observe_new(|workspace: &mut Workspace, _window, _cx| {
        workspace.register_action(|workspace, _: &ViewReleaseNotesLocally, window, cx| {
            view_release_notes_locally(workspace, window, cx);
        });
    })
    .detach();
}

fn show_update_status(updater: Entity<AutoUpdater>, cx: &mut App) {
    type UpdateAction = fn(&mut AutoUpdater, &mut Context<AutoUpdater>);
    let id = NotificationId::unique::<AutoUpdater>();
    let state = updater.read(cx);
    let channel = state.channel();
    let app = channel.display_name();
    let mut detail = None;
    let mut action: Option<(&str, UpdateAction)> = None;
    let releases = || ("QMR Zed Releases", format!("{REPOSITORY_URL}/releases"));
    let mut link = None;
    let message = match state.status() {
        UpdateStatus::Idle => return dismiss_app_notification(&id, cx),
        UpdateStatus::Unsupported => {
            link = Some(releases());
            i18n::text(
                "QMR Zed updates are available for x86_64 Windows and Linux only.",
                cx,
            )
        }
        UpdateStatus::Checking(_) => {
            i18n::format("Checking for {app} updates…", &[("app", app)], cx)
        }
        UpdateStatus::NoUpdate(None) => {
            link = Some(releases());
            i18n::format("No releases found for {app}.", &[("app", app)], cx)
        }
        UpdateStatus::NoUpdate(Some(latest)) => {
            link = Some(("View Release Notes", latest.notes_url()));
            let versions = if channel == ReleaseChannel::Preview {
                "Installed: {current} · Latest preview: {latest}"
            } else {
                "Installed: {current} · Latest stable: {latest}"
            };
            detail = Some(i18n::format(
                versions,
                &[
                    ("current", &state.current_version()),
                    ("latest", &latest.display_version()),
                ],
                cx,
            ));
            i18n::format(
                "No newer version of {app} is available.",
                &[("app", app)],
                cx,
            )
        }
        UpdateStatus::Available(release) => {
            action = Some(("Download", AutoUpdater::download));
            link = Some(("View Release Notes", release.notes_url()));
            i18n::format(
                "{app} {version} is available.",
                &[("app", app), ("version", &release.display_version())],
                cx,
            )
        }
        UpdateStatus::Downloading(release) => i18n::format(
            "Downloading {app} {version}…",
            &[("app", app), ("version", &release.display_version())],
            cx,
        ),
        UpdateStatus::Ready(pending) => {
            let release = &pending.package.release;
            let label = if pending.is_installed() {
                "Restart Now"
            } else if cfg!(target_os = "windows") {
                "Quit and Install"
            } else {
                "Install and Restart"
            };
            action = Some((label, AutoUpdater::install));
            let link_label = if !pending.is_installed()
                && matches!(pending.warning, Some(UpdateStage::Install))
            {
                "QMR Zed Releases"
            } else {
                "View Release Notes"
            };
            link = Some((link_label, release.notes_url()));
            if !pending.is_installed() && channel != ReleaseChannel::global(cx) {
                detail = Some(i18n::text(
                    "This installs alongside your current version.",
                    cx,
                ));
            }
            if let Some(stage) = &pending.warning {
                let warning = match stage {
                    UpdateStage::Check => i18n::text("Could not check for a newer version.", cx),
                    UpdateStage::Install if pending.is_installed() => i18n::text(
                        "QMR Zed did not restart. Try again or restart it manually.",
                        cx,
                    ),
                    UpdateStage::Install => i18n::text(
                        "The installer did not start. Try again or install from the release page.",
                        cx,
                    ),
                    _ => i18n::text(failure_message(stage), cx),
                };
                detail = Some(match detail {
                    Some(note) => format!("{warning}\n{note}").into(),
                    None => warning,
                });
            }
            let message = if pending.is_installed() {
                "{app} {version} is installed. Restart to use it."
            } else {
                "{app} {version} is ready to install."
            };
            i18n::format(
                message,
                &[("app", app), ("version", &release.display_version())],
                cx,
            )
        }
        UpdateStatus::Installing => i18n::text("Preparing to install the update…", cx),
        UpdateStatus::Failed(stage, error) => {
            action = Some(("Retry", AutoUpdater::check));
            link = Some(releases());
            detail = Some(error.clone().into());
            i18n::text(failure_message(stage), cx)
        }
    };
    let updater = updater.downgrade();
    show_app_notification(id, cx, move |cx| {
        cx.new(|cx| {
            MessageNotification::new(message.clone(), cx)
                .show_suppress_button(false)
                .when_some(detail.clone(), |notification, detail| {
                    notification.secondary_content(detail)
                })
                .when_some(link.clone(), |notification, (label, url)| {
                    notification
                        .more_info_message(i18n::text(label, cx))
                        .more_info_url(url)
                })
                .when_some(action, |notification, (label, action)| {
                    let updater = updater.clone();
                    notification
                        .primary_message(i18n::text(label, cx))
                        .primary_on_click(move |_, cx| {
                            // The button dismisses this notification before we show the next one.
                            let updater = updater.clone();
                            cx.defer(move |cx| {
                                updater.update(cx, action).log_err();
                            });
                        })
                })
        })
    });
}

fn failure_message(stage: &UpdateStage) -> &'static str {
    match stage {
        UpdateStage::Check => "Could not check for QMR Zed updates.",
        UpdateStage::Download => "Could not download or verify the QMR Zed update.",
        UpdateStage::Install => "Could not install the QMR Zed update.",
    }
}

util::fs_embed! {
    struct ReleaseNotes,
    crate_relative = "../../release-notes",
    root_relative = "release-notes",
    include = ["v*.md"],
}

fn notify_release_notes_failed_to_show(
    workspace: &mut Workspace,
    _window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let url = release_notes_url(cx);

    struct ReleaseNotesError {
        url: String,
    }

    impl WorkspaceError for ReleaseNotesError {
        fn primary_message(&self) -> SharedString {
            "Couldn't load release notes".into()
        }
        fn severity(&self) -> ErrorSeverity {
            ErrorSeverity::Error
        }
        fn primary_action(&self) -> ErrorAction {
            ErrorAction::link("View in Browser", self.url.clone())
        }
    }

    workspace.show_error(ReleaseNotesError { url }, cx);
}

fn view_release_notes_locally(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let mut version = AppVersion::global(cx);
    version.build = semver::BuildMetadata::EMPTY;
    let version = release_channel::display_version(&version.to_string());
    let Some(notes) = ReleaseNotes::get(&format!("v{version}.md")) else {
        notify_release_notes_failed_to_show(workspace, window, cx);
        return;
    };

    let markdown = workspace
        .app_state()
        .languages
        .language_for_name("Markdown");

    cx.spawn_in(window, async move |workspace, cx| {
        let markdown = markdown.await.log_err();
        let res: Option<()> = maybe!(async {
            let body = String::from_utf8(notes.data.into_owned()).log_err()?;
            let project = workspace
                .read_with(cx, |workspace, _| workspace.project().clone())
                .ok()?;
            let (language_registry, buffer) = project.update(cx, |project, cx| {
                (
                    project.languages().clone(),
                    project.create_buffer(markdown, false, cx),
                )
            });
            let buffer = buffer.await.ok()?;
            buffer.update(cx, |buffer, cx| buffer.edit([(0..0, body)], None, cx));

            let title = format!("QMR Zed v{version}");
            let buffer = cx.new(|cx| MultiBuffer::singleton(buffer, cx).with_title(title));

            let ws_handle = workspace.clone();
            workspace
                .update_in(cx, |workspace, window, cx| {
                    let editor =
                        cx.new(|cx| Editor::for_multibuffer(buffer, Some(project), window, cx));
                    let markdown_preview: Entity<MarkdownPreviewView> = MarkdownPreviewView::new(
                        MarkdownPreviewMode::Default,
                        editor,
                        ws_handle,
                        language_registry,
                        window,
                        cx,
                    );
                    workspace.add_item_to_active_pane(
                        Box::new(markdown_preview),
                        None,
                        true,
                        window,
                        cx,
                    );
                    cx.notify();
                })
                .ok()
        })
        .await;
        if res.is_none() {
            workspace
                .update_in(cx, notify_release_notes_failed_to_show)
                .log_err();
        }
    })
    .detach();
}
