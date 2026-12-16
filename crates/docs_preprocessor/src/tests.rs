use super::*;
use serde_json::json;

#[test]
fn test_find_binding_prefers_exact_match_over_parameterized() {
    let keymap: KeymapFile = serde_json::from_value(json!([
        {
            "bindings": {
                "ctrl-tab": "workspace_sidebar::ToggleTerminalSwitcher",
                "ctrl-shift-tab": ["workspace_sidebar::ToggleTerminalSwitcher", { "select_last": true }]
            }
        }
    ]))
    .unwrap();

    let binding = find_binding_in_keymap(&keymap, "workspace_sidebar::ToggleTerminalSwitcher");
    assert_eq!(binding.as_deref(), Some("ctrl-tab"));
}

#[test]
fn test_find_binding_falls_back_to_parameterized_match() {
    let keymap: KeymapFile = serde_json::from_value(json!([
        {
            "bindings": {
                "ctrl-shift-tab": ["workspace_sidebar::ToggleTerminalSwitcher", { "select_last": true }]
            }
        }
    ]))
    .unwrap();

    let binding = find_binding_in_keymap(&keymap, "workspace_sidebar::ToggleTerminalSwitcher");
    assert_eq!(binding.as_deref(), Some("ctrl-shift-tab"));
}

#[test]
fn test_find_binding_prefers_exact_match_regardless_of_order() {
    let keymap: KeymapFile = serde_json::from_value(json!([
        {
            "bindings": {
                "ctrl-shift-tab": ["workspace_sidebar::ToggleTerminalSwitcher", { "select_last": true }],
                "ctrl-tab": "workspace_sidebar::ToggleTerminalSwitcher"
            }
        }
    ]))
    .unwrap();

    let binding = find_binding_in_keymap(&keymap, "workspace_sidebar::ToggleTerminalSwitcher");
    assert_eq!(binding.as_deref(), Some("ctrl-tab"));
}

#[test]
fn test_find_binding_later_section_overrides_earlier() {
    let keymap: KeymapFile = serde_json::from_value(json!([
        { "bindings": { "ctrl-a": "some::Action" } },
        { "bindings": { "ctrl-b": "some::Action" } }
    ]))
    .unwrap();

    let binding = find_binding_in_keymap(&keymap, "some::Action");
    assert_eq!(binding.as_deref(), Some("ctrl-b"));
}

#[test]
fn markdown_source_preserves_code_without_breaking_the_page() {
    let markdown = "<script>let text = 'QMR Zed';</script>\n";
    let embedded = page_source_json(markdown).expect("encode Markdown");
    assert!(!embedded.contains('<'));
    assert_eq!(
        serde_json::from_str::<String>(&embedded).expect("decode"),
        markdown
    );
}

#[test]
fn page_title_includes_the_fork_name_once() {
    let default = "QMR Zed documentation";
    assert_eq!(
        page_title("Getting Started with QMR Zed", default),
        "Getting Started with QMR Zed"
    );
    assert_eq!(
        page_title(r#""Windows & Projects""#, default),
        "Windows &amp; Projects | QMR Zed documentation"
    );
    assert_eq!(
        page_title("</title>", default),
        "&lt;/title&gt; | QMR Zed documentation"
    );
}
