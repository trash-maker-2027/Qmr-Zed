mod application_menu;
pub mod collab;
mod onboarding_banner;
mod title_bar_settings;
mod update_version;

use crate::application_menu::ApplicationMenu;

use arrayvec::ArrayVec;
use path::PathStyle;
pub use platform_title_bar::{
    self, DraggedWindowTab, MergeAllWindows, MoveTabToNewWindow, PlatformTitleBar,
    ShowNextWindowTab, ShowPreviousWindowTab,
};
use project::repo_identity_path;

#[cfg(not(target_os = "macos"))]
use crate::application_menu::{
    ActivateDirection, ActivateMenuLeft, ActivateMenuRight, OpenApplicationMenu,
};

use auto_update::AutoUpdateStatus;
use call::ActiveCall;
use client::{Client, UserStore};

use gpui::{
    Action, Anchor, AnyElement, App, Context, Element, Entity, Focusable, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Render, ScrollHandle, StatefulInteractiveElement,
    Styled, Subscription, TaskExt, WeakEntity, Window, actions, canvas, div, fill,
    linear_color_stop, linear_gradient,
};
use onboarding_banner::OnboardingBanner;
use project::{Project, git_store::GitStoreEvent, trusted_worktrees::TrustedWorktrees};
use remote::RemoteConnectionOptions;
use settings::Settings as _;

use std::{cell::Cell, sync::Arc};
use theme::ActiveTheme;
use title_bar_settings::TitleBarSettings;
use ui::{
    ButtonLike, ContextMenu, IconWithIndicator, Indicator, PopoverMenu, PopoverMenuHandle,
    TintColor, Tooltip, prelude::*,
};
use update_version::UpdateVersion;
use util::ResultExt;
use workspace::{
    MultiWorkspace, SidebarSide, ToggleWorkspaceSidebar, ToggleWorktreeSecurity, Workspace,
    notifications::NotifyResultExt, sidebar_side_context_menu,
};

use zed_actions::OpenRemote;

pub use onboarding_banner::restore_banner;

const MAX_PROJECT_NAME_LENGTH: usize = 40;
const SCROLL_FADE_WIDTH: Pixels = px(20.);
actions!(
    collab,
    [
        /// Toggles the user menu dropdown.
        ToggleUserMenu,
        /// Toggles the project menu dropdown.
        ToggleProjectMenu,
        /// Switches to a different git branch.
        SwitchBranch,
        /// A debug action to simulate an update being available to test the update banner UI.
        SimulateUpdateAvailable
    ]
);

pub fn init(cx: &mut App) {
    platform_title_bar::PlatformTitleBar::init(cx);

    cx.observe_new(|workspace: &mut Workspace, window, cx| {
        let Some(window) = window else {
            return;
        };
        let multi_workspace = workspace.multi_workspace().cloned();
        let item = cx.new(|cx| TitleBar::new("title-bar", workspace, multi_workspace, window, cx));
        workspace.set_titlebar_item(item.into(), window, cx);

        workspace.register_action(|workspace, _: &SimulateUpdateAvailable, _window, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    titlebar.toggle_update_simulation(cx);
                });
            }
        });

        #[cfg(not(target_os = "macos"))]
        workspace.register_action(|workspace, action: &OpenApplicationMenu, _, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    if let Some(ref menu) = titlebar.application_menu {
                        menu.update(cx, |menu, cx| menu.open_menu(action, cx));
                    }
                });
            }
        });

        #[cfg(not(target_os = "macos"))]
        workspace.register_action(|workspace, _: &ActivateMenuRight, _, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    if let Some(ref menu) = titlebar.application_menu {
                        menu.update(cx, |menu, cx| {
                            menu.navigate_menus_in_direction(ActivateDirection::Right, cx)
                        });
                    }
                });
            }
        });

        #[cfg(not(target_os = "macos"))]
        workspace.register_action(|workspace, _: &ActivateMenuLeft, _, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    if let Some(ref menu) = titlebar.application_menu {
                        menu.update(cx, |menu, cx| {
                            menu.navigate_menus_in_direction(ActivateDirection::Left, cx)
                        });
                    }
                });
            }
        });
    })
    .detach();
}

pub struct TitleBar {
    platform_titlebar: Entity<PlatformTitleBar>,
    project: Entity<Project>,
    user_store: Entity<UserStore>,
    client: Arc<Client>,
    workspace: WeakEntity<Workspace>,
    multi_workspace: Option<WeakEntity<MultiWorkspace>>,
    application_menu: Option<Entity<ApplicationMenu>>,
    items_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
    banner: Option<Entity<OnboardingBanner>>,
    update_version: Entity<UpdateVersion>,
    screen_share_popover_handle: PopoverMenuHandle<ContextMenu>,
    _diagnostics_subscription: Option<gpui::Subscription>,
}

struct TitleBarItemFocus {
    handle: gpui::FocusHandle,
    was_focused: Cell<bool>,
    bounds: Cell<gpui::Bounds<Pixels>>,
}

impl TitleBarItemFocus {
    fn reveal(&self, scroll: &ScrollHandle) {
        let bounds = self.bounds.get();
        let viewport = scroll.bounds();
        let margin =
            SCROLL_FADE_WIDTH.min((viewport.size.width - bounds.size.width).max(px(0.)) / 2.);
        let delta = if bounds.left() < viewport.left() + margin
            || bounds.size.width > viewport.size.width
        {
            viewport.left() + margin - bounds.left()
        } else if bounds.right() > viewport.right() - margin {
            viewport.right() - margin - bounds.right()
        } else {
            return;
        };
        let mut offset = scroll.offset();
        offset.x = (offset.x + delta).clamp(-scroll.max_offset().x, px(0.));
        scroll.set_offset(offset);
    }
}

fn scrollable_item(
    id: impl Into<ElementId>,
    scroll: &ScrollHandle,
    active_menu: Option<&ElementId>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<Div> {
    let id = id.into();
    let state = window.use_keyed_state(id.clone(), cx, |_, cx| TitleBarItemFocus {
        handle: cx.focus_handle(),
        was_focused: Cell::new(false),
        bounds: Cell::default(),
    });
    let item = state.read(cx);
    // Switching menus briefly restores the previous focus. Keep the target button in view
    // instead of scrolling back to that control while the new popover takes focus.
    let focused = scroll.max_offset().x > px(0.)
        && window.last_input_was_keyboard()
        && match active_menu {
            Some(menu) => menu == &id,
            None => item.handle.contains_focused(window, cx),
        };
    let was_focused = item.was_focused.replace(focused);
    if focused && !was_focused {
        item.reveal(scroll);
    }
    div()
        .track_focus(&item.handle)
        .on_children_prepainted(move |children, _, cx| {
            if let Some(bounds) = children.first() {
                state.read(cx).bounds.set(*bounds);
            }
        })
        .id(id)
}

impl Render for TitleBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.multi_workspace.is_none() {
            if let Some(mw) = self
                .workspace
                .upgrade()
                .and_then(|ws| ws.read(cx).multi_workspace().cloned())
            {
                self.multi_workspace = Some(mw.clone());
                if let Some(multi_workspace) = mw.upgrade() {
                    self._subscriptions
                        .push(cx.observe(&multi_workspace, |_, _, cx| cx.notify()));
                }
                self.platform_titlebar.update(cx, |titlebar, _cx| {
                    titlebar.set_multi_workspace(mw);
                });
            }
        }

        let title_bar_settings = *TitleBarSettings::get_global(cx);
        let button_layout = title_bar_settings.button_layout;
        let mut children = <ArrayVec<_, 5>>::new();

        let mut project_name = None;
        if let Some(worktree) = self.effective_active_worktree(cx) {
            let path_style = worktree.read(cx).path_style();
            let repository = self.get_repository_for_worktree(&worktree, path_style, cx);
            let worktree_abs_path = worktree.read(cx).abs_path();
            project_name = worktree
                .read(cx)
                .root_name()
                .file_name()
                .map(|name| SharedString::from(name.to_string()));
            if let Some(repo) = &repository {
                let repo = repo.read(cx);
                let identity = repo_identity_path(&repo.common_dir_abs_path, path_style);
                let display_name =
                    if path_style.extension(identity) == Some(std::ffi::OsStr::new("git")) {
                        path_style.file_stem(identity)
                    } else {
                        path_style.file_name(identity)
                    };

                if let Some(repo_name) = display_name.and_then(|n| n.to_str()) {
                    let visible_worktrees_in_repo =
                        self.visible_worktrees_in_repository(repo, path_style, cx);
                    let name = if visible_worktrees_in_repo == 1 {
                        if let Ok(relative) = path_style
                            .strip_prefix(&worktree_abs_path, &*repo.work_directory_abs_path)
                        {
                            if relative.as_os_str().is_empty() {
                                repo_name.to_string()
                            } else {
                                format!(
                                    "{}{}{}",
                                    repo_name,
                                    path_style.primary_separator(),
                                    relative.display()
                                )
                            }
                        } else {
                            repo_name.to_string()
                        }
                    } else {
                        repo_name.to_string()
                    };
                    project_name = Some(SharedString::from(name));
                }
            }
        }

        let active_menu = self
            .application_menu
            .as_ref()
            .and_then(|menu| menu.read(cx).active_item_id());
        let item = |id: &'static str, window: &mut Window, cx: &mut App| {
            scrollable_item(id, &self.items_scroll, active_menu.as_ref(), window, cx)
        };
        children.push(
            h_flex()
                .id("title-bar-items")
                .min_w_0()
                .mr_2()
                .overflow_x_scroll()
                .track_scroll(&self.items_scroll)
                .h_full()
                .gap_0p5()
                .children(
                    self.render_sidebar_toggle(SidebarSide::Left, cx)
                        .map(|toggle| item("sidebar-toggle-item", window, cx).child(toggle)),
                )
                .children(self.application_menu.clone())
                .children(self.render_restricted_mode(cx))
                .when(title_bar_settings.show_project_items, |title_bar| {
                    title_bar
                        .children(
                            self.render_project_host(cx)
                                .map(|host| item("project-host-item", window, cx).child(host)),
                        )
                        .child(
                            item("project-name-item", window, cx).child(self.render_project_name(
                                project_name,
                                window,
                                cx,
                            )),
                        )
                })
                .child(self.render_scroll_fades(window, cx))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .into_any_element(),
        );

        if title_bar_settings.show_onboarding_banner {
            if let Some(banner) = &self.banner {
                children.push(banner.clone().into_any_element())
            }
        }

        children.push(
            h_flex()
                .flex_none()
                .pr_1()
                .gap_1()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .children(
                    self.workspace
                        .upgrade()
                        .map(|workspace| workspace.read(cx).tools().clone()),
                )
                .child(self.update_version.clone())
                .when(TitleBarSettings::get_global(cx).show_user_menu, |this| {
                    this.child(self.render_user_menu_button(cx))
                })
                .children(self.render_sidebar_toggle(SidebarSide::Right, cx))
                .into_any_element(),
        );

        self.platform_titlebar.update(cx, |this, _| {
            this.set_button_layout(button_layout);
            this.set_children(children);
        });
        self.platform_titlebar.clone().into_any_element()
    }
}

impl TitleBar {
    pub fn new(
        id: impl Into<ElementId>,
        workspace: &Workspace,
        multi_workspace: Option<WeakEntity<MultiWorkspace>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let project = workspace.project().clone();
        let git_store = project.read(cx).git_store().clone();
        let user_store = workspace.app_state().user_store.clone();
        let client = workspace.app_state().client.clone();
        let active_call = ActiveCall::global(cx);

        let items_scroll = ScrollHandle::new();
        let application_menu = (PlatformStyle::platform() != PlatformStyle::Mac
            || option_env!("ZED_USE_CROSS_PLATFORM_MENU").is_some())
        .then(|| cx.new(|cx| ApplicationMenu::new(items_scroll.clone(), cx)));

        let mut subscriptions = Vec::new();
        if let Some(multi_workspace) = multi_workspace.as_ref().and_then(WeakEntity::upgrade) {
            subscriptions.push(cx.observe(&multi_workspace, |_, _, cx| cx.notify()));
        }
        subscriptions.push(
            cx.observe(&workspace.weak_handle().upgrade().unwrap(), |_, _, cx| {
                cx.notify()
            }),
        );

        subscriptions.push(cx.observe(&active_call, |this, _, cx| this.active_call_changed(cx)));
        subscriptions.push(
            cx.subscribe(&git_store, move |_, _, event, cx| match event {
                GitStoreEvent::ActiveRepositoryChanged(_)
                | GitStoreEvent::RepositoryUpdated(_, _, true) => {
                    cx.notify();
                }
                _ => {}
            }),
        );
        subscriptions.push(cx.observe(&user_store, |_a, _, cx| cx.notify()));
        subscriptions.push(cx.observe_button_layout_changed(window, |_, _, cx| cx.notify()));
        subscriptions.push(cx.observe_global::<settings::SettingsStore>(|_, cx| cx.notify()));
        if let Some(trusted_worktrees) = TrustedWorktrees::try_get_global(cx) {
            subscriptions.push(cx.subscribe(&trusted_worktrees, |_, _, _, cx| {
                cx.notify();
            }));
        }

        let update_version = cx.new(|cx| UpdateVersion::new(cx));
        let platform_titlebar = cx.new(|cx| {
            let mut titlebar = PlatformTitleBar::new(id, cx);
            if let Some(mw) = multi_workspace.clone() {
                titlebar = titlebar.with_multi_workspace(mw);
            }
            titlebar
        });

        let banner = None;

        let mut this = Self {
            platform_titlebar,
            application_menu,
            items_scroll,
            workspace: workspace.weak_handle(),
            multi_workspace,
            project,
            user_store,
            client,
            _subscriptions: subscriptions,
            banner,
            update_version,
            screen_share_popover_handle: PopoverMenuHandle::default(),
            _diagnostics_subscription: None,
        };

        this.observe_diagnostics(cx);

        this
    }

    fn render_scroll_fades(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scroll = self.items_scroll.clone();
        let background = self
            .platform_titlebar
            .update(cx, |bar, cx| bar.title_bar_color(window, cx));
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let bounds = scroll.bounds();
                let offset = -scroll.offset().x;
                for (right, overflow) in [(false, offset), (true, scroll.max_offset().x - offset)] {
                    if overflow <= px(0.) {
                        continue;
                    }
                    let mut edge = bounds;
                    edge.size.width = SCROLL_FADE_WIDTH.min(bounds.size.width / 2.).min(overflow);
                    if right {
                        edge.origin.x = bounds.right() - edge.size.width;
                    }
                    window.paint_quad(fill(
                        edge,
                        linear_gradient(
                            if right { 90. } else { 270. },
                            linear_color_stop(background.opacity(0.), 0.),
                            linear_color_stop(background, 1.),
                        ),
                    ));
                }
            },
        )
        .absolute()
        .size_full()
    }

    fn render_sidebar_toggle(
        &self,
        side: SidebarSide,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let multi_workspace = self.multi_workspace.as_ref()?.upgrade()?;
        let multi_workspace = multi_workspace.read(cx);
        if !multi_workspace.multi_workspace_enabled(cx)
            || multi_workspace.sidebar_open()
            || multi_workspace.sidebar_side(cx) != side
        {
            return None;
        }
        let on_right = side == SidebarSide::Right;
        let has_notifications = multi_workspace.sidebar_has_notifications(cx);
        let indicator_border = cx.theme().colors().title_bar_background;

        Some(
            sidebar_side_context_menu("sidebar-titlebar-toggle-menu", cx)
                .anchor(if on_right {
                    Anchor::TopRight
                } else {
                    Anchor::TopLeft
                })
                .attach(if on_right {
                    Anchor::BottomRight
                } else {
                    Anchor::BottomLeft
                })
                .trigger(move |_, _, cx| {
                    IconButton::new(
                        "toggle-workspace-sidebar",
                        if on_right {
                            IconName::ThreadsSidebarRightClosed
                        } else {
                            IconName::ThreadsSidebarLeftClosed
                        },
                    )
                    .icon_size(IconSize::Medium)
                    .size(ButtonSize::Medium)
                    .width(px(28.0))
                    .tab_index(0isize)
                    .aria_label(i18n::text("Toggle Sidebar", cx))
                    .when(has_notifications, |this| {
                        this.indicator(Indicator::dot().color(Color::Accent))
                            .indicator_border_color(Some(indicator_border))
                    })
                    .tooltip(|_, cx| {
                        Tooltip::localized_for_action("Toggle Sidebar", &ToggleWorkspaceSidebar, cx)
                    })
                    .on_click(|_, window, cx| {
                        if let Some(multi_workspace) = window.root::<MultiWorkspace>().flatten() {
                            multi_workspace.update(cx, |multi_workspace, cx| {
                                multi_workspace.toggle_sidebar(window, cx);
                            });
                        }
                    })
                })
                .into_any_element(),
        )
    }

    fn worktree_count(&self, cx: &App) -> usize {
        self.project.read(cx).visible_worktrees(cx).count()
    }

    fn toggle_update_simulation(&mut self, cx: &mut Context<Self>) {
        self.update_version
            .update(cx, |banner, cx| banner.update_simulation(cx));
        cx.notify();
    }

    /// Returns the worktree to display in the title bar.
    /// - Prefer the worktree owning the project's active repository
    /// - Fall back to the first visible worktree
    pub fn effective_active_worktree(&self, cx: &App) -> Option<Entity<project::Worktree>> {
        let project = self.project.read(cx);

        if let Some(repo) = project.active_repository(cx) {
            let repo = repo.read(cx);
            let repo_path = &repo.work_directory_abs_path;

            for worktree in project.visible_worktrees(cx) {
                let worktree_path = worktree.read(cx).abs_path();
                if worktree_path == *repo_path || worktree_path.starts_with(repo_path.as_ref()) {
                    return Some(worktree);
                }
            }
        }

        project.visible_worktrees(cx).next()
    }

    fn get_repository_for_worktree(
        &self,
        worktree: &Entity<project::Worktree>,
        path_style: PathStyle,
        cx: &App,
    ) -> Option<Entity<project::git_store::Repository>> {
        let project = self.project.read(cx);
        let git_store = project.git_store().read(cx);
        let worktree_path = worktree.read(cx).abs_path();

        git_store
            .repositories()
            .values()
            .filter(|repo| {
                let repo_path = &repo.read(cx).work_directory_abs_path;
                worktree_path == *repo_path
                    || path_style.starts_with(&worktree_path, repo_path.as_ref())
            })
            .max_by_key(|repo| repo.read(cx).work_directory_abs_path.as_os_str().len())
            .cloned()
    }

    fn visible_worktrees_in_repository(
        &self,
        repository: &project::git_store::Repository,
        path_style: PathStyle,
        cx: &App,
    ) -> usize {
        let repo_path = &repository.work_directory_abs_path;
        self.project
            .read(cx)
            .visible_worktrees(cx)
            .filter(|worktree| {
                let worktree_path = worktree.read(cx).abs_path();
                worktree_path == *repo_path
                    || path_style.starts_with(&worktree_path, repo_path.as_ref())
            })
            .count()
    }

    fn render_remote_project_connection(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let workspace = self.workspace.clone();

        let options = self.project.read(cx).remote_connection_options(cx)?;
        let host: SharedString = options.display_name().into();

        let (nickname, tooltip_title, icon) = match options {
            RemoteConnectionOptions::Ssh(options) => (
                options.nickname.map(|nick| nick.into()),
                "Remote Project",
                IconName::Server,
            ),
            RemoteConnectionOptions::Wsl(_) => (None, "Remote Project", IconName::Linux),
            RemoteConnectionOptions::Docker(_dev_container_connection) => {
                (None, "Dev Container", IconName::Box)
            }
            #[cfg(any(test, feature = "test-support"))]
            RemoteConnectionOptions::Mock(_) => (None, "Mock Remote Project", IconName::Server),
        };

        let nickname = nickname.unwrap_or_else(|| host.clone());

        let (indicator_color, meta) = match self.project.read(cx).remote_connection_state(cx)? {
            remote::ConnectionState::Connecting => (Color::Info, format!("Connecting to: {host}")),
            remote::ConnectionState::Connected => (Color::Success, format!("Connected to: {host}")),
            remote::ConnectionState::HeartbeatMissed => (
                Color::Warning,
                format!("Connection attempt to {host} missed. Retrying..."),
            ),
            remote::ConnectionState::Reconnecting => (
                Color::Warning,
                format!("Lost connection to {host}. Reconnecting..."),
            ),
            remote::ConnectionState::Disconnected => {
                (Color::Error, format!("Disconnected from {host}"))
            }
        };

        let icon_color = match self.project.read(cx).remote_connection_state(cx)? {
            remote::ConnectionState::Connecting => Color::Info,
            remote::ConnectionState::Connected => Color::Default,
            remote::ConnectionState::HeartbeatMissed => Color::Warning,
            remote::ConnectionState::Reconnecting => Color::Warning,
            remote::ConnectionState::Disconnected => Color::Error,
        };

        let meta = SharedString::from(meta);

        Some(
            PopoverMenu::new("remote-project-menu")
                .menu(move |window, cx| {
                    let workspace_entity = workspace.upgrade()?;
                    let fs = workspace_entity.read(cx).project().read(cx).fs().clone();
                    Some(recent_projects::RemoteServerProjects::popover(
                        fs,
                        workspace.clone(),
                        None,
                        window,
                        cx,
                    ))
                })
                .trigger_with_tooltip(
                    ButtonLike::new("remote_project")
                        .selected_style(ButtonStyle::Tinted(TintColor::Accent))
                        .child(
                            h_flex()
                                .gap_2()
                                .max_w_32()
                                .child(
                                    IconWithIndicator::new(
                                        Icon::new(icon).size(IconSize::Small).color(icon_color),
                                        Some(Indicator::dot().color(indicator_color)),
                                    )
                                    .indicator_border_color(Some(
                                        cx.theme().colors().title_bar_background,
                                    ))
                                    .into_any_element(),
                                )
                                .child(Label::new(nickname).size(LabelSize::Small).truncate()),
                        ),
                    move |_window, cx| {
                        Tooltip::with_meta(
                            tooltip_title,
                            Some(&OpenRemote::default()),
                            meta.clone(),
                            cx,
                        )
                    },
                )
                .anchor(gpui::Anchor::TopLeft)
                .into_any_element(),
        )
    }

    pub fn render_restricted_mode(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let has_restricted_worktrees =
            TrustedWorktrees::has_restricted_worktrees(&self.project.read(cx).worktree_store(), cx);
        if !has_restricted_worktrees {
            return None;
        }

        let button = Button::localized("restricted_mode_trigger", "Restricted Mode")
            .style(ButtonStyle::Tinted(TintColor::Warning))
            .label_size(LabelSize::Small)
            .color(Color::Warning)
            .start_icon(
                Icon::new(IconName::Warning)
                    .size(IconSize::Small)
                    .color(Color::Warning),
            )
            .tooltip(|_, cx| {
                Tooltip::with_meta(
                    "You're in Restricted Mode",
                    Some(&ToggleWorktreeSecurity),
                    "Mark this project as trusted and unlock all features",
                    cx,
                )
            })
            .on_click({
                cx.listener(move |this, _, window, cx| {
                    this.workspace
                        .update(cx, |workspace, cx| {
                            workspace.show_worktree_trust_security_modal(true, window, cx)
                        })
                        .log_err();
                })
            });

        if ui::utils::MACOS_SDK_26_OR_LATER {
            // Make up for Tahoe's traffic light buttons having less spacing around them
            Some(div().child(button).ml_0p5().into_any_element())
        } else {
            Some(button.into_any_element())
        }
    }

    pub fn render_project_host(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.project.read(cx).is_via_remote_server() {
            return self.render_remote_project_connection(cx);
        }

        if self.project.read(cx).is_disconnected(cx) {
            return Some(
                Button::localized("disconnected", "Disconnected")
                    .disabled(true)
                    .color(Color::Disabled)
                    .label_size(LabelSize::Small)
                    .into_any_element(),
            );
        }

        let host = self.project.read(cx).host()?;
        let host_user = self.user_store.read(cx).get_cached_user(host.user_id)?;
        let participant_index = self
            .user_store
            .read(cx)
            .participant_indices()
            .get(&host_user.legacy_id)?;

        Some(
            Button::new("project_owner_trigger", host_user.username.clone())
                .color(Color::Player(participant_index.0))
                .label_size(LabelSize::Small)
                .tab_index(0isize)
                .tooltip(move |_, cx| {
                    let tooltip_title = format!(
                        "{} is sharing this project. Click to follow.",
                        host_user.username
                    );

                    Tooltip::with_meta(tooltip_title, None, "Click to Follow", cx)
                })
                .on_click({
                    let host_peer_id = host.peer_id;
                    cx.listener(move |this, _, window, cx| {
                        this.workspace
                            .update(cx, |workspace, cx| {
                                workspace.follow(host_peer_id, window, cx);
                            })
                            .log_err();
                    })
                })
                .into_any_element(),
        )
    }

    fn render_project_name(
        &self,
        name: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let workspace = self.workspace.clone();

        let is_project_selected = name.is_some();

        let display_name = if let Some(ref name) = name {
            util::truncate_and_trailoff(name, MAX_PROJECT_NAME_LENGTH)
        } else {
            "Open Recent Project".to_string()
        };

        let is_sidebar_open = self
            .multi_workspace
            .as_ref()
            .and_then(|mw| mw.upgrade())
            .map(|mw| mw.read(cx).sidebar_open())
            .unwrap_or(false)
            && PlatformTitleBar::is_multi_workspace_enabled(cx);

        let is_terminal_list_view_active = self
            .multi_workspace
            .as_ref()
            .and_then(|mw| mw.upgrade())
            .map(|mw| mw.read(cx).is_terminal_list_view_active(cx))
            .unwrap_or(false);

        let menu_id = if is_sidebar_open && is_terminal_list_view_active {
            "sidebar-title-recent-projects-menu"
        } else {
            "recent-projects-menu"
        };

        let focus_handle = workspace
            .upgrade()
            .map(|w| w.read(cx).focus_handle(cx))
            .unwrap_or_else(|| cx.focus_handle());

        let window_project_groups: Vec<_> = self
            .multi_workspace
            .as_ref()
            .and_then(|mw| mw.upgrade())
            .map(|mw| mw.read(cx).project_group_keys())
            .unwrap_or_default();

        PopoverMenu::new(menu_id)
            .menu(move |window, cx| {
                Some(recent_projects::RecentProjects::popover(
                    workspace.clone(),
                    window_project_groups.clone(),
                    None,
                    focus_handle.clone(),
                    window,
                    cx,
                ))
            })
            .trigger_with_tooltip(
                Button::new("project_name_trigger", display_name)
                    .label_size(TitleBarSettings::get_global(cx).label_size(window))
                    .tab_index(0isize)
                    .when(self.worktree_count(cx) > 1, |this| {
                        this.end_icon(
                            Icon::new(IconName::ChevronDown)
                                .size(IconSize::XSmall)
                                .color(Color::Muted),
                        )
                    })
                    .selected_style(ButtonStyle::Tinted(TintColor::Accent))
                    .when(!is_project_selected, |s| s.color(Color::Muted)),
                move |_window, cx| {
                    Tooltip::localized_for_action(
                        "Recent Projects",
                        &zed_actions::OpenRecent::default(),
                        cx,
                    )
                },
            )
            .anchor(gpui::Anchor::TopLeft)
            .into_any_element()
    }

    fn active_call_changed(&mut self, cx: &mut Context<Self>) {
        self.observe_diagnostics(cx);
        cx.notify();
    }

    fn observe_diagnostics(&mut self, cx: &mut Context<Self>) {
        let diagnostics = ActiveCall::global(cx)
            .read(cx)
            .room()
            .and_then(|room| room.read(cx).diagnostics().cloned());

        if let Some(diagnostics) = diagnostics {
            self._diagnostics_subscription = Some(cx.observe(&diagnostics, |_, _, cx| cx.notify()));
        } else {
            self._diagnostics_subscription = None;
        }
    }

    #[allow(dead_code)]
    fn share_project(&mut self, cx: &mut Context<Self>) {
        let active_call = ActiveCall::global(cx);
        let project = self.project.clone();
        active_call
            .update(cx, |call, cx| call.share_project(project, cx))
            .detach_and_log_err(cx);
    }

    #[allow(dead_code)]
    fn unshare_project(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let active_call = ActiveCall::global(cx);
        let project = self.project.clone();
        active_call
            .update(cx, |call, cx| call.unshare_project(project, cx))
            .log_err();
    }

    #[allow(dead_code)]
    fn render_connection_status(
        &self,
        status: &client::Status,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match status {
            client::Status::ConnectionError
            | client::Status::ConnectionLost
            | client::Status::Reauthenticating
            | client::Status::Reconnecting
            | client::Status::ReconnectionError { .. } => Some(
                div()
                    .id("disconnected")
                    .child(Icon::new(IconName::Disconnected).size(IconSize::Small))
                    .tooltip(Tooltip::localized_text("Disconnected"))
                    .into_any_element(),
            ),
            client::Status::UpgradeRequired => {
                let auto_updater = auto_update::AutoUpdater::get(cx);
                let label = match auto_updater.map(|auto_update| auto_update.read(cx).status()) {
                    Some(AutoUpdateStatus::Updated { .. }) => "Please restart Zed to Collaborate",
                    Some(AutoUpdateStatus::Installing { .. })
                    | Some(AutoUpdateStatus::Downloading { .. })
                    | Some(AutoUpdateStatus::Checking) => "Updating...",
                    Some(AutoUpdateStatus::Idle)
                    | Some(AutoUpdateStatus::Errored { .. })
                    | None => "Please update Zed to Collaborate",
                };

                Some(
                    Button::new("connection-status", label)
                        .label_size(LabelSize::Small)
                        .on_click(|_, window, cx| {
                            if let Some(auto_updater) = auto_update::AutoUpdater::get(cx)
                                && auto_updater.read(cx).status().is_updated()
                            {
                                workspace::reload(cx);
                                return;
                            }
                            auto_update::check(&Default::default(), window, cx);
                        })
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub fn render_sign_in_button(&mut self, _: &mut Context<Self>) -> Button {
        let client = self.client.clone();
        let workspace = self.workspace.clone();
        Button::localized("sign_in", "Sign In")
            .label_size(LabelSize::Small)
            .tab_index(0isize)
            .on_click(move |_, window, cx| {
                let client = client.clone();
                let workspace = workspace.clone();
                window
                    .spawn(cx, async move |mut cx| {
                        client
                            .sign_in_with_optional_connect(true, cx)
                            .await
                            .notify_workspace_async_err(workspace, &mut cx);
                    })
                    .detach();
            })
    }

    pub fn render_user_menu_button(&mut self, cx: &mut Context<Self>) -> impl Element {
        let show_update_button = self.update_version.read(cx).show_update_in_menu_bar();

        let trigger = ButtonLike::new("user-menu")
            .aria_label(i18n::text("User menu", cx))
            .tab_index(0isize)
            .child(Icon::new(IconName::ChevronDown).size(IconSize::Small));

        PopoverMenu::new("user-menu")
            .trigger(trigger)
            .menu(move |window, cx| {
                ContextMenu::build(window, cx, |menu, _, _cx| {
                    menu.when(show_update_button, |this| {
                        this.custom_entry(
                            move |_window, _cx| {
                                h_flex()
                                    .w_full()
                                    .gap_1()
                                    .justify_between()
                                    .child(
                                        Label::localized("Restart to update Zed")
                                            .color(Color::Accent),
                                    )
                                    .child(
                                        Icon::new(IconName::Download)
                                            .size(IconSize::Small)
                                            .color(Color::Accent),
                                    )
                                    .into_any_element()
                            },
                            move |_, cx| {
                                workspace::reload(cx);
                            },
                        )
                        .separator()
                    })
                    .action("Settings", zed_actions::OpenSettings.boxed_clone())
                    .localize_last()
                    .action("Keymap", Box::new(zed_actions::OpenKeymap))
                    .localize_last()
                    .action(
                        "Themes…",
                        zed_actions::theme_selector::Toggle::default().boxed_clone(),
                    )
                    .localize_last()
                    .action(
                        "Icon Themes…",
                        zed_actions::icon_theme_selector::Toggle::default().boxed_clone(),
                    )
                    .localize_last()
                    .action(
                        "Extensions",
                        zed_actions::Extensions::default().boxed_clone(),
                    )
                    .localize_last()
                })
                .into()
            })
            .anchor(Anchor::TopRight)
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;
    use gpui::{
        Menu, MenuItem, ScrollDelta, ScrollEvent, TestAppContext, UpdateGlobal, point, size,
    };
    use settings::SettingsStore;

    #[gpui::test]
    async fn large_menu_labels_scroll_without_pushing_tools_out_of_view(cx: &mut TestAppContext) {
        let app = cx.update(workspace::AppState::test);
        cx.update(|cx| {
            call::init(app.client.clone(), app.user_store.clone(), cx);
            init(cx);
            cx.bind_keys(
                settings::KeymapFile::load_asset_allow_partial_failure(
                    settings::DEFAULT_KEYMAP_PATH,
                    cx,
                )
                .unwrap(),
            );
            cx.set_menus(
                [
                    "Zed",
                    "File",
                    "Edit",
                    "Selection",
                    "View",
                    "Go",
                    "Window",
                    "Help",
                ]
                .into_iter()
                .map(|name| {
                    Menu::new(name).items([MenuItem::action(name, zed_actions::OpenSettings)])
                }),
            );
        });
        let project = Project::test(app.fs.clone(), [], cx).await;
        let (multi, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let scroll = multi.read_with(cx, |multi, cx| {
            let bar = multi
                .workspace()
                .read(cx)
                .titlebar_item()
                .unwrap()
                .downcast::<TitleBar>()
                .unwrap();
            bar.read(cx).items_scroll.clone()
        });
        cx.simulate_resize(size(px(460.), px(400.)));
        cx.update(|_, cx| {
            SettingsStore::update_global(cx, |store, cx| {
                store.update_user_settings(cx, |settings| {
                    settings.title_bar.get_or_insert_default().font_size = Some(20.0.into());
                });
            });
        });
        cx.run_until_parked();
        let tools = cx.debug_bounds("workspace-tools").unwrap();
        assert!(tools.right() <= px(460.));
        assert!(scroll.bounds().right() <= tools.left());
        assert!(scroll.max_offset().x > px(0.));
        let menu = *cx
            .all_debug_bounds("title-bar-menu-item")
            .first()
            .expect("menu item");
        cx.simulate_event(ScrollEvent {
            position: menu.center(),
            delta: ScrollDelta::Lines(point(0., -50.)),
            ..Default::default()
        });
        cx.run_until_parked();
        assert_eq!(scroll.offset().x, -scroll.max_offset().x);
        assert_eq!(cx.debug_bounds("workspace-tools"), Some(tools));

        cx.simulate_keystrokes("f6");
        assert_eq!(scroll.offset().x, px(0.));
        let menu_count = cx.all_debug_bounds("title-bar-menu-item").len();
        let assert_visible = |index: usize, cx: &mut gpui::VisualTestContext| {
            let menus = cx.all_debug_bounds("title-bar-menu-item");
            let bounds = menus.get(index).expect("menu item");
            assert!(
                bounds.left() >= scroll.bounds().left(),
                "{index}: {bounds:?}"
            );
            assert!(
                bounds.right() <= scroll.bounds().right(),
                "{index}: {bounds:?}"
            );
        };
        for index in 0..menu_count {
            cx.simulate_keystrokes("right");
            assert_visible(index, cx);
        }
        cx.simulate_keystrokes("right");
        assert_eq!(scroll.offset().x, -scroll.max_offset().x);
        assert_eq!(cx.debug_bounds("workspace-tools"), Some(tools));
        for (keys, index, selector) in [
            ("f10", 0, "MENU_ITEM-Zed"),
            ("down left", menu_count - 1, "MENU_ITEM-Help"),
            ("right", 0, "MENU_ITEM-Zed"),
            ("right right", 2, "MENU_ITEM-Edit"),
            ("right left", 2, "MENU_ITEM-Edit"),
            ("left left", 0, "MENU_ITEM-Zed"),
        ] {
            cx.simulate_keystrokes(keys);
            cx.update(|window, cx| window.simulate_next_frame(cx));
            assert_visible(index, cx);
            let popup = cx.debug_bounds(selector).expect("open menu");
            // The popover must not jump when it takes focus two frames later.
            for _ in 0..2 {
                cx.update(|window, cx| window.simulate_next_frame(cx));
            }
            cx.run_until_parked();
            assert_visible(index, cx);
            assert_eq!(cx.debug_bounds(selector), Some(popup));
        }

        cx.simulate_keystrokes("right escape");
        for _ in 0..3 {
            cx.update(|window, cx| window.simulate_next_frame(cx));
        }
        assert!(cx.debug_bounds("MENU_ITEM-Zed").is_none());
        assert!(cx.debug_bounds("MENU_ITEM-File").is_none());
        assert_eq!(scroll.offset().x, -scroll.max_offset().x);
    }
}
