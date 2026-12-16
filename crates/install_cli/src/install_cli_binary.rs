use super::register_zed_scheme;
use anyhow::Result;
use gpui::{AppContext as _, AsyncApp, Context, PromptLevel, Window, actions};
use release_channel::ReleaseChannel;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use util::ResultExt;
use workspace::notifications::simple_message_notification::MessageNotification;
use workspace::notifications::{DetachAndPromptErr, NotificationId};
use workspace::{Toast, Workspace};

actions!(
    cli,
    [
        /// Installs the QMR Zed CLI tool to the system PATH.
        InstallCliBinary,
    ]
);

/// Attempts to install the CLI symlink. Returns the installed path on success,
/// or `None` if the user dismissed the macOS administrator authentication
/// prompt. Returns an error if the install could not be completed, most
/// commonly because the user is not an admin.
async fn install_script(cx: &AsyncApp) -> Result<Option<PathBuf>> {
    let cli_path = cx.update(|cx| cx.path_for_auxiliary_executable("cli"))?;
    let bin_dir_path = Path::new("/usr/local/bin");
    let link = bin_dir_path.join(release_channel::RELEASE_CHANNEL.url_scheme());
    let link_path = link.as_path();

    let previous = match smol::fs::read_link(link_path).await {
        Ok(target) if target == cli_path => return Ok(Some(link)),
        Ok(target) => {
            let bundle = format!("{}.app", release_channel::RELEASE_CHANNEL.display_name());
            anyhow::ensure!(
                target.ends_with(Path::new(&bundle).join("Contents/MacOS/cli")),
                "{} already points to {}",
                link_path.display(),
                target.display()
            );
            target
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => PathBuf::new(),
        Err(error) => return Err(error.into()),
    };

    const INSTALL_LINK: &str = include_str!("install_link.sh");
    let attempt = smol::process::Command::new("/bin/sh")
        .args(["-c", INSTALL_LINK, "qmrzed-install-cli"])
        .arg(&cli_path)
        .arg(link_path)
        .arg(&previous)
        .output()
        .await?;
    if attempt.status.success() {
        return Ok(Some(link));
    }
    anyhow::ensure!(
        attempt.status.code() == Some(77),
        "cannot install CLI: {}",
        String::from_utf8_lossy(&attempt.stderr).trim()
    );

    // Either removing the old link or creating the new one can require
    // authorization. Pass paths as data and recheck the target after prompting.
    let output = smol::process::Command::new("/usr/bin/osascript")
        .args([
            "-e",
            r#"on run argv
                set cmd to "/bin/sh -c " & quoted form of (item 1 of argv) & " qmrzed-install-cli"
                repeat with i from 2 to 4
                    set cmd to cmd & " " & quoted form of (item i of argv)
                end repeat
                do shell script cmd with administrator privileges
            end run"#,
        ])
        .arg(INSTALL_LINK)
        .arg(&cli_path)
        .arg(link_path)
        .arg(&previous)
        .output()
        .await?;

    if output.status.success() {
        return Ok(Some(link_path.into()));
    }

    // osascript reports "User canceled." (error -128) when the administrator
    // prompt is dismissed. Treat that as a cancellation rather than a failure
    // so we don't show an error the user already chose to avoid.
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("User canceled") || stderr.contains("-128") {
        return Ok(None);
    }

    // The privileged write failed, most commonly because the user is not an
    // admin.
    anyhow::bail!("error running osascript: {}", stderr.trim());
}

pub fn install_cli_binary(window: &mut Window, cx: &mut Context<Workspace>) {
    const LINUX_PROMPT_DETAIL: &str = "If you used the QMR Zed installer, add ~/.local/bin to your PATH. For a package manager installation, check the package's command name.";

    cx.spawn_in(window, async move |workspace, cx| {
        if cfg!(any(target_os = "linux", target_os = "freebsd")) {
            let prompt = cx.prompt(
                PromptLevel::Warning,
                "CLI should already be installed",
                Some(LINUX_PROMPT_DETAIL),
                &["OK"],
            );
            cx.background_spawn(prompt).detach();
            return Ok(());
        }
        let path = match install_script(cx.deref()).await {
            Ok(Some(path)) => path,
            // The user dismissed the administrator prompt; nothing to do.
            Ok(None) => return Ok(()),
            Err(error) => {
                log::error!("failed to install QMR Zed CLI: {error:#}");
                workspace.update(cx, |workspace, cx| {
                    struct CliInstallFailed;

                    workspace.show_notification(
                        NotificationId::unique::<CliInstallFailed>(),
                        cx,
                        |cx| {
                            cx.new(|cx| {
                                MessageNotification::new(
                                    "You can add the QMR Zed CLI to your PATH manually.",
                                    cx,
                                )
                                .with_title("Couldn't install the QMR Zed CLI")
                                .more_info_message("Show me how")
                                .more_info_url(release_channel::docs_url("installation.md"))
                            })
                        },
                    );
                })?;
                return Ok(());
            }
        };

        workspace.update_in(cx, |workspace, _, cx| {
            struct InstalledQmrZedCli;

            workspace.show_toast(
                Toast::new(
                    NotificationId::unique::<InstalledQmrZedCli>(),
                    i18n::format(
                        "Installed {path}. You can launch {app} from your terminal.",
                        &[
                            ("path", path.to_string_lossy().as_ref()),
                            ("app", ReleaseChannel::global(cx).display_name()),
                        ],
                        cx,
                    )
                    .to_string(),
                ),
                cx,
            )
        })?;
        register_zed_scheme(cx).await.log_err();
        Ok(())
    })
    .detach_and_prompt_err("Cannot install the QMR Zed CLI", window, cx, |_, _, _| None);
}
