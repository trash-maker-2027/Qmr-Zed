use gpui::{Action, Entity, OwnedMenu, OwnedMenuItem, ScrollHandle, Subscription, actions};
use project::DisableAiSettings;
use settings::{Settings, SettingsStore};

use schemars::JsonSchema;
use serde::Deserialize;

use smallvec::SmallVec;
use ui::{ContextMenu, PopoverMenu, PopoverMenuHandle, prelude::*};

use crate::title_bar_settings::TitleBarSettings;

actions!(
    app_menu,
    [
        /// Activates the menu on the right in the client-side application menu.
        ///
        /// Does not apply to platform menu bars (e.g. on macOS).
        ActivateMenuRight,
        /// Activates the menu on the left in the client-side application menu.
        ///
        /// Does not apply to platform menu bars (e.g. on macOS).
        ActivateMenuLeft
    ]
);

/// Opens the named menu in the client-side application menu.
///
/// Does not apply to platform menu bars (e.g. on macOS).
#[derive(Clone, Deserialize, JsonSchema, PartialEq, Default, Action)]
#[action(namespace = app_menu)]
pub struct OpenApplicationMenu(String);

#[cfg(not(target_os = "macos"))]
pub enum ActivateDirection {
    Left,
    Right,
}

#[derive(Clone)]
struct MenuEntry {
    id: ElementId,
    menu: OwnedMenu,
    handle: PopoverMenuHandle<ContextMenu>,
}

pub struct ApplicationMenu {
    entries: SmallVec<[MenuEntry; 8]>,
    items_scroll: ScrollHandle,
    pending_menu_index: Option<usize>,
    _settings_subscription: Subscription,
}

impl ApplicationMenu {
    pub fn new(items_scroll: ScrollHandle, cx: &mut Context<Self>) -> Self {
        let menus = cx.get_menus().unwrap_or_default();

        let entries = Self::build_entries(menus);
        let mut disable_ai = DisableAiSettings::get_global(cx).disable_ai;
        let settings_subscription =
            cx.observe_global::<SettingsStore>(move |application_menu, cx| {
                let new_disable_ai = DisableAiSettings::get_global(cx).disable_ai;
                if new_disable_ai != disable_ai {
                    disable_ai = new_disable_ai;
                    for entry in &application_menu.entries {
                        if entry.handle.is_deployed() {
                            entry.handle.hide(cx);
                        }
                    }
                    let menus = cx.get_menus().unwrap_or_default();
                    application_menu.pending_menu_index = None;
                    application_menu.entries = Self::build_entries(menus);
                }
                cx.notify();
            });

        Self {
            entries,
            items_scroll,
            pending_menu_index: None,
            _settings_subscription: settings_subscription,
        }
    }

    fn build_entries(menus: Vec<OwnedMenu>) -> SmallVec<[MenuEntry; 8]> {
        menus
            .into_iter()
            .map(|menu| MenuEntry {
                id: format!("{}-menu-item", menu.name).into(),
                menu,
                handle: PopoverMenuHandle::default(),
            })
            .collect()
    }

    fn sanitize_menu_items(items: Vec<OwnedMenuItem>) -> Vec<OwnedMenuItem> {
        let mut cleaned = Vec::new();
        let mut last_was_separator = false;

        for item in items {
            match item {
                OwnedMenuItem::Separator => {
                    if !last_was_separator {
                        cleaned.push(item);
                        last_was_separator = true;
                    }
                }
                OwnedMenuItem::Submenu(submenu) => {
                    // Skip empty submenus
                    if !submenu.items.is_empty() {
                        cleaned.push(OwnedMenuItem::Submenu(submenu));
                        last_was_separator = false;
                    }
                }
                item => {
                    cleaned.push(item);
                    last_was_separator = false;
                }
            }
        }

        // Remove trailing separator
        if let Some(OwnedMenuItem::Separator) = cleaned.last() {
            cleaned.pop();
        }

        cleaned
    }

    fn build_menu_from_items(
        entry: MenuEntry,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<ContextMenu> {
        ContextMenu::build(window, cx, |menu, window, cx| {
            // This menu flattens submenus, so left/right should reach the menu bar bindings.
            let menu = menu
                .key_context("menu ApplicationMenu")
                .when_some(window.focused(cx), |menu, focused| menu.context(focused));
            let sanitized_items = Self::sanitize_menu_items(entry.menu.items);

            sanitized_items
                .into_iter()
                .fold(menu, |menu, item| match item {
                    OwnedMenuItem::Separator => menu.separator(),
                    OwnedMenuItem::Action {
                        name,
                        action,
                        checked,
                        disabled,
                        ..
                    } => menu.action_checked_with_disabled(name, action, checked, disabled),
                    OwnedMenuItem::Submenu(submenu) => {
                        submenu
                            .items
                            .into_iter()
                            .fold(menu, |menu, item| match item {
                                OwnedMenuItem::Separator => menu.separator(),
                                OwnedMenuItem::Action {
                                    name,
                                    action,
                                    checked,
                                    disabled,
                                    ..
                                } => menu
                                    .action_checked_with_disabled(name, action, checked, disabled),
                                OwnedMenuItem::Submenu(_) => menu,
                                OwnedMenuItem::SystemMenu(_) => {
                                    // A system menu doesn't make sense in this context, so ignore it
                                    menu
                                }
                            })
                    }
                    OwnedMenuItem::SystemMenu(_) => {
                        // A system menu doesn't make sense in this context, so ignore it
                        menu
                    }
                })
        })
    }

    fn deployed_menu_index(&self) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.handle.is_deployed())
    }

    fn active_menu_index(&self) -> Option<usize> {
        self.pending_menu_index
            .or_else(|| self.deployed_menu_index())
    }

    pub(super) fn active_item_id(&self) -> Option<ElementId> {
        self.entries
            .get(self.active_menu_index()?)
            .map(|entry| entry.id.clone())
    }

    fn render_standard_menu(
        &self,
        entry: &MenuEntry,
        label_size: LabelSize,
        active_menu: Option<&ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::Stateful<Div> {
        let current_handle = entry.handle.clone();

        let menu_name = entry.menu.name.clone();
        let entry = entry.clone();

        let all_handles: Vec<_> = self
            .entries
            .iter()
            .map(|entry| entry.handle.clone())
            .collect();

        let item_id = entry.id.clone();
        crate::scrollable_item(item_id, &self.items_scroll, active_menu, window, cx)
            .debug_selector(|| "title-bar-menu-item".to_string())
            .when(cfg!(not(windows)), |item| item.block_mouse_except_scroll())
            .child(
                PopoverMenu::new(format!("{}-menu-popover", menu_name))
                    .menu(move |window, cx| {
                        Self::build_menu_from_items(entry.clone(), window, cx).into()
                    })
                    .trigger(
                        Button::new(
                            SharedString::from(format!("{}-menu-trigger", menu_name)),
                            menu_name,
                        )
                        .style(ButtonStyle::Subtle)
                        .label_size(label_size)
                        .tab_index(0isize),
                    )
                    .with_handle(current_handle.clone()),
            )
            .on_hover(move |hover_enter, window, cx| {
                if *hover_enter
                    && !current_handle.is_deployed()
                    && (open_menus_on_hover(cx)
                        || all_handles.iter().any(|handle| handle.is_deployed()))
                {
                    all_handles.iter().for_each(|h| h.hide(cx));

                    // We need to defer this so that this menu handle can take focus from the previous menu
                    let handle = current_handle.clone();
                    window.defer(cx, move |window, cx| handle.show(window, cx));
                }
            })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn open_menu(&mut self, action: &OpenApplicationMenu, cx: &mut Context<Self>) {
        // Custom keymaps may still use the original F10 menu argument.
        let name = match action.0.as_str() {
            "Zed" => "QMR Zed",
            name => name,
        };
        self.pending_menu_index = self
            .entries
            .iter()
            .position(|entry| entry.menu.name == name);
        cx.notify();
    }

    #[cfg(not(target_os = "macos"))]
    pub fn navigate_menus_in_direction(
        &mut self,
        direction: ActivateDirection,
        cx: &mut Context<Self>,
    ) {
        let Some(current_index) = self.active_menu_index() else {
            // No menu is open, so there is nothing to switch between. Let the
            // arrow key continue to the title bar's toolbar navigation so it
            // can move focus between title bar controls. Without this, the
            // `left`/`right` bindings in the `ApplicationMenu` context would
            // silently swallow the key as a no-op.
            cx.propagate();
            return;
        };

        let next_index = match direction {
            ActivateDirection::Left => {
                if current_index == 0 {
                    self.entries.len() - 1
                } else {
                    current_index - 1
                }
            }
            ActivateDirection::Right => {
                if current_index == self.entries.len() - 1 {
                    0
                } else {
                    current_index + 1
                }
            }
        };

        self.pending_menu_index = Some(next_index);
        cx.notify();
    }
}

pub(crate) fn open_menus_on_hover(cx: &mut App) -> bool {
    TitleBarSettings::get_global(cx).open_menus_on_hover
}

impl Render for ApplicationMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label_size = TitleBarSettings::get_global(cx).label_size(window);
        let active_menu = self.active_item_id();
        let menu_bar = div()
            .key_context("ApplicationMenu")
            .flex()
            .flex_row()
            .gap_x_1()
            .children(self.entries.iter().map(|entry| {
                self.render_standard_menu(entry, label_size, active_menu.as_ref(), window, cx)
            }));
        if let Some(target) = self.pending_menu_index {
            let previous = self.deployed_menu_index();
            // Popovers anchor to the previous frame's trigger bounds. Allow the button to
            // scroll into view, but don't override a newer arrow key or a dismissal.
            cx.on_next_frame(window, move |this, window, cx| {
                if this.pending_menu_index != Some(target) {
                    return;
                }
                this.pending_menu_index = None;
                if previous != this.deployed_menu_index() || previous == Some(target) {
                    cx.notify();
                    return;
                }
                let Some(entry) = this.entries.get(target) else {
                    return;
                };
                let handle = entry.handle.clone();
                if let Some(previous) = previous.and_then(|index| this.entries.get(index)) {
                    previous.handle.hide(cx);
                }
                window.defer(cx, move |window, cx| handle.show(window, cx));
            });
        }

        menu_bar
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Action, Menu, MenuItem, OwnedMenu, OwnedMenuItem, ScrollHandle, TestAppContext,
        UpdateGlobal,
    };
    use project::DisableAiSettings;
    use settings::{Settings, SettingsStore};

    use crate::application_menu::{
        ApplicationMenu, MenuEntry, OpenApplicationMenu, TitleBarSettings,
    };

    fn init_test(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let settings_store = SettingsStore::test(cx);
            cx.set_global(settings_store);
            DisableAiSettings::register(cx);
            theme_settings::init(theme::LoadThemes::JustBase, cx);
        });
    }

    fn owned_menu(name: &str, item_name: &str) -> OwnedMenu {
        OwnedMenu {
            name: name.into(),
            disabled: false,
            items: vec![OwnedMenuItem::Action {
                name: item_name.to_string(),
                action: OpenApplicationMenu(String::new()).boxed_clone(),
                os_action: None,
                checked: false,
                disabled: false,
            }],
        }
    }

    fn has_item(entries: &[MenuEntry], menu_name: &str, item_name: &str) -> bool {
        entries.iter().any(|entry| {
            entry.menu.name == menu_name
                && entry.menu.items.iter().any(
                    |item| matches!(item, OwnedMenuItem::Action { name, .. } if name == item_name),
                )
        })
    }

    fn menu_entry<'a>(entries: &'a [MenuEntry], menu_name: &str) -> &'a MenuEntry {
        entries
            .iter()
            .find(|entry| entry.menu.name == menu_name)
            .expect("expected menu")
    }

    fn view_menu(include_agent_panel: bool) -> Menu {
        let mut items = Vec::new();
        if include_agent_panel {
            items.push(MenuItem::action(
                "Agent Panel",
                OpenApplicationMenu(String::new()),
            ));
        }
        items.push(MenuItem::action(
            "Diagnostics",
            OpenApplicationMenu(String::new()),
        ));

        Menu {
            name: "View".into(),
            items,
            disabled: false,
        }
    }

    #[test]
    fn test_build_entries_reflects_current_menu_data() {
        let with_agent_panel =
            ApplicationMenu::build_entries(vec![owned_menu("View", "Agent Panel")]);
        assert!(has_item(&with_agent_panel, "View", "Agent Panel"));

        let without_agent_panel =
            ApplicationMenu::build_entries(vec![owned_menu("View", "Diagnostics")]);
        assert!(!has_item(&without_agent_panel, "View", "Agent Panel"));
    }

    #[gpui::test]
    fn menu_font_size_updates_without_changing_the_ui_scale(cx: &mut TestAppContext) {
        init_test(cx);
        cx.update(|cx| cx.set_menus(vec![view_menu(false)]));
        let (_, cx) = cx.add_window_view(|_, cx| ApplicationMenu::new(ScrollHandle::new(), cx));
        let menu_width = |cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.debug_bounds("title-bar-menu-item").unwrap().size.width
        };
        let original = menu_width(cx);
        let original_rem = cx.update(|window, _| window.rem_size());
        for (size, expected) in [(16.5, 16.5), (72., 20.), (0., 8.), (12., 12.)] {
            cx.update(|_, cx| {
                SettingsStore::update_global(cx, |store, cx| {
                    store.update_user_settings(cx, |settings| {
                        settings.title_bar.get_or_insert_default().font_size = Some(size.into());
                    });
                });
            });
            let width = menu_width(cx);
            cx.update(|window, cx| {
                assert_eq!(window.rem_size(), original_rem);
                assert_eq!(
                    TitleBarSettings::get_global(cx).font_size,
                    gpui::px(expected)
                );
            });
            assert_eq!(width.cmp(&original), expected.total_cmp(&12.));
        }
    }

    #[gpui::test]
    fn test_entries_refresh_on_settings_change(cx: &mut TestAppContext) {
        init_test(cx);

        cx.update(|cx| {
            // The fork disables AI by default; exercise both sides of the legacy transition explicitly.
            DisableAiSettings::override_global(DisableAiSettings { disable_ai: false }, cx);
            cx.set_menus(vec![view_menu(true)]);
        });

        let (app_menu, cx) =
            cx.add_window_view(|_, cx| ApplicationMenu::new(ScrollHandle::new(), cx));
        let view_handle = cx.update(|window, cx| {
            let view_handle = app_menu.read_with(cx, |app_menu, _| {
                menu_entry(&app_menu.entries, "View").handle.clone()
            });
            view_handle.show(window, cx);
            view_handle
        });
        assert!(view_handle.is_deployed());

        assert!(app_menu.read_with(cx, |app_menu, _| has_item(
            &app_menu.entries,
            "View",
            "Agent Panel"
        )));

        assert!(app_menu.read_with(cx, |app_menu, _| has_item(
            &app_menu.entries,
            "View",
            "Diagnostics"
        )));

        cx.update(|_, cx| {
            cx.set_menus(vec![view_menu(false)]);
            DisableAiSettings::override_global(DisableAiSettings { disable_ai: true }, cx);
        });

        assert!(!view_handle.is_deployed());
        assert!(
            !app_menu.read_with(cx, |app_menu, _| has_item(
                &app_menu.entries,
                "View",
                "Agent Panel"
            )),
            "expected Agent Panel is not in the View menu"
        );

        assert!(app_menu.read_with(cx, |app_menu, _| has_item(
            &app_menu.entries,
            "View",
            "Diagnostics"
        )));

        cx.update(|_, cx| {
            cx.set_menus(vec![view_menu(true)]);
            DisableAiSettings::override_global(DisableAiSettings { disable_ai: false }, cx);
        });

        assert!(app_menu.read_with(cx, |app_menu, _| has_item(
            &app_menu.entries,
            "View",
            "Agent Panel"
        )));
        assert!(app_menu.read_with(cx, |app_menu, _| has_item(
            &app_menu.entries,
            "View",
            "Diagnostics"
        )));
    }

    #[gpui::test]
    fn test_entries_preserve_deployed_menu_on_unrelated_settings_change(cx: &mut TestAppContext) {
        init_test(cx);

        cx.update(|cx| {
            cx.set_menus(vec![
                Menu::new("QMR Zed").items([MenuItem::action(
                    "Settings",
                    OpenApplicationMenu(String::new()),
                )]),
                view_menu(true),
            ]);
        });

        let (app_menu, cx) =
            cx.add_window_view(|_, cx| ApplicationMenu::new(ScrollHandle::new(), cx));

        let zed_handle = cx.update(|window, cx| {
            let zed_handle = app_menu.read_with(cx, |app_menu, _| {
                menu_entry(&app_menu.entries, "QMR Zed").handle.clone()
            });
            zed_handle.show(window, cx);
            zed_handle
        });
        cx.run_until_parked();
        assert!(zed_handle.is_deployed());

        cx.update(|window, cx| {
            let view_handle = app_menu.read_with(cx, |app_menu, _| {
                menu_entry(&app_menu.entries, "View").handle.clone()
            });
            zed_handle.hide(cx);
            view_handle.show(window, cx);
        });
        cx.run_until_parked();
        assert!(!zed_handle.is_deployed());

        assert!(app_menu.read_with(cx, |app_menu, _| {
            menu_entry(&app_menu.entries, "View").handle.is_deployed()
        }));

        cx.update(|_, cx| {
            SettingsStore::update_global(cx, |_, _| {});
        });
        cx.run_until_parked();

        assert!(app_menu.read_with(cx, |app_menu, _| {
            menu_entry(&app_menu.entries, "View").handle.is_deployed()
        }));
    }
}
