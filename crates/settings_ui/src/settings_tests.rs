use super::*;
use fs::Fs;
use gpui::TestAppContext;
use serde_json::{Value, json};
use settings::{LocalSettingsKind, LocalSettingsPath, SettingsFile};

fn settings_app(cx: &mut App) -> Arc<AppState> {
    test::register_settings(cx);
    let state = AppState::test(cx);
    AppState::set_global(state.clone(), cx);
    init_renderers(cx);
    state
}

fn make_view(window: &mut Window, cx: &mut Context<SettingsWindow>) -> SettingsWindow {
    settings_app(cx);
    let mut view = SettingsWindow::test(window, cx);
    view.pages.clear();
    view.build_ui(window, cx);
    view.build_search_index(cx);
    view
}

fn fields(pages: &[SettingsPage]) -> impl Iterator<Item = &SettingItem> {
    pages
        .iter()
        .flat_map(|page| page.items.iter())
        .flat_map(|item| {
            let (main, children) = match item {
                SettingsPageItem::SettingItem(setting) => (Some(setting), &[][..]),
                SettingsPageItem::DynamicItem(dynamic) => {
                    (Some(&dynamic.discriminant), dynamic.fields.as_slice())
                }
                _ => (None, &[][..]),
            };
            main.into_iter().chain(children.iter().flatten())
        })
}

fn field<'a>(view: &'a SettingsWindow, path: &str) -> &'a SettingItem {
    fields(&view.pages)
        .find(|setting| setting.field.json_path() == Some(path))
        .unwrap_or_else(|| panic!("missing settings field {path}"))
}

fn control<T: 'static>(view: &SettingsWindow, path: &str, cx: &App) -> FieldControl<T> {
    let setting = fields(&view.pages)
        .find(|setting| {
            setting.field.json_path() == Some(path)
                && setting.field.control_type() == TypeId::of::<FieldControl<T>>()
        })
        .unwrap_or_else(|| panic!("missing control {path}: {}", std::any::type_name::<T>()));
    let resolved = setting
        .field
        .resolve(&view.current_file, view.current_language(), cx);
    *resolved
        .control
        .downcast::<FieldControl<T>>()
        .expect("type checked above")
}

#[gpui::test]
fn every_visible_setting_has_a_control_and_a_unique_search_result(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.update(cx, |view, cx| {
        for os in ["windows", "linux", "macos"] {
            view.pages = page_data::settings_data_for_platform(cx, os);
            view.build_search_index(cx);
            let renderers = cx.global::<SettingFieldRenderer>().renderers.borrow();
            for item in fields(&view.pages) {
                let path = item.field.json_path().expect("settings path");
                assert!(!path.contains('$'), "{path}");
                assert!(
                    item.field.control_type() == TypeId::of::<JsonSetting>()
                        || renderers.contains_key(&item.field.control_type()),
                    "{os}: {path} {}",
                    item.field.type_name()
                );
                assert_eq!(
                    view.filter_by_json_path(&format!("#{path}")).len(),
                    1,
                    "{os}: {path}"
                );
            }
            for path in ["terminal.toolbar.breadcrumbs", "git.inline_blame.location"] {
                assert!(!fields(&view.pages).any(|field| field.field.json_path() == Some(path)));
            }
            for (path, expected) in [
                ("use_system_window_tabs", os == "macos"),
                ("fullscreen_mode", os == "macos"),
                ("on_last_window_closed", os == "macos"),
                ("terminal.option_as_meta", os == "macos"),
                ("title_bar.button_layout", os == "linux"),
                ("middle_click_paste", os == "linux"),
                ("window_decorations", os == "linux"),
                ("use_system_prompts", os != "linux"),
                ("wsl_connections", os == "windows"),
                ("auto_update", cfg!(target_arch = "x86_64") && os != "macos"),
                (
                    "update_channel",
                    cfg!(target_arch = "x86_64") && os != "macos",
                ),
            ] {
                assert_eq!(
                    !view.filter_by_json_path(path).is_empty(),
                    expected,
                    "{os}: {path}"
                );
            }
        }
    });
}

#[gpui::test]
fn settings_match_file_and_language_scopes(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.read_with(cx, |view, _| {
        for path in [
            "file_scan_exclusions",
            "file_scan_inclusions",
            "private_files",
            "hidden_files",
            "scan_symlinks",
            "terminal.path_hyperlink_regexes",
            "terminal.path_hyperlink_timeout_ms",
        ] {
            assert_eq!(field(view, path).files, USER | PROJECT_ROOT, "{path}");
        }
        for path in ["read_only_files", "lsp", "git_hosting_providers"] {
            assert_eq!(field(view, path).files, USER | PROJECT, "{path}");
        }
        assert_eq!(field(view, "modeline_lines").files, USER);
        for item in fields(&view.pages) {
            if matches!(
                item.field.json_path(),
                Some("auto_update" | "update_channel")
            ) {
                assert_eq!(item.files, USER);
            }
        }
        for scope in [USER, PROJECT] {
            let page = page_data::language_subpage(scope);
            let mut keys = Vec::new();
            for item in &page {
                match item {
                    SettingsPageItem::SettingItem(item) => {
                        assert!(item.field.is_language());
                        assert!(item.files.contains(scope));
                        keys.push(item.field.json_path().expect("language setting"));
                    }
                    SettingsPageItem::SectionHeader(_) => {}
                    _ => panic!("unexpected item in language subpage"),
                }
            }
            for name in [
                "tab_size",
                "hard_tabs",
                "format_on_save",
                "extend_list_on_newline",
                "indent_list_on_tab",
                "jsx_tag_auto_close.enabled",
                "semantic_tokens",
            ] {
                assert!(keys.contains(&name), "{scope:?}: missing {name}");
            }
            for name in [
                "completion_menu_scrollbar",
                "completion_detail_alignment",
                "completion_menu_item_kind",
                "code_lens",
                "language_detection",
                "middle_click_paste",
                "modeline_lines",
                "go_to_definition_fallback",
                "go_to_definition_scroll_strategy",
                "lsp_results_location",
            ] {
                assert!(
                    !keys.contains(&name),
                    "{scope:?}: unexpected global setting {name}"
                );
            }
        }
    });
}

#[gpui::test]
fn inherited_values_do_not_offer_reset(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.update(cx, |view, cx| {
        SettingsStore::update(cx, |store, cx| {
            store
                .set_user_settings(
                    r#"{
                "ui_font_family": "My UI", "buffer_font_family": "My Editor",
                "buffer_font_size": 22, "scrollbar": {"show": "always"},
                "workspace_terminal": {"dock": "bottom"},
                "soft_wrap": "prefer_line"
            }"#,
                    cx,
                )
                .unwrap();
        });
        assert_eq!(
            control::<settings::DockSide>(view, "workspace_terminal.dock", cx).value,
            Some(settings::DockSide::Left)
        );
        assert_eq!(
            control::<settings::SoftWrap>(view, "soft_wrap", cx).value,
            Some(settings::SoftWrap::None)
        );
        for (path, expected) in [
            ("markdown_preview.font_family", "My UI"),
            ("markdown_preview.code_font_family", "My Editor"),
            ("terminal.font_family", "My Editor"),
            ("mermaid_font_family", "My UI"),
        ] {
            let value = control::<settings::FontFamilyName>(view, path, cx).value;
            assert_eq!(
                value.expect("inherited family").0.as_ref(),
                expected,
                "{path}"
            );
        }
        for path in [
            "terminal.font_size",
            "markdown_preview.font_size",
            "terminal.font_family",
            "markdown_preview.font_family",
            "markdown_preview.code_font_family",
            "mermaid_font_family",
            "terminal.scrollbar.show",
            "project_panel.scrollbar.show",
            "git_panel.scrollbar.show",
            "outline_panel.scrollbar.show",
        ] {
            let resolved = field(view, path)
                .field
                .resolve(&SettingsUiFile::User, None, cx);
            assert!(resolved.state.reset.is_none(), "{path}");
            assert_eq!(resolved.state.source, Some(SettingsFile::User), "{path}");
        }
        SettingsStore::update(cx, |store, cx| {
            store
                .set_user_settings(r#"{"terminal":{"font_size":20}}"#, cx)
                .unwrap();
        });
        assert!(
            field(view, "terminal.font_size")
                .field
                .resolve(&SettingsUiFile::User, None, cx)
                .state
                .reset
                .is_some()
        );
    });
}

#[gpui::test]
fn project_terminal_controls_read_local_values(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.update(cx, |view, cx| {
        let id = WorktreeId::from_usize(101);
        view.current_file = SettingsUiFile::Project((id, RelPath::empty_arc()));
        SettingsStore::update(cx, |store, cx| {
            let user = json!({
                "terminal": {"shell": "system", "working_directory": "always_home"},
                "tab_size": 4,
                (std::env::consts::OS): {
                    "tab_size": 6, "terminal": {"shell": {"program": "platform-shell"}}
                }
            });
            store.set_user_settings(&user.to_string(), cx).unwrap();
        });
        assert_eq!(
            control::<NonZeroU32>(view, "tab_size", cx).value,
            NonZeroU32::new(6)
        );
        assert_eq!(
            control::<String>(view, "terminal.shell.program", cx)
                .value
                .as_deref(),
            Some("platform-shell")
        );
        assert!(
            field(view, "tab_size")
                .field
                .resolve(&view.current_file, None, cx)
                .state
                .overridden_by
                .is_none()
        );
        SettingsStore::update(cx, |store, cx| {
            let local = json!({"terminal":{
                "shell": {"program": "cmd.exe"},
                "working_directory": {"always": {"directory": "C:/work"}},
                "path_hyperlink_timeout_ms": 42
            }});
            store
                .set_local_settings(
                    id,
                    LocalSettingsPath::InWorktree(RelPath::empty_arc()),
                    LocalSettingsKind::Settings,
                    Some(&local.to_string()),
                    cx,
                )
                .unwrap();
        });
        assert_eq!(
            control::<settings::ShellDiscriminants>(view, "terminal.shell", cx).value,
            Some(settings::ShellDiscriminants::Program)
        );
        assert_eq!(
            control::<String>(view, "terminal.shell.program", cx)
                .value
                .as_deref(),
            Some("cmd.exe")
        );
        assert_eq!(
            control::<settings::WorkingDirectoryDiscriminants>(
                view,
                "terminal.working_directory",
                cx
            )
            .value,
            Some(settings::WorkingDirectoryDiscriminants::Always)
        );
        assert_eq!(
            control::<String>(view, "terminal.working_directory.always.directory", cx)
                .value
                .as_deref(),
            Some("C:/work")
        );
        assert_eq!(
            control::<u64>(view, "terminal.path_hyperlink_timeout_ms", cx).value,
            Some(42)
        );
    });
}

#[gpui::test]
fn overrides_are_labeled_without_editing_another_layer(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.update(cx, |view, cx| {
        let channel = release_channel::RELEASE_CHANNEL.dev_name();
        let os = std::env::consts::OS;
        let settings = json!({
            "title_bar": {"font_size":13},
            "tab_size":4,
            (channel): {"title_bar":{"font_size":15}, "tab_size":6},
            (os): {"title_bar":{"font_size":17}},
            "profiles": {
                "Work": {"settings":{"title_bar":{"font_size":19}, "tab_size":8}},
                "Clean": {"base":"default","settings":{}}
            }
        });
        SettingsStore::update(cx, |store, cx| {
            store.set_user_settings(&settings.to_string(), cx).unwrap();
        });
        let source = |key, cx: &App| {
            field(view, key)
                .field
                .resolve(&SettingsUiFile::User, None, cx)
                .state
                .overridden_by
        };
        let inherited_tab_size = |cx: &App| {
            SettingsStore::global(cx).get_value_from_file(
                SettingsFile::Project((WorktreeId::from_usize(12), RelPath::empty_arc())),
                cx,
                |content| content.project.all_languages.defaults.tab_size,
            )
        };
        assert_eq!(
            inherited_tab_size(cx),
            (SettingsFile::User, NonZeroU32::new(6))
        );
        assert_eq!(
            control::<NonZeroU32>(view, "tab_size", cx).value,
            NonZeroU32::new(4)
        );
        assert_eq!(source("title_bar.font_size", cx).as_deref(), Some(os));
        assert_eq!(source("tab_size", cx).as_deref(), Some(channel));
        assert_eq!(
            control::<settings::TitleBarFontSize>(view, "title_bar.font_size", cx).value,
            Some(settings::TitleBarFontSize(13.0))
        );
        assert_eq!(
            SettingsStore::global(cx)
                .merged_settings()
                .title_bar
                .as_ref()
                .unwrap()
                .font_size,
            Some(settings::TitleBarFontSize(17.0))
        );
        cx.set_global(settings::ActiveSettingsProfileName("Work".into()));
        assert_eq!(
            inherited_tab_size(cx),
            (SettingsFile::User, NonZeroU32::new(8))
        );
        assert_eq!(
            source("title_bar.font_size", cx).as_deref(),
            Some("profiles.Work")
        );
        cx.set_global(settings::ActiveSettingsProfileName("Clean".into()));
        assert_eq!(inherited_tab_size(cx).0, SettingsFile::Default);
        assert_eq!(source("tab_size", cx).as_deref(), Some("profiles.Clean"));
    });
}

#[test]
fn json_navigation_handles_literal_dots_comments_and_missing_keys() {
    let text = r#"{
        // "experimental.theme_overrides": {}
        "experimental.theme_overrides": {"colors":{}},
        "languages": {"Vue.js":{"formatter":"prettier"}},
        "experimental":{"permissions":{"default":"prompt"}}
    }"#;
    let (range, found) =
        setting_position(text, &json_key_path("experimental.theme_overrides", None)).unwrap();
    assert!(found);
    assert_eq!(&text[range], r#"{"colors":{}}"#);
    let (range, found) =
        setting_position(text, &json_key_path("formatter", Some("Vue.js"))).unwrap();
    assert!(found);
    assert_eq!(&text[range], r#""prettier""#);
    let (range, found) = setting_position(
        text,
        &json_key_path("experimental.permissions.resources", None),
    )
    .unwrap();
    assert!(!found);
    assert!(range.is_empty());
    assert!(text[range.start..].starts_with(r#""default""#));
}

#[gpui::test]
async fn queued_updates_preserve_their_scope_and_first_icon_selection(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    let fs = cx.update(|_, cx| <dyn Fs>::global(cx));
    fs.create_dir(paths::config_dir()).await.unwrap();
    view.update_in(cx, |view, window, cx| {
        let icon = control::<settings::IconThemeName>(view, "icon_theme", cx);
        (icon.on_change)(
            Some(settings::IconThemeName("Test Icons".into())),
            window,
            cx,
        );
        let language = SharedString::new_static("Rust");
        let setting =
            field(view, "hard_tabs")
                .field
                .resolve(&SettingsUiFile::User, Some(&language), cx);
        let tabs = setting.control.downcast::<FieldControl<bool>>().unwrap();
        (tabs.on_change)(Some(true), window, cx);
        drop(language);
        let sidebar = control::<bool>(view, "workspace_sidebar.auto_open", cx);
        (sidebar.on_change)(Some(false), window, cx);
    });
    cx.run_until_parked();
    let text = fs
        .load(paths::settings_file())
        .await
        .expect("created settings.json");
    let json: Value = settings::parse_json_with_comments(&text).unwrap();
    assert_eq!(json["icon_theme"], "Test Icons");
    assert_eq!(json["languages"]["Rust"]["hard_tabs"], true);
    assert_eq!(json["workspace_sidebar"]["auto_open"], false);
    assert!(json.get("hard_tabs").is_none());
    assert!(json.get("theme").is_none());
}

#[gpui::test]
async fn language_links_and_registry_refresh_follow_real_language_names(cx: &mut TestAppContext) {
    use futures::FutureExt as _;
    let (view, cx) = cx.add_window_view(make_view);
    view.update_in(cx, |view, window, cx| view.observe_languages(window, cx));
    let registry = cx.update(|_, cx| AppState::global(cx).languages.clone());
    for name in ["C#", "C++", "Vue.js", "Plain Test"] {
        registry.register_extension_language(
            name.into(),
            None,
            Default::default(),
            false,
            None,
            Arc::new(|| {
                async { anyhow::bail!("the settings list must not load languages") }.boxed()
            }),
        );
    }
    cx.run_until_parked();
    view.update_in(cx, |view, window, cx| {
        view.open_path("languages", window, cx);
        assert!(view.current_language().is_none());
        for name in ["C#", "C++", "Vue.js", "Plain Test"] {
            let path = format!("languages.{name}.indent_guides.line_width");
            assert_eq!(view.filter_by_json_path(&path).len(), 1, "{path}");
            view.open_path(&path, window, cx);
            assert_eq!(view.current_language().map(AsRef::as_ref), Some(name));
            let key = view
                .field_path(field(view, "indent_guides.line_width"))
                .unwrap();
            assert_eq!(key, path);
            for channel in ReleaseChannel::ALL {
                let link = settings_link(channel, &key);
                assert!(!link.contains([' ', '#', '+', '$']));
                assert!(link.starts_with(channel.url_scheme()));
                let encoded = release_channel::app_link_path(&link)
                    .unwrap()
                    .strip_prefix("settings/")
                    .unwrap();
                assert_eq!(urlencoding::decode(encoded).unwrap(), path);
            }
        }
        assert!(
            view.filter_by_json_path("languages.C#.modeline_lines")
                .is_empty()
        );
        assert_eq!(
            view.filter_by_json_path("languages.$(language).tab_size"),
            view.filter_by_json_path("tab_size")
        );
    });
    registry.remove_languages(&["C#".into()], &[]);
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert!(view.filter_by_json_path("languages.C#").is_empty());
        assert_eq!(
            view.current_language().map(AsRef::as_ref),
            Some("Plain Test")
        );
    });
    registry.remove_languages(&["Plain Test".into()], &[]);
    cx.run_until_parked();
    view.read_with(cx, |view, _| assert!(view.current_language().is_none()));
}

#[gpui::test]
async fn queued_dock_changes_preserve_other_sides(cx: &mut TestAppContext) {
    use settings::DockPosition::{Bottom, Left, Right};
    let (view, cx) = cx.add_window_view(make_view);
    let fs = cx.update(|_, cx| <dyn Fs>::global(cx));
    fs.create_dir(paths::config_dir()).await.unwrap();
    view.update_in(cx, |view, window, cx| {
        let docks = control::<Vec<settings::DockPosition>>(view, "resize_all_panels_in_dock", cx);
        assert_eq!(docks.value, Some(vec![Left]));
        // All three switches were rendered from the same snapshot.
        (docks.on_change)(Some(vec![Left, Bottom]), window, cx);
        (docks.on_change)(Some(vec![Left, Right]), window, cx);
        (docks.on_change)(Some(Vec::new()), window, cx);
    });
    cx.run_until_parked();
    let text = fs.load(paths::settings_file()).await.unwrap();
    let json: Value = settings::parse_json_with_comments(&text).unwrap();
    assert_eq!(
        json["resize_all_panels_in_dock"],
        json!(["bottom", "right"])
    );
}

#[gpui::test]
async fn added_controls_write_exact_keys_and_preserve_permission_rules(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    let supports_updates = cfg!(all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "windows")
    ));
    let fs = cx.update(|_, cx| <dyn Fs>::global(cx));
    fs.create_dir(paths::config_dir()).await.unwrap();
    fs.as_fake()
        .insert_file(
            paths::settings_file(),
            br#"{
        // Preserve this comment.
        "experimental":{"permissions":{"resources":[]}},
        "unknown_future_setting": "kept"
    }"#
            .to_vec(),
        )
        .await;
    view.update_in(cx, |view, window, cx| {
        macro_rules! change {
            ($path:literal, $value:expr) => {
                (control(view, $path, cx).on_change)(Some($value), window, cx);
            };
        }
        if supports_updates {
            change!("auto_update", true);
            change!("update_channel", settings::UpdateChannel::Preview);
        }
        change!(
            "experimental.permissions.default",
            settings::ResourcePermission::Prompt
        );
        change!(
            "experimental.permissions.management",
            settings::ResourceManagement::Ask
        );
        change!(
            "dev_container_use_buildkit",
            page_data::BuildkitPreference::Off
        );
        change!("read_ssh_config", false);
        change!("use_podman", true);
        change!("jupyter.enabled", false);
        change!("repl.max_columns", 92usize);
        change!("repl.inline_output", false);
        change!("terminal.path_hyperlink_timeout_ms", 8u64);
        change!(
            "line_indicator_format",
            settings::LineIndicatorFormat::Short
        );
        change!(
            "resize_all_panels_in_dock",
            vec![settings::DockPosition::Right]
        );
        change!(
            "outline_panel.scrollbar.show",
            settings::ShowScrollbar::Always
        );
        change!("git_commit_buffer_font_size", settings::FontSize(18.0));
        change!(
            "markdown_preview.theme",
            page_data::PreviewThemeMode::Dynamic
        );
        change!("unstable.ui_density", settings::UiDensity::Comfortable);
        change!("confirm_quit", true);
        change!("lsp_document_links", false);
        change!(
            "global_lsp_settings.notifications.dismiss_timeout_ms",
            321u64
        );
        change!("global_lsp_settings.request_timeout", 11u64);
        change!("extend_list_on_newline", false);
        change!("indent_list_on_tab", false);
        change!(
            "call_hierarchy.modal_max_width",
            settings::ModalWidthContent::XLarge
        );
        change!(
            "file_finder.modal_max_width",
            settings::ModalWidthContent::Full
        );
        change!("node.path", String::from("custom-node"));
        change!("node.npm_path", String::from("custom-npm"));
        change!("node.ignore_system_version", true);
        change!("load_direnv", settings::DirenvSettings::Disabled);
        change!("journal.path", String::from("notes"));
        change!("journal.hour_format", settings::HourFormat::Hour24);
    });
    cx.run_until_parked();
    let text = fs.load(paths::settings_file()).await.unwrap();
    assert!(text.contains("Preserve this comment."));
    let json: Value = settings::parse_json_with_comments(&text).unwrap();
    assert_eq!(json["unknown_future_setting"], "kept");
    if supports_updates {
        assert_eq!(json["auto_update"], true);
        assert_eq!(json["update_channel"], "preview");
    }
    assert_eq!(
        json["experimental"]["permissions"],
        json!({"default":"prompt","management":"ask","resources":[]})
    );
    assert_eq!(json["dev_container_use_buildkit"], false);
    assert_eq!(json["use_podman"], true);
    assert_eq!(json["read_ssh_config"], false);
    assert_eq!(json["jupyter"]["enabled"], false);
    assert_eq!(json["repl"]["max_columns"], 92);
    assert_eq!(json["repl"]["inline_output"], false);
    assert_eq!(json["terminal"]["path_hyperlink_timeout_ms"], 8);
    assert_eq!(json["line_indicator_format"], "short");
    assert_eq!(json["resize_all_panels_in_dock"], json!(["right"]));
    assert_eq!(json["outline_panel"]["scrollbar"]["show"], "always");
    assert_eq!(json["git_commit_buffer_font_size"].as_f64(), Some(18.0));
    assert_eq!(json["markdown_preview"]["theme"]["dark"], "Claude Dark");
    assert_eq!(json["unstable.ui_density"], "comfortable");
    assert_eq!(json["confirm_quit"], true);
    assert_eq!(json["lsp_document_links"], false);
    assert_eq!(
        json["global_lsp_settings"]["notifications"]["dismiss_timeout_ms"],
        321
    );
    assert_eq!(json["global_lsp_settings"]["request_timeout"], 11);
    assert_eq!(json["extend_list_on_newline"], false);
    assert_eq!(json["indent_list_on_tab"], false);
    assert_eq!(json["call_hierarchy"]["modal_max_width"], "xlarge");
    assert_eq!(json["file_finder"]["modal_max_width"], "full");
    assert_eq!(
        json["node"],
        json!({"path":"custom-node","npm_path":"custom-npm","ignore_system_version":true})
    );
    assert_eq!(json["load_direnv"], "disabled");
    assert_eq!(
        json["journal"],
        json!({"path":"notes","hour_format":"hour24"})
    );
}

#[gpui::test]
fn translated_labels_cover_new_controls_and_enum_variants(cx: &mut TestAppContext) {
    use heck::ToTitleCase as _;
    fn check(source: &str) {
        assert!(
            i18n::lookup(source, i18n::Locale::SimplifiedChinese).is_some(),
            "missing Simplified Chinese translation: {source}"
        );
    }
    fn check_labels<T: strum::VariantNames>(title_case: bool) {
        for name in T::VARIANTS {
            if title_case {
                check(&name.to_title_case());
            } else {
                check(name);
            }
        }
    }
    let (view, cx) = cx.add_window_view(make_view);
    view.read_with(cx, |_, cx| {
        for os in ["windows", "linux", "macos"] {
            let pages = page_data::settings_data_for_platform(cx, os);
            for page in &pages {
                check(page.title);
                for item in &page.items {
                    if let SettingsPageItem::SectionHeader(title) = item {
                        check(title);
                    }
                    if let SettingsPageItem::DynamicItem(dynamic) = item {
                        assert_eq!(dynamic.fields.len(), dynamic.variant_names.len());
                        for (index, fields) in dynamic.fields.iter().enumerate() {
                            if fields.is_empty() {
                                continue;
                            }
                            check(&dynamic.variant_names[index].to_title_case());
                            for child in fields {
                                let path = child.field.json_path().unwrap();
                                assert!(
                                    dynamic.inactive_hint(path, Some(index), cx).is_none(),
                                    "{path}"
                                );
                            }
                        }
                    }
                }
            }
            for item in fields(&pages) {
                check(item.title);
                if !item.description.is_empty() {
                    check(item.description);
                }
            }
        }
    });
    check_labels::<settings::LineEndingSetting>(false);
    check_labels::<settings::DefaultOpenBehavior>(false);
    check_labels::<settings::CliDefaultOpenBehavior>(false);
    check_labels::<settings::ResourcePermission>(true);
    check_labels::<settings::ResourceManagement>(true);
    check_labels::<settings::HourFormat>(false);
    check_labels::<settings::TerminalNotificationDisplay>(true);
    check_labels::<settings::TerminalNotificationSound>(true);
    check_labels::<settings::UiDensity>(true);
    check_labels::<settings::UpdateChannel>(true);
    check_labels::<settings::ModalWidthContent>(true);
    check_labels::<settings::LineIndicatorFormat>(true);
    check_labels::<settings::DirenvSettings>(true);
    check_labels::<page_data::BuildkitPreference>(true);
    check_labels::<page_data::PreviewThemeMode>(true);
    for name in ["Cmd Or Ctrl", "System Default", "Open Keymap", "Configure"] {
        check(name);
    }
}

#[gpui::test]
async fn numeric_fields_clamp_on_focus_out_and_show_what_was_saved(cx: &mut TestAppContext) {
    let editors = Rc::new(RefCell::new(Vec::new()));
    let _subscription = cx.update(|cx| {
        cx.observe_new({
            let editors = editors.clone();
            move |_: &mut Editor, _, cx| editors.borrow_mut().push(cx.weak_entity())
        })
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = make_view(window, cx);
        view.list_state = ListState::new(0, gpui::ListAlignment::Top, px(0.)).measure_all();
        window.activate_window();
        view
    });
    let fs = cx.update(|_, cx| <dyn Fs>::global(cx));
    fs.create_dir(paths::config_dir()).await.unwrap();
    let initial =
        r#"{"workspace_terminal":{"flexible":false},"indent_guides":{"active_line_width":5}}"#;
    fs.as_fake()
        .insert_file(paths::settings_file(), initial.as_bytes().to_vec())
        .await;
    cx.update(|_, cx| {
        SettingsStore::update(cx, |store, cx| {
            store.set_user_settings(initial, cx).unwrap()
        })
    });
    cx.simulate_resize(gpui::size(px(1000.), px(640.)));
    let search_bar = view.read_with(cx, |view, _| view.search_bar.clone());
    for (path, typed, expected) in [
        ("tab_size", "0", 1.0),
        ("tab_size", "200", 128.0),
        ("indent_guides.line_width", "18", 10.0),
        ("indent_guides.active_line_width", "0", 1.0),
        ("workspace_sidebar.default_width", "950", 800.0),
        ("workspace_terminal.default_width", "100", 300.0),
        ("terminal.minimum_contrast", "150", 106.0),
        ("terminal.max_scroll_history_lines", "150000", 100000.0),
        ("repl.max_lines", "0", 1.0),
        ("repl.max_lines", "100000", 256.0),
        ("repl.max_columns", "100000", 512.0),
        ("repl.max_columns", "0", 0.0),
        ("terminal.scroll_multiplier", "0", 0.01),
        ("scroll_sensitivity", "-12", 0.01),
        ("fast_scroll_sensitivity", "0", 0.01),
    ] {
        view.update_in(cx, |view, window, cx| view.open_path(path, window, cx));
        cx.run_until_parked();
        let input = editors
            .borrow()
            .iter()
            .rev()
            .filter_map(WeakEntity::upgrade)
            .find(|editor| editor != &search_bar)
            .unwrap_or_else(|| panic!("missing numeric editor for {path}"));
        input.update_in(cx, |editor, window, cx| {
            editor.focus_handle(cx).focus(window, cx);
            editor.set_text(typed, window, cx);
        });
        cx.run_until_parked();
        search_bar.update_in(cx, |editor, window, cx| {
            editor.focus_handle(cx).focus(window, cx)
        });
        cx.run_until_parked();
        let text = fs.load(paths::settings_file()).await.unwrap();
        let json: Value = settings::parse_json_with_comments(&text).unwrap();
        let value = path.split('.').fold(&json, |value, key| &value[key]);
        assert_eq!(value.as_f64(), Some(expected), "{path}: {text}");
        assert_eq!(
            input.read_with(cx, |input, cx| input.text(cx)),
            expected.to_string(),
            "{path}"
        );
    }
}

#[gpui::test]
fn real_settings_pages_render_in_both_locales(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = make_view(window, cx);
        cx.set_global(audio::AvailableAudioDevices::default());
        view.list_state = ListState::new(0, gpui::ListAlignment::Top, px(0.)).measure_all();
        view.reset_list_state();
        view
    });
    let pages = view.read_with(cx, |view, _| {
        view.navbar_entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| entry.is_root.then_some(index))
            .collect::<Vec<_>>()
    });
    for (locale, width) in [
        (i18n::Locale::SimplifiedChinese, 720.),
        (i18n::Locale::English, 1024.),
    ] {
        cx.update(|_, cx| cx.set_global(locale));
        cx.simulate_resize(gpui::size(px(width), px(680.)));
        for &index in &pages {
            view.update_in(cx, |view, window, cx| {
                view.open_and_scroll_to_navbar_entry(index, None, false, window, cx);
                cx.notify();
            });
            cx.run_until_parked();
            view.read_with(cx, |view, _| {
                assert!(view.list_state.item_count() > 2);
                assert!(view.list_state.viewport_bounds().size.height > px(0.));
            });
        }
    }
}

#[gpui::test]
async fn project_edits_keep_inherited_shell_arguments_and_language_scope(cx: &mut TestAppContext) {
    use futures::FutureExt as _;
    let state = cx.update(|cx| {
        let state = settings_app(cx);
        let queue = ProjectSettingsUpdateQueue::new(cx);
        cx.set_global(queue);
        state
    });
    let fs = state.fs.as_fake();
    fs.insert_tree("/project", json!({"sub":{".zed":{"settings.json":"{}"}}}))
        .await;
    let project = Project::test(fs.clone(), ["/project".as_ref()], cx).await;
    let id = project.read_with(cx, |project, cx| {
        project.worktrees(cx).next().unwrap().read(cx).id()
    });
    let owner = cx.add_window(|window, cx| MultiWorkspace::test_new(project, window, cx));
    state.languages.register_extension_language(
        "Rust".into(),
        None,
        Default::default(),
        false,
        None,
        Arc::new(|| async { anyhow::bail!("unexpected language load") }.boxed()),
    );
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut view = SettingsWindow::test(window, cx);
        view.original_window = Some(owner);
        view.current_file = SettingsUiFile::Project((id, RelPath::empty_arc()));
        view.pages.clear();
        view.build_ui(window, cx);
        view.build_search_index(cx);
        view
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        SettingsStore::update(cx, |store, cx| {
            let user = json!({
                "terminal":{"shell":"system"},
                (std::env::consts::OS): {"terminal":{"shell":{"with_arguments":{
                    "program": "shell", "args": ["--login"], "title_override": "Old"
                }}}}
            });
            store.set_user_settings(&user.to_string(), cx).unwrap();
        });
    });
    let shell_title = view.read_with(cx, |view, cx| {
        control::<String>(view, "terminal.shell.with_arguments.title_override", cx)
    });
    assert_eq!(shell_title.value.as_deref(), Some("Old"));
    let tabs = view.update_in(cx, |view, window, cx| {
        view.current_file =
            SettingsUiFile::Project((id, RelPath::from_unix_str("sub").unwrap().into_arc()));
        view.open_path("languages.Rust.hard_tabs", window, cx);
        assert_eq!(view.current_language().map(AsRef::as_ref), Some("Rust"));
        control::<bool>(view, "hard_tabs", cx)
    });
    cx.update(|window, cx| {
        (shell_title.on_change)(Some("New".to_string()), window, cx);
        (tabs.on_change)(Some(true), window, cx);
        view.update(cx, |view, _| {
            view.current_file = SettingsUiFile::User;
            view.sub_page_stack.clear();
        });
    });
    cx.run_until_parked();
    let text = fs
        .load("/project/sub/.zed/settings.json".as_ref())
        .await
        .unwrap();
    let json: Value = settings::parse_json_with_comments(&text).unwrap();
    assert_eq!(json["languages"]["Rust"]["hard_tabs"], true, "{text}");
    assert!(json.get("hard_tabs").is_none());
    assert!(json.get("terminal").is_none());
    let root = fs
        .load("/project/.zed/settings.json".as_ref())
        .await
        .unwrap();
    let json: Value = settings::parse_json_with_comments(&root).unwrap();
    assert!(json.get("languages").is_none());
    assert_eq!(
        json["terminal"]["shell"],
        json!({"with_arguments":{"program":"shell","args":["--login"],"title_override":"New"}})
    );
    assert!(!fs.is_file(paths::settings_file()).await);
}

#[gpui::test]
async fn switching_icon_theme_modes_uses_the_fork_default(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    let fs = cx.update(|_, cx| <dyn Fs>::global(cx));
    fs.create_dir(paths::config_dir()).await.unwrap();
    view.update_in(cx, |view, window, cx| {
        let mode = control::<settings::IconThemeSelectionDiscriminants>(view, "icon_theme", cx);
        (mode.on_change)(
            Some(settings::IconThemeSelectionDiscriminants::Dynamic),
            window,
            cx,
        );
    });
    cx.run_until_parked();
    let text = fs.load(paths::settings_file()).await.unwrap();
    let json: Value = settings::parse_json_with_comments(&text).unwrap();
    assert_eq!(
        json["icon_theme"],
        json!({"mode":"system","light":"Claude Icons","dark":"Claude Icons"})
    );
}

#[gpui::test]
fn canonical_paths_cover_dynamic_fields_and_legacy_links(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.read_with(cx, |view, _| {
        for (path, parent) in [
            ("theme.dark", "theme"),
            ("icon_theme.mode", "icon_theme"),
            ("buffer_line_height.custom", "buffer_line_height"),
            ("gutter.git_gutter_width.custom", "gutter.git_gutter_width"),
            (
                "project_panel.title_tooltip_delay.custom",
                "project_panel.title_tooltip_delay",
            ),
            ("autosave.after_delay.milliseconds", "autosave"),
            ("git.enable_diff", "git.disable_git"),
            ("terminal.shell.with_arguments.args", "terminal.shell"),
            (
                "terminal.working_directory.always.directory",
                "terminal.working_directory",
            ),
            (
                "markdown_preview.max_width",
                "markdown_preview.limit_content_width",
            ),
            ("markdown_preview.theme.light", "markdown_preview.theme"),
            (
                "workspace_terminal.default_width",
                "workspace_terminal.flexible",
            ),
        ] {
            let target = view.filter_by_json_path(path);
            assert_eq!(target.len(), 1, "{path}");
            assert_eq!(target, view.filter_by_json_path(parent), "{path}");
        }
        for (previous, key) in [
            ("languages.$(language).tab_size", "tab_size"),
            ("terminal.working_directory$", "terminal.working_directory"),
            ("icon_theme$string", "icon_theme"),
            ("git.inline_blame.location", "git.inline_blame.enabled"),
            ("session.trust_all_projects", "session.trust_all_worktrees"),
            ("prettier.options", "prettier"),
            ("editor.search.center_on_match", "search.center_on_match"),
            ("file_type_associations", "file_types"),
            ("settings_profiles", "profiles"),
            ("preview_channel_settings", "preview"),
        ] {
            let target = view.filter_by_json_path(previous);
            assert_eq!(target.len(), 1, "{previous}");
            assert_eq!(target, view.filter_by_json_path(key));
        }
    });
}

#[gpui::test]
fn inactive_settings_name_the_required_choice(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.update(cx, |view, cx| {
        SettingsStore::update(cx, |store, cx| {
            store
                .set_user_settings(
                    r#"{"git":{"disable_git":true},"workspace_terminal":{"flexible":true}}"#,
                    cx,
                )
                .unwrap();
        });
        for (locale, option, off) in [
            (i18n::Locale::English, "With Arguments", "Off"),
            (i18n::Locale::SimplifiedChinese, "带参数", "关"),
        ] {
            cx.set_global(locale);
            for (path, choice) in [
                ("terminal.shell.with_arguments.program", option),
                ("workspace_terminal.default_width", off),
                ("git.enable_status", off),
            ] {
                let [index] = view.filter_by_json_path(path)[..] else {
                    panic!("expected one result for {path}");
                };
                let entry = &view.search_index.as_ref().unwrap().key_lut[index];
                let SettingsPageItem::DynamicItem(item) =
                    &view.pages[entry.page_index].items[entry.item_index]
                else {
                    panic!("expected a dynamic setting for {path}");
                };
                let selected =
                    (item.pick_discriminant)(SettingsStore::global(cx).merged_settings());
                let hint = item.inactive_hint(path, selected, cx).unwrap();
                assert!(hint.contains(choice), "{path}: {hint}");
            }
        }
    });
}

#[gpui::test]
fn a_project_search_does_not_leave_headers_for_hidden_user_settings(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.update_in(cx, |view, window, cx| {
        view.current_file =
            SettingsUiFile::Project((WorktreeId::from_usize(1), RelPath::empty_arc()));
        for key in [
            "modeline_lines",
            "theme.dark",
            "global_lsp_settings.request_timeout",
        ] {
            assert!(matches!(
                view.fallback_target_for_path(key),
                Some(SettingsFileTarget::User)
            ));
            view.open_path(key, window, cx);
            assert!(
                view.filter_table.iter().flatten().all(|visible| !visible),
                "{key}"
            );
        }
        assert!(
            view.fallback_target_for_path("file_scan_exclusions")
                .is_none()
        );
        view.open_path("file_scan_exclusions", window, cx);
        assert_eq!(view.visible_page_items().count(), 2);
    });
}

#[gpui::test]
fn nested_files_only_offer_settings_read_from_subdirectories(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.update_in(cx, |view, window, cx| {
        let id = WorktreeId::from_usize(1);
        view.current_file =
            SettingsUiFile::Project((id, RelPath::from_unix_str("sub").unwrap().into_arc()));
        for key in [
            "terminal.shell",
            "terminal.working_directory",
            "terminal.env",
            "terminal.path_hyperlink_timeout_ms",
            "scan_symlinks",
            "file_scan_exclusions",
            "file_scan_inclusions",
            "file_scan_depth",
            "private_files",
            "hidden_files",
        ] {
            assert_eq!(
                view.fallback_target_for_path(key),
                Some(SettingsFileTarget::Project(id)),
                "{key}"
            );
            view.open_path(key, window, cx);
            assert!(
                view.filter_table.iter().flatten().all(|visible| !visible),
                "{key}"
            );
        }
        for key in ["read_only_files", "file_types", "tab_size"] {
            assert!(view.fallback_target_for_path(key).is_none(), "{key}");
            view.open_path(key, window, cx);
            assert_eq!(view.visible_page_items().count(), 2, "{key}");
        }

        // The previous scope must not be editable during an asynchronous search.
        view.search_bar.update(cx, |editor, cx| {
            editor.set_text("terminal", window, cx);
        });
        view.build_ui(window, cx);
        for (page, visible) in view.pages.iter().zip(&view.filter_table) {
            for (item, shown) in page.items.iter().zip(visible) {
                if *shown && let Some(scope) = item.files() {
                    assert!(scope.contains(SUBDIRECTORY), "{item:?}");
                }
            }
        }
    });
}

#[gpui::test]
fn language_fields_follow_the_same_precedence_as_the_editor(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    view.update(cx, |view, cx| {
        let name = SharedString::new_static("TestLang");
        let id = WorktreeId::from_usize(8);
        let project = SettingsUiFile::Project((id, RelPath::empty_arc()));
        let tabs = |file: &SettingsUiFile, cx: &App| {
            let field = field(view, "tab_size").field.resolve(file, Some(&name), cx);
            let control = field
                .control
                .downcast::<FieldControl<NonZeroU32>>()
                .unwrap();
            (control.value.unwrap().get(), field.state.reset.is_some())
        };
        SettingsStore::update(cx, |store, cx| {
            let extensions = settings::ExtensionsSettingsContent {
                all_languages: serde_json::from_value(json!({
                    "languages": {"TestLang": {"tab_size": 2}}
                }))
                .unwrap(),
            };
            store.set_extension_settings(extensions, cx).unwrap();
        });
        assert_eq!(tabs(&SettingsUiFile::User, cx), (2, false));
        SettingsStore::update(cx, |store, cx| {
            store.set_global_settings(r#"{"tab_size":3}"#, cx).unwrap();
        });
        assert_eq!(tabs(&project, cx), (3, false));
        SettingsStore::update(cx, |store, cx| {
            store.set_user_settings(r#"{"tab_size":5}"#, cx).unwrap();
        });
        assert_eq!(tabs(&SettingsUiFile::User, cx), (5, false));
        SettingsStore::update(cx, |store, cx| {
            store
                .set_user_settings(
                    r#"{"tab_size":5,"languages":{"TestLang":{"tab_size":6}}}"#,
                    cx,
                )
                .unwrap();
        });
        assert_eq!(tabs(&SettingsUiFile::User, cx), (6, true));
        assert_eq!(tabs(&project, cx), (6, false));
        for (json, expected) in [
            (json!({"tab_size": 7}), (7, false)),
            (
                json!({"tab_size": 7, "languages":{"TestLang":{"tab_size": 8}}}),
                (8, true),
            ),
        ] {
            SettingsStore::update(cx, |store, cx| {
                store
                    .set_local_settings(
                        id,
                        LocalSettingsPath::InWorktree(RelPath::empty_arc()),
                        LocalSettingsKind::Settings,
                        Some(&json.to_string()),
                        cx,
                    )
                    .unwrap();
            });
            assert_eq!(tabs(&project, cx), expected);
        }
    });
}

#[gpui::test]
async fn missing_project_json_is_initialized_only_in_the_editor(cx: &mut TestAppContext) {
    let state = cx.update(settings_app);
    let fs = state.fs.as_fake();
    fs.insert_tree("/project", json!({})).await;
    let project = Project::test(fs.clone(), ["/project".as_ref()], cx).await;
    let id = project.read_with(cx, |project, cx| {
        project.worktrees(cx).next().unwrap().read(cx).id()
    });
    let owner = cx.add_window(|window, cx| {
        let workspace = cx.new(|cx| Workspace::new(None, project, state, window, cx));
        MultiWorkspace::new(workspace, window, cx)
    });
    let view = cx.add_window(|window, cx| SettingsWindow::new(Some(owner), window, cx));
    view.update(cx, |view, window, cx| {
        select_settings_file_target(SettingsFileTarget::Project(id), view, window, cx);
        view.open_settings_json(Some(json_key_path("terminal.env", None)), window, cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    owner
        .update(cx, |owner, _, cx| {
            let editor = owner
                .workspace()
                .read(cx)
                .active_item_as::<Editor>(cx)
                .unwrap();
            assert_eq!(
                editor.read(cx).text(cx),
                initial_project_settings_content().replace("\r\n", "\n")
            );
        })
        .unwrap();
    assert!(!fs.is_file("/project/.zed/settings.json".as_ref()).await);
}

#[gpui::test]
async fn project_target_and_json_navigation_respect_nested_files(cx: &mut TestAppContext) {
    let state = cx.update(settings_app);
    let fs = state.fs.as_fake();
    let nested = r#"{"tab_size":8,"read_only_files":["build","out"]}"#;
    fs.insert_tree("/project", json!({"sub":{}})).await;
    let project = Project::test(fs.clone(), ["/project".as_ref()], cx).await;
    let id = project.read_with(cx, |project, cx| {
        project.worktrees(cx).next().unwrap().read(cx).id()
    });
    fs.insert_tree("/other", json!({})).await;
    let other = Project::test(fs.clone(), ["/other".as_ref()], cx).await;
    let owner = cx.add_window(|window, cx| {
        let workspace = cx.new(|cx| Workspace::new(None, other, state.clone(), window, cx));
        MultiWorkspace::new(workspace, window, cx)
    });
    owner
        .update(cx, |owner, window, cx| {
            owner.retain_active_workspace(cx);
            let target = cx.new(|cx| Workspace::new(None, project, state, window, cx));
            owner.add(target.clone(), window, cx);
            assert_ne!(owner.workspace(), &target);
        })
        .unwrap();
    cx.executor().run_until_parked();
    fs.pause_events();
    fs.insert_tree("/project/sub/.zed", json!({"settings.json":nested}))
        .await;
    let sub = RelPath::from_unix_str("sub").unwrap().into_arc();
    cx.update(|cx| {
        SettingsStore::update(cx, |store, cx| {
            store.set_user_settings(r#"{"tab_size":6}"#, cx).unwrap();
            store
                .set_local_settings(
                    id,
                    LocalSettingsPath::InWorktree(sub.clone()),
                    LocalSettingsKind::Settings,
                    Some(nested),
                    cx,
                )
                .unwrap();
        });
    });
    let view = cx.add_window(|window, cx| SettingsWindow::new(Some(owner), window, cx));
    view.update(cx, |view, window, cx| {
        select_settings_file_target(SettingsFileTarget::Project(id), view, window, cx);
        assert_eq!(
            view.current_file,
            SettingsUiFile::Project((id, RelPath::empty_arc()))
        );
        assert_eq!(
            control::<NonZeroU32>(view, "tab_size", cx).value,
            NonZeroU32::new(6)
        );
        let child = view
            .files
            .iter()
            .position(|(file, _)| file == &SettingsUiFile::Project((id, sub.clone())))
            .expect("nested file independently selectable");
        view.change_file(child, window, cx);
        assert_eq!(
            control::<NonZeroU32>(view, "tab_size", cx).value,
            NonZeroU32::new(8)
        );
        view.open_settings_json(Some(json_key_path("read_only_files", None)), window, cx);
    })
    .unwrap();
    cx.executor().run_until_parked();
    fs.unpause_events_and_flush();
    let editor = owner
        .update(cx, |owner, _, cx| {
            assert!(
                owner
                    .workspace()
                    .read(cx)
                    .project()
                    .read(cx)
                    .worktree_for_id(id, cx)
                    .is_some(),
                "opening a setting should activate its workspace"
            );
            owner
                .workspace()
                .read(cx)
                .active_item_as::<Editor>(cx)
                .unwrap()
        })
        .unwrap();
    editor.update(cx, |editor, cx| {
        let selection = editor
            .selections
            .newest::<MultiBufferOffset>(&editor.display_snapshot(cx));
        assert_eq!(editor.text(cx), nested);
        assert_eq!(
            &nested[selection.start.0..selection.end.0],
            r#"["build","out"]"#
        );
    });
    assert!(!fs.is_file("/project/.zed/settings.json".as_ref()).await);
    assert_eq!(
        fs.load("/project/sub/.zed/settings.json".as_ref())
            .await
            .unwrap(),
        nested
    );
}

#[gpui::test]
async fn removing_overrides_keeps_sibling_settings(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(make_view);
    let fs = cx.update(|_, cx| <dyn Fs>::global(cx));
    fs.create_dir(paths::config_dir()).await.unwrap();
    let text = r#"{
        "icon_theme": "My Icons",
        "buffer_font_size": 22,
        "terminal": {"font_size": 18, "bell": "system"},
        "tab_size": 6,
        "languages": {"Rust": {"tab_size": 4, "hard_tabs": true}}
    }"#;
    fs.as_fake()
        .insert_file(paths::settings_file(), text.as_bytes().to_vec())
        .await;
    view.update_in(cx, |view, window, cx| {
        SettingsStore::update(cx, |store, cx| {
            store.set_user_settings(text, cx).unwrap();
        });
        for (key, language) in [
            ("icon_theme", None),
            ("terminal.font_size", None),
            ("tab_size", Some(SharedString::new_static("Rust"))),
        ] {
            let field = field(view, key)
                .field
                .resolve(&view.current_file, language.as_ref(), cx);
            let reset = field
                .state
                .reset
                .unwrap_or_else(|| panic!("missing reset for {key}"));
            reset(window, cx);
        }
    });
    cx.run_until_parked();
    let text = fs.load(paths::settings_file()).await.unwrap();
    let json: Value = settings::parse_json_with_comments(&text).unwrap();
    assert_eq!(
        json,
        json!({
            "buffer_font_size": 22,
            "terminal": {"bell": "system"},
            "tab_size": 6,
            "languages": {"Rust": {"hard_tabs": true}}
        })
    );
}

#[gpui::test]
fn indexed_keys_exist_in_the_correct_json_schema(cx: &mut TestAppContext) {
    fn contains(root: &Value, schema: &Value, path: &[String]) -> bool {
        let Some((next, rest)) = path.split_first() else {
            return true;
        };
        if let Some(property) = schema["properties"].get(next) {
            return contains(root, property, rest);
        }
        if let Some(reference) = schema["$ref"].as_str().and_then(|s| s.strip_prefix('#'))
            && let Some(target) = root.pointer(reference)
        {
            return contains(root, target, path);
        }
        ["anyOf", "oneOf", "allOf"].iter().any(|kind| {
            schema[*kind]
                .as_array()
                .is_some_and(|schemas| schemas.iter().any(|sub| contains(root, sub, path)))
        })
    }

    let params = settings::SettingsJsonSchemaParams {
        language_names: &["Rust".to_owned()],
        font_names: &[],
        theme_names: &[],
        icon_theme_names: &[],
        lsp_adapter_names: &[],
        action_names: &[],
        action_documentation: &HashMap::default(),
        deprecations: &HashMap::default(),
        deprecation_messages: &HashMap::default(),
    };
    let user = SettingsStore::json_schema(&params);
    let project = SettingsStore::project_json_schema(&params);
    let (view, cx) = cx.add_window_view(make_view);
    view.read_with(cx, |_, cx| {
        for os in ["windows", "macos", "linux"] {
            let pages = page_data::settings_data_for_platform(cx, os);
            for item in fields(&pages) {
                let path = item.field.json_path().unwrap();
                for (mask, schema) in [(USER, &user), (PROJECT, &project)] {
                    if !item.files.contains(mask) {
                        continue;
                    }
                    let key = json_key_path(path, None);
                    assert!(contains(schema, schema, &key), "{mask:?}: {path}");
                    if item.field.is_language() {
                        let key = json_key_path(path, Some("Rust"));
                        assert!(contains(schema, schema, &key), "{mask:?}: {key:?}");
                    }
                }
            }
        }
    });
}

#[gpui::test]
async fn opening_a_missing_permission_rule_does_not_write_a_policy(cx: &mut TestAppContext) {
    let state = cx.update(settings_app);
    let fs = state.fs.as_fake();
    let user = r#"{
        // Keep this file unchanged.
        "experimental":{"permissions":{"default":"denied"}}
    }"#;
    fs.create_dir(paths::config_dir()).await.unwrap();
    fs.insert_file(paths::settings_file(), user.as_bytes().to_vec())
        .await;
    let project = Project::test(fs.clone(), [], cx).await;
    let owner = cx.add_window(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let settings = cx.add_window(|window, cx| SettingsWindow::new(Some(owner), window, cx));
    settings
        .update(cx, |view, window, cx| {
            let keys = json_key_path("experimental.permissions.resources", None);
            view.open_settings_json(Some(keys), window, cx);
        })
        .unwrap();
    cx.executor().run_until_parked();
    let editor = owner
        .update(cx, |owner, _, cx| {
            owner
                .workspace()
                .read(cx)
                .active_item_as::<Editor>(cx)
                .unwrap()
        })
        .unwrap();
    editor.update(cx, |editor, cx| {
        let cursor = editor
            .selections
            .newest::<MultiBufferOffset>(&editor.display_snapshot(cx));
        assert_eq!(editor.text(cx), user);
        assert_eq!(cursor.start, cursor.end);
        assert!(user[cursor.start.0..].starts_with(r#""default""#));
    });
    assert_eq!(fs.load(paths::settings_file()).await.unwrap(), user);
}
