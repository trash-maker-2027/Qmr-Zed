use windows::Win32::System::Console::SCROLLLOCK_ON;

use super::*;

fn key_for_binding(name: &str, layout: HKL) -> Option<(VIRTUAL_KEY, u32)> {
    let key = match name {
        "enter" | "return" => VK_RETURN,
        "numpad_enter" | "numpadenter" => return Some((VK_RETURN, ENHANCED_KEY)),
        "backspace" => VK_BACK,
        "escape" | "esc" => VK_ESCAPE,
        "tab" => VK_TAB,
        "space" => VK_SPACE,
        "delete" => VK_DELETE,
        "insert" => VK_INSERT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" => VK_PRIOR,
        "pagedown" => VK_NEXT,
        "pause" => VK_PAUSE,
        "menu" => VK_APPS,
        name if name.starts_with('f') && name.len() > 1 => {
            let number = name.strip_prefix('f')?.parse::<u16>().ok()?;
            if !(1..=24).contains(&number) {
                return None;
            }
            VIRTUAL_KEY(VK_F1.0 + number - 1)
        }
        name => {
            let mut units = name.encode_utf16();
            let unit = units.next()?;
            if units.next().is_some() {
                return None;
            }
            let mapped = unsafe { VkKeyScanExW(unit, layout) };
            if mapped == -1 || mapped & !0x7ff != 0 {
                return None;
            }
            let mut flags = 0;
            if mapped & 0x100 != 0 {
                flags |= SHIFT_PRESSED;
            }
            if mapped & 0x200 != 0 {
                flags |= LEFT_CTRL_PRESSED;
            }
            if mapped & 0x400 != 0 {
                flags |= if mapped & 0x200 != 0 {
                    RIGHT_ALT_PRESSED
                } else {
                    LEFT_ALT_PRESSED
                };
            }
            return Some((VIRTUAL_KEY(mapped as u16 & 0xff), flags));
        }
    };
    let enhanced = matches!(
        key,
        VK_DELETE
            | VK_INSERT
            | VK_UP
            | VK_DOWN
            | VK_LEFT
            | VK_RIGHT
            | VK_HOME
            | VK_END
            | VK_PRIOR
            | VK_NEXT
            | VK_APPS
    );
    Some((key, if enhanced { ENHANCED_KEY } else { 0 }))
}

fn locks() -> u32 {
    let mut locks = 0;
    for (key, flag) in [
        (VK_NUMLOCK, NUMLOCK_ON),
        (VK_CAPITAL, CAPSLOCK_ON),
        (VK_SCROLL, SCROLLLOCK_ON),
    ] {
        if unsafe { GetKeyState(i32::from(key.0)) } & 1 != 0 {
            locks |= flag;
        }
    }
    locks
}

impl WindowsInput {
    // Explicit SendKeystroke bindings have no source scan code. Synthesize the
    // requested chord, without releasing modifiers held by the physical user.
    pub(super) fn synthesize(&self, stroke: &gpui::Keystroke) -> Option<Vec<Record>> {
        let layout = unsafe { GetKeyboardLayout(0) };
        let (key, mut requested) = key_for_binding(&stroke.key, layout)?;
        let modifiers = stroke.modifiers;
        if modifiers.function || modifiers.platform {
            return None;
        }
        if modifiers.shift {
            requested |= SHIFT_PRESSED;
        }
        if modifiers.control {
            requested |= LEFT_CTRL_PRESSED;
        }
        if modifiers.alt && requested & ALT == 0 {
            requested |= LEFT_ALT_PRESSED;
        }
        let scan = scan_code(key, 0, layout);
        if scan == 0 {
            return None;
        }
        let mut records = Vec::with_capacity(8);
        let mut control = locks();
        let mut added = Vec::new();
        let modifier_record = |key, flag, control, down| {
            let enhanced = matches!(flag, RIGHT_ALT_PRESSED | RIGHT_CTRL_PRESSED);
            Record {
                key,
                scan: scan_code(key, 0, layout),
                unit: 0,
                down,
                control: control | if enhanced { ENHANCED_KEY } else { 0 },
                layout: LayoutKeys::default(),
            }
        };
        for (key, mask) in [
            (VK_CONTROL, CTRL),
            (VK_MENU, ALT),
            (VK_SHIFT, SHIFT_PRESSED),
        ] {
            if requested & mask == 0 {
                continue;
            }
            let held = self.held_modifiers & mask;
            if held != 0 {
                control |= held;
            } else {
                let flag = requested & mask;
                control |= flag;
                added.push((key, flag));
                records.push(modifier_record(key, flag, control, true));
            }
        }
        let key_control = control | requested & ENHANCED_KEY;
        let mut state = key_state(key_control);
        let mut units = [0; 16];
        let probe = key_characters(key, scan, &state, layout, &mut units);
        let mut characters = probe;
        let mut caps_units = [0; 16];
        if key_control & CAPSLOCK_ON != 0 && translation_for_key(key, probe, key_control).is_some()
        {
            state[VK_CAPITAL.0 as usize] = 1;
            let caps = key_characters(key, scan, &state, layout, &mut caps_units);
            if !caps.is_empty() {
                characters = caps;
            }
        }
        let record = |unit, down| Record {
            key,
            scan,
            unit,
            down,
            control: key_control,
            layout: LayoutKeys::read(key, unit, key_control, layout),
        };
        // A synthetic binding has no TranslateMessage call to emit the units.
        let characters = if characters.is_empty() {
            &[0][..]
        } else {
            characters
        };
        records.extend(characters.iter().map(|&unit| record(unit, true)));
        records.push(record(single_unit(probe), false));
        for (modifier, flag) in added.into_iter().rev() {
            control &= !flag;
            records.push(modifier_record(modifier, flag, control, false));
        }
        Some(records)
    }
}
