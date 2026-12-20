use anyhow::{Context as _, Result};
use collections::HashMap;
use gpui::{App, AppContext as _, Context, Entity, Task, WeakEntity};

use futures::{FutureExt, future::Shared};
use language::LanguageName;
use remote::{Interactive, RemoteClient, StagedCommandReservation, StagedLaunch};
use rpc::proto;
use settings::{Settings, SettingsLocation};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use terminal::{
    Terminal, TerminalBuilder, TerminalMode, insert_zed_terminal_env,
    terminal_settings::TerminalSettings,
};
use util::{
    command::new_std_command,
    get_default_system_shell, get_system_shell, maybe,
    paths::PathStyle,
    rel_path::RelPath,
    shell::{Shell, ShellKind},
    shell_builder::ShellBuilder,
};

use crate::{Project, ProjectPath};

pub struct Terminals {
    pub(crate) local_handles: Vec<WeakEntity<terminal::Terminal>>,
}

impl Project {
    pub fn active_entry_directory(&self, cx: &App) -> Option<PathBuf> {
        let entry_id = self.active_entry()?;
        let worktree = self.worktree_for_entry(entry_id, cx)?;
        let worktree = worktree.read(cx);
        let entry = worktree.entry_for_id(entry_id)?;

        let absolute_path = worktree.absolutize(entry.path.as_ref());
        if entry.is_dir() {
            Some(absolute_path)
        } else {
            absolute_path.parent().map(|p| p.to_path_buf())
        }
    }

    pub fn active_project_directory(&self, cx: &App) -> Option<Arc<Path>> {
        self.active_entry()
            .and_then(|entry_id| self.worktree_for_entry(entry_id, cx))
            .into_iter()
            .chain(self.worktrees(cx))
            .find_map(|tree| tree.read(cx).root_dir())
    }

    pub fn first_project_directory(&self, cx: &App) -> Option<PathBuf> {
        let worktree = self.worktrees(cx).next()?;
        let worktree = worktree.read(cx);
        if worktree.root_entry()?.is_dir() {
            Some(worktree.abs_path().to_path_buf())
        } else {
            None
        }
    }

    pub fn create_terminal_shell(
        &mut self,
        cwd: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Task<Result<Entity<Terminal>>> {
        self.create_shell_at(cwd, false, cx)
    }

    /// Starts a shell in the requested directory on the project host or, when requested, locally.
    pub fn create_shell_at(
        &mut self,
        cwd: Option<PathBuf>,
        force_local: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<Entity<Terminal>>> {
        self.create_terminal(cwd, force_local, None, cx)
    }

    /// Runs one command in a PTY using the project host's shell.
    pub fn create_command_terminal(
        &mut self,
        command: String,
        cwd: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Task<Result<Entity<Terminal>>> {
        let (program, args) = match self.host_shell_command(command, cx) {
            Ok(command) => command,
            Err(error) => return Task::ready(Err(error)),
        };
        self.create_terminal(
            cwd,
            false,
            Some(Shell::WithArguments {
                program,
                args,
                title_override: None,
            }),
            cx,
        )
    }

    fn create_terminal(
        &mut self,
        cwd: Option<PathBuf>,
        force_local: bool,
        command_shell: Option<Shell>,
        cx: &mut Context<Self>,
    ) -> Task<Result<Entity<Terminal>>> {
        let path = cwd.map(|p| Arc::from(&*p));
        let is_via_remote = !force_local && self.remote_client.is_some();
        let local_in_remote_project = force_local && self.remote_client.is_some();
        // A client directory can have the same spelling as an unrelated remote worktree.
        let project_path = path
            .as_ref()
            .filter(|_| !local_in_remote_project)
            .and_then(|path| self.find_worktree(path, cx))
            .map(|(worktree, path)| ProjectPath {
                worktree_id: worktree.read(cx).id(),
                path,
            });
        let settings_location = project_path.as_ref().map(|path| SettingsLocation {
            worktree_id: path.worktree_id,
            path: RelPath::empty(),
        });
        let settings = TerminalSettings::get(settings_location, cx).clone();
        // Activation scripts are typed into an interactive shell after it starts.
        let detect_venv = command_shell.is_none() && settings.detect_venv.as_option().is_some();
        let local_path = if is_via_remote { None } else { path.clone() };

        let toolchain = project_path
            .filter(|_| detect_venv)
            .map(|path| self.active_toolchain(path, LanguageName::new_static("Python"), cx));
        let remote_client = if force_local {
            None
        } else {
            self.remote_client.clone()
        };
        let remote_shell_request = remote_client
            .as_ref()
            .filter(|_| command_shell.is_none())
            .map(|remote_client| {
                remote_client
                    .read(cx)
                    .proto_client()
                    .request(proto::GetTerminalShell {
                        project_id: proto::REMOTE_SERVER_PROJECT_ID,
                        worktree_id: settings_location
                            .map(|settings_location| settings_location.worktree_id.to_proto()),
                    })
            });
        let shell = match &remote_client {
            Some(remote_client) => remote_client
                .read(cx)
                .shell()
                .unwrap_or_else(get_default_system_shell),
            None => settings.shell.program(),
        };
        let env_shell = match &remote_client {
            Some(_) => shell.clone(),
            None => get_system_shell(),
        };

        let path_style = if local_in_remote_project {
            PathStyle::local()
        } else {
            self.path_style(cx)
        };

        // Prepare a task for resolving the environment
        let env_task =
            self.resolve_directory_environment(&env_shell, path.clone(), remote_client.clone(), cx);

        let lang_registry = self.languages.clone();
        cx.spawn(async move |project, cx| {
            let shell_override = if let Some(remote_shell_request) = remote_shell_request {
                let response = remote_shell_request
                    .await
                    .context("failed to get terminal shell settings from remote server")?;
                let shell = response
                    .shell
                    .context("remote server returned no terminal shell")?;
                let shell = shell_from_proto(shell)
                    .context("remote server returned an invalid terminal shell")?;
                log::debug!("create_shell_at: using remote terminal shell setting: {shell:?}");
                Some(shell)
            } else {
                command_shell
            };
            let shell_program = shell_override.as_ref().map(Shell::program).unwrap_or(shell);
            let shell_kind = ShellKind::new(&shell_program, path_style.is_windows());
            let mut env = env_task.await.unwrap_or_default();
            env.extend(settings.env);

            let activation_script = maybe!(async {
                let toolchain = toolchain?.await?;
                let language = lang_registry
                    .language_for_name(&toolchain.language_name.0)
                    .await
                    .ok()?;
                let lister = language.toolchain_lister()?;
                Some(
                    cx.update(|cx| lister.activation_script(&toolchain, shell_kind, cx))
                        .await,
                )
            })
            .await
            .unwrap_or_default();

            let shell = shell_override.unwrap_or(settings.shell);
            let launch = if let Some(remote_client) = remote_client {
                cx.update(|cx| create_remote_shell(shell, env, path, &remote_client, cx))
                    .await?
            } else {
                LaunchShell {
                    shell,
                    env,
                    reservation: None,
                }
            };
            let LaunchShell {
                shell,
                env,
                reservation,
            } = launch;
            let builder = project
                .update(cx, move |_, cx| {
                    TerminalBuilder::new(
                        local_path.map(|path| path.to_path_buf()),
                        TerminalMode::interactive(),
                        shell,
                        env,
                        settings.cursor_shape,
                        settings.alternate_scroll,
                        settings.max_scroll_history_lines,
                        settings.path_hyperlink_regexes,
                        Duration::from_millis(settings.path_hyperlink_timeout_ms),
                        is_via_remote,
                        cx.entity_id().as_u64(),
                        cx,
                        activation_script,
                        path_style,
                    )
                })?
                .await?;
            project.update(cx, move |project, cx| {
                project.add_terminal(builder, reservation, cx)
            })
        })
    }

    pub fn terminal_settings<'a>(
        &'a self,
        path: &'a Option<PathBuf>,
        cx: &'a App,
    ) -> &'a TerminalSettings {
        let mut settings_location = None;
        if let Some(path) = path.as_ref()
            && let Some((worktree, _)) = self.find_worktree(path, cx)
        {
            settings_location = Some(SettingsLocation {
                worktree_id: worktree.read(cx).id(),
                path: RelPath::empty(),
            });
        }
        TerminalSettings::get(settings_location, cx)
    }

    pub fn exec_in_shell(
        &self,
        command: String,
        cx: &mut Context<Self>,
    ) -> Task<Result<(smol::process::Command, Option<StagedCommandReservation>)>> {
        let path = self.first_project_directory(cx);
        let remote_client = self.remote_client.clone();
        let settings = self.terminal_settings(&path, cx).clone();
        let (command, args) = match self.host_shell_command(command, cx) {
            Ok(command) => command,
            Err(error) => return Task::ready(Err(error)),
        };

        let env_task = self.resolve_directory_environment(
            &command,
            path.as_ref().map(|p| Arc::from(&**p)),
            remote_client.clone(),
            cx,
        );

        cx.spawn(async move |_, cx| {
            let mut env = env_task.await.unwrap_or_default();
            env.extend(settings.env);

            let (mut process, reservation) = if let Some(remote_client) = remote_client {
                let StagedLaunch {
                    command,
                    reservation,
                } = remote_client
                    .update(cx, |client, cx| {
                        client.build_staged_command(
                            Some(command),
                            args,
                            env,
                            None,
                            Interactive::No,
                            cx,
                        )
                    })
                    .await?;
                let mut process = new_std_command(command.program);
                process.args(command.args).envs(command.env);
                (process, reservation)
            } else {
                let mut process = new_std_command(command);
                process.args(args).envs(env);
                if let Some(path) = path {
                    process.current_dir(path);
                }
                (process, None)
            };
            util::set_pre_exec_to_start_new_session(&mut process);
            Ok((smol::process::Command::from(process), reservation))
        })
    }

    pub fn local_terminal_handles(&self) -> &Vec<WeakEntity<terminal::Terminal>> {
        &self.terminals.local_handles
    }

    fn host_shell_command(&self, command: String, cx: &App) -> Result<(String, Vec<String>)> {
        let shell = match &self.remote_client {
            Some(client) => Shell::Program(
                client
                    .read(cx)
                    .shell()
                    .context("the remote shell is unavailable")?,
            ),
            None => Shell::System,
        };
        Ok(ShellBuilder::new(&shell, self.path_style(cx).is_windows())
            .non_interactive()
            .build(Some(command), &[]))
    }

    fn resolve_directory_environment(
        &self,
        shell: &str,
        path: Option<Arc<Path>>,
        remote_client: Option<Entity<RemoteClient>>,
        cx: &mut App,
    ) -> Shared<Task<Option<HashMap<String, String>>>> {
        if let Some(path) = &path {
            let shell = Shell::Program(shell.to_string());
            self.environment
                .update(cx, |project_env, cx| match &remote_client {
                    Some(remote_client) => project_env.remote_directory_environment(
                        &shell,
                        path.clone(),
                        remote_client.clone(),
                        cx,
                    ),
                    None => project_env.local_directory_environment(&shell, path.clone(), cx),
                })
        } else {
            Task::ready(None).shared()
        }
    }

    fn add_terminal(
        &mut self,
        builder: TerminalBuilder,
        reservation: Option<StagedCommandReservation>,
        cx: &mut Context<Self>,
    ) -> Entity<Terminal> {
        let terminal_handle = cx.new(|cx| builder.subscribe(cx));

        self.terminals
            .local_handles
            .push(terminal_handle.downgrade());

        if let Some(reservation) = reservation {
            terminal_handle.update(cx, |terminal, _| {
                terminal.hold_until_exit(Box::new(reservation))
            });
        }
        let id = terminal_handle.entity_id();
        cx.observe_release(&terminal_handle, move |project, _terminal, cx| {
            let handles = &mut project.terminals.local_handles;

            if let Some(index) = handles
                .iter()
                .position(|terminal| terminal.entity_id() == id)
            {
                handles.remove(index);
                cx.notify();
            }
        })
        .detach();

        terminal_handle
    }
}

struct LaunchShell {
    shell: Shell,
    env: HashMap<String, String>,
    reservation: Option<StagedCommandReservation>,
}

fn create_remote_shell(
    shell: Shell,
    mut env: HashMap<String, String>,
    working_directory: Option<Arc<Path>>,
    remote_client: &Entity<RemoteClient>,
    cx: &mut App,
) -> Task<Result<LaunchShell>> {
    insert_zed_terminal_env(&mut env, &release_channel::AppVersion::global(cx));

    let (program, args) = match shell {
        Shell::System => (None, Vec::new()),
        Shell::Program(program) => (Some(program), Vec::new()),
        Shell::WithArguments { program, args, .. } => (Some(program), args),
    };

    let host = remote_client.read(cx).connection_options().display_name();
    let command = remote_client.update(cx, |remote_client, cx| {
        remote_client.build_staged_command(
            program,
            args,
            env,
            working_directory.map(|path| path.display().to_string()),
            Interactive::Yes,
            cx,
        )
    });

    cx.background_spawn(async move {
        let StagedLaunch {
            command,
            reservation,
        } = command.await?;
        log::debug!("Connecting to a remote server: {:?}", command.program);
        Ok(LaunchShell {
            shell: Shell::WithArguments {
                program: command.program,
                args: command.args,
                title_override: Some(format!("{host} — Terminal")),
            },
            env: command.env,
            reservation,
        })
    })
}

pub fn shell_from_proto(proto: proto::Shell) -> anyhow::Result<Shell> {
    let shell_type = proto.shell_type.context("invalid shell type")?;
    let shell = match shell_type {
        proto::shell::ShellType::System(_) => Shell::System,
        proto::shell::ShellType::Program(program) => Shell::Program(program),
        proto::shell::ShellType::WithArguments(program) => Shell::WithArguments {
            program: program.program,
            args: program.args,
            title_override: None,
        },
    };
    Ok(shell)
}

pub fn shell_to_proto(shell: Shell) -> proto::Shell {
    let shell_type = match shell {
        Shell::System => proto::shell::ShellType::System(proto::System {}),
        Shell::Program(program) => proto::shell::ShellType::Program(program),
        Shell::WithArguments {
            program,
            args,
            title_override: _,
        } => proto::shell::ShellType::WithArguments(proto::shell::WithArguments { program, args }),
    };
    proto::Shell {
        shell_type: Some(shell_type),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::channel::oneshot;
    use gpui::{TestAppContext, UpdateGlobal as _};
    use parking_lot::Mutex;
    use pretty_assertions::assert_eq;
    use remote::{ConnectionState, RemoteConnectionOptions};
    use rpc::TypedEnvelope;
    use settings::SettingsStore;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[gpui::test]
    async fn command_terminal_uses_the_remote_host_shell(
        cx: &mut TestAppContext,
        server_cx: &mut TestAppContext,
    ) {
        let (client, staged) = init_remote_client(cx, server_cx, |_, _| {}).await;
        let project = remote_project(client.clone(), cx);
        let command = "printf '%s' 'two words' | cat";
        let (program, args) = project.read_with(cx, |project, cx| {
            project.host_shell_command(command.into(), cx).unwrap()
        });
        let launch = cx
            .update(|cx| {
                create_remote_shell(
                    Shell::WithArguments {
                        program,
                        args,
                        title_override: None,
                    },
                    HashMap::from_iter([("PROJECT_ENV".into(), "value".into())]),
                    Some(Arc::from(Path::new("/remote/project"))),
                    &client,
                    cx,
                )
            })
            .await
            .unwrap();
        let requests = take_staged_requests(&staged, server_cx);
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.program, "sh");
        assert_eq!(request.args, ["-c", command]);
        assert_eq!(request.env["PROJECT_ENV"], "value");
        assert_eq!(request.env["TERM_PROGRAM"], "qmrzed");
        let title = client.read_with(cx, |client, _| {
            format!("{} — Terminal", client.connection_options().display_name())
        });
        assert_eq!(
            launch.shell,
            expected_mock_staged_shell("/remote/project", &request.token, title)
        );
        assert!(launch.env.is_empty());
    }

    #[gpui::test]
    async fn old_unix_server_rejects_a_launch_without_sending_the_environment(
        cx: &mut TestAppContext,
        server_cx: &mut TestAppContext,
    ) {
        let (client, staged) = init_remote_client(cx, server_cx, |options, cx| {
            remote::MockConnection::intercept_messages(
                options,
                cx,
                |_| {},
                |envelope| {
                    if let Some(proto::envelope::Payload::RemoteStarted(started)) =
                        &mut envelope.payload
                    {
                        started.supports_staged_commands = false;
                    }
                },
            );
        })
        .await;
        let result = client.update(cx, stage_login_shell).await;
        assert!(
            result
                .err()
                .expect("old server")
                .to_string()
                .contains("needs to be updated")
        );
        assert!(take_staged_requests(&staged, server_cx).is_empty());
    }

    #[gpui::test]
    async fn local_shell_in_a_remote_project_starts_in_the_client_directory(
        cx: &mut TestAppContext,
        server: &mut TestAppContext,
    ) {
        cx.executor().allow_parking();
        let project = Project::test_remote(cx, server).await;
        let (program, args) = if cfg!(windows) {
            (
                "cmd.exe",
                vec![
                    "/d",
                    "/c",
                    r"if exist src\terminals.rs echo client-directory",
                ],
            )
        } else {
            (
                "/bin/sh",
                vec!["-c", "test -f src/terminals.rs && echo client-directory"],
            )
        };
        cx.update(|cx| {
            SettingsStore::update_global(cx, |store, cx| {
                store.update_user_settings(cx, |settings| {
                    settings.terminal.get_or_insert_default().project.shell =
                        Some(settings::Shell::WithArguments {
                            program: program.into(),
                            args: args.into_iter().map(str::to_owned).collect(),
                            title_override: None,
                        });
                })
            })
        });
        let terminal = project
            .update(cx, |project, cx| {
                project.create_shell_at(Some(PathBuf::from(env!("CARGO_MANIFEST_DIR"))), true, cx)
            })
            .await
            .unwrap();
        cx.condition(&terminal, |terminal, _| {
            !terminal.has_active_pty_resources()
        })
        .await;
        assert!(terminal.read_with(cx, |terminal, _| {
            terminal.get_content().contains("client-directory")
        }));
    }

    #[gpui::test]
    async fn remote_terminal_launch_validates_and_execs_in_shell(
        cx: &mut TestAppContext,
        server_cx: &mut TestAppContext,
    ) {
        let (remote_client, staged_requests) = init_remote_client(cx, server_cx, |_, _| {}).await;
        let project = remote_project(remote_client.clone(), cx);

        let (exec_command, reservation) = project
            .update(cx, |project, cx| {
                project.exec_in_shell(String::from("echo hello"), cx)
            })
            .await
            .unwrap();
        let requests = take_staged_requests(&staged_requests, server_cx);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].program, "sh");
        assert_eq!(requests[0].args, ["-c", "echo hello"]);
        let args = exec_command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        assert!(args.iter().any(|arg| arg == "-T"));
        assert_eq!(args.last(), Some(&requests[0].token));
        assert!(!args.iter().any(|arg| arg.contains("echo hello")));
        drop(reservation);

        for (key, value, expected) in [
            (
                "SECRET",
                String::from("a\0b"),
                "Environment variable SECRET contains a NUL byte",
            ),
            (
                "ZED_SELECTED_TEXT",
                "x".repeat(16 * 1024 * 1024 + 1),
                "Remote command exceeds 16 MiB",
            ),
        ] {
            let result = remote_client
                .update(cx, |client, cx| {
                    client.build_staged_command(
                        None,
                        Vec::new(),
                        HashMap::from_iter([(String::from(key), value)]),
                        None,
                        Interactive::Yes,
                        cx,
                    )
                })
                .await
                .map(|_| ())
                .map_err(|error| error.to_string());
            assert_eq!(result, Err(String::from(expected)));
        }
        assert_eq!(
            staged_requests.read_with(server_cx, |requests, _| requests.len()),
            0
        );
    }

    #[gpui::test]
    async fn remote_terminals_use_independent_tokens_and_release_them(
        cx: &mut TestAppContext,
        server_cx: &mut TestAppContext,
    ) {
        let sent_messages = Arc::new(Mutex::new(Vec::new()));
        let (client, staged) = init_remote_client(cx, server_cx, {
            let sent_messages = sent_messages.clone();
            move |options, cx| record_client_messages(options, sent_messages, cx)
        })
        .await;
        let project = remote_project(client.clone(), cx);
        let stage = |cx: &mut App| {
            create_remote_shell(
                Shell::System,
                HashMap::from_iter([(
                    "ZED_ENV_TEST".to_string(),
                    "zed-terminal-canary".to_string(),
                )]),
                Some(Arc::from(Path::new("/repo/subdir"))),
                &client,
                cx,
            )
        };
        let initial = cx.update(stage).await.unwrap();
        let terminal = project.update(cx, |project, cx| {
            project.add_terminal(display_only_builder(cx), initial.reservation, cx)
        });
        let second = cx.update(stage).await.unwrap();
        let requests = take_staged_requests(&staged, server_cx);
        assert_eq!(requests.len(), 2);
        let title = client.read_with(cx, |client, _| {
            format!("{} — Terminal", client.connection_options().display_name())
        });
        assert_eq!(
            initial.shell,
            expected_mock_staged_shell("/repo/subdir", &requests[0].token, title)
        );
        assert_eq!(requests[0].args, ["-l"]);
        assert_eq!(requests[0].env["ZED_ENV_TEST"], "zed-terminal-canary");
        assert_ne!(requests[0].token, requests[1].token);
        cx.run_until_parked();
        assert!(released_tokens(&sent_messages).is_empty());
        drop(second);
        cx.run_until_parked();
        assert_eq!(
            released_tokens(&sent_messages),
            std::slice::from_ref(&requests[1].token)
        );
        cx.update(|_| drop(terminal));
        cx.run_until_parked();
        assert_eq!(
            released_tokens(&sent_messages),
            [requests[1].token.clone(), requests[0].token.clone()]
        );
    }

    #[gpui::test]
    async fn remote_terminal_launch_fails_on_shutdown(
        cx: &mut TestAppContext,
        server_cx: &mut TestAppContext,
    ) {
        let (_release_reply, staging_gate) = oneshot::channel();
        let (remote_client, staged_requests) = init_gated_remote_client(
            cx,
            server_cx,
            Arc::new(Mutex::new(Some(staging_gate.shared()))),
            |_, _| {},
        )
        .await;
        let launch = remote_client.update(cx, stage_login_shell);
        cx.run_until_parked();
        assert_eq!(
            staged_requests.read_with(server_cx, |requests, _| requests.len()),
            1
        );

        let shutdown = remote_client.update(cx, |client, cx| {
            client.shutdown_processes(
                None::<proto::ShutdownRemoteServer>,
                cx.background_executor().clone(),
            )
        });
        if let Some(shutdown) = shutdown {
            shutdown.await;
        }
        cx.run_until_parked();
        assert_eq!(
            launch.now_or_never().map(|launch| launch
                .map(|launch| launch.command.args)
                .map_err(|error| error.to_string())),
            Some(Err(String::from(
                "Failed to stage the remote command: connection lost: oneshot canceled"
            )))
        );
    }

    #[gpui::test]
    async fn remote_client_shutdown_during_pending_heartbeat_does_not_panic(
        cx: &mut TestAppContext,
        server_cx: &mut TestAppContext,
    ) {
        cx.update(|cx| release_channel::init(semver::Version::new(0, 0, 0), cx));
        server_cx.update(|cx| release_channel::init(semver::Version::new(0, 0, 0), cx));
        let (opts, server_session, connect_guard) = RemoteClient::fake_server(cx, server_cx);
        let ping_count = Arc::new(AtomicUsize::new(0));
        let (_release_ping, ping_gate) = oneshot::channel::<()>();
        let ping_gate = ping_gate.shared();
        let handler_entity = server_cx.new(|_| ());
        server_session.add_request_handler::<proto::Ping, _, _, _>(handler_entity.downgrade(), {
            let ping_count = ping_count.clone();
            move |_, _, _| {
                let count = ping_count.fetch_add(1, Ordering::SeqCst);
                let ping_gate = ping_gate.clone();
                async move {
                    if count >= 1 {
                        ping_gate.await.ok();
                    }
                    Ok(proto::Ack {})
                }
            }
        });
        drop(connect_guard);
        let remote_client = RemoteClient::connect_mock(opts, cx).await;
        cx.executor().advance_clock(Duration::from_secs(6));
        cx.run_until_parked();
        assert!(ping_count.load(Ordering::SeqCst) >= 2);

        let shutdown = remote_client.update(cx, |client, cx| {
            client.shutdown_processes(
                Some(proto::ShutdownRemoteServer {}),
                cx.background_executor().clone(),
            )
        });
        let shutdown_task = cx.background_spawn(async move {
            if let Some(shutdown) = shutdown {
                shutdown.await;
            }
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(60));
        shutdown_task.await;
        cx.run_until_parked();
        drop(remote_client);
    }

    #[gpui::test]
    async fn remote_terminal_staging_survives_reconnect(
        cx: &mut TestAppContext,
        server_cx: &mut TestAppContext,
    ) {
        cx.executor().allow_parking();
        cx.update(|cx| cx.set_global(terminal::HeadlessTerminal(true)));
        let (release_reply, gate_rx) = oneshot::channel();
        let staging_gate = Arc::new(Mutex::new(Some(gate_rx.shared())));
        let flush_id = Arc::new(AtomicUsize::new(0));
        let flush_ack_seen = Arc::new(AtomicBool::new(false));
        let replayed_before_flush_ack = Arc::new(AtomicBool::new(false));
        let (remote_client, staged_requests) =
            init_gated_remote_client(cx, server_cx, staging_gate.clone(), {
                let flush_id = flush_id.clone();
                let flush_ack_seen = flush_ack_seen.clone();
                let replayed_before_flush_ack = replayed_before_flush_ack.clone();
                move |options, cx| {
                    remote::MockConnection::intercept_messages(
                        options,
                        cx,
                        {
                            let flush_id = flush_id.clone();
                            move |envelope| {
                                if matches!(
                                    envelope.payload,
                                    Some(proto::envelope::Payload::FlushBufferedMessages(_))
                                ) {
                                    flush_id.store(envelope.id as usize, Ordering::SeqCst);
                                }
                            }
                        },
                        move |envelope| {
                            let expected_flush_id = flush_id.load(Ordering::SeqCst);
                            if expected_flush_id != 0
                                && envelope.responding_to == Some(expected_flush_id as u32)
                            {
                                flush_ack_seen.store(true, Ordering::SeqCst);
                            }
                            if matches!(
                                envelope.payload,
                                Some(proto::envelope::Payload::StageRemoteCommandResponse(_))
                            ) && expected_flush_id != 0
                                && !flush_ack_seen.load(Ordering::SeqCst)
                            {
                                replayed_before_flush_ack.store(true, Ordering::SeqCst);
                            }
                        },
                    );
                }
            })
            .await;

        let launch = remote_client.update(cx, stage_login_shell);
        cx.run_until_parked();
        assert_eq!(
            staged_requests.read_with(server_cx, |requests, _| requests.len()),
            1
        );
        remote_client
            .update(cx, |client, cx| client.simulate_disconnect(cx))
            .await;
        *staging_gate.lock() = None;
        release_reply.send(()).ok();
        server_cx.run_until_parked();
        cx.run_until_parked();
        assert!(replayed_before_flush_ack.load(Ordering::SeqCst));
        let staged = launch.await.unwrap();
        let initial_token = take_staged_requests(&staged_requests, server_cx)[0]
            .token
            .clone();
        assert_eq!(
            staged.command.args.last().map(String::as_str),
            Some(initial_token.as_str())
        );

        let (reconnect_slot, _observe_reconnect) =
            on_next_reconnect(&remote_client, cx, |client, cx| {
                let shells = (
                    client.read(cx).shell(),
                    client.read(cx).default_system_shell(),
                );
                let task = client.update(cx, stage_login_shell);
                (shells, task)
            });
        remote_client
            .update(cx, |client, cx| client.simulate_disconnect(cx))
            .await;
        server_cx.run_until_parked();
        cx.run_until_parked();
        drop(_observe_reconnect);
        let ((shell, default_shell), next_launch) = reconnect_slot
            .lock()
            .take()
            .expect("a new shell should start while reconnecting");
        assert_eq!(
            (shell, default_shell),
            (Some(String::from("sh")), Some(String::from("sh")))
        );
        let next = next_launch.await.unwrap();
        let next_requests = take_staged_requests(&staged_requests, server_cx);
        assert_eq!(next_requests.len(), 1);
        assert_ne!(next_requests[0].token, initial_token);

        let (shutdown_slot, _observe_shutdown) =
            on_next_reconnect(&remote_client, cx, |client, cx| {
                let launch = client.update(cx, stage_login_shell);
                let shutdown = client.update(cx, |client, cx| {
                    client.shutdown_processes(
                        None::<proto::ShutdownRemoteServer>,
                        cx.background_executor().clone(),
                    )
                });
                (launch, shutdown)
            });
        remote_client
            .update(cx, |client, cx| client.simulate_disconnect(cx))
            .await;
        cx.run_until_parked();
        let (shutdown_launch, shutdown_task) = shutdown_slot
            .lock()
            .take()
            .expect("stage_login_shell should start while reconnecting");
        if let Some(shutdown) = shutdown_task {
            shutdown.await;
        }
        server_cx.run_until_parked();
        cx.run_until_parked();
        drop(_observe_shutdown);
        assert_eq!(
            shutdown_launch
                .now_or_never()
                .map(|result| result.map(|_| ()).map_err(|error| error.to_string())),
            Some(Err(String::from("no remote connection")))
        );

        drop(next);
        drop(staged);
        cx.run_until_parked();
    }

    async fn init_remote_client(
        cx: &mut TestAppContext,
        server_cx: &mut TestAppContext,
        configure_connection: impl FnOnce(&RemoteConnectionOptions, &mut App),
    ) -> (Entity<RemoteClient>, Entity<Vec<proto::StageRemoteCommand>>) {
        init_gated_remote_client(
            cx,
            server_cx,
            Arc::new(Mutex::new(None)),
            configure_connection,
        )
        .await
    }

    async fn init_gated_remote_client(
        cx: &mut TestAppContext,
        server_cx: &mut TestAppContext,
        staging_gate: Arc<Mutex<Option<Shared<oneshot::Receiver<()>>>>>,
        configure_connection: impl FnOnce(&RemoteConnectionOptions, &mut App),
    ) -> (Entity<RemoteClient>, Entity<Vec<proto::StageRemoteCommand>>) {
        cx.update(|cx| release_channel::init(semver::Version::new(0, 0, 0), cx));
        server_cx.update(|cx| release_channel::init(semver::Version::new(0, 0, 0), cx));
        let (opts, server_session, connect_guard) = RemoteClient::fake_server(cx, server_cx);
        let staged_requests = server_cx.new(|_| Vec::new());
        server_session.add_request_handler::<proto::Ping, _, _, _>(
            staged_requests.downgrade(),
            |_, _, _| async { Ok(proto::Ack {}) },
        );
        server_session.add_request_handler(
            staged_requests.downgrade(),
            move |staged_requests, envelope: TypedEnvelope<proto::StageRemoteCommand>, mut cx| {
                staged_requests.update(&mut cx, |requests, _| requests.push(envelope.payload));
                let gate = staging_gate.lock().clone();
                async move {
                    if let Some(gate) = gate {
                        gate.await.ok();
                    }
                    Ok(proto::StageRemoteCommandResponse {
                        socket_path: String::from("/state/exec.sock"),
                    })
                }
            },
        );
        cx.update(|cx| configure_connection(&opts, cx));
        drop(connect_guard);
        (RemoteClient::connect_mock(opts, cx).await, staged_requests)
    }

    fn take_staged_requests(
        staged_requests: &Entity<Vec<proto::StageRemoteCommand>>,
        server_cx: &mut TestAppContext,
    ) -> Vec<proto::StageRemoteCommand> {
        staged_requests.update(server_cx, |requests, _| std::mem::take(requests))
    }

    fn on_next_reconnect<T: 'static>(
        remote_client: &Entity<RemoteClient>,
        cx: &mut TestAppContext,
        mut callback: impl FnMut(&Entity<RemoteClient>, &mut App) -> T + 'static,
    ) -> (Arc<Mutex<Option<T>>>, gpui::Subscription) {
        let slot = Arc::new(Mutex::new(None));
        let subscription = cx.update(|cx| {
            let slot = slot.clone();
            cx.observe(remote_client, move |client, cx| {
                if client.read(cx).connection_state() == ConnectionState::Reconnecting {
                    let mut slot = slot.lock();
                    if slot.is_none() {
                        *slot = Some(callback(&client, cx));
                    }
                }
            })
        });
        (slot, subscription)
    }

    fn remote_project(
        remote_client: Entity<RemoteClient>,
        cx: &mut TestAppContext,
    ) -> Entity<Project> {
        cx.update(|cx| {
            let settings_store = settings::SettingsStore::test(cx);
            cx.set_global(settings_store);
            Project::remote(
                remote_client,
                cx.new(|_| managed_resources::ManagedResourceStore::default()),
                Arc::new(language::LanguageRegistry::test(
                    cx.background_executor().clone(),
                )),
                fs::FakeFs::new(cx.background_executor().clone()),
                false,
                cx,
            )
        })
    }

    fn stage_login_shell(
        remote_client: &mut RemoteClient,
        cx: &mut Context<RemoteClient>,
    ) -> Task<Result<StagedLaunch>> {
        remote_client.build_staged_command(
            None,
            Vec::new(),
            HashMap::default(),
            None,
            Interactive::Yes,
            cx,
        )
    }

    fn record_client_messages(
        options: &RemoteConnectionOptions,
        sent_messages: Arc<Mutex<Vec<proto::envelope::Payload>>>,
        cx: &mut App,
    ) {
        remote::MockConnection::intercept_messages(
            options,
            cx,
            move |envelope| {
                if let Some(payload) = &envelope.payload {
                    sent_messages.lock().push(payload.clone());
                }
            },
            |_| {},
        )
    }

    fn released_tokens(sent_messages: &Mutex<Vec<proto::envelope::Payload>>) -> Vec<String> {
        sent_messages
            .lock()
            .iter()
            .filter_map(|payload| match payload {
                proto::envelope::Payload::ReleaseStagedCommand(release) => {
                    Some(release.token.clone())
                }
                _ => None,
            })
            .collect()
    }

    fn expected_mock_staged_shell(working_dir: &str, token: &str, title: String) -> Shell {
        #[cfg(unix)]
        let (program, prefix) = ("/bin/sh", &["-c", "exit 0", "mock"][..]);
        #[cfg(not(unix))]
        let (program, prefix) = ("cmd.exe", &["/C", "exit", "0", "mock"][..]);
        let args = prefix
            .iter()
            .copied()
            .chain([
                "-t",
                "-w",
                working_dir,
                "remote-server",
                "exec",
                "--socket",
                "/state/exec.sock",
                "--token",
                token,
            ])
            .map(String::from)
            .collect::<Vec<_>>();
        Shell::WithArguments {
            program: String::from(program),
            args,
            title_override: Some(title),
        }
    }

    fn display_only_builder(cx: &App) -> TerminalBuilder {
        TerminalBuilder::new_display_only(
            terminal::terminal_settings::CursorShape::default(),
            terminal::terminal_settings::AlternateScroll::On,
            None,
            0,
            cx.background_executor(),
            util::paths::PathStyle::Unix,
        )
    }
}
