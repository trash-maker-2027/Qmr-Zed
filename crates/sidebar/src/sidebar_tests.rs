use super::*;
use gpui::TestAppContext;
use terminal_view::workspace_terminal_panel::test_support::add_terminal;
use util::path;

async fn terminal_sidebar(
    cx: &mut TestAppContext,
) -> (
    Entity<MultiWorkspace>,
    Entity<Sidebar>,
    &mut gpui::VisualTestContext,
) {
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
        theme_settings::init(theme::LoadThemes::JustBase, cx);
        editor::init(cx);
        terminal_view::workspace_terminal_panel::init(cx);
        cx.bind_keys(
            settings::KeymapFile::load_asset_allow_partial_failure(
                settings::DEFAULT_KEYMAP_PATH,
                cx,
            )
            .unwrap(),
        );
    });
    let fs = fs::FakeFs::new(cx.executor());
    fs.insert_tree(path!("/project"), serde_json::json!({"main.rs": ""}))
        .await;
    let project = project::Project::test(fs, [path!("/project").as_ref()], cx).await;
    let (multi, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let sidebar = cx.new_window_entity(|window, cx| Sidebar::new(multi.clone(), window, cx));
    multi.update(cx, |multi, cx| {
        multi.register_sidebar(sidebar.clone(), cx);
        multi.open_sidebar(cx);
    });
    (multi, sidebar, cx)
}

fn add_terminal_panel(
    workspace: &Entity<Workspace>,
    cx: &mut gpui::VisualTestContext,
) -> Entity<WorkspaceTerminalPanel> {
    workspace.update_in(cx, |workspace, window, cx| {
        let panel = cx.new(|cx| WorkspaceTerminalPanel::new(workspace, window, cx));
        workspace.add_panel(panel.clone(), window, cx);
        add_terminal(&panel, window, cx);
        workspace.focus_panel::<WorkspaceTerminalPanel>(window, cx);
        panel
    })
}

fn add_saved_terminal(
    multi: &Entity<MultiWorkspace>,
    title: Option<&'static str>,
    cx: &mut gpui::VisualTestContext,
) -> TerminalId {
    let id = TerminalId::from_key_string("8e8ab7c0-09df-47db-bbc9-666d38165931").unwrap();
    cx.update(|_, cx| {
        let project = multi.read(cx).workspace().read(cx).project();
        let saved = TerminalMetadata {
            terminal_id: id,
            force_local: false,
            workspace_id: None,
            title: "Shell".into(),
            custom_title: title.map(SharedString::from),
            created_at: chrono::Utc::now(),
            worktree_paths: project.read(cx).worktree_paths(cx),
            remote_connection: None,
            working_directory: None,
        };
        TerminalMetadataStore::global(cx).update(cx, |store, cx| store.save(saved, cx));
    });
    cx.run_until_parked();
    id
}

fn terminal_row(
    sidebar: &Entity<Sidebar>,
    id: TerminalId,
    cx: &mut gpui::VisualTestContext,
) -> gpui::Bounds<Pixels> {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    sidebar.read_with(cx, |sidebar, _| {
        let index = sidebar.terminal_index(id).unwrap();
        sidebar.list_state.bounds_for_item(index).unwrap()
    })
}

fn click_close_on_hover(row: gpui::Bounds<Pixels>, cx: &mut gpui::VisualTestContext) {
    cx.simulate_mouse_move(row.center(), None, gpui::Modifiers::none());
    cx.run_until_parked();
    let close = cx
        .all_debug_bounds("ICON-Close")
        .into_iter()
        .find(|button| row.contains(&button.center()))
        .expect("the hovered row has a close button");
    assert!(close.right() <= row.right());
    cx.simulate_click(close.center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
async fn only_the_visible_terminal_has_an_accent_bar_during_keyboard_navigation(
    cx: &mut TestAppContext,
) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    let workspace = multi.read_with(cx, |multi, _| multi.workspace().clone());
    let panel = add_terminal_panel(&workspace, cx);
    let active = panel.read_with(cx, |panel, _| panel.active_terminal_id().unwrap());
    let selected = add_saved_terminal(&multi, Some("Build"), cx);
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.selection = sidebar.terminal_index(selected);
        sidebar.focus_handle.focus(window, cx);
        cx.notify();
    });
    let active_row = terminal_row(&sidebar, active, cx);
    let selected_row = terminal_row(&sidebar, selected, cx);
    cx.update(|window, cx| {
        let scale = window.scale_factor();
        let colors = cx.theme().colors();
        let quads = window.painted_quads();
        let has_bar = |row: gpui::Bounds<Pixels>| {
            quads.iter().any(|quad| {
                quad.bounds == row.scale(scale) && quad.border_color == colors.text_accent
            })
        };
        assert!(has_bar(active_row));
        assert!(!has_bar(selected_row));
        assert!(quads.iter().any(|quad| {
            quad.bounds == selected_row.scale(scale)
                && quad.background.as_solid() == Some(colors.ghost_element_selected)
        }));
    });
}

#[gpui::test]
async fn clicking_terminal_rows_toggles_one_surface_without_closing_sessions(
    cx: &mut TestAppContext,
) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    let workspace = multi.read_with(cx, |multi, _| multi.workspace().clone());
    let panel = add_terminal_panel(&workspace, cx);
    let (first, first_view) = panel.read_with(cx, |panel, _| {
        (
            panel.active_terminal_id().unwrap(),
            panel.visible_terminal_view().unwrap().clone(),
        )
    });
    let second = cx.update(|window, cx| add_terminal(&panel, window, cx));
    let second_view = panel.read_with(cx, |panel, _| {
        panel.visible_terminal_view().unwrap().clone()
    });
    let click = |id, cx: &mut gpui::VisualTestContext| {
        let row = terminal_row(&sidebar, id, cx);
        cx.simulate_click(row.center(), gpui::Modifiers::none());
        cx.run_until_parked();
    };
    let assert_visible = |id, cx: &mut gpui::VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(sidebar.read(cx).visible_terminal_id, id);
            assert_eq!(
                WorkspaceTerminalPanel::is_visible(&workspace, cx),
                id.is_some()
            );
            let panel = panel.read(cx);
            assert!(panel.has_terminal(first) && panel.has_terminal(second));
            if let Some(id) = id {
                let view = if id == first {
                    &first_view
                } else {
                    &second_view
                };
                assert_eq!(panel.active_terminal_id(), Some(id));
                assert_eq!(panel.visible_terminal_view(), Some(view));
                assert!(view.focus_handle(cx).is_focused(window));
            }
        });
        if id.is_some() {
            let body = cx.debug_bounds("workspace-terminal-body").unwrap();
            assert_eq!(body, cx.debug_bounds("workspace-terminal-panel").unwrap());
        } else {
            assert!(cx.debug_bounds("workspace-terminal-body").is_none());
        }
    };
    cx.run_until_parked();
    assert_visible(Some(second), cx);
    click(second, cx);
    assert_visible(None, cx);
    click(second, cx);
    assert_visible(Some(second), cx);
    click(first, cx);
    assert_visible(Some(first), cx);
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.filter_editor.focus_handle(cx).focus(window, cx);
    });
    click(first, cx);
    assert_visible(None, cx);
    click(second, cx);
    assert_visible(Some(second), cx);
    workspace.update_in(cx, |workspace, window, cx| {
        workspace.close_panel::<WorkspaceTerminalPanel>(window, cx);
    });
    cx.run_until_parked();
    assert_visible(None, cx);
    click(first, cx);
    assert_visible(Some(first), cx);
    let row = terminal_row(&sidebar, second, cx);
    click_close_on_hover(row, cx);
    panel.read_with(cx, |panel, _| {
        assert!(!panel.has_terminal(second));
        assert_eq!(panel.visible_terminal_view(), Some(&first_view));
    });
    assert_eq!(
        sidebar.read_with(cx, |sidebar, _| sidebar.visible_terminal_id),
        Some(first)
    );
}

#[gpui::test]
async fn a_terminal_behind_a_zoomed_editor_is_not_the_visible_terminal(cx: &mut TestAppContext) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    let workspace = multi.read_with(cx, |multi, _| multi.workspace().clone());
    cx.update(|_, cx| {
        let mut settings = workspace::WorkspaceTerminalSettings::get_global(cx).clone();
        settings.dock = settings::DockSide::Right;
        workspace::WorkspaceTerminalSettings::override_global(settings, cx);
    });
    let panel = add_terminal_panel(&workspace, cx);
    let id = panel.read_with(cx, |panel, _| panel.active_terminal_id().unwrap());
    let pane = workspace.update_in(cx, |workspace, window, cx| {
        let editor = cx.new(|cx| Editor::single_line(window, cx));
        workspace.add_item_to_active_pane(Box::new(editor), None, true, window, cx);
        workspace.active_pane().clone()
    });
    cx.run_until_parked();
    let click = |cx: &mut gpui::VisualTestContext| {
        let row = terminal_row(&sidebar, id, cx);
        cx.simulate_click(row.center(), gpui::Modifiers::none());
        cx.run_until_parked();
    };
    click(cx);
    cx.update(|window, cx| {
        assert!(!workspace.read(cx).right_dock().read(cx).is_open());
        assert!(pane.read(cx).has_focus(window, cx));
    });
    click(cx);
    pane.update_in(cx, |pane, window, cx| {
        pane.zoom_in(&workspace::ZoomIn, window, cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(pane.read(cx).is_zoomed());
        assert_eq!(sidebar.read(cx).visible_terminal_id, None);
    });
    click(cx);
    cx.update(|_, cx| {
        assert!(!pane.read(cx).is_zoomed());
        assert_eq!(
            visible_terminal(&workspace, cx),
            Some((id, DockPosition::Right))
        );
    });
}

#[gpui::test]
async fn clicking_another_projects_visible_terminal_switches_instead_of_hiding(
    cx: &mut TestAppContext,
) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    let first = multi.read_with(cx, |multi, _| multi.workspace().clone());
    let first_panel = add_terminal_panel(&first, cx);
    let first_id = first_panel.read_with(cx, |panel, _| panel.active_terminal_id().unwrap());
    let fs = fs::FakeFs::new(cx.executor());
    fs.insert_tree(path!("/other"), serde_json::json!({})).await;
    let project = project::Project::test(fs, [path!("/other").as_ref()], cx).await;
    let second = multi.update_in(cx, |multi, window, cx| {
        multi.test_add_workspace(project, window, cx)
    });
    let second_panel = add_terminal_panel(&second, cx);
    let second_id = second_panel.read_with(cx, |panel, _| panel.active_terminal_id().unwrap());
    for (workspace, id) in [(&first, first_id), (&second, second_id), (&first, first_id)] {
        let row = terminal_row(&sidebar, id, cx);
        cx.simulate_click(row.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        multi.read_with(cx, |multi, cx| {
            assert_eq!(multi.workspace(), workspace);
            assert!(WorkspaceTerminalPanel::is_visible(workspace, cx));
            let sidebar = sidebar.read(cx);
            assert_eq!(sidebar.visible_terminal_id, Some(id));
            let mut active_groups = sidebar.entries.iter().filter_map(|entry| match entry {
                Entry::Project {
                    active: true, key, ..
                } => Some(key),
                _ => None,
            });
            assert_eq!(
                active_groups.next(),
                Some(&workspace.read(cx).project_group_key(cx))
            );
            assert!(active_groups.next().is_none());
        });
    }
}

#[test]
fn active_group_prefers_an_exact_ssh_profile_over_a_shared_remote_identity() {
    let key = |nickname: &str| {
        ProjectGroupKey::new(
            Some(RemoteConnectionOptions::Ssh(remote::SshConnectionOptions {
                host: "server.example".into(),
                nickname: Some(nickname.to_owned()),
                ..Default::default()
            })),
            util::path_list::PathList::new(&[path!("/project")]),
        )
    };
    let groups = ["first", "second"].map(|nickname| workspace::ProjectGroup {
        key: key(nickname),
        workspaces: Vec::new(),
        expanded: true,
    });
    assert_eq!(active_group_index(&groups, &key("second")), Some(1));
    assert_eq!(active_group_index(&groups, &key("restored")), Some(0));
    assert_eq!(
        active_group_index(&groups, &ProjectGroupKey::default()),
        None
    );
}

#[gpui::test]
async fn project_numbers_follow_group_order_not_filtered_rows(cx: &mut TestAppContext) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    add_saved_terminal(&multi, Some("Build"), cx);
    let server = ProjectGroupKey::new(None, util::path_list::PathList::new(&[path!("/server")]));
    multi.update(cx, |multi, cx| {
        multi.retain_active_workspace(cx);
        multi.test_add_project_group(workspace::ProjectGroup {
            key: server.clone(),
            expanded: true,
            workspaces: Vec::new(),
        });
        cx.notify();
    });
    cx.run_until_parked();
    let server_number = |cx: &mut gpui::VisualTestContext| {
        sidebar.read_with(cx, |sidebar, _| {
            sidebar.entries.iter().find_map(|entry| match entry {
                Entry::Project { key, ordinal, .. } if *key == server => Some(*ordinal),
                _ => None,
            })
        })
    };
    assert_eq!(server_number(cx), Some(2));
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar
            .filter_editor
            .update(cx, |editor, cx| editor.set_text("server", window, cx));
    });
    cx.run_until_parked();
    sidebar.read_with(cx, |sidebar, _| assert_eq!(sidebar.entries.len(), 1));
    assert_eq!(server_number(cx), Some(2));
    multi.update(cx, |multi, cx| {
        assert!(multi.move_project_group_up(&server, cx))
    });
    cx.run_until_parked();
    assert_eq!(server_number(cx), Some(1));
}

#[gpui::test]
async fn filter_focus_preserves_the_visible_project_target(cx: &mut TestAppContext) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    let first = multi.read_with(cx, |multi, _| multi.workspace().clone());
    let fs = fs::FakeFs::new(cx.executor());
    fs.insert_tree(path!("/other"), serde_json::json!({})).await;
    let project = project::Project::test(fs, [path!("/other").as_ref()], cx).await;
    multi.update_in(cx, |multi, window, cx| {
        multi.test_add_workspace(project, window, cx)
    });
    cx.run_until_parked();

    let index = sidebar.update_in(cx, |sidebar, window, cx| {
        let key = first.read(cx).project_group_key(cx);
        let index = sidebar
            .entries
            .iter()
            .position(|entry| entry.key() == &key)
            .expect("first project");
        sidebar.selection = index.checked_sub(1);
        sidebar.move_selection(true, window, cx);
        index
    });
    cx.run_until_parked();
    let field = cx
        .debug_bounds("workspace-sidebar-header")
        .expect("search header");
    cx.simulate_click(field.center(), gpui::Modifiers::none());
    cx.run_until_parked();

    let name = cx
        .all_debug_bounds(&format!("sidebar-project-name-{index}"))
        .pop()
        .expect("project name");
    cx.update(|window, cx| {
        assert!(
            sidebar
                .read(cx)
                .filter_editor
                .focus_handle(cx)
                .is_focused(window)
        );
        let position = name.center().scale(window.scale_factor());
        assert!(
            window.painted_quads().iter().any(|quad| {
                quad.bounds.contains(&position)
                    && quad.background.as_solid() == Some(cx.theme().colors().element_active)
            }),
            "the project that Enter will open must remain highlighted"
        );
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    multi.read_with(cx, |multi, _| assert_eq!(multi.workspace(), &first));
}

#[gpui::test]
async fn renaming_a_terminal_in_the_sidebar_preserves_the_active_session(cx: &mut TestAppContext) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    let workspace = multi.read_with(cx, |multi, _| multi.workspace().clone());
    let panel = add_terminal_panel(&workspace, cx);
    let first = panel.read_with(cx, |panel, _| panel.active_terminal_id().unwrap());
    let second = cx.update(|window, cx| add_terminal(&panel, window, cx));
    let row = terminal_row(&sidebar, first, cx);
    cx.simulate_mouse_down(
        row.center(),
        gpui::MouseButton::Right,
        gpui::Modifiers::none(),
    );
    cx.simulate_mouse_up(
        row.center(),
        gpui::MouseButton::Right,
        gpui::Modifiers::none(),
    );
    // RightClickMenu focuses its deferred view after two frames.
    for _ in 0..2 {
        cx.update(|window, cx| window.simulate_next_frame(cx));
    }
    cx.dispatch_action(menu::SelectFirst);
    cx.dispatch_action(menu::Confirm);
    cx.run_until_parked();
    assert!(cx.debug_bounds("sidebar-terminal-rename").is_some());
    cx.simulate_input("build");
    cx.simulate_keystrokes("enter");
    cx.update(|window, cx| {
        let panel = panel.read(cx);
        assert_eq!(panel.active_terminal_id(), Some(second));
        assert!(
            panel
                .visible_terminal_view()
                .unwrap()
                .focus_handle(cx)
                .is_focused(window)
        );
        assert_eq!(
            panel
                .terminal_metadata(first, cx)
                .unwrap()
                .custom_title
                .as_deref(),
            Some("build")
        );
    });
    multi.update_in(cx, |multi, window, cx| {
        multi.set_all_groups_expanded(false);
        multi.close_sidebar(window, cx);
    });
    cx.simulate_keystrokes("f2");
    assert!(cx.debug_bounds("sidebar-terminal-rename").is_some());
    cx.simulate_input("ignored");
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("sidebar-terminal-rename").is_none());
    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.active_terminal_id(), Some(second));
        assert_eq!(
            panel.terminal_metadata(second, cx).unwrap().custom_title,
            None
        );
    });
}

#[gpui::test]
async fn renaming_reveals_the_active_terminal_in_a_long_collapsed_group(cx: &mut TestAppContext) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    cx.simulate_resize(gpui::size(px(900.), px(400.)));
    let workspace = multi.read_with(cx, |multi, _| multi.workspace().clone());
    let panel = add_terminal_panel(&workspace, cx);
    cx.update(|window, cx| {
        for _ in 0..32 {
            add_terminal(&panel, window, cx);
        }
    });
    cx.run_until_parked();
    let id = sidebar.update_in(cx, |sidebar, window, cx| {
        let last = sidebar.entries.last().unwrap();
        let id = last.terminal_id().unwrap();
        let key = last.key().clone();
        panel.update(cx, |panel, cx| {
            panel.activate_terminal(id, true, window, cx)
        });
        sidebar.set_group_expanded(&key, false, cx);
        sidebar.update_entries(cx);
        assert!(sidebar.terminal_index(id).is_none());
        id
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("f2");
    let editor = cx.debug_bounds("sidebar-terminal-rename").unwrap();
    assert!(editor.top() > px(0.) && editor.bottom() <= px(400.));
    cx.simulate_input("Build");
    cx.simulate_keystrokes("enter");
    panel.read_with(cx, |panel, cx| {
        assert_eq!(
            panel
                .terminal_metadata(id, cx)
                .unwrap()
                .custom_title
                .as_deref(),
            Some("Build")
        );
    });
}

#[gpui::test]
async fn sidebar_rename_does_not_start_a_saved_terminal(cx: &mut TestAppContext) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    let workspace = multi.read_with(cx, |multi, _| multi.workspace().clone());
    let id = add_saved_terminal(&multi, Some("Previous name"), cx);
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.selection = sidebar.terminal_index(id);
        sidebar.focus_handle.focus(window, cx);
    });
    cx.simulate_keystrokes("f2 delete");
    cx.simulate_input("test server");
    cx.simulate_keystrokes("enter");
    cx.update(|_, cx| {
        let store = TerminalMetadataStore::global(cx);
        assert_eq!(
            store.read(cx).entry(id).unwrap().display_title(),
            "test server"
        );
        assert!(
            workspace
                .read(cx)
                .panel::<WorkspaceTerminalPanel>(cx)
                .is_none()
        );
    });
    cx.simulate_keystrokes("f2 delete enter");
    cx.update(|_, cx| {
        let store = TerminalMetadataStore::global(cx);
        assert_eq!(store.read(cx).entry(id).unwrap().display_title(), "Shell");
        assert!(
            workspace
                .read(cx)
                .panel::<WorkspaceTerminalPanel>(cx)
                .is_none()
        );
    });
}

#[gpui::test]
async fn sidebar_rename_survives_a_pending_terminal_restore(cx: &mut TestAppContext) {
    use terminal_view::workspace_terminal_panel::test_support;
    cx.executor().allow_parking();
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    cx.update(|_, cx| test_support::configure_interactive_shell(cx));
    let workspace = multi.read_with(cx, |multi, _| multi.workspace().clone());
    let panel = workspace.update_in(cx, |workspace, window, cx| {
        let panel = cx.new(|cx| WorkspaceTerminalPanel::new(workspace, window, cx));
        workspace.add_panel(panel.clone(), window, cx);
        panel
    });
    for (title, expected) in [("Build", Some("Build")), ("", None)] {
        let id = add_saved_terminal(&multi, Some("Previous name"), cx);
        sidebar.update_in(cx, |sidebar, window, cx| {
            let mut terminal = sidebar.terminal_by_id(id).unwrap().clone();
            terminal.metadata.working_directory = Some(env!("CARGO_MANIFEST_DIR").into());
            sidebar.open_sidebar_terminal(terminal, window, cx);
            assert!(panel.read(cx).has_pending_terminal(id));
            sidebar.start_renaming_terminal(id, window.focused(cx), window, cx);
            sidebar
                .rename
                .as_ref()
                .unwrap()
                .editor
                .update(cx, |editor, cx| {
                    editor.set_text(title, window, cx);
                });
            sidebar.finish_renaming_terminal(true, window, cx);
        });
        let (restored, view) = test_support::wait_for_ready_shell(&panel, cx).await;
        assert_eq!(restored, id);
        cx.update(|window, cx| {
            assert_eq!(view.read(cx).custom_title(), expected);
            let store = TerminalMetadataStore::global(cx);
            assert_eq!(
                store.read(cx).entry(id).unwrap().custom_title.as_deref(),
                expected
            );
            panel.update(cx, |panel, cx| panel.close_terminal(id, window, cx));
        });
    }
}

#[gpui::test]
async fn opening_a_project_keeps_ungrouped_shells_in_the_same_window(cx: &mut TestAppContext) {
    use terminal_view::workspace_terminal_panel::test_support;
    cx.executor().allow_parking();
    let app = cx.update(workspace::AppState::test);
    cx.update(|cx| {
        project::DisableAiSettings::register(cx);
        editor::init(cx);
        terminal_view::workspace_terminal_panel::init(cx);
        test_support::configure_interactive_shell(cx);
    });
    let folder = std::path::PathBuf::from(path!("/project"));
    app.fs
        .as_fake()
        .insert_tree(&folder, serde_json::json!({}))
        .await;
    let project = project::Project::test(app.fs.clone(), [], cx).await;
    let (multi, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let scratch = multi.read_with(cx, |multi, _| multi.workspace().clone());
    let panel = scratch.update_in(cx, |workspace, window, cx| {
        let panel = cx.new(|cx| WorkspaceTerminalPanel::new(workspace, window, cx));
        workspace.add_panel(panel.clone(), window, cx);
        panel.update(cx, |panel, cx| {
            panel.new_terminal(Some(workspace), window, cx)
        });
        panel
    });
    let (id, view) = test_support::wait_for_ready_shell(&panel, cx).await;
    let sidebar = cx.new_window_entity(|window, cx| Sidebar::new(multi.clone(), window, cx));
    multi.update(cx, |multi, cx| multi.register_sidebar(sidebar.clone(), cx));
    let named = multi
        .update_in(cx, |multi, window, cx| {
            multi.open_project(vec![folder.clone()], OpenMode::Activate, window, cx)
        })
        .await
        .unwrap();
    cx.run_until_parked();
    multi.read_with(cx, |multi, _| {
        assert_eq!(multi.workspace(), &named);
        assert!(multi.workspaces().any(|workspace| workspace == &scratch));
    });
    sidebar.update_in(cx, |sidebar, window, cx| {
        let index = sidebar
            .entries
            .iter()
            .position(|entry| {
                matches!(
                    entry, Entry::Project { title, .. } if title == "Ungrouped"
                )
            })
            .unwrap();
        assert!(
            matches!(&sidebar.entries[index + 1], Entry::Terminal(terminal)
            if terminal.metadata.terminal_id == id && terminal.workspace.as_ref() == Some(&scratch))
        );
        sidebar.activate_entry(index + 1, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        multi.read_with(cx, |multi, _| multi.workspace().clone()),
        scratch
    );
    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.visible_terminal_view(), Some(&view));
        assert!(view.read(cx).terminal().read(cx).has_active_pty_resources());
    });
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.click_terminal(id, window, cx)
    });
    cx.update(|_, cx| {
        assert!(!WorkspaceTerminalPanel::is_visible(&scratch, cx));
        assert!(view.read(cx).terminal().read(cx).has_active_pty_resources());
    });
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.click_terminal(id, window, cx)
    });
    cx.update(|_, cx| {
        assert!(WorkspaceTerminalPanel::is_visible(&scratch, cx));
        assert_eq!(panel.read(cx).visible_terminal_view(), Some(&view));
    });
    scratch.update_in(cx, |workspace, window, cx| {
        workspace.add_folder_to_project(&workspace::AddFolderToProject, window, cx)
    });
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|_| Some(vec![folder]));
    cx.run_until_parked();
    multi.read_with(cx, |multi, cx| {
        assert_eq!(multi.workspace(), &named);
        assert!(scratch.read(cx).root_paths(cx).is_empty());
        assert_eq!(panel.read(cx).visible_terminal_view(), Some(&view));
    });
}

#[gpui::test]
async fn folderless_terminals_follow_their_owner_across_project_switches(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
        theme_settings::init(theme::LoadThemes::JustBase, cx);
        editor::init(cx);
        terminal_view::workspace_terminal_panel::init(cx);
    });
    let fs = fs::FakeFs::new(cx.executor());
    fs.insert_tree(path!("/project"), serde_json::json!({}))
        .await;
    let first_project = project::Project::test(fs.clone(), [], cx).await;
    let second_project = project::Project::test(fs.clone(), [], cx).await;
    let other_project = project::Project::test(fs.clone(), [], cx).await;
    let named_project = project::Project::test(fs, [path!("/project").as_ref()], cx).await;
    let other_window =
        cx.add_window(|window, cx| MultiWorkspace::test_new(other_project, window, cx));
    let other_id = other_window
        .update(cx, |mw, _, cx| {
            mw.set_random_database_id(cx);
            mw.workspace().read(cx).database_id().unwrap()
        })
        .unwrap();
    let (multi, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(first_project, window, cx));
    let (first, second) = multi.update_in(cx, |multi, window, cx| {
        multi.set_random_database_id(cx);
        let first = multi.workspace().clone();
        let second = multi.test_add_workspace(second_project, window, cx);
        (first, second)
    });
    let panel = second.update_in(cx, |workspace, window, cx| {
        assert!(workspace.database_id().is_none());
        let panel = cx.new(|cx| WorkspaceTerminalPanel::new(workspace, window, cx));
        workspace.add_panel(panel.clone(), window, cx);
        WorkspaceTerminalPanel::run_shell_command(workspace, "echo scratch".into(), window, cx);
        panel
    });
    cx.condition(&panel, |panel, _| panel.active_terminal_id().is_some())
        .await;
    let (second_id, original_view) = panel.read_with(cx, |panel, _| {
        (
            panel.active_terminal_id().unwrap(),
            panel.visible_terminal_view().unwrap().clone(),
        )
    });
    multi.update_in(cx, |multi, window, cx| {
        multi.test_add_workspace(named_project, window, cx);
    });
    let sidebar = cx.new_window_entity(|window, cx| Sidebar::new(multi.clone(), window, cx));
    multi.update(cx, |multi, cx| {
        multi.register_sidebar(sidebar.clone(), cx);
        multi.open_sidebar(cx);
    });
    cx.run_until_parked();
    let first_id = TerminalId::from_key_string("8e8ab7c0-09df-47db-bbc9-666d38165931").unwrap();
    let foreign_id = TerminalId::from_key_string("8e8ab7c0-09df-47db-bbc9-666d38165933").unwrap();
    cx.update(|_, cx| {
        let owners = [
            (first_id, first.read(cx).database_id().unwrap()),
            (foreign_id, other_id),
        ];
        TerminalMetadataStore::global(cx).update(cx, |store, cx| {
            for (terminal_id, owner) in owners {
                store.save(
                    TerminalMetadata {
                        terminal_id,
                        workspace_id: Some(owner),
                        force_local: false,
                        title: "Scratch".into(),
                        custom_title: None,
                        created_at: chrono::Utc::now(),
                        worktree_paths: Default::default(),
                        remote_connection: None,
                        working_directory: None,
                    },
                    cx,
                );
            }
        });
    });
    cx.run_until_parked();
    sidebar.update_in(cx, |sidebar, window, cx| {
        let owners: HashMap<_, _> = sidebar
            .entries
            .iter()
            .filter_map(|entry| {
                let Entry::Terminal(terminal) = entry else {
                    return None;
                };
                Some((
                    terminal.metadata.terminal_id,
                    terminal.workspace.clone().unwrap(),
                ))
            })
            .collect();
        assert_eq!(
            owners,
            HashMap::from([(first_id, first.clone()), (second_id, second.clone())])
        );
        sidebar.set_group_expanded(&first.read(cx).project_group_key(cx), false, cx);
        sidebar
            .filter_editor
            .update(cx, |editor, cx| editor.set_text("unmatched", window, cx));
        sidebar.update_entries(cx);
        assert!(sidebar.entries.is_empty());
        sidebar.toggle_terminal_switcher(false, window, cx);
        let switcher = sidebar.switcher.as_ref().unwrap();
        assert_eq!(
            switcher
                .read(cx)
                .entries()
                .iter()
                .map(|entry| entry.terminal_id)
                .collect::<HashSet<_>>(),
            HashSet::from([first_id, second_id])
        );
        switcher.update(cx, |_, cx| {
            cx.emit(TerminalSwitcherEvent::Confirmed(second_id))
        });
    });
    assert_eq!(
        multi.read_with(cx, |multi, _| multi.workspace().clone()),
        second
    );
    panel.read_with(cx, |panel, _| {
        assert_eq!(panel.visible_terminal_view(), Some(&original_view))
    });
    let terminal = original_view.read_with(cx, |view, _| view.terminal().clone());
    cx.condition(&terminal, |terminal, _| {
        !terminal.has_active_pty_resources()
    })
    .await;
    assert!(terminal.read_with(cx, |terminal, _| terminal.get_content().contains("scratch")));
}

#[gpui::test]
async fn saved_terminals_remain_visible_after_project_path_changes(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
        theme_settings::init(theme::LoadThemes::JustBase, cx);
        editor::init(cx);
        terminal_view::workspace_terminal_panel::init(cx);
    });
    let fs = fs::FakeFs::new(cx.executor());
    fs.insert_tree(path!("/project"), serde_json::json!({"main.rs":""}))
        .await;
    fs.insert_tree(path!("/extra"), serde_json::json!({"other.rs":""}))
        .await;
    let project = project::Project::test(fs, [path!("/project").as_ref()], cx).await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project.clone(), window, cx));
    let workspace =
        multi_workspace.read_with(cx, |multi_workspace, _| multi_workspace.workspace().clone());
    workspace.update_in(cx, |workspace, window, cx| {
        let panel = cx.new(|cx| WorkspaceTerminalPanel::new(workspace, window, cx));
        workspace.add_panel(panel, window, cx);
    });
    let sidebar =
        cx.new_window_entity(|window, cx| Sidebar::new(multi_workspace.clone(), window, cx));
    multi_workspace.update(cx, |workspace, cx| {
        workspace.register_sidebar(sidebar.clone(), cx);
        workspace.open_sidebar(cx);
    });
    cx.run_until_parked();
    sidebar.read_with(cx, |sidebar, _| {
        assert!(
            sidebar
                .entries
                .iter()
                .any(|entry| matches!(entry, Entry::Project { branch: None, .. }))
        );
    });
    let terminal_ids: HashSet<_> = cx.update(|_, cx| {
        let paths = project.read(cx).worktree_paths(cx);
        TerminalMetadataStore::global(cx).update(cx, |store, cx| {
            [
                ("8e8ab7c0-09df-47db-bbc9-666d38165931", "Build"),
                ("8e8ab7c0-09df-47db-bbc9-666d38165932", "Server"),
            ]
            .into_iter()
            .map(|(terminal_id, title)| {
                let terminal_id = TerminalId::from_key_string(terminal_id).unwrap();
                store.save(
                    TerminalMetadata {
                        force_local: false,
                        workspace_id: None,
                        terminal_id,
                        title: title.into(),
                        custom_title: None,
                        created_at: chrono::Utc::now(),
                        worktree_paths: paths.clone(),
                        remote_connection: None,
                        working_directory: None,
                    },
                    cx,
                );
                terminal_id
            })
            .collect()
        })
    });
    let (added, _) = project
        .update(cx, |project, cx| {
            project.find_or_create_worktree(path!("/extra"), true, cx)
        })
        .await
        .unwrap();
    let added_id = added.read_with(cx, |worktree, _| worktree.id());

    for remove in [false, true] {
        if remove {
            project.update(cx, |project, cx| project.remove_worktree(added_id, cx));
        }
        cx.run_until_parked();
        multi_workspace.update(cx, |workspace, _| workspace.test_expand_all_groups());
        sidebar.update_in(cx, |sidebar, window, cx| {
            sidebar.update_entries(cx);
            let visible_ids: HashSet<_> = sidebar
                .entries
                .iter()
                .filter_map(|entry| match entry {
                    Entry::Terminal(terminal) => Some(terminal.metadata.terminal_id),
                    Entry::Project { .. } => None,
                })
                .collect();
            assert_eq!(visible_ids, terminal_ids);
            sidebar.toggle_terminal_switcher(false, window, cx);
            let switcher = sidebar.switcher.as_ref().unwrap();
            let switcher_ids: HashSet<_> = switcher
                .read(cx)
                .entries()
                .iter()
                .map(|metadata| metadata.terminal_id)
                .collect();
            assert_eq!(switcher_ids, terminal_ids);
            switcher.update(cx, |_, cx| cx.emit(TerminalSwitcherEvent::Dismissed));
        });
        cx.run_until_parked();
    }
}

#[gpui::test]
async fn search_reveals_collapsed_projects_to_assistive_technology(cx: &mut TestAppContext) {
    let (multi, sidebar, cx) = terminal_sidebar(cx).await;
    add_saved_terminal(&multi, Some("Build"), cx);
    sidebar.update(cx, |sidebar, cx| {
        sidebar.update_entries(cx);
        let key = sidebar.entries[0].key().clone();
        sidebar.set_group_expanded(&key, false, cx);
    });
    cx.simulate_accessibility_activation();
    for (query, expanded) in [("", false), ("build", true), ("", false)] {
        sidebar.update_in(cx, |sidebar, window, cx| {
            sidebar
                .filter_editor
                .update(cx, |editor, cx| editor.set_text(query, window, cx));
            sidebar.update_entries(cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let update = window.last_a11y_tree_update().unwrap();
            let (_, disclosure) = update
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == gpui::Role::Button && node.label() == Some("project")
                })
                .expect("project disclosure button");
            assert_eq!(disclosure.is_expanded(), Some(expanded), "query: {query}");
            assert_eq!(sidebar.read(cx).entries.len(), if expanded { 2 } else { 1 });
        });
    }
}

#[gpui::test]
async fn right_sidebar_reserves_space_for_search_text_at_large_ui_sizes(cx: &mut TestAppContext) {
    let (_, sidebar, cx) = terminal_sidebar(cx).await;
    cx.update(|_, cx| {
        let mut settings = WorkspaceSidebarSettings::get_global(cx).clone();
        settings.position = settings::SidebarDockPosition::Right;
        WorkspaceSidebarSettings::override_global(settings, cx);
    });
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar
            .filter_editor
            .update(cx, |editor, cx| editor.set_text("serve", window, cx));
    });
    for (width, size) in [(268., 16.), (268., 24.), (268., 26.), (200., 32.)] {
        sidebar.update(cx, |sidebar, cx| sidebar.set_width(Some(px(width)), cx));
        cx.update(|_, cx| theme_settings::adjust_ui_font_size(cx, |_| px(size)));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let input = cx.debug_bounds("sidebar-filter-input").unwrap();
        assert!(
            input.size.width >= px(48.),
            "sidebar: {width}px, font: {size}px, {input:?}"
        );
    }
}

#[gpui::test]
async fn terminal_entries_filter_collapse_and_close(cx: &mut TestAppContext) {
    let (multi_workspace, sidebar, cx) = terminal_sidebar(cx).await;
    let terminal_id = add_saved_terminal(&multi_workspace, Some("Build"), cx);
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.update_entries(cx);
        assert_eq!(sidebar.entries.len(), 2);
        let key = sidebar.entries[0].key().clone();
        sidebar.set_group_expanded(&key, false, cx);
        sidebar.update_entries(cx);
        assert_eq!(sidebar.entries.len(), 1);
        sidebar
            .filter_editor
            .update(cx, |editor, cx| editor.set_text("build", window, cx));
        sidebar.update_entries(cx);
        assert_eq!(
            sidebar.entries.len(),
            2,
            "search reveals terminals in collapsed projects"
        );
        sidebar.selection = Some(1);
        sidebar.close_selected_terminal(window, cx);
        assert!(
            TerminalMetadataStore::global(cx)
                .read(cx)
                .entry(terminal_id)
                .is_none()
        );
        sidebar.reset_filter_editor_text(window, cx);
        sidebar.update_entries(cx);
        assert_eq!(
            sidebar.entries.len(),
            1,
            "closing a terminal preserves its project"
        );
    });

    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.filter_editor.update(cx, |editor, cx| {
            editor.set_text("no matching projects or terminals", window, cx)
        });
        sidebar.update_entries(cx);
        assert!(sidebar.entries.is_empty());
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let header = cx
        .debug_bounds("workspace-sidebar-header")
        .expect("the header remains visible when filtering returns no entries");
    let add_project = cx
        .debug_bounds("ICON-FolderAdd")
        .expect("add project remains reachable without visible entries");
    assert!(header.contains(&add_project.center()));
    let clear_filter = cx
        .debug_bounds("ICON-Close")
        .expect("an unmatched search can still be cleared");
    assert!(header.contains(&clear_filter.center()));
    cx.simulate_click(clear_filter.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    sidebar.read_with(cx, |sidebar, cx| {
        assert!(!sidebar.has_filter_query(cx));
        assert_eq!(sidebar.entries.len(), 1);
    });

    let close_sidebar = cx
        .debug_bounds("ICON-ThreadsSidebarLeftOpen")
        .expect("the sidebar toggle is available in the header");
    assert!(header.contains(&close_sidebar.center()));
    cx.simulate_click(close_sidebar.center(), gpui::Modifiers::none());
    multi_workspace.read_with(cx, |workspace, _| assert!(!workspace.sidebar_open()));

    cx.update(|_, cx| {
        let mut settings = WorkspaceSidebarSettings::get_global(cx).clone();
        settings.position = settings::SidebarDockPosition::Right;
        WorkspaceSidebarSettings::override_global(settings, cx);
    });
    sidebar.update_in(cx, |sidebar, window, cx| {
        sidebar.set_width(Some(px(200.)), cx);
        sidebar.filter_editor.update(cx, |editor, cx| {
            editor.set_text("no matching projects or terminals", window, cx)
        });
        sidebar.update_entries(cx);
    });
    multi_workspace.update(cx, |workspace, cx| workspace.open_sidebar(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let header = cx
        .debug_bounds("workspace-sidebar-header")
        .expect("the narrow right sidebar retains its search header");
    assert!(header.size.width <= px(200.));
    for selector in [
        "ICON-FolderAdd",
        "ICON-Close",
        "ICON-ThreadsSidebarRightOpen",
    ] {
        let button = cx.debug_bounds(selector).expect("header action is visible");
        assert!(header.contains(&button.center()));
    }
}

#[gpui::test]
async fn terminal_rows_reflow_after_resizing_and_renaming(cx: &mut TestAppContext) {
    let (multi_workspace, sidebar, cx) = terminal_sidebar(cx).await;
    sidebar.update(cx, |sidebar, cx| sidebar.set_width(Some(px(200.)), cx));
    let terminal_id = add_saved_terminal(&multi_workspace, None, cx);

    let height = |cx: &mut gpui::VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        sidebar.read_with(cx, |sidebar, _| {
            assert!(matches!(sidebar.entries[1], Entry::Terminal(_)));
            sidebar.list_state.bounds_for_item(1).unwrap().size.height
        })
    };
    let rename = |title: SharedString, cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| {
            TerminalMetadataStore::global(cx).update(cx, |store, cx| {
                store.rename_terminal(terminal_id, title, cx)
            });
        });
    };
    let one_line = height(cx);
    let icon_width = |cx: &mut gpui::VisualTestContext| {
        cx.debug_bounds("sidebar-terminal-icon-1")
            .unwrap()
            .size
            .width
    };
    let original_icon_width = icon_width(cx);
    let project_name = cx.debug_bounds("sidebar-project-name-0").unwrap();
    let icon = cx.debug_bounds("sidebar-terminal-icon-1").unwrap();
    let chevron = cx.debug_bounds("ICON-ChevronDown").unwrap();
    assert!(icon.center().x >= chevron.center().x);
    assert!(icon.left() < project_name.left());
    assert!(cx.debug_bounds("sidebar-project-ordinal-0").is_none());
    let title = "Compile the server tests";
    rename(title.into(), cx);
    let two_lines = height(cx);
    assert!(two_lines > one_line);
    rename(format!("{} 验收Marker", title.repeat(12)).into(), cx);
    assert_eq!(
        height(cx),
        two_lines,
        "longer titles are limited to two lines"
    );
    let filter = |query: &'static str, cx: &mut gpui::VisualTestContext| {
        sidebar.update_in(cx, |sidebar, window, cx| {
            sidebar
                .filter_editor
                .update(cx, |editor, cx| editor.set_text(query, window, cx));
        });
        cx.run_until_parked();
    };
    filter("no matching terminal", cx);
    sidebar.read_with(cx, |sidebar, _| assert!(sidebar.entries.is_empty()));
    filter("验收marker", cx);
    assert_eq!(
        height(cx),
        two_lines,
        "the hidden suffix is still searchable"
    );
    filter("", cx);
    assert_eq!(height(cx), two_lines);

    rename(title.into(), cx);
    sidebar.update(cx, |sidebar, cx| sidebar.set_width(Some(px(600.)), cx));
    assert_eq!(height(cx), one_line);
    sidebar.update(cx, |sidebar, cx| sidebar.set_width(Some(px(200.)), cx));
    assert_eq!(height(cx), two_lines);
    cx.update(|_, cx| theme_settings::adjust_ui_font_size(cx, |size| size + px(6.)));
    assert!(height(cx) > two_lines);
    assert!(icon_width(cx) > original_icon_width);
    assert!(
        cx.debug_bounds("sidebar-terminal-icon-1")
            .unwrap()
            .center()
            .x
            >= cx.debug_bounds("ICON-ChevronDown").unwrap().center().x
    );
    rename("Docs".into(), cx);
    let short_with_larger_font = height(cx);
    rename(title.into(), cx);
    assert!(height(cx) > short_with_larger_font);
    let row = sidebar.read_with(cx, |sidebar, _| {
        sidebar.list_state.bounds_for_item(1).unwrap()
    });
    click_close_on_hover(row, cx);
    sidebar.read_with(cx, |sidebar, cx| {
        assert!(
            TerminalMetadataStore::global(cx)
                .read(cx)
                .entry(terminal_id)
                .is_none()
        );
        assert!(matches!(
            sidebar.entries.as_slice(),
            [Entry::Project { .. }]
        ));
    });
}

#[gpui::test]
async fn project_row_tracks_external_branch_changes(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
        theme_settings::init(theme::LoadThemes::JustBase, cx);
        let themes = theme::ThemeRegistry::global(cx);
        theme_settings::load_user_theme(
            &themes,
            include_bytes!("../../../assets/themes/claude/claude.json"),
        )
        .unwrap();
        theme::GlobalTheme::update_theme(cx, themes.get("Claude Dark").unwrap());
        editor::init(cx);
        terminal_view::workspace_terminal_panel::init(cx);
    });
    let fs = fs::FakeFs::new(cx.executor());
    fs.insert_tree(
        path!("/project"),
        serde_json::json!({".git": {}, "main.rs": ""}),
    )
    .await;
    let dot_git = std::path::Path::new(path!("/project/.git"));
    fs.set_branch_name(dot_git, Some("main"));
    let project = project::Project::test(fs.clone(), [path!("/project").as_ref()], cx).await;
    let scan = project.read_with(cx, |project, cx| {
        project
            .visible_worktrees(cx)
            .next()
            .unwrap()
            .read(cx)
            .as_local()
            .unwrap()
            .scan_complete()
    });
    scan.await;
    let (multi_workspace, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let sidebar =
        cx.new_window_entity(|window, cx| Sidebar::new(multi_workspace.clone(), window, cx));
    multi_workspace.update(cx, |ws, cx| {
        ws.register_sidebar(sidebar.clone(), cx);
        ws.open_sidebar(cx);
    });
    let mut branch_offset = None;
    let long_branch = "fix/calendar-load-performance-from-terminal-in-large-workspaces";
    for branch_name in ["main", long_branch] {
        if branch_name == long_branch {
            fs.set_branch_name(dot_git, Some(branch_name));
        }
        cx.condition(&sidebar, |sidebar, _| {
            sidebar.entries.iter().any(|entry| {
                matches!(
                    entry,
                    Entry::Project { branch: Some((_, _, label)), .. }
                        if label.as_ref() == branch_name
                )
            })
        })
        .await;
        for width in [200., 300., 420.] {
            sidebar.update(cx, |sidebar, cx| sidebar.set_width(Some(px(width)), cx));
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let name = cx.debug_bounds("sidebar-project-name-0").unwrap();
            let branch = cx.debug_bounds("sidebar-project-branch-0").unwrap();
            let add_terminal = cx.debug_bounds("ICON-Plus").unwrap();
            assert!(name.size.width >= px(40.), "{width}: {name:?}");
            assert!(branch.size.width >= px(32.), "{width}: {branch:?}");
            let gap = branch.left() - name.right();
            assert!(
                (px(0.)..=px(8.)).contains(&gap),
                "{width}: {name:?} {branch:?}"
            );
            if width >= 300. {
                let offset = branch.left() - name.left();
                assert_eq!(
                    *branch_offset.get_or_insert(offset),
                    offset,
                    "the branch should follow the project name at {width}px with {branch_name}"
                );
            }
            assert!(
                branch.right() <= add_terminal.left(),
                "{width}: {branch:?} {add_terminal:?}"
            );
            if branch_name == long_branch {
                assert!(
                    add_terminal.left() - branch.right() <= ROW_BUTTON_SIZE,
                    "a long branch should use the space left by a short name at {width}px"
                );
            }
        }
    }
    let ordinal = cx.debug_bounds("sidebar-project-ordinal-0").unwrap();
    let name = cx.debug_bounds("sidebar-project-name-0").unwrap();
    assert!(ordinal.right() < name.left());
    cx.update(|window, cx| {
        let row = sidebar.read(cx).list_state.bounds_for_item(0).unwrap();
        assert!(window.painted_quads().iter().any(|quad| {
            quad.bounds == row.scale(window.scale_factor())
                && quad.background.as_solid() == Some(cx.theme().colors().element_selected)
        }));
    });

    sidebar.update(cx, |sidebar, cx| sidebar.set_width(Some(px(250.)), cx));
    cx.update(|_, cx| theme_settings::adjust_ui_font_size(cx, |_| px(22.)));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("sidebar-project-ordinal-0").is_none());
    let branch = cx.debug_bounds("sidebar-project-branch-0").unwrap();
    assert!(branch.size.width >= px(65.), "{branch:?}");
}
