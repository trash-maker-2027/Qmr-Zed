#[cfg(test)]
mod sidebar_tests;
#[cfg(windows)]
mod terminal_agents;
mod terminal_switcher;
use editor::Editor;
use gpui::{
    AnyElement, App, Context, Decorations, Entity, EntityId, EventEmitter, FocusHandle, Focusable,
    ListState, Render, Subscription, TaskExt, TextStyleRefinement, WeakEntity, Window, prelude::*,
};
use platform_title_bar::apply_title_bar_insets;
use project::git_store::{GitStoreEvent, Repository, RepositoryEvent};
use recent_projects::sidebar_recent_projects::SidebarRecentProjects;
use remote::RemoteConnectionOptions;
use serde::{Deserialize, Serialize};
use settings::{Settings, SettingsStore};
use std::collections::{HashMap, HashSet};
use terminal_switcher::{TerminalSwitcher, TerminalSwitcherEvent};
use terminal_view::{
    terminal_metadata_store::{TerminalMetadata, TerminalMetadataStore},
    workspace_terminal_panel::{RenameTerminal, TerminalId, WorkspaceTerminalPanel},
};
use ui::{
    ContextMenu, Divider, IconWithIndicator, Indicator, KeyBinding, PopoverMenu, PopoverMenuHandle,
    TintColor, Tooltip, prelude::*, right_click_menu, utils::platform_title_bar_height,
};
use util::ResultExt;
use workspace::{
    CloseWindow, FocusWorkspaceSidebar, MultiWorkspace, MultiWorkspaceEvent, OpenMode,
    ProjectGroupKey, Sidebar as WorkspaceSidebar, SidebarSide, ToggleWorkspaceSidebar, Workspace,
    WorkspaceSidebarSettings, dock::DockPosition, sidebar_side_context_menu,
};
use zed_actions::OpenRecent;
use zed_actions::workspace_sidebar::FocusSidebarFilter;

const ROW_BUTTON_SIZE: Pixels = px(24.);

fn sidebar_detail_width(window: &Window) -> Pixels {
    // Leave room for the project name, branch picker and actions at larger UI sizes.
    px(250.).max(window.rem_size() * 14.)
}

gpui::actions!(
    workspace_sidebar,
    [
        /// Creates a terminal in the selected project.
        NewTerminalInGroup,
    ]
);

#[derive(Clone, PartialEq)]
enum Entry {
    Project {
        key: ProjectGroupKey,
        title: SharedString,
        expanded: bool,
        active: bool,
        ordinal: usize,
        branch: Option<(Entity<Workspace>, Entity<Repository>, SharedString)>,
    },
    Terminal(SidebarTerminal),
}

#[derive(Clone, PartialEq)]
struct SidebarTerminal {
    key: ProjectGroupKey,
    metadata: TerminalMetadata,
    workspace: Option<Entity<Workspace>>,
    notified: bool,
}

impl SidebarTerminal {
    fn panel(&self, cx: &App) -> Option<Entity<WorkspaceTerminalPanel>> {
        self.workspace
            .as_ref()?
            .read(cx)
            .panel::<WorkspaceTerminalPanel>(cx)
    }
}

struct TerminalRename {
    id: TerminalId,
    initial_title: SharedString,
    editor: Entity<Editor>,
    previous_focus: Option<FocusHandle>,
    _blur: Subscription,
}

fn visible_terminal(workspace: &Entity<Workspace>, cx: &App) -> Option<(TerminalId, DockPosition)> {
    let (panel, position) = WorkspaceTerminalPanel::visible_panel(workspace, cx)?;
    Some((panel.read(cx).active_terminal_id()?, position))
}

fn terminal_group_name(key: &ProjectGroupKey, cx: &App) -> SharedString {
    if key.path_list().is_empty() {
        i18n::text("Ungrouped", cx)
    } else {
        key.display_name(&HashMap::new())
    }
}

fn active_group_index(
    groups: &[workspace::ProjectGroup],
    current: &ProjectGroupKey,
) -> Option<usize> {
    // Restored groups can omit SSH nicknames or other connection details.
    // Prefer the exact group if several have the same remote identity.
    groups
        .iter()
        .position(|group| group.key == *current)
        .or_else(|| groups.iter().position(|group| group.key.matches(current)))
}

impl Entry {
    fn terminal_id(&self) -> Option<TerminalId> {
        match self {
            Self::Terminal(terminal) => Some(terminal.metadata.terminal_id),
            Self::Project { .. } => None,
        }
    }

    fn key(&self) -> &ProjectGroupKey {
        match self {
            Self::Project { key, .. } => key,
            Self::Terminal(terminal) => &terminal.key,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct SerializedSidebar {
    width: Option<f32>,
    #[serde(default)]
    width_set_by_user: bool,
}

pub struct Sidebar {
    multi_workspace: WeakEntity<MultiWorkspace>,
    focus_handle: FocusHandle,
    filter_editor: Entity<Editor>,
    width: Pixels,
    width_set_by_user: bool,
    selection: Option<usize>,
    entries: Vec<Entry>,
    terminals: Vec<SidebarTerminal>,
    collapsed_transient_groups: HashSet<ProjectGroupKey>,
    list_state: ListState,
    row_font: Option<(gpui::Font, Pixels)>,
    recent_projects_popover_handle: PopoverMenuHandle<SidebarRecentProjects>,
    observed: HashMap<EntityId, Subscription>,
    switcher: Option<Entity<TerminalSwitcher>>,
    switcher_subscription: Option<Subscription>,
    terminal_history: Vec<TerminalId>,
    active_workspace_id: EntityId,
    visible_terminal_id: Option<TerminalId>,
    rename: Option<TerminalRename>,
}

impl Sidebar {
    fn schedule_update_entries(cx: &mut Context<Self>) {
        let sidebar = cx.weak_entity();
        cx.defer(move |cx| {
            sidebar
                .update(cx, |this, cx| this.update_entries(cx))
                .log_err();
        });
    }

    pub fn new(
        multi_workspace: Entity<MultiWorkspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        #[cfg(windows)]
        terminal_agents::AgentMonitor::observe_sidebar(cx);
        let filter_editor = cx.new(|cx| {
            let mut editor = Editor::single_line(window, cx);
            editor.set_text_style_refinement(TextStyleRefinement {
                font_size: Some(TextSize::Small.rems(cx).into()),
                ..Default::default()
            });
            editor.set_placeholder_text(
                i18n::static_text("Search projects and terminals…", cx),
                window,
                cx,
            );
            editor
        });
        cx.subscribe(&filter_editor, |this: &mut Self, _, event, cx| {
            if matches!(event, editor::EditorEvent::BufferEdited) {
                this.selection = None;
                this.update_entries(cx);
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(
            &multi_workspace,
            window,
            |this, multi_workspace, event, window, cx| {
                if let MultiWorkspaceEvent::RenameActiveTerminal = event {
                    if let Some((id, _)) =
                        visible_terminal(multi_workspace.read(cx).workspace(), cx)
                    {
                        this.start_renaming_terminal(id, window.focused(cx), window, cx);
                    }
                } else {
                    Self::schedule_update_entries(cx);
                }
            },
        )
        .detach();
        cx.observe(&multi_workspace, |_, _, cx| {
            Self::schedule_update_entries(cx);
        })
        .detach();
        cx.observe(&TerminalMetadataStore::global(cx), |_, _, cx| {
            Self::schedule_update_entries(cx);
        })
        .detach();
        let mut previous_width = WorkspaceSidebarSettings::get_global(cx).default_width;
        cx.observe_global::<SettingsStore>(move |this, cx| {
            let width = WorkspaceSidebarSettings::get_global(cx).default_width;
            if width != previous_width {
                previous_width = width;
                this.set_width(None, cx);
            }
            cx.notify();
        })
        .detach();
        let list_state = ListState::new(0, gpui::ListAlignment::Top, px(500.0));
        let focus_handle = cx.focus_handle();
        cx.on_focus_in(&focus_handle, window, |this, window, cx| {
            if this.selection.is_none() && this.focus_handle.is_focused(window) {
                this.filter_editor.focus_handle(cx).focus(window, cx);
            }
        })
        .detach();
        let mut sidebar = Self {
            multi_workspace: multi_workspace.downgrade(),
            focus_handle,
            filter_editor,
            width: WorkspaceSidebarSettings::get_global(cx).default_width,
            width_set_by_user: false,
            selection: None,
            entries: Vec::new(),
            terminals: Vec::new(),
            collapsed_transient_groups: HashSet::new(),
            list_state,
            row_font: None,
            recent_projects_popover_handle: PopoverMenuHandle::default(),
            observed: HashMap::new(),
            switcher: None,
            switcher_subscription: None,
            terminal_history: Vec::new(),
            active_workspace_id: multi_workspace.read(cx).workspace().entity_id(),
            visible_terminal_id: None,
            rename: None,
        };
        sidebar.update_entries(cx);
        sidebar
    }

    fn update_entries(&mut self, cx: &mut Context<Self>) {
        let Some(multi_workspace) = self.multi_workspace.upgrade() else {
            return;
        };
        let mut groups = multi_workspace.read(cx).project_groups(cx);
        let current = multi_workspace.read(cx).workspace().clone();
        let visible_terminal_id = visible_terminal(&current, cx).map(|(id, _)| id);
        if let Some(active) = visible_terminal_id
            && self.terminal_history.first() != Some(&active)
        {
            self.terminal_history.retain(|terminal| *terminal != active);
            self.terminal_history.insert(0, active);
        }
        let query = self.filter_editor.read(cx).text(cx).to_lowercase();
        let store = TerminalMetadataStore::global(cx);
        for workspace in multi_workspace.read(cx).workspaces() {
            let key = workspace.read(cx).project_group_key(cx);
            if let Some(group) = groups.iter_mut().find(|group| group.key.matches(&key)) {
                if !group.workspaces.contains(workspace) {
                    group.workspaces.push(workspace.clone());
                }
            } else {
                groups.push(workspace::ProjectGroup {
                    expanded: !self.collapsed_transient_groups.contains(&key),
                    key,
                    workspaces: vec![workspace.clone()],
                });
            }
        }
        let active_group = active_group_index(&groups, &current.read(cx).project_group_key(cx));
        let mut entries = Vec::new();
        let mut all_terminals = Vec::new();
        let mut seen = HashSet::new();
        let mut observed = HashSet::new();
        let mut ordinal = 0;
        for (group_index, group) in groups.into_iter().enumerate() {
            let title = terminal_group_name(&group.key, cx);
            let mut terminals = self.group_terminals(&group, &store, &mut observed, cx);
            terminals.retain(|terminal| seen.insert(terminal.metadata.terminal_id));
            terminals.sort_by_key(|terminal| std::cmp::Reverse(terminal.metadata.created_at));
            if group.key.path_list().is_empty() && terminals.is_empty() {
                continue;
            }
            // Keep project numbers stable when the search hides earlier groups.
            ordinal += 1;
            all_terminals.extend(terminals.iter().cloned());
            let project_matches = query.is_empty() || title.to_lowercase().contains(&query);
            terminals.retain(|terminal| {
                let terminal = &terminal.metadata;
                project_matches
                    || terminal.display_title().to_lowercase().contains(&query)
                    || terminal.title.to_lowercase().contains(&query)
                    || terminal
                        .folder_paths()
                        .ordered_paths()
                        .any(|path| path.to_string_lossy().to_lowercase().contains(&query))
            });
            if (!project_matches || group.key.path_list().is_empty()) && terminals.is_empty() {
                continue;
            }
            let branch = multi_workspace
                .read(cx)
                .last_active_workspace_for_group(&group.key, cx)
                .or_else(|| group.workspaces.first().cloned())
                .filter(|_| !group.key.path_list().is_empty())
                .and_then(|workspace| {
                    let project = workspace.read(cx).project().read(cx);
                    let repository = project.active_repository(cx).or_else(|| {
                        project.visible_worktrees(cx).find_map(|worktree| {
                            let path = project.project_path_for_absolute_path(
                                &worktree.read(cx).abs_path(),
                                cx,
                            )?;
                            project
                                .git_store()
                                .read(cx)
                                .repository_and_path_for_project_path(&path, cx)
                                .map(|(repo, _)| repo)
                        })
                    });
                    let git_store = project.git_store().clone();
                    observed.insert(git_store.entity_id());
                    self.observed
                        .entry(git_store.entity_id())
                        .or_insert_with(|| {
                            cx.subscribe(&git_store, |_, _, event, cx| {
                                if matches!(
                                    event,
                                    GitStoreEvent::ActiveRepositoryChanged(_)
                                        | GitStoreEvent::RepositoryAdded
                                        | GitStoreEvent::RepositoryRemoved(_)
                                        | GitStoreEvent::RepositoryUpdated(
                                            _,
                                            RepositoryEvent::HeadChanged
                                                | RepositoryEvent::BranchListChanged,
                                            _
                                        )
                                ) {
                                    Self::schedule_update_entries(cx);
                                }
                            })
                        });
                    let repository = repository?;
                    let repo = repository.read(cx);
                    let name = repo
                        .branch
                        .as_ref()
                        .map(|branch| branch.name().to_owned())
                        .or_else(|| {
                            repo.head_commit
                                .as_ref()
                                .map(|head| head.sha.chars().take(8).collect())
                        })?;
                    Some((workspace, repository, SharedString::from(name)))
                });
            entries.push(Entry::Project {
                branch,
                key: group.key.clone(),
                title,
                expanded: group.expanded,
                active: active_group == Some(group_index),
                ordinal,
            });
            if group.expanded || !query.is_empty() {
                entries.extend(terminals.into_iter().map(Entry::Terminal));
            }
        }
        self.terminals = all_terminals;
        self.observed.retain(|id, _| observed.contains(id));
        #[cfg(windows)]
        terminal_agents::AgentMonitor::watch_entries(
            &entries,
            multi_workspace.read(cx).sidebar_open(),
            cx,
        );
        if self.entries == entries
            && self.active_workspace_id == current.entity_id()
            && self.visible_terminal_id == visible_terminal_id
        {
            return;
        }
        self.active_workspace_id = current.entity_id();
        self.visible_terminal_id = visible_terminal_id;
        if let Some(rename) = &self.rename
            && !entries
                .iter()
                .any(|entry| entry.terminal_id() == Some(rename.id))
        {
            self.rename = None;
        }
        self.selection = self.selection.filter(|index| *index < entries.len());
        let count = entries.len();
        if self.list_state.item_count() != count {
            self.list_state.reset(count);
        } else {
            for (index, (old, new)) in self.entries.iter().zip(&entries).enumerate() {
                let height_may_change = match (old, new) {
                    (Entry::Project { .. }, Entry::Project { .. }) => false,
                    (Entry::Terminal(old), Entry::Terminal(new)) => {
                        old.metadata.title != new.metadata.title
                            || old.metadata.custom_title != new.metadata.custom_title
                    }
                    _ => true,
                };
                if height_may_change {
                    self.list_state.remeasure_items(index..index + 1);
                }
            }
        }
        self.entries = entries;
        cx.notify();
    }

    fn group_terminals(
        &mut self,
        group: &workspace::ProjectGroup,
        store: &Entity<TerminalMetadataStore>,
        observed: &mut HashSet<EntityId>,
        cx: &mut Context<Self>,
    ) -> Vec<SidebarTerminal> {
        let host = group.key.host();
        let mut terminals: HashMap<_, _> = store
            .read(cx)
            .entries_for_main_worktree_path(group.key.path_list(), host.as_ref())
            .map(|metadata| (metadata.terminal_id, metadata.clone()))
            .collect();
        let mut owners = HashMap::new();
        for workspace in &group.workspaces {
            observed.insert(workspace.entity_id());
            self.observed
                .entry(workspace.entity_id())
                .or_insert_with(|| {
                    cx.observe(workspace, |_, _, cx| {
                        Self::schedule_update_entries(cx);
                    })
                });
            let state = workspace.read(cx);
            let panel = state.panel::<WorkspaceTerminalPanel>(cx);
            let paths = state.project().read(cx).worktree_paths(cx);
            for metadata in store
                .read(cx)
                .entries_for_path(paths.folder_path_list(), host.as_ref())
            {
                let id = metadata.terminal_id;
                if group.key.path_list().is_empty() {
                    let owns_saved = metadata.workspace_id.is_some()
                        && metadata.workspace_id == state.database_id();
                    let owns_live = panel.as_ref().is_some_and(|panel| {
                        let panel = panel.read(cx);
                        panel.has_terminal(id) || panel.has_pending_terminal(id)
                    });
                    if !owns_saved && !owns_live {
                        continue;
                    }
                }
                owners
                    .entry(id)
                    .or_insert_with(|| (workspace.clone(), false));
                terminals.entry(id).or_insert_with(|| metadata.clone());
            }
            if let Some(panel) = panel {
                observed.insert(panel.entity_id());
                self.observed.entry(panel.entity_id()).or_insert_with(|| {
                    cx.observe(&panel, |_, _, cx| {
                        Self::schedule_update_entries(cx);
                    })
                });
                for terminal in panel.read(cx).terminals(cx) {
                    owners.insert(terminal.id, (workspace.clone(), terminal.has_notification));
                    if let std::collections::hash_map::Entry::Vacant(entry) =
                        terminals.entry(terminal.id)
                        && let Some(metadata) = panel.read(cx).terminal_metadata(terminal.id, cx)
                    {
                        entry.insert(metadata);
                    }
                }
                for metadata in terminals.values() {
                    if panel.read(cx).has_pending_terminal(metadata.terminal_id) {
                        owners.insert(metadata.terminal_id, (workspace.clone(), false));
                    }
                }
            }
        }
        terminals
            .into_values()
            .map(|metadata| {
                let (workspace, notified) = owners
                    .remove(&metadata.terminal_id)
                    .map_or((None, false), |(workspace, notified)| {
                        (Some(workspace), notified)
                    });
                SidebarTerminal {
                    key: group.key.clone(),
                    workspace,
                    notified,
                    metadata,
                }
            })
            .collect()
    }

    fn activate_entry(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.entries.get(index).cloned() else {
            return;
        };
        self.selection = Some(index);
        match entry {
            Entry::Project { key, .. } => self.open_group(key, false, window, cx),
            Entry::Terminal(terminal) => self.open_sidebar_terminal(terminal, window, cx),
        }
    }

    fn click_terminal(&mut self, id: TerminalId, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.as_ref().is_some_and(|rename| rename.id == id) {
            return;
        }
        let Some(multi_workspace) = self.multi_workspace.upgrade() else {
            return;
        };
        self.selection = None;
        let current = multi_workspace.read(cx).workspace().clone();
        if let Some((visible, position)) = visible_terminal(&current, cx)
            && visible == id
        {
            current.update(cx, |workspace, cx| {
                workspace.toggle_dock(position, window, cx)
            });
        } else if let Some(terminal) = self.terminal_by_id(id).cloned() {
            self.open_sidebar_terminal(terminal, window, cx);
        }
        cx.notify();
    }

    fn terminal_by_id(&self, id: TerminalId) -> Option<&SidebarTerminal> {
        self.terminals
            .iter()
            .find(|terminal| terminal.metadata.terminal_id == id)
    }

    fn terminal_index(&self, id: TerminalId) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.terminal_id() == Some(id))
    }

    fn open_sidebar_terminal(
        &mut self,
        terminal: SidebarTerminal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SidebarTerminal {
            key,
            metadata,
            workspace,
            ..
        } = terminal;
        if let Some(workspace) = workspace {
            self.activate_terminal(workspace, metadata, window, cx);
        } else if !metadata.folder_paths().is_empty() {
            self.open_terminal_workspace(key, metadata, window, cx);
        }
    }

    fn activate_terminal(
        &mut self,
        workspace: Entity<Workspace>,
        metadata: TerminalMetadata,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(multi_workspace) = self.multi_workspace.upgrade() {
            multi_workspace.update(cx, |multi_workspace, cx| {
                if multi_workspace.workspace() != &workspace {
                    multi_workspace.activate(workspace.clone(), None, window, cx);
                }
                multi_workspace.retain_active_workspace(cx);
            });
        }
        workspace.update(cx, |workspace, cx| {
            WorkspaceTerminalPanel::open_saved_terminal(workspace, metadata, window, cx);
        });
    }

    fn open_terminal_workspace(
        &mut self,
        key: ProjectGroupKey,
        metadata: TerminalMetadata,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(multi_workspace) = self.multi_workspace.upgrade() else {
            return;
        };
        let current = multi_workspace.read(cx).workspace().clone();
        let modal_workspace = current.clone();
        let task = multi_workspace.update(cx, |multi_workspace, cx| {
            multi_workspace.find_or_create_workspace(
                metadata.folder_paths().clone(),
                key.host(),
                Some(key),
                |options, window, cx| connect_remote(current, options, window, cx),
                None,
                OpenMode::Activate,
                None,
                window,
                cx,
            )
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            remote_connection::dismiss_connection_modal(&modal_workspace, cx);
            let workspace = result?;
            this.update_in(cx, |this, window, cx| {
                this.activate_terminal(workspace, metadata, window, cx)
            })?;
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
    }

    fn open_group(
        &mut self,
        key: ProjectGroupKey,
        create_terminal: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(multi_workspace) = self.multi_workspace.upgrade() else {
            return;
        };
        let existing = multi_workspace
            .read(cx)
            .last_active_workspace_for_group(&key, cx);
        if let Some(workspace) = existing {
            multi_workspace.update(cx, |multi_workspace, cx| {
                multi_workspace.activate(workspace.clone(), None, window, cx);
                multi_workspace.retain_active_workspace(cx);
            });
            if create_terminal {
                Self::create_terminal(workspace, window, cx);
            }
            return;
        }
        let current = multi_workspace.read(cx).workspace().clone();
        let modal_workspace = current.clone();
        let task = multi_workspace.update(cx, |multi_workspace, cx| {
            multi_workspace.find_or_create_workspace(
                key.path_list().clone(),
                key.host(),
                Some(key),
                |options, window, cx| connect_remote(current, options, window, cx),
                None,
                OpenMode::Activate,
                None,
                window,
                cx,
            )
        });
        cx.spawn_in(window, async move |_, cx| {
            let result = task.await;
            remote_connection::dismiss_connection_modal(&modal_workspace, cx);
            let workspace = result?;
            if create_terminal {
                cx.update(|window, cx| Self::create_terminal(workspace, window, cx))?;
            }
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
    }

    fn create_terminal(workspace: Entity<Workspace>, window: &mut Window, cx: &mut App) {
        workspace.update(cx, |workspace, cx| {
            WorkspaceTerminalPanel::open_shell(workspace, None, false, window, cx);
        });
    }

    fn new_terminal_in_group(
        &mut self,
        _: &NewTerminalInGroup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = self
            .selection
            .and_then(|index| self.entries.get(index))
            .map(|entry| entry.key().clone())
            .or_else(|| {
                self.multi_workspace.upgrade().map(|multi_workspace| {
                    multi_workspace
                        .read(cx)
                        .workspace()
                        .read(cx)
                        .project_group_key(cx)
                })
            });
        if let Some(key) = key {
            self.open_group(key, true, window, cx);
        }
    }

    fn close_selected_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.is_none()
            && let Some(id) = self.selected_terminal_id()
        {
            self.close_terminal(id, window, cx);
        }
    }

    fn selected_terminal_id(&self) -> Option<TerminalId> {
        self.entries.get(self.selection?)?.terminal_id()
    }

    fn close_terminal(&mut self, id: TerminalId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(terminal) = self.terminal_by_id(id) else {
            return;
        };
        if let Some(panel) = terminal.panel(cx) {
            panel.update(cx, |panel, cx| panel.close_terminal(id, window, cx));
        } else {
            TerminalMetadataStore::global(cx).update(cx, |store, cx| store.delete(id, cx));
        }
        self.update_entries(cx);
    }

    fn start_renaming_terminal(
        &mut self,
        id: TerminalId,
        previous_focus: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_entries(cx);
        let Some(terminal) = self.terminal_by_id(id) else {
            return;
        };
        let initial_title = terminal.metadata.editable_title();
        let index = if let Some(index) = self.terminal_index(id) {
            index
        } else {
            let key = terminal.key.clone();
            self.reset_filter_editor_text(window, cx);
            self.set_group_expanded(&key, true, cx);
            self.update_entries(cx);
            let Some(index) = self.terminal_index(id) else {
                return;
            };
            index
        };
        let editor = cx.new(|cx| {
            let mut editor = Editor::single_line(window, cx);
            editor.set_text(initial_title.clone(), window, cx);
            editor.select_all(&editor::actions::SelectAll, window, cx);
            editor
        });
        let focus = editor.focus_handle(cx);
        self.rename = Some(TerminalRename {
            id,
            initial_title,
            editor,
            previous_focus,
            _blur: cx.on_blur(&focus, window, |this, window, cx| {
                this.finish_renaming_terminal(true, window, cx);
            }),
        });
        self.reveal_entry(index);
        self.list_state.remeasure_items(index..index + 1);
        focus.focus(window, cx);
        cx.notify();
    }

    fn finish_renaming_terminal(
        &mut self,
        confirm: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        let id = rename.id;
        if confirm && let Some(terminal) = self.terminal_by_id(id) {
            let title = SharedString::from(rename.editor.read(cx).text(cx));
            if title != rename.initial_title {
                let renamed = terminal.panel(cx).is_some_and(|panel| {
                    panel.update(cx, |panel, cx| panel.rename_terminal(id, title.clone(), cx))
                });
                if !renamed {
                    TerminalMetadataStore::global(cx)
                        .update(cx, |store, cx| store.rename_terminal(id, title, cx));
                }
            }
        }
        if let Some(index) = self.terminal_index(id) {
            self.list_state.remeasure_items(index..index + 1);
        }
        if rename.editor.focus_handle(cx).is_focused(window)
            && let Some(focus) = rename.previous_focus
        {
            focus.focus(window, cx);
        }
        cx.notify();
    }

    fn expand_selected(&mut self, expanded: bool, cx: &mut Context<Self>) {
        if let Some(key) = self
            .selection
            .and_then(|index| self.entries.get(index))
            .map(|entry| entry.key().clone())
        {
            self.set_group_expanded(&key, expanded, cx);
            self.update_entries(cx);
        }
    }

    fn reveal_entry(&self, index: usize) {
        if self.list_state.bounds_for_item(index).is_some() {
            self.list_state.scroll_to_reveal_item(index);
        } else {
            // After expanding a group the list has no row heights for pixel-based scrolling yet.
            self.list_state.scroll_to(gpui::ListOffset {
                item_ix: index,
                offset_in_item: px(0.),
            });
        }
    }

    fn move_selection(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.entries.len();
        if count == 0 {
            return;
        }
        let index = match self.selection {
            Some(index) if forward => (index + 1) % count,
            Some(index) => (index + count - 1) % count,
            None if forward => 0,
            None => count - 1,
        };
        self.selection = Some(index);
        self.focus_handle.focus(window, cx);
        self.reveal_entry(index);
        cx.notify();
    }

    fn cycle(
        &mut self,
        projects: bool,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(multi_workspace) = self.multi_workspace.upgrade() else {
            return;
        };
        let workspace = multi_workspace.read(cx).workspace();
        let active_key = workspace.read(cx).project_group_key(cx);
        let active_terminal = workspace
            .read(cx)
            .panel::<WorkspaceTerminalPanel>(cx)
            .and_then(|panel| panel.read(cx).active_terminal_id());
        let choices: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| matches!(entry, Entry::Project { .. }) == projects)
            .collect();
        if choices.is_empty() {
            return;
        }
        let current = choices.iter().position(|(_, entry)| match entry {
            Entry::Project { key, .. } => *key == active_key,
            Entry::Terminal(terminal) => Some(terminal.metadata.terminal_id) == active_terminal,
        });
        let index = current.map_or(if forward { 0 } else { choices.len() - 1 }, |index| {
            if forward {
                (index + 1) % choices.len()
            } else {
                (index + choices.len() - 1) % choices.len()
            }
        });
        if let Some((index, _)) = choices.get(index) {
            self.activate_entry(*index, window, cx);
        }
    }

    fn render_entry(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(entry) = self.entries.get(index).cloned() else {
            return div().into_any_element();
        };
        let selected = self.selection == Some(index)
            && (self.focus_handle.is_focused(window)
                || self.filter_editor.focus_handle(cx).is_focused(window));
        let show_numbers = self.width >= sidebar_detail_width(window);
        let colors = cx.theme().colors();
        match entry {
            Entry::Project {
                key,
                title,
                branch,
                expanded,
                active,
                ordinal,
            } => {
                let toggle_key = key.clone();
                let new_key = key.clone();
                let menu_key = key.clone();
                // The chevron toggles the saved preference, even in search. Report
                // the children search temporarily reveals to assistive technology.
                let shown_expanded =
                    expanded || matches!(self.entries.get(index + 1), Some(Entry::Terminal(_)));
                let branch = branch.map(|(workspace, repository, name)| {
                    let workspace = workspace.downgrade();
                    div()
                        .debug_selector(|| format!("sidebar-project-branch-{index}"))
                        .min_w_0()
                        .max_w(relative(0.46))
                        .child(
                            PopoverMenu::new(("project-branch", index))
                                .full_width(true)
                                .menu(move |window, cx| {
                                    git_ui_core::build_branch_picker(
                                        workspace.clone(),
                                        Some(repository.clone()),
                                        window,
                                        cx,
                                    )
                                })
                                .trigger_with_tooltip(
                                    Button::new(("project-branch-trigger", index), name.clone())
                                        .full_width()
                                        .truncate(true)
                                        .start_icon(
                                            Icon::new(IconName::GitBranch)
                                                .size(IconSize::XSmall)
                                                .color(Color::Muted),
                                        )
                                        .size(ButtonSize::Compact)
                                        .label_size(LabelSize::Small)
                                        .color(Color::Muted),
                                    Tooltip::text(name),
                                ),
                        )
                });
                h_flex()
                    .id(("project", index))
                    .cursor_pointer()
                    .pl(px(5.))
                    .pr(px(4.))
                    .py(px(3.))
                    .gap(px(2.))
                    .w_full()
                    .border_t_1()
                    .border_color(colors.border)
                    .bg(if active {
                        colors.element_selected
                    } else {
                        colors.panel_background
                    })
                    .when_else(
                        selected,
                        |row| row.bg(colors.element_active),
                        |row| row.hover(|row| row.bg(colors.ghost_element_hover)),
                    )
                    .when(show_numbers, |row| {
                        row.child(
                            h_flex()
                                .debug_selector(|| format!("sidebar-project-ordinal-{index}"))
                                .flex_none()
                                .min_w(rems(1.6))
                                .justify_center()
                                .child(
                                    Label::new(format!("{ordinal:02}"))
                                        .buffer_font(cx)
                                        .size(LabelSize::Small)
                                        .single_line()
                                        .color(if active { Color::Accent } else { Color::Muted }),
                                ),
                        )
                    })
                    .child(
                        IconButton::new(
                            ("expand-project", index),
                            if expanded {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            },
                        )
                        .icon_size(IconSize::Small)
                        .aria_label(title.clone())
                        .aria_expanded(shown_expanded)
                        .icon_color(if active { Color::Accent } else { Color::Muted })
                        .width(ROW_BUTTON_SIZE)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_group_expanded(&toggle_key, !expanded, cx);
                            this.update_entries(cx);
                            cx.stop_propagation();
                        }))
                        .render(window, cx)
                        .height(ROW_BUTTON_SIZE.into()),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .id(("project-name", index))
                                    .tooltip(Tooltip::text(title.clone()))
                                    .debug_selector(|| format!("sidebar-project-name-{index}"))
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(
                                        Label::new(title)
                                            .weight(gpui::FontWeight::SEMIBOLD)
                                            .color(if active {
                                                Color::Accent
                                            } else {
                                                Color::Default
                                            })
                                            .truncate(),
                                    ),
                            )
                            .children(branch),
                    )
                    .child(
                        IconButton::new(("new-terminal", index), IconName::Plus)
                            .icon_size(IconSize::Small)
                            .aria_label(i18n::text("New Terminal", cx))
                            .icon_color(if active { Color::Accent } else { Color::Muted })
                            .width(ROW_BUTTON_SIZE)
                            .tooltip(Tooltip::localized_text("New Terminal"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_group(new_key.clone(), true, window, cx);
                                cx.stop_propagation();
                            }))
                            .render(window, cx)
                            .height(ROW_BUTTON_SIZE.into()),
                    )
                    .children((!key.path_list().is_empty()).then(|| {
                        PopoverMenu::new(("project-menu", index))
                            .menu({
                                let multi_workspace = self.multi_workspace.clone();
                                move |window, cx| {
                                    let multi_workspace = multi_workspace.clone();
                                    let key = menu_key.clone();
                                    Some(ContextMenu::build(window, cx, move |menu, _, _| {
                                        let up = multi_workspace.clone();
                                        let up_key = key.clone();
                                        let down = multi_workspace.clone();
                                        let down_key = key.clone();
                                        let new_window = multi_workspace.clone();
                                        let window_key = key.clone();
                                        menu.entry("Move Up", None, move |_, cx| {
                                            up.update(cx, |multi_workspace, cx| {
                                                multi_workspace.move_project_group_up(&up_key, cx)
                                            })
                                            .log_err();
                                        })
                                        .localize_last()
                                        .entry("Move Down", None, move |_, cx| {
                                            down.update(cx, |multi_workspace, cx| {
                                                multi_workspace
                                                    .move_project_group_down(&down_key, cx)
                                            })
                                            .log_err();
                                        })
                                        .localize_last()
                                        .entry("Open in New Window", None, move |window, cx| {
                                            new_window
                                                .update(cx, |multi_workspace, cx| {
                                                    multi_workspace
                                                        .open_project_group_in_new_window(
                                                            &window_key,
                                                            window,
                                                            cx,
                                                        )
                                                        .detach_and_log_err(cx)
                                                })
                                                .log_err();
                                        })
                                        .localize_last()
                                        .separator()
                                        .entry("Close Project", None, move |window, cx| {
                                            multi_workspace
                                                .update(cx, |multi_workspace, cx| {
                                                    multi_workspace
                                                        .remove_project_group(&key, window, cx)
                                                        .detach_and_log_err(cx)
                                                })
                                                .log_err();
                                        })
                                        .localize_last()
                                    }))
                                }
                            })
                            .trigger(
                                IconButton::new(("project-options", index), IconName::Ellipsis)
                                    .icon_size(IconSize::Small)
                                    .aria_label(i18n::text("More Options", cx))
                                    .icon_color(Color::Muted)
                                    .tooltip(Tooltip::localized_text("More Options"))
                                    .width(ROW_BUTTON_SIZE)
                                    .render(window, cx)
                                    .height(ROW_BUTTON_SIZE.into()),
                            )
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.selection = Some(index);
                        this.open_group(key.clone(), false, window, cx);
                    }))
                    .into_any_element()
            }
            Entry::Terminal(SidebarTerminal {
                metadata, notified, ..
            }) => {
                let id = metadata.terminal_id;
                let active = self.visible_terminal_id == Some(id);
                let title = metadata.display_title();
                let icon = IconName::Terminal;
                #[cfg(windows)]
                let icon = terminal_agents::AgentMonitor::icon_for(id, cx).unwrap_or(icon);
                let icon = Icon::new(icon)
                    .size(IconSize::Small)
                    .color(if notified || active {
                        Color::Accent
                    } else {
                        Color::Muted
                    });
                let icon = IconWithIndicator::new(
                    icon,
                    notified.then(|| Indicator::dot().color(Color::Accent)),
                );
                let background = if selected {
                    colors.ghost_element_selected
                } else if active {
                    colors
                        .surface_background
                        .blend(colors.text_accent.opacity(0.08))
                } else {
                    colors.surface_background
                };
                let row = h_flex()
                    .id(("terminal", index))
                    .group("sidebar-terminal")
                    .role(gpui::Role::ListItem)
                    .aria_selected(active)
                    .aria_label(title.clone())
                    .cursor_pointer()
                    .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                        window.prevent_default()
                    })
                    .pl(if show_numbers { rems(2.) } else { rems(0.5) })
                    .pr(px(4.))
                    .py(px(1.))
                    .gap(px(3.))
                    .w_full()
                    .bg(background)
                    .border_l(px(3.))
                    .border_color(if active {
                        colors.text_accent
                    } else {
                        colors.border_transparent
                    })
                    .when(!selected && !active, |row| {
                        row.hover(|row| row.bg(colors.ghost_element_hover))
                    })
                    .child(
                        h_flex()
                            .flex_none()
                            .w(ROW_BUTTON_SIZE)
                            .justify_center()
                            .child(
                                div()
                                    .flex_none()
                                    .debug_selector(|| format!("sidebar-terminal-icon-{index}"))
                                    .child(icon),
                            ),
                    )
                    .child(
                        div()
                            .id(("terminal-title", index))
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .when(self.rename.is_none(), |label| {
                                let title = title.clone();
                                label.tooltip(move |_, cx| {
                                    if active {
                                        Tooltip::with_meta(
                                            title.clone(),
                                            None,
                                            i18n::text("Hide Terminal Panel", cx),
                                            cx,
                                        )
                                    } else {
                                        Tooltip::simple(title.clone(), cx)
                                    }
                                })
                            })
                            .child(self.render_terminal_title(id, title, active || selected, cx)),
                    )
                    .child(
                        IconButton::new(("close-terminal", index), IconName::Close)
                            .icon_size(IconSize::Small)
                            .aria_label(i18n::text("Close Terminal", cx))
                            .icon_color(Color::Muted)
                            .when(!selected, |button| {
                                button.visible_on_hover("sidebar-terminal")
                            })
                            .width(ROW_BUTTON_SIZE)
                            .tooltip(Tooltip::localized_text("Close Terminal"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.close_terminal(id, window, cx);
                                cx.stop_propagation();
                            }))
                            .render(window, cx)
                            .height(ROW_BUTTON_SIZE.into()),
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.click_terminal(id, window, cx)),
                    );
                let sidebar = cx.weak_entity();
                right_click_menu(("terminal-menu", index))
                    .trigger(move |_, _, _| row)
                    .menu(move |window, cx| {
                        let previous_focus = window.focused(cx);
                        let sidebar = sidebar.clone();
                        ContextMenu::build(window, cx, move |menu, _, _| {
                            let rename = move |window: &mut Window, cx: &mut App| {
                                sidebar
                                    .update(cx, |sidebar, cx| {
                                        sidebar.start_renaming_terminal(
                                            id,
                                            previous_focus.clone(),
                                            window,
                                            cx,
                                        )
                                    })
                                    .log_err();
                            };
                            menu.entry("Rename", Some(Box::new(RenameTerminal)), rename)
                                .localize_last()
                        })
                    })
                    .into_any_element()
            }
        }
    }

    fn render_terminal_title(
        &self,
        id: TerminalId,
        title: SharedString,
        highlighted: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        if let Some(rename) = &self.rename
            && rename.id == id
        {
            return div()
                .debug_selector(|| "sidebar-terminal-rename".to_string())
                .capture_action(
                    cx.listener(|this, _: &editor::actions::Newline, window, cx| {
                        this.finish_renaming_terminal(true, window, cx);
                        cx.stop_propagation();
                    }),
                )
                .capture_action(
                    cx.listener(|this, _: &editor::actions::Cancel, window, cx| {
                        this.finish_renaming_terminal(false, window, cx);
                        cx.stop_propagation();
                    }),
                )
                .on_action(cx.listener(|this, _: &menu::Confirm, window, cx| {
                    this.finish_renaming_terminal(true, window, cx);
                }))
                .on_action(cx.listener(|this, _: &menu::Cancel, window, cx| {
                    this.finish_renaming_terminal(false, window, cx);
                }))
                .child(rename.editor.clone())
                .into_any_element();
        }
        Label::new(title)
            .size(LabelSize::Small)
            .color(if highlighted {
                Color::Accent
            } else {
                Color::Muted
            })
            .line_clamp(2)
            .into_any_element()
    }

    fn has_filter_query(&self, cx: &App) -> bool {
        !self.filter_editor.read(cx).text(cx).is_empty()
    }
    fn reset_filter_editor_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter_editor
            .update(cx, |editor, cx| editor.set_text("", window, cx));
    }
    fn editor_confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.entries.is_empty() {
            self.activate_entry(self.selection.unwrap_or(0), window, cx);
        }
    }
    fn set_group_expanded(
        &mut self,
        key: &ProjectGroupKey,
        expanded: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(mw) = self.multi_workspace.upgrade() {
            mw.update(cx, |mw, cx| {
                if let Some(state) = mw.group_state_by_key_mut(key) {
                    state.expanded = expanded;
                    mw.serialize(cx);
                } else if expanded {
                    self.collapsed_transient_groups.remove(key);
                } else {
                    self.collapsed_transient_groups.insert(key.clone());
                }
            });
        }
    }
    fn render_sidebar_header(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_query = self.has_filter_query(cx);
        let sidebar_on_left = self.side(cx) == SidebarSide::Left;
        let sidebar_on_right = self.side(cx) == SidebarSide::Right;
        let not_fullscreen = !platform_title_bar::is_fullscreen(window);
        let traffic_lights = cfg!(target_os = "macos") && not_fullscreen && sidebar_on_left;
        let left_window_controls = !cfg!(target_os = "macos") && not_fullscreen && sidebar_on_left;
        let right_window_controls =
            !cfg!(target_os = "macos") && not_fullscreen && sidebar_on_right;
        let header_height = platform_title_bar_height(window);
        let left_controls = left_window_controls
            .then(|| Self::render_left_window_controls(window, cx))
            .flatten();
        let right_controls = right_window_controls
            .then(|| Self::render_right_window_controls(window, cx))
            .flatten();
        let controls_width = if traffic_lights {
            px(ui::utils::TRAFFIC_LIGHT_PADDING)
        } else if cfg!(target_os = "windows") && right_controls.is_some() {
            px(108.)
        } else if left_controls.is_some() || right_controls.is_some() {
            let count = cx.button_layout().map_or(0, |layout| {
                let buttons = if sidebar_on_left {
                    layout.left
                } else {
                    layout.right
                };
                buttons.iter().flatten().count()
            });
            window.rem_size() * (count as f32 * 2. + 0.75)
        } else {
            px(0.)
        };
        // Reserve room for the query even after the clear button appears.
        let min_search_width = px(160.).max(window.rem_size() * 10.);
        let separate_controls =
            controls_width > px(0.) && self.width - controls_width < min_search_width;
        let search_width = if separate_controls {
            self.width
        } else {
            self.width - controls_width
        };
        let compact_search = search_width < min_search_width;
        let filter_focused = self.filter_editor.focus_handle(cx).is_focused(window);
        let mut search_controls = Some(
            h_flex()
                .debug_selector(|| "workspace-sidebar-header".to_string())
                .flex_1()
                .min_w_0()
                .when_else(compact_search, |row| row.gap_px(), |row| row.gap_1())
                .child(self.render_sidebar_toggle_button(cx))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .id("sidebar-search")
                        .cursor_text()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.filter_editor.focus_handle(cx).focus(window, cx);
                        }))
                        .h(header_height - px(8.))
                        .when_else(
                            compact_search,
                            |field| field.px(px(2.)).gap(px(2.)),
                            |field| field.px_1p5().gap_1p5(),
                        )
                        .border_b_1()
                        .border_color(if filter_focused {
                            cx.theme().colors().text_accent
                        } else {
                            cx.theme().colors().border
                        })
                        .when(search_width >= sidebar_detail_width(window), |field| {
                            field.child(
                                Icon::new(IconName::MagnifyingGlass)
                                    .size(IconSize::XSmall)
                                    .color(Color::Muted),
                            )
                        })
                        .child(self.render_filter_input(cx))
                        .when(
                            search_width >= px(300.).max(window.rem_size() * 18.)
                                && self.selection.is_some()
                                && !filter_focused
                                && !has_query,
                            |this| this.child(KeyBinding::for_action(&FocusSidebarFilter, cx)),
                        )
                        .when(has_query, |this| {
                            this.child(
                                IconButton::new("clear_filter", IconName::Close)
                                    .icon_size(IconSize::XSmall)
                                    .aria_label(i18n::text("Clear Search", cx))
                                    .width(ROW_BUTTON_SIZE)
                                    .tooltip(Tooltip::localized_text("Clear Search"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.reset_filter_editor_text(window, cx);
                                        this.update_entries(cx);
                                    })),
                            )
                        }),
                )
                .child(self.render_recent_projects_button(cx)),
        );

        let header = h_flex()
            .h(header_height)
            .flex_none()
            .map(|header| match window.window_decorations() {
                Decorations::Client { .. } => apply_title_bar_insets(
                    header,
                    left_window_controls,
                    right_window_controls,
                    true,
                ),
                Decorations::Server => header.mt_px().pb_px(),
            })
            .children(left_controls)
            .map(|this| {
                if traffic_lights {
                    this.pl(px(ui::utils::TRAFFIC_LIGHT_PADDING))
                } else if !left_window_controls {
                    this.pl_1p5()
                } else {
                    this
                }
            })
            .when(!right_window_controls, |this| this.pr_1p5())
            .gap_1()
            .when(!separate_controls, |this| {
                this.when(traffic_lights, |this| {
                    this.child(Divider::vertical().color(ui::DividerColor::Border))
                })
                .children(search_controls.take())
            })
            .when(separate_controls, |this| this.child(div().flex_1()))
            .children(right_controls);
        v_flex()
            .flex_none()
            .bg(if window.is_window_active() {
                cx.theme().colors().title_bar_background
            } else {
                cx.theme().colors().title_bar_inactive_background
            })
            .child(header)
            .when_some(search_controls, |this, row| {
                this.child(
                    row.h(header_height)
                        .flex_none()
                        .w_full()
                        .px_1p5()
                        .border_b_1()
                        .border_color(cx.theme().colors().border),
                )
            })
    }
    fn render_left_window_controls(window: &Window, cx: &mut App) -> Option<AnyElement> {
        platform_title_bar::render_left_window_controls(
            cx.button_layout(),
            Box::new(CloseWindow),
            window,
        )
    }
    fn render_right_window_controls(window: &Window, cx: &mut App) -> Option<AnyElement> {
        platform_title_bar::render_right_window_controls(
            cx.button_layout(),
            Box::new(CloseWindow),
            window,
        )
    }
    fn render_sidebar_toggle_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let on_right = self.side(cx) == SidebarSide::Right;

        sidebar_side_context_menu("sidebar-toggle-menu", cx)
            .anchor(if on_right {
                gpui::Anchor::TopRight
            } else {
                gpui::Anchor::TopLeft
            })
            .attach(if on_right {
                gpui::Anchor::BottomRight
            } else {
                gpui::Anchor::BottomLeft
            })
            .trigger(move |_is_active, _window, cx| {
                let icon = if on_right {
                    IconName::ThreadsSidebarRightOpen
                } else {
                    IconName::ThreadsSidebarLeftOpen
                };
                IconButton::new("sidebar-close-toggle", icon)
                    .icon_size(IconSize::Small)
                    .width(ButtonSize::Default.rems())
                    .aria_label(i18n::text("Toggle Sidebar", cx))
                    .tab_index(0isize)
                    .tooltip(Tooltip::element(move |_window, cx| {
                        v_flex()
                            .gap_1()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .justify_between()
                                    .child(Label::localized("Toggle Sidebar"))
                                    .child(KeyBinding::for_action(&ToggleWorkspaceSidebar, cx)),
                            )
                            .child(
                                h_flex()
                                    .pt_1()
                                    .gap_2()
                                    .border_t_1()
                                    .border_color(cx.theme().colors().border_variant)
                                    .justify_between()
                                    .child(Label::localized("Focus Sidebar"))
                                    .child(KeyBinding::for_action(&FocusWorkspaceSidebar, cx)),
                            )
                            .into_any_element()
                    }))
                    .on_click(|_, window, cx| {
                        if let Some(multi_workspace) = window.root::<MultiWorkspace>().flatten() {
                            multi_workspace.update(cx, |multi_workspace, cx| {
                                multi_workspace.close_sidebar(window, cx);
                            });
                        }
                    })
            })
    }
    fn render_filter_input(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "sidebar-filter-input".to_string())
            .min_w_0()
            .flex_1()
            .capture_action(
                cx.listener(|this, _: &editor::actions::Newline, window, cx| {
                    this.editor_confirm(window, cx);
                }),
            )
            .child(self.filter_editor.clone())
    }
    fn render_recent_projects_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let multi_workspace = self.multi_workspace.upgrade();

        let workspace = multi_workspace
            .as_ref()
            .map(|mw| mw.read(cx).workspace().downgrade());

        let focus_handle = workspace
            .as_ref()
            .and_then(|ws| ws.upgrade())
            .map(|w| w.read(cx).focus_handle(cx))
            .unwrap_or_else(|| cx.focus_handle());

        let window_project_groups: Vec<ProjectGroupKey> = multi_workspace
            .as_ref()
            .map(|mw| mw.read(cx).project_group_keys())
            .unwrap_or_default();

        let popover_handle = self.recent_projects_popover_handle.clone();

        PopoverMenu::new("sidebar-recent-projects-menu")
            .with_handle(popover_handle)
            .menu(move |window, cx| {
                workspace.as_ref().map(|ws| {
                    SidebarRecentProjects::popover(
                        ws.clone(),
                        window_project_groups.clone(),
                        focus_handle.clone(),
                        window,
                        cx,
                    )
                })
            })
            .trigger_with_tooltip(
                IconButton::new("open-project", IconName::FolderAdd)
                    .icon_size(IconSize::Small)
                    .width(ButtonSize::Default.rems())
                    .aria_label(i18n::text("Add Project", cx))
                    .tab_index(0isize)
                    .selected_style(ButtonStyle::Tinted(TintColor::Accent)),
                Tooltip::localized_for_action_title("Add Project", &OpenRecent::default()),
            )
            .offset(gpui::Point {
                x: px(-2.0),
                y: px(2.0),
            })
            .anchor(gpui::Anchor::TopRight)
            .attach(gpui::Anchor::BottomRight)
    }
}
impl WorkspaceSidebar for Sidebar {
    fn new_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(multi_workspace) = self.multi_workspace.upgrade() {
            let workspace = multi_workspace.read(cx).workspace().clone();
            Self::create_terminal(workspace, window, cx);
        }
    }
    fn width(&self, _: &App) -> Pixels {
        self.width
    }
    fn set_width(&mut self, width: Option<Pixels>, cx: &mut Context<Self>) {
        self.width_set_by_user = width.is_some();
        self.width = width
            .unwrap_or_else(|| WorkspaceSidebarSettings::get_global(cx).default_width)
            .clamp(px(200.0), px(800.0));
        cx.emit(workspace::SidebarEvent::SerializeNeeded);
        cx.notify();
    }
    fn has_notifications(&self, _: &App) -> bool {
        self.entries
            .iter()
            .any(|entry| matches!(entry, Entry::Terminal(terminal) if terminal.notified))
    }
    fn side(&self, cx: &App) -> SidebarSide {
        WorkspaceSidebarSettings::get_global(cx).side()
    }
    fn prepare_for_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.selection = None;
        self.filter_editor.focus_handle(cx).focus(window, cx);
    }
    fn toggle_terminal_switcher(
        &mut self,
        select_last: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(switcher) = &self.switcher {
            switcher.update(cx, |switcher, cx| switcher.cycle(select_last, cx));
            return;
        }
        let Some(multi_workspace) = self.multi_workspace.upgrade() else {
            return;
        };
        let current = multi_workspace.read(cx).workspace();
        let active_terminal = current
            .read(cx)
            .panel::<WorkspaceTerminalPanel>(cx)
            .and_then(|panel| panel.read(cx).active_terminal_id());
        self.update_entries(cx);
        let mut entries: Vec<_> = self
            .terminals
            .iter()
            .map(|terminal| terminal.metadata.clone())
            .collect();
        entries.sort_by_key(|metadata| {
            (
                Some(metadata.terminal_id) != active_terminal,
                self.terminal_history
                    .iter()
                    .position(|id| *id == metadata.terminal_id)
                    .unwrap_or(usize::MAX),
                std::cmp::Reverse(metadata.created_at),
            )
        });
        if entries.is_empty() {
            return;
        }
        let previous_focus = window.focused(cx);
        let switcher = cx.new(|cx| TerminalSwitcher::new(entries, select_last, window, cx));
        self.switcher_subscription =
            Some(
                cx.subscribe_in(&switcher, window, move |this, _, event, window, cx| {
                    this.switcher.take();
                    this.switcher_subscription.take();
                    if let Some(multi_workspace) = this.multi_workspace.upgrade() {
                        multi_workspace.update(cx, |multi_workspace, cx| {
                            multi_workspace.set_sidebar_overlay(None, cx)
                        });
                    }
                    match event {
                        TerminalSwitcherEvent::Confirmed(id) => {
                            this.update_entries(cx);
                            if let Some(terminal) = this.terminal_by_id(*id).cloned() {
                                this.open_sidebar_terminal(terminal, window, cx);
                            }
                        }
                        TerminalSwitcherEvent::Dismissed => {
                            if let Some(focus) = &previous_focus {
                                focus.focus(window, cx);
                            }
                        }
                    }
                }),
            );
        multi_workspace.update(cx, |multi_workspace, cx| {
            multi_workspace.set_sidebar_overlay(Some(switcher.clone().into()), cx)
        });
        switcher.focus_handle(cx).focus(window, cx);
        self.switcher = Some(switcher);
    }
    fn cycle_project(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.cycle(true, forward, window, cx);
    }
    fn cycle_terminal(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.cycle(false, forward, window, cx);
    }
    fn serialized_state(&self, _: &App) -> Option<String> {
        serde_json::to_string(&SerializedSidebar {
            width: self.width_set_by_user.then(|| self.width.into()),
            width_set_by_user: self.width_set_by_user,
        })
        .log_err()
    }
    fn restore_serialized_state(&mut self, state: &str, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(saved) = serde_json::from_str::<SerializedSidebar>(state).log_err()
            && let Some(width) = saved
                .width
                .filter(|width| saved.width_set_by_user || *width != 300.0)
        {
            self.width = px(width).clamp(px(200.0), px(800.0));
            self.width_set_by_user = true;
        }
        cx.notify();
    }
}
impl EventEmitter<workspace::SidebarEvent> for Sidebar {}
impl Focusable for Sidebar {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row_font = (window.text_style().font(), window.rem_size());
        if self.row_font.as_ref() != Some(&row_font) {
            self.row_font = Some(row_font);
            self.list_state.remeasure();
        }
        v_flex()
            .id("workspace-sidebar")
            .key_context("WorkspaceSidebar")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(cx.theme().colors().panel_background)
            .when_else(
                self.side(cx) == SidebarSide::Left,
                |sidebar| sidebar.border_r_1(),
                |sidebar| sidebar.border_l_1(),
            )
            .border_color(cx.theme().colors().border)
            .on_action(cx.listener(Self::new_terminal_in_group))
            .on_action(cx.listener(|this, _: &RenameTerminal, window, cx| {
                if let Some(id) = this.selected_terminal_id() {
                    this.start_renaming_terminal(id, window.focused(cx), window, cx);
                }
            }))
            .on_action(cx.listener(
                |this, _: &terminal_view::workspace_terminal_panel::CloseTerminal, window, cx| {
                    this.close_selected_terminal(window, cx)
                },
            ))
            .on_action(cx.listener(|this, _: &menu::SelectFirst, _, cx| {
                this.selection = (!this.entries.is_empty()).then_some(0);
                this.reveal_entry(0);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &menu::SelectLast, _, cx| {
                this.selection = this.entries.len().checked_sub(1);
                if let Some(index) = this.selection {
                    this.reveal_entry(index);
                }
                cx.notify();
            }))
            .on_action(
                cx.listener(|this, _: &menu::SelectChild, _, cx| this.expand_selected(true, cx)),
            )
            .on_action(
                cx.listener(|this, _: &menu::SelectParent, _, cx| this.expand_selected(false, cx)),
            )
            .on_action(cx.listener(|this, _: &menu::Cancel, window, cx| {
                if this.has_filter_query(cx) {
                    this.reset_filter_editor_text(window, cx);
                } else if let Some(mw) = this.multi_workspace.upgrade() {
                    mw.read(cx).workspace().focus_handle(cx).focus(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &FocusSidebarFilter, window, cx| {
                this.filter_editor.focus_handle(cx).focus(window, cx)
            }))
            .on_action(cx.listener(|this, _: &menu::SelectNext, window, cx| {
                this.move_selection(true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &menu::SelectPrevious, window, cx| {
                this.move_selection(false, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &menu::Confirm, window, cx| this.editor_confirm(window, cx)),
            )
            .child(self.render_sidebar_header(window, cx))
            .child(
                div().flex_1().overflow_hidden().child(
                    gpui::list(
                        self.list_state.clone(),
                        cx.processor(|this, index, window, cx| {
                            this.render_entry(index, window, cx)
                        }),
                    )
                    .size_full(),
                ),
            )
    }
}
fn connect_remote(
    modal_workspace: Entity<Workspace>,
    connection_options: RemoteConnectionOptions,
    window: &mut Window,
    cx: &mut Context<MultiWorkspace>,
) -> gpui::Task<anyhow::Result<Option<Entity<remote::RemoteClient>>>> {
    remote_connection::connect_with_modal(&modal_workspace, connection_options, window, cx)
}
