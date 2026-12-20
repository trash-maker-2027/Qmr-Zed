use std::{
    any::{Any, TypeId, type_name},
    rc::Rc,
    sync::LazyLock,
};

use gpui::{App, ReadGlobal as _, SharedString, Window};
use settings::{
    LanguageSettingsContent, SettingsContent, SettingsFile, SettingsStore,
    UserSettingsContentExt as _,
};
use util::ResultExt as _;

use crate::{SettingsUiFile, update_settings_file};

pub(super) struct SettingField<T: 'static> {
    pub pick: fn(&SettingsContent) -> Option<&T>,
    pub write: fn(&mut SettingsContent, Option<T>, &App),
    pub json_path: Option<&'static str>,
}

pub(super) struct LanguageSettingField<T: 'static> {
    pub pick: fn(&LanguageSettingsContent) -> Option<&T>,
    pub write: fn(&mut LanguageSettingsContent, Option<T>),
    pub json_path: Option<&'static str>,
}

pub(super) struct ShellField<T: 'static> {
    pub path: &'static str,
    pub pick: fn(&settings::Shell) -> Option<&T>,
    pub write: fn(&mut Option<settings::Shell>, Option<T>),
}

pub(super) struct InheritedField<T: 'static> {
    field: SettingField<T>,
    fallback: fn(&SettingsContent) -> Option<&T>,
}

impl<T> SettingField<T> {
    pub fn with_fallback(self, fallback: fn(&SettingsContent) -> Option<&T>) -> InheritedField<T> {
        InheritedField {
            field: self,
            fallback,
        }
    }
}

pub(super) enum JsonSetting {
    Global(&'static str),
    Language(&'static str),
}

pub(super) type ResetAction = Box<dyn Fn(&mut Window, &mut App)>;

pub(super) struct FieldControl<T> {
    pub value: Option<T>,
    pub json_path: Option<&'static str>,
    pub on_change: Rc<dyn Fn(Option<T>, &mut Window, &mut App)>,
}

#[derive(Default)]
pub(super) struct FieldState {
    pub source: Option<SettingsFile>,
    pub reset: Option<ResetAction>,
    pub overridden_by: Option<String>,
}

pub(super) struct ResolvedField {
    pub control: Box<dyn Any>,
    pub state: FieldState,
}

pub(super) trait AnySettingField {
    fn json_path(&self) -> Option<&'static str>;
    fn is_language(&self) -> bool;
    fn type_name(&self) -> &'static str;
    fn control_type(&self) -> TypeId;
    fn resolve(
        &self,
        file: &SettingsUiFile,
        language: Option<&SharedString>,
        cx: &App,
    ) -> ResolvedField;
}

impl AnySettingField for JsonSetting {
    fn json_path(&self) -> Option<&'static str> {
        Some(match self {
            Self::Global(path) | Self::Language(path) => path,
        })
    }

    fn is_language(&self) -> bool {
        matches!(self, Self::Language(_))
    }

    fn type_name(&self) -> &'static str {
        type_name::<Self>()
    }

    fn control_type(&self) -> TypeId {
        TypeId::of::<Self>()
    }

    fn resolve(&self, _: &SettingsUiFile, _: Option<&SharedString>, _: &App) -> ResolvedField {
        ResolvedField {
            control: Box::new(()),
            state: FieldState::default(),
        }
    }
}

trait FieldDefinition {
    type Value: 'static;
    const LANGUAGE: bool = false;
    fn path(&self) -> Option<&'static str>;
    fn pick<'a>(
        &self,
        content: &'a SettingsContent,
        language: Option<&str>,
    ) -> Option<&'a Self::Value>;
    fn fallback<'a>(
        &self,
        _content: &'a SettingsContent,
        _language: Option<&str>,
    ) -> Option<&'a Self::Value> {
        None
    }
    fn writer(
        &self,
        _file: &SettingsUiFile,
        language: Option<&SharedString>,
        _: Option<&Self::Value>,
    ) -> impl Fn(&mut SettingsContent, Option<Self::Value>, &App) + Send + Clone + 'static;
}

impl<T> FieldDefinition for SettingField<T> {
    type Value = T;

    fn path(&self) -> Option<&'static str> {
        self.json_path
    }

    fn pick<'a>(&self, content: &'a SettingsContent, _: Option<&str>) -> Option<&'a T> {
        (self.pick)(content)
    }

    fn writer(
        &self,
        _file: &SettingsUiFile,
        _: Option<&SharedString>,
        _: Option<&Self::Value>,
    ) -> impl Fn(&mut SettingsContent, Option<T>, &App) + Send + Clone + 'static {
        self.write
    }
}

pub(super) struct LinkedDocksField;

impl FieldDefinition for LinkedDocksField {
    type Value = Vec<settings::DockPosition>;

    fn path(&self) -> Option<&'static str> {
        Some("resize_all_panels_in_dock")
    }

    fn pick<'a>(&self, content: &'a SettingsContent, _: Option<&str>) -> Option<&'a Self::Value> {
        content.workspace.resize_all_panels_in_dock.as_ref()
    }

    fn writer(
        &self,
        _: &SettingsUiFile,
        _: Option<&SharedString>,
        previous: Option<&Self::Value>,
    ) -> impl Fn(&mut SettingsContent, Option<Self::Value>, &App) + Send + Clone + 'static {
        let previous = previous.cloned().unwrap_or_default();
        move |content, value, _| {
            let setting = &mut content.workspace.resize_all_panels_in_dock;
            let (Some(current), Some(selected)) = (setting.as_mut(), value.as_ref()) else {
                *setting = value;
                return;
            };
            // Several switches can be clicked before the file watcher refreshes
            // the row. Apply only the changes relative to the displayed value.
            current.retain(|side| !previous.contains(side) || selected.contains(side));
            for side in selected {
                if !previous.contains(side) && !current.contains(side) {
                    current.push(*side);
                }
            }
        }
    }
}

impl<T> FieldDefinition for InheritedField<T> {
    type Value = T;

    fn path(&self) -> Option<&'static str> {
        self.field.json_path
    }

    fn pick<'a>(&self, content: &'a SettingsContent, _: Option<&str>) -> Option<&'a T> {
        (self.field.pick)(content)
    }

    fn fallback<'a>(&self, content: &'a SettingsContent, _: Option<&str>) -> Option<&'a T> {
        (self.fallback)(content)
    }

    fn writer(
        &self,
        _file: &SettingsUiFile,
        _: Option<&SharedString>,
        _: Option<&Self::Value>,
    ) -> impl Fn(&mut SettingsContent, Option<T>, &App) + Send + Clone + 'static {
        self.field.write
    }
}

// Local files are parsed as ProjectSettingsContent. The editor writes both
// file types through SettingsContent, where the same keys live under terminal.
pub(super) fn project_terminal(
    content: &SettingsContent,
) -> Option<&settings::ProjectTerminalSettingsContent> {
    content
        .project
        .terminal
        .as_ref()
        .or_else(|| content.terminal.as_ref().map(|terminal| &terminal.project))
}

impl<T> FieldDefinition for ShellField<T> {
    type Value = T;

    fn path(&self) -> Option<&'static str> {
        Some(self.path)
    }

    fn pick<'a>(&self, content: &'a SettingsContent, _: Option<&str>) -> Option<&'a T> {
        (self.pick)(project_terminal(content)?.shell.as_ref()?)
    }

    fn writer(
        &self,
        file: &SettingsUiFile,
        _: Option<&SharedString>,
        _: Option<&Self::Value>,
    ) -> impl Fn(&mut SettingsContent, Option<T>, &App) + Send + Clone + 'static {
        let file = file.to_settings();
        let write = self.write;
        move |content, value, cx| {
            // The shell is replaced as a unit. Editing one inherited member
            // must preserve the program, arguments and title from its parent.
            let shell = &mut content.terminal.get_or_insert_default().project.shell;
            if shell.is_none() {
                *shell = SettingsStore::global(cx)
                    .get_value_up_to_file(file.clone(), cx, |content| {
                        project_terminal(content)?.shell.clone()
                    })
                    .1;
            }
            write(shell, value);
        }
    }
}

impl<T> FieldDefinition for LanguageSettingField<T> {
    type Value = T;
    const LANGUAGE: bool = true;

    fn path(&self) -> Option<&'static str> {
        self.json_path
    }

    fn pick<'a>(&self, content: &'a SettingsContent, language: Option<&str>) -> Option<&'a T> {
        let all = &content.project.all_languages;
        (self.pick)(match language {
            Some(name) => all.languages.0.get(name)?,
            None => &all.defaults,
        })
    }

    fn fallback<'a>(&self, content: &'a SettingsContent, language: Option<&str>) -> Option<&'a T> {
        language?;
        (self.pick)(&content.project.all_languages.defaults)
    }

    fn writer(
        &self,
        _file: &SettingsUiFile,
        language: Option<&SharedString>,
        _: Option<&Self::Value>,
    ) -> impl Fn(&mut SettingsContent, Option<T>, &App) + Send + Clone + 'static {
        // Bind the language before queuing the write. The originating page may be
        // gone (or a different language selected) when the file is read.
        let language = language.cloned();
        let write = self.write;
        move |content, value, _| {
            let all = &mut content.project.all_languages;
            let target = match &language {
                Some(name) => all.languages.0.entry(name.to_string()).or_default(),
                None => &mut all.defaults,
            };
            write(target, value);
        }
    }
}

impl<F: FieldDefinition> AnySettingField for F
where
    F::Value: Clone + PartialEq + Send,
{
    fn json_path(&self) -> Option<&'static str> {
        self.path()
    }
    fn is_language(&self) -> bool {
        Self::LANGUAGE
    }
    fn type_name(&self) -> &'static str {
        type_name::<F::Value>()
    }
    fn control_type(&self) -> TypeId {
        TypeId::of::<FieldControl<F::Value>>()
    }

    fn resolve(
        &self,
        file: &SettingsUiFile,
        language: Option<&SharedString>,
        cx: &App,
    ) -> ResolvedField {
        let store = SettingsStore::global(cx);
        let target = file.to_settings();
        let name = language.map(AsRef::as_ref);
        let pick = |content| self.pick(content, name);
        let fallback = |content| self.fallback(content, name);
        let explicit = store.get_content_for_file(target.clone()).and_then(pick);
        // Compare against an empty file, not the built-in defaults. An explicit
        // override can match the default (or only share its enum discriminant).
        // A non-optional field such as suggest_extensions is present even in {}.
        static EMPTY: LazyLock<SettingsContent> = LazyLock::new(SettingsContent::default);
        let modified = explicit.is_some() && explicit != pick(&EMPTY);

        // AllLanguageSettingsContent merges each layer's root settings before
        // its language overrides. A project tab_size therefore beats a user
        // languages.Rust.tab_size. In contrast, a terminal font only falls
        // back to the editor font if no layer specifies the terminal font.
        let per_language = Self::LANGUAGE && name.is_some();
        let (source, value) = if per_language {
            store.get_value_from_file(target, cx, |content| {
                pick(content).or_else(|| fallback(content))
            })
        } else {
            let (source, value) = store.get_value_from_file(target.clone(), cx, pick);
            if value.is_some() {
                (source, value)
            } else {
                store.get_value_from_file(target, cx, fallback)
            }
        };
        let overridden_by = matches!(file, SettingsUiFile::User)
            .then(|| {
                override_source(store, cx, |content| {
                    self.pick(content, name) != self.pick(&EMPTY, name)
                        || ((per_language || explicit.is_none())
                            && self.fallback(content, name).is_some())
                })
            })
            .flatten();
        let file = file.clone();
        let json_path = self.path();
        let write = self.writer(&file, language, value);
        let on_change = Rc::new(move |value, window: &mut Window, cx: &mut App| {
            let write = write.clone();
            update_settings_file(
                file.clone(),
                window,
                cx,
                Box::new(move |content, cx| {
                    write(content, value, cx);
                }),
            )
            .log_err();
        });
        let reset = modified.then(|| {
            let on_change = on_change.clone();
            Box::new(move |window: &mut Window, cx: &mut App| on_change(None, window, cx))
                as ResetAction
        });
        ResolvedField {
            state: FieldState {
                source: value.map(|_| source),
                reset,
                overridden_by,
            },
            control: Box::new(FieldControl {
                json_path,
                value: value.cloned(),
                on_change,
            }),
        }
    }
}

fn override_source(
    store: &SettingsStore,
    cx: &App,
    is_set: impl Fn(&SettingsContent) -> bool,
) -> Option<String> {
    let user = store.raw_user_settings()?;
    if let Some(profile) = user.for_profile(cx)
        && (profile.base == settings::ProfileBase::Default || is_set(&profile.settings))
    {
        return Some(format!(
            "profiles.{}",
            cx.global::<settings::ActiveSettingsProfileName>().0
        ));
    }
    if user.for_os().is_some_and(&is_set) {
        return Some(std::env::consts::OS.into());
    }
    if user.for_release_channel().is_some_and(is_set) {
        return Some(release_channel::RELEASE_CHANNEL.dev_name().into());
    }
    None
}
