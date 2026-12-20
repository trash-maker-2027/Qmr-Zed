use audio::AvailableAudioDevices;
use cpal::DeviceId;
use gpui::{AnyElement, App, SharedString, Window};
use settings::AudioOutputDeviceName;
use ui::{ContextMenu, FluentBuilder, IconPosition, IntoElement, PopoverMenu, PopoverMenuHandle};
use util::ResultExt as _;

use crate::{
    FieldControl, SettingsFieldMetadata, render_picker_trigger_button, wire_picker_trigger_a11y,
};

pub(crate) fn render_output_audio_device_dropdown(
    field: FieldControl<AudioOutputDeviceName>,
    _metadata: Option<&SettingsFieldMetadata>,
    title: &'static str,
    description: &'static str,
    _window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    audio::ensure_devices_initialized(cx);
    let configured = field.value.and_then(|device| device.0);
    let current_id = configured
        .as_deref()
        .and_then(|id| id.parse::<DeviceId>().ok());
    let current = cx
        .global::<AvailableAudioDevices>()
        .0
        .iter()
        .find(|device| Some(&device.id) == current_id.as_ref());
    let label = match current {
        Some(device) => SharedString::from(device.desc.name().to_string()),
        None if configured.is_some() => i18n::text("Unavailable (using system default)", cx),
        None => i18n::text("System Default", cx),
    };
    let handle = PopoverMenuHandle::default();
    PopoverMenu::new("output-audio-device-dropdown")
        .trigger(wire_picker_trigger_a11y(
            render_picker_trigger_button("audio-device".into(), label)
                .aria_label(title)
                .when(!description.is_empty(), |button| {
                    button.aria_description(description)
                }),
            handle.clone(),
        ))
        .menu(move |window, cx| {
            let current_id = current_id.clone();
            let on_change = field.on_change.clone();
            let menu = ContextMenu::build_persistent(window, cx, move |menu, _, cx| {
                let devices = &cx.global::<AvailableAudioDevices>().0;
                let mut menu = menu.keep_open_on_confirm(false).toggleable_entry(
                    i18n::text("System Default", cx),
                    !devices
                        .iter()
                        .any(|device| Some(&device.id) == current_id.as_ref()),
                    IconPosition::Start,
                    None,
                    {
                        let on_change = on_change.clone();
                        move |window, cx| on_change(None, window, cx)
                    },
                );
                for device in devices {
                    let on_change = on_change.clone();
                    let id = device.id.to_string();
                    menu = menu.toggleable_entry(
                        device.to_string(),
                        Some(&device.id) == current_id.as_ref(),
                        IconPosition::Start,
                        None,
                        move |window, cx| {
                            on_change(Some(AudioOutputDeviceName(Some(id.clone()))), window, cx)
                        },
                    );
                }
                menu
            });
            let devices = audio::refresh_audio_devices(cx);
            menu.update(cx, |_, cx| {
                cx.spawn_in(window, async move |menu, cx| {
                    devices.await;
                    if let Some(menu) = menu.upgrade() {
                        menu.update_in(cx, |menu, window, cx| {
                            menu.rebuild(window, cx);
                            menu.select_toggled_or_first(window, cx);
                        })
                        .log_err();
                    }
                })
                .detach();
            });
            Some(menu)
        })
        .with_handle(handle)
        .into_any_element()
}
