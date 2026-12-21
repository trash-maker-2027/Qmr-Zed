use std::str::FromStr;
use std::sync::Arc;

use extension::ExtensionMetadata;
use extension_host::ExtensionStore;
use fuzzy::{StringMatch, StringMatchCandidate, match_strings};
use gpui::{App, DismissEvent, Entity, EventEmitter, Focusable, Task, WeakEntity, prelude::*};
use picker::{Picker, PickerDelegate};
use release_channel::ReleaseChannel;
use semver::Version;
use ui::{HighlightedLabel, ListItem, ListItemSpacing, prelude::*};
use util::ResultExt;
use workspace::ModalView;

pub struct ExtensionVersionSelector {
    picker: Entity<Picker<ExtensionVersionSelectorDelegate>>,
}

impl ModalView for ExtensionVersionSelector {}

impl EventEmitter<DismissEvent> for ExtensionVersionSelector {}

impl Focusable for ExtensionVersionSelector {
    fn focus_handle(&self, cx: &App) -> gpui::FocusHandle {
        self.picker.focus_handle(cx)
    }
}

impl Render for ExtensionVersionSelector {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        v_flex().child(self.picker.clone())
    }
}

impl ExtensionVersionSelector {
    pub fn new(
        delegate: ExtensionVersionSelectorDelegate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let picker = cx.new(|cx| Picker::uniform_list(delegate, window, cx));
        Self { picker }
    }
}

pub struct ExtensionVersionSelectorDelegate {
    selector: WeakEntity<ExtensionVersionSelector>,
    extension_versions: Vec<ExtensionMetadata>,
    candidates: Arc<Vec<StringMatchCandidate>>,
    selected_index: usize,
    matches: Vec<StringMatch>,
}

impl ExtensionVersionSelectorDelegate {
    pub fn new(
        selector: WeakEntity<ExtensionVersionSelector>,
        mut extension_versions: Vec<ExtensionMetadata>,
    ) -> Self {
        extension_versions.sort_unstable_by(|a, b| {
            let a_version = Version::from_str(&a.manifest.version);
            let b_version = Version::from_str(&b.manifest.version);

            match (a_version, b_version) {
                (Ok(a_version), Ok(b_version)) => b_version.cmp(&a_version),
                _ => b.published_at.cmp(&a.published_at),
            }
        });

        let candidates = extension_versions
            .iter()
            .enumerate()
            .map(|(index, extension)| {
                StringMatchCandidate::new(index, &format!("v{}", extension.manifest.version))
            })
            .collect::<Vec<_>>();
        let matches = candidates
            .iter()
            .map(|candidate| StringMatch {
                candidate_id: candidate.id,
                score: 0.0,
                positions: Default::default(),
                string: candidate.string.clone(),
            })
            .collect();

        Self {
            selector,
            extension_versions,
            candidates: Arc::new(candidates),
            selected_index: 0,
            matches,
        }
    }
}

impl PickerDelegate for ExtensionVersionSelectorDelegate {
    type ListItem = ui::ListItem;

    fn name() -> &'static str {
        "extension version selector"
    }

    fn placeholder_text(&self, _window: &mut Window, cx: &mut App) -> Arc<str> {
        i18n::static_text("Select extension version...", cx).into()
    }

    fn match_count(&self) -> usize {
        self.matches.len()
    }

    fn selected_index(&self) -> usize {
        self.selected_index
    }

    fn set_selected_index(
        &mut self,
        ix: usize,
        _window: &mut Window,
        _cx: &mut Context<Picker<Self>>,
    ) {
        self.selected_index = ix;
    }

    fn update_matches(
        &mut self,
        query: String,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> Task<()> {
        let background_executor = cx.background_executor().clone();
        let candidates = self.candidates.clone();

        cx.spawn_in(window, async move |this, cx| {
            let matches = match_strings(
                candidates,
                &query,
                false,
                true,
                100,
                Default::default(),
                background_executor,
            )
            .await;

            this.update(cx, |this, _cx| {
                this.delegate.matches = matches;
                this.delegate.selected_index = this
                    .delegate
                    .selected_index
                    .min(this.delegate.matches.len().saturating_sub(1));
            })
            .log_err();
        })
    }

    fn confirm(&mut self, _secondary: bool, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        if self.matches.is_empty() {
            self.dismissed(window, cx);
            return;
        }

        let candidate_id = self.matches[self.selected_index].candidate_id;
        let extension_version = &self.extension_versions[candidate_id];

        if !extension_host::is_version_compatible(ReleaseChannel::global(cx), extension_version) {
            return;
        }

        ExtensionStore::global(cx).update(cx, |store, cx| {
            store.install_extension(
                extension_version.id.clone(),
                extension_version.manifest.version.clone(),
                cx,
            );
        });
        self.dismissed(window, cx);
    }

    fn dismissed(&mut self, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        self.selector.update(cx, |_, cx| cx.emit(DismissEvent)).ok();
    }

    fn render_match(
        &self,
        ix: usize,
        selected: bool,
        _: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> Option<Self::ListItem> {
        let version_match = &self.matches.get(ix)?;
        let extension_version = &self.extension_versions.get(version_match.candidate_id)?;

        let is_version_compatible =
            extension_host::is_version_compatible(ReleaseChannel::global(cx), extension_version);
        let disabled = !is_version_compatible;

        Some(
            ListItem::new(ix)
                .inset(true)
                .spacing(ListItemSpacing::Sparse)
                .toggle_state(selected)
                .disabled(disabled)
                .child(
                    HighlightedLabel::new(
                        version_match.string.clone(),
                        version_match.positions.clone(),
                    )
                    .when(disabled, |label| label.color(Color::Muted)),
                )
                .end_slot(
                    h_flex()
                        .gap_2()
                        .when(!is_version_compatible, |this| {
                            this.child(Label::localized("Incompatible").color(Color::Muted))
                        })
                        .child(
                            Label::new(
                                extension_version
                                    .published_at
                                    .format("%Y-%m-%d")
                                    .to_string(),
                            )
                            .when(disabled, |label| label.color(Color::Muted)),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[gpui::test]
    fn selecting_a_version_downloads_it_without_a_trust_prompt(cx: &mut TestAppContext) {
        let _state = crate::init_test(cx);
        let requests = Arc::new(AtomicUsize::new(0));
        cx.update(|cx| cx.http_client()).as_fake().replace_handler({
            let requests = requests.clone();
            move |_, request| {
                assert_eq!(request.uri().path(), "/extensions/example/1.0.0/download");
                requests.fetch_add(1, Ordering::SeqCst);
                async {
                    Ok(http_client::Response::builder()
                        .status(503)
                        .body("offline".into())?)
                }
            }
        });
        let versions = ["1.0.0", "2.0.0"].map(|version| {
            serde_json::from_value(serde_json::json!({
                "id": "example", "name": "Example", "version": version, "schema_version": 1,
                "authors": [], "repository": "https://example.com", "provides": ["languages"],
                "published_at": "2026-01-01T00:00:00Z", "download_count": 1
            }))
            .expect("extension version")
        });
        let (selector, cx) = cx.add_window_view(|window, cx| {
            let delegate = ExtensionVersionSelectorDelegate::new(cx.weak_entity(), versions.into());
            ExtensionVersionSelector::new(delegate, window, cx)
        });
        let picker = selector.read_with(cx, |selector, _| selector.picker.clone());
        picker.update_in(cx, |picker, window, cx| {
            picker.delegate.set_selected_index(1, window, cx);
            picker.delegate.confirm(false, window, cx);
        });
        cx.run_until_parked();
        assert!(!cx.has_pending_prompt());
        assert_eq!(requests.load(Ordering::SeqCst), 1);
        cx.update(|_, cx| {
            use settings::Settings as _;
            assert!(
                extension_host::ExtensionSettings::get_global(cx).should_auto_update("example")
            );
        });
    }
}
