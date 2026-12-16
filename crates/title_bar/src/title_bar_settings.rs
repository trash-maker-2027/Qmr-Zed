use gpui::{Pixels, Window, WindowButtonLayout, px, rems};
use settings::{RegisterSetting, Settings, SettingsContent, TitleBarFontSize};
use ui::LabelSize;

#[derive(Copy, Clone, Debug, RegisterSetting)]
pub struct TitleBarSettings {
    pub font_size: Pixels,
    pub show_project_items: bool,
    pub show_user_menu: bool,
    pub open_menus_on_hover: bool,
    pub button_layout: Option<WindowButtonLayout>,
}

impl TitleBarSettings {
    pub fn label_size(&self, window: &Window) -> LabelSize {
        LabelSize::Custom(rems(self.font_size / window.rem_size()))
    }
}

impl Settings for TitleBarSettings {
    fn from_settings(s: &SettingsContent) -> Self {
        let content = s.title_bar.clone().unwrap();
        TitleBarSettings {
            font_size: px(content.font_size.map_or(12., |size| {
                size.0.clamp(TitleBarFontSize::MIN, TitleBarFontSize::MAX)
            })),
            show_project_items: content.show_project_items.unwrap(),
            show_user_menu: content.show_user_menu.unwrap(),
            open_menus_on_hover: content.open_menus_on_hover.unwrap(),
            button_layout: content.button_layout.unwrap_or_default().into_layout(),
        }
    }
}
