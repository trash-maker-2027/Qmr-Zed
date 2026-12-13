//! Windows Terminal 1.25 keyboard semantics (Microsoft, MIT; see
//! windows_input/LICENSE-MIT). The PTY requests Win32 input;
//! sending just one special key in that format changes how ConPTY parses Esc
//! for the rest of the session. See ../docs/windows-keyboard.md.

mod synthetic;
#[cfg(test)]
mod tests;
mod vt;

use alacritty_terminal::term::TermMode;
use gpui::{WindowsKeyEvent, WindowsKeyKind, WindowsKeyTranslation};
use windows::Win32::{
    System::Console::{
        CAPSLOCK_ON, ENHANCED_KEY, LEFT_ALT_PRESSED, LEFT_CTRL_PRESSED, NUMLOCK_ON,
        RIGHT_ALT_PRESSED, RIGHT_CTRL_PRESSED, SHIFT_PRESSED,
    },
    UI::Input::KeyboardAndMouse::*,
};

const ALT: u32 = LEFT_ALT_PRESSED | RIGHT_ALT_PRESSED;
const CTRL: u32 = LEFT_CTRL_PRESSED | RIGHT_CTRL_PRESSED;

#[derive(Default)]
pub(super) struct WindowsInput {
    last_key: Option<(VIRTUAL_KEY, u16)>,
    vt: vt::State,
    held_modifiers: u32,
}

#[derive(Clone, Copy)]
struct Record {
    key: VIRTUAL_KEY,
    scan: u16,
    unit: u16,
    down: bool,
    control: u32,
    layout: LayoutKeys,
}

impl Record {
    fn enhanced(self) -> bool {
        self.control & ENHANCED_KEY != 0
    }

    fn encode(self, mode: TermMode, state: &mut vt::State) -> String {
        if mode.contains(TermMode::WIN32_INPUT)
            && !mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL)
        {
            // TerminalCore emits one record per message, even on autorepeat.
            format!(
                "{}{};{};{};{};{};1_",
                mode.csi(),
                self.key.0,
                self.scan,
                self.unit,
                u8::from(self.down),
                self.control
            )
        } else {
            state.encode(self, mode)
        }
    }
}

fn modifier(key: VIRTUAL_KEY, enhanced: bool) -> u32 {
    match key {
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => SHIFT_PRESSED,
        VK_CONTROL if enhanced => RIGHT_CTRL_PRESSED,
        VK_CONTROL | VK_LCONTROL => LEFT_CTRL_PRESSED,
        VK_RCONTROL => RIGHT_CTRL_PRESSED,
        VK_MENU if enhanced => RIGHT_ALT_PRESSED,
        VK_MENU | VK_LMENU => LEFT_ALT_PRESSED,
        VK_RMENU => RIGHT_ALT_PRESSED,
        _ => 0,
    }
}

fn key_state(control: u32) -> [u8; 256] {
    let mut state = [0; 256];
    for (key, mask) in [
        (VK_SHIFT, SHIFT_PRESSED),
        (VK_CONTROL, CTRL),
        (VK_MENU, ALT),
    ] {
        if control & mask != 0 {
            state[key.0 as usize] = 0x80;
        }
    }
    state
}

fn key_characters<'a>(
    key: VIRTUAL_KEY,
    scan: u16,
    state: &[u8; 256],
    layout: HKL,
    units: &'a mut [u16; 16],
) -> &'a [u16] {
    // Do not consume the keyboard layout's pending dead key. For physical
    // keys the actual text must still come from TranslateMessage.
    let count = unsafe { ToUnicodeEx(key.0.into(), scan.into(), state, units, 5, Some(layout)) };
    translated_units(count, units)
}

fn translated_units(count: i32, units: &[u16]) -> &[u16] {
    // A negative result indicates a dead key. Otherwise only the reported
    // prefix is valid, even if ToUnicodeEx wrote more into the buffer.
    let len = if count < 0 { 1 } else { count as usize };
    units.get(..len).unwrap_or(units)
}

fn single_unit(units: &[u16]) -> u16 {
    match units {
        [unit] => *unit,
        _ => 0,
    }
}

#[derive(Default, Clone, Copy)]
struct LayoutKeys {
    unmodified: Option<char>,
    base: Option<char>,
    shifted: Option<char>,
}

impl LayoutKeys {
    fn read(key: VIRTUAL_KEY, unit: u16, control: u32, layout: HKL) -> Self {
        if !(1..=254).contains(&key.0) || key == VK_PACKET {
            return Self::default();
        }
        let alt_gr = control & ALT != 0 && control & CTRL != 0 && unit > 0x20 && unit != 0x7f;
        let lookup = |mut flags| {
            if alt_gr {
                flags |= LEFT_CTRL_PRESSED | RIGHT_ALT_PRESSED;
            }
            let mut state = key_state(flags);
            for (modifier, mask) in [
                (VK_LSHIFT, SHIFT_PRESSED),
                (VK_LMENU, LEFT_ALT_PRESSED),
                (VK_RMENU, RIGHT_ALT_PRESSED),
                (VK_LCONTROL, LEFT_CTRL_PRESSED),
                (VK_RCONTROL, RIGHT_CTRL_PRESSED),
            ] {
                if flags & mask != 0 {
                    state[modifier.0 as usize] = 0x80;
                }
            }
            state[VK_CAPITAL.0 as usize] = u8::from(flags & CAPSLOCK_ON != 0);
            state[key.0 as usize] = 0x80;
            let mut units = [0; 3];
            let count =
                unsafe { ToUnicodeEx(key.0.into(), 0, &state, &mut units, 5, Some(layout)) };
            let mut chars =
                char::decode_utf16(units.get(..usize::try_from(count).ok()?)?.iter().copied());
            let first = chars.next()?.ok()?;
            chars.next().is_none().then_some(first)
        };
        let base = lookup(0);
        let shifted = if control & SHIFT_PRESSED != 0 {
            lookup(SHIFT_PRESSED)
        } else {
            None
        };
        let unmodified = if control & CAPSLOCK_ON != 0 {
            lookup(control & (CAPSLOCK_ON | SHIFT_PRESSED))
        } else if control & SHIFT_PRESSED != 0 {
            shifted
        } else {
            base
        };
        Self {
            unmodified,
            base: base.and_then(|character| {
                let mut lowercase = character.to_lowercase();
                let first = lowercase.next()?;
                lowercase.next().is_none().then_some(first)
            }),
            shifted,
        }
    }
}

fn scan_code(key: VIRTUAL_KEY, scan: u16, layout: HKL) -> u16 {
    if scan != 0 {
        scan
    } else {
        unsafe { MapVirtualKeyExW(key.0.into(), MAPVK_VK_TO_VSC, Some(layout)) as u16 }
    }
}

fn character_key(unit: u16, scan: u16, layout: HKL) -> VIRTUAL_KEY {
    if scan != 0 {
        let key = unsafe { MapVirtualKeyExW(scan.into(), MAPVK_VSC_TO_VK, Some(layout)) };
        if key != 0 {
            return VIRTUAL_KEY(key as u16);
        }
    }
    let mapped = unsafe { VkKeyScanExW(unit, layout) };
    VIRTUAL_KEY(if mapped == -1 {
        0
    } else {
        mapped as u16 & 0xff
    })
}

fn translation_for_key(
    key: VIRTUAL_KEY,
    units: &[u16],
    control: u32,
) -> Option<WindowsKeyTranslation> {
    let alt_only = control & ALT != 0 && control & CTRL == 0;
    match units {
        [] | [0] => None,
        [_] if alt_only || key == VK_TAB => None,
        [unit] if char::from_u32((*unit).into()).is_some_and(char::is_control) => {
            Some(WindowsKeyTranslation::Control(*unit))
        }
        _ => Some(WindowsKeyTranslation::Text(units.len())),
    }
}

fn key_transition_unit(key: VIRTUAL_KEY, units: &[u16], control: u32, down: bool) -> Option<u16> {
    // The absence of a single unit does not imply the absence of text.
    // Only keyup needs a zero placeholder for a multi-unit translation.
    if down && translation_for_key(key, units, control).is_some() {
        return None;
    }
    Some(single_unit(units))
}

impl WindowsInput {
    fn translation(event: &WindowsKeyEvent) -> Option<WindowsKeyTranslation> {
        let layout = HKL(event.layout as _);
        let key = VIRTUAL_KEY(event.virtual_key);
        let scan = scan_code(key, event.scan_code, layout);
        if key == VK_PACKET || scan == 0 || !(1..=254).contains(&key.0) {
            return Some(WindowsKeyTranslation::Text(1));
        }
        let control = event.control_key_state;
        let mut units = [0; 16];
        let characters = key_characters(key, scan, &key_state(control), layout, &mut units);
        translation_for_key(key, characters, control)
    }

    // Resolve the layout on the UI thread before acquiring the terminal lock.
    fn prepare(&mut self, event: WindowsKeyEvent) -> Option<Record> {
        let layout = HKL(event.layout as _);
        let control = event.control_key_state;
        let mut key = VIRTUAL_KEY(event.virtual_key);
        let mut scan = event.scan_code;
        let down = event.kind != WindowsKeyKind::Up;
        let unit = match event.kind {
            WindowsKeyKind::Down | WindowsKeyKind::Up => {
                self.last_key = Some((key, scan));
                let flag = modifier(key, control & ENHANCED_KEY != 0);
                // Both Shift keys share one control-state bit. Releasing one
                // must not synthesize an extra Shift while the other is down.
                if down || control & flag != 0 {
                    self.held_modifiers |= flag;
                } else {
                    self.held_modifiers &= !flag;
                }
                if !(1..=254).contains(&key.0) || key == VK_PACKET {
                    return None;
                }
                scan = scan_code(key, scan, layout);
                if scan == 0 {
                    return None;
                }
                let mut units = [0; 16];
                let characters = key_characters(key, scan, &key_state(control), layout, &mut units);
                key_transition_unit(key, characters, control, down)?
            }
            WindowsKeyKind::Character(unit) => {
                let previous = self
                    .last_key
                    .take()
                    .filter(|(_, previous_scan)| *previous_scan == scan);
                if key.0 == 0 {
                    key = previous.map(|(key, _)| key).unwrap_or_default();
                }
                if key.0 == 0 {
                    key = character_key(unit, scan, layout);
                }
                unit
            }
            WindowsKeyKind::Dead => {
                self.last_key = None;
                return None;
            }
        };
        Some(Record {
            key,
            scan,
            unit,
            down,
            control,
            layout: LayoutKeys::read(key, unit, control, layout),
        })
    }
}

#[derive(Default)]
struct InputEffect {
    user_input: bool,
    enter: bool,
}

impl WindowsInput {
    fn effect(&self, event: WindowsKeyEvent) -> InputEffect {
        let key = VIRTUAL_KEY(event.virtual_key);
        let user_input = match event.kind {
            WindowsKeyKind::Up | WindowsKeyKind::Dead => false,
            WindowsKeyKind::Down => {
                modifier(key, event.control_key_state & ENHANCED_KEY != 0) == 0
                    && !matches!(
                        key,
                        VK_CAPITAL | VK_NUMLOCK | VK_SCROLL | VK_LWIN | VK_RWIN | VK_PACKET
                    )
            }
            // A deferred keydown already cancelled startup and moved the viewport.
            WindowsKeyKind::Character(_) => {
                (event.virtual_key == 0 || key == VK_PACKET)
                    && !self
                        .last_key
                        .is_some_and(|(key, scan)| scan == event.scan_code && key != VK_PACKET)
            }
        };
        InputEffect {
            user_input,
            enter: user_input && (key == VK_RETURN || event.kind == WindowsKeyKind::Character(13)),
        }
    }
}

impl crate::Terminal {
    /// Whether this session is backed by ConPTY, independent of its current encoding.
    pub fn windows_keyboard_enabled(&self) -> bool {
        self.term_config.windows_input
    }

    /// Shortcut routing must see a just-completed screen switch even before the next frame.
    pub fn windows_alt_screen(&self) -> bool {
        self.term
            .lock_unfair()
            .mode()
            .contains(TermMode::ALT_SCREEN)
    }

    /// What character messages Windows should generate for this physical key.
    pub fn windows_key_translation(event: &WindowsKeyEvent) -> Option<WindowsKeyTranslation> {
        WindowsInput::translation(event)
    }

    /// Forward a native event after application shortcuts and IME processing.
    pub fn windows_key(&mut self, event: WindowsKeyEvent) {
        // A shortcut can enter vi mode with Ctrl and Shift already down.
        // Releases still belong to the session that received their presses.
        if !self.windows_keyboard_enabled()
            || (self.vi_mode_enabled && event.kind != WindowsKeyKind::Up)
        {
            return;
        }
        let effect = self.windows_input.effect(event);
        let record = self.windows_input.prepare(event);
        self.write_windows_keys(record, effect);
    }

    /// Cancel only transient key state. The application retains its negotiated modes.
    pub fn cancel_windows_keys(&mut self) {
        self.windows_input = WindowsInput::default();
    }

    pub(super) fn send_windows_keystroke(&mut self, stroke: &gpui::Keystroke) -> bool {
        let Some(records) = self.windows_input.synthesize(stroke) else {
            log::warn!(
                "terminal::SendKeystroke is not representable on this Windows keyboard layout"
            );
            return false;
        };
        let enter = records.iter().any(|record| record.key == VK_RETURN);
        self.write_windows_keys(
            records,
            InputEffect {
                user_input: true,
                enter,
            },
        );
        true
    }

    fn write_windows_keys(
        &mut self,
        records: impl IntoIterator<Item = Record>,
        effect: InputEffect,
    ) {
        if effect.user_input {
            self.begin_user_input();
            self.scroll_on_input();
        }
        // The parser enqueues replies under this lock, so mode selection and
        // enqueueing must not straddle an intervening DECSET or Kitty push.
        let term = self.term.clone();
        let term = term.lock_unfair();
        if effect.enter {
            self.record_input_boundary(&term);
        }
        let mut bytes = Vec::new();
        for record in records {
            let encoded = record.encode(*term.mode(), &mut self.windows_input.vt);
            bytes.extend_from_slice(encoded.as_bytes());
        }
        if !bytes.is_empty() {
            #[cfg(any(test, feature = "test-support"))]
            self.input_log.push(bytes.clone());
            self.write_to_pty(bytes);
        }
    }

    pub(super) fn windows_focus(&self, focused: bool) {
        let term = self.term.lock_unfair();
        if term.mode().contains(TermMode::FOCUS_IN_OUT) {
            let suffix = if focused { 'I' } else { 'O' };
            self.write_to_pty(format!("{}{suffix}", term.mode().csi()).into_bytes());
        }
    }

    pub(super) fn windows_paste(&mut self, text: &str) {
        let text = filter_paste(text);
        if text.is_empty() {
            return;
        }
        self.begin_user_input();
        self.scroll_on_input();
        let term = self.term.clone();
        let term = term.lock_unfair();
        if text.contains('\r') {
            self.record_input_boundary(&term);
        }
        let bytes = if term.mode().contains(TermMode::BRACKETED_PASTE) {
            format!("\x1b[200~{text}\x1b[201~").into_bytes()
        } else {
            text.into_bytes()
        };
        #[cfg(any(test, feature = "test-support"))]
        self.input_log.push(bytes.clone());
        self.write_to_pty(bytes);
    }
}

fn filter_paste(text: &str) -> String {
    let mut filtered = String::with_capacity(text.len());
    let mut previous_cr = false;
    for character in text.chars() {
        match character {
            '\n' if !previous_cr => filtered.push('\r'),
            '\r' | '\t' => filtered.push(character),
            character if !character.is_control() => filtered.push(character),
            _ => {}
        }
        previous_cr = character == '\r';
    }
    filtered
}
