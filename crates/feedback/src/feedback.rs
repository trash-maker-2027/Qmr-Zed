use extension_host::ExtensionStore;
use gpui::{App, ClipboardItem, PromptLevel, actions};
use release_channel::REPOSITORY_URL;
use system_specs::{CopySystemSpecsIntoClipboard, SystemSpecs};
use util::ResultExt;
use workspace::Workspace;
use zed_actions::feedback::{FileBugReport, RequestFeature};

actions!(
    zed,
    [
        /// Opens the QMR Zed repository on GitHub.
        #[action(deprecated_aliases = ["zed::OpenZedRepo"])]
        OpenQmrZedRepo,
        /// Copies installed extensions to the clipboard for bug reports.
        CopyInstalledExtensionsIntoClipboard
    ]
);

pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, _| {
        workspace
            .register_action(|_, _: &CopySystemSpecsIntoClipboard, window, cx| {
                let specs = SystemSpecs::new(window, cx, client::os_name(), client::os_version());
                let message = i18n::static_text("Copied into clipboard", cx);
                let ok = i18n::static_text("OK", cx);

                cx.spawn_in(window, async move |_, cx| {
                    let specs = specs.await.to_string();

                    cx.update(|_, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(specs.clone()))
                    })
                    .log_err();

                    cx.prompt(PromptLevel::Info, message, Some(&specs), &[ok])
                        .await
                })
                .detach();
            })
            .register_action(|_, _: &CopyInstalledExtensionsIntoClipboard, window, cx| {
                let clipboard_text = format_installed_extensions_for_clipboard(cx);
                cx.write_to_clipboard(ClipboardItem::new_string(clipboard_text.clone()));
                drop(window.prompt(
                    PromptLevel::Info,
                    i18n::static_text("Copied into clipboard", cx),
                    Some(&clipboard_text),
                    &[i18n::static_text("OK", cx)],
                    cx,
                ));
            })
            .register_action(|_, _: &RequestFeature, _, cx| {
                cx.open_url(&format!(
                    "{REPOSITORY_URL}/issues/new?template=12_feature_request.yml"
                ));
            })
            .register_action(|_, _: &FileBugReport, _, cx| {
                cx.open_url(&format!(
                    "{REPOSITORY_URL}/issues/new?template=10_bug_report.yml"
                ));
            })
            .register_action(|_, _: &OpenQmrZedRepo, _, cx| {
                cx.open_url(REPOSITORY_URL);
            });
    })
    .detach();
}

fn format_installed_extensions_for_clipboard(cx: &mut App) -> String {
    let store = ExtensionStore::global(cx);
    let store = store.read(cx);
    let mut lines = Vec::with_capacity(store.extension_index.extensions.len());

    for (extension_id, entry) in store.extension_index.extensions.iter() {
        let line = format!(
            "- {} ({}) v{}{}",
            entry.manifest.name,
            extension_id,
            entry.manifest.version,
            if entry.dev { " (dev)" } else { "" }
        );
        lines.push(line);
    }

    lines.sort();

    if lines.is_empty() {
        return "No extensions installed.".to_string();
    }

    format!(
        "Installed extensions ({}):\n{}",
        lines.len(),
        lines.join("\n")
    )
}
