//! Port of Windows Terminal's TerminalInput::HandleKey for VT and Kitty.
//! Win32 records bypass this state entirely, including its repeat filtering.

use super::*;

#[derive(Default)]
pub(super) struct State {
    high_surrogate: Option<u16>,
    last_key: Option<VIRTUAL_KEY>,
    control: u32,
}

#[derive(Default)]
struct Csi {
    code: u32,
    modifiers: u8,
    event: u8,
    shifted: Option<char>,
    alternate: Option<u32>,
    text: Option<char>,
}

impl Csi {
    fn format(mut self, mode: TermMode, suffix: char) -> String {
        let mut output = String::from(mode.csi());
        if self.modifiers != 0 || self.event != 0 {
            self.modifiers += 1;
            self.code = self.code.max(1);
        }
        if self.code != 0 {
            output.push_str(&self.code.to_string());
        }
        if self.shifted.is_some() || self.alternate.is_some() {
            output.push(':');
            if let Some(shifted) = self.shifted {
                output.push_str(&u32::from(shifted).to_string());
            }
            if let Some(alternate) = self.alternate {
                output.push(':');
                output.push_str(&alternate.to_string());
            }
        }
        if self.modifiers != 0 || self.text.is_some() {
            output.push(';');
            if self.modifiers != 0 {
                output.push_str(&self.modifiers.to_string());
            }
            if self.event != 0 {
                output.push(':');
                output.push_str(&self.event.to_string());
            }
            if let Some(text) = self.text {
                output.push(';');
                output.push_str(&u32::from(text).to_string());
            }
        }
        output.push(suffix);
        output
    }
}

impl State {
    pub(super) fn encode(&mut self, record: Record, mode: TermMode) -> String {
        let Record {
            key, down, unit, ..
        } = record;
        let previous = self.control;
        self.control = record.control;
        let modifier = modifier(key, record.enhanced());
        // The on-screen keyboard can set RightAlt without a corresponding keydown.
        if previous & RIGHT_ALT_PRESSED == 0 && !(down && modifier == RIGHT_ALT_PRESSED) {
            self.control &= !RIGHT_ALT_PRESSED;
        }
        if (0xd800..=0xdbff).contains(&unit) {
            self.high_surrogate = Some(unit);
            return String::new();
        }
        let character = match (self.high_surrogate.take(), unit) {
            (Some(high), 0xdc00..=0xdfff) => {
                char::decode_utf16([high, unit]).next().and_then(Result::ok)
            }
            _ => char::from_u32(unit.into()),
        }
        .unwrap_or(char::REPLACEMENT_CHARACTER);
        if down && (key.0 == 0 || key == VK_PACKET) {
            return character.to_string();
        }
        if down
            && (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&key.0)
            && matches!(self.control, LEFT_ALT_PRESSED | RIGHT_ALT_PRESSED)
        {
            return String::new();
        }

        let repeat = if !down {
            self.last_key = None;
            false
        } else if modifier != 0 {
            previous & modifier != 0
        } else {
            self.last_key.replace(key) == Some(key)
        };
        let all_keys = mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC);
        if (repeat && (modifier != 0 || mode.contains(TermMode::NO_AUTOREPEAT)))
            || (modifier != 0 && !all_keys)
        {
            return String::new();
        }
        if !down
            && (!mode.contains(TermMode::REPORT_EVENT_TYPES)
                || (!all_keys
                    && (matches!(key, VK_TAB | VK_BACK)
                        || (key == VK_RETURN && !record.enhanced()))))
        {
            return String::new();
        }

        let any_alt = self.control & ALT != 0;
        let any_ctrl = self.control & CTRL != 0;
        let alt_gr = any_alt && any_ctrl && character > ' ' && character != '\x7f';
        // TerminalInput 1.25 does not update its AltGr timing fields. Inferring
        // Ctrl from the delay here would turn printable text like '@' into NUL.
        let ctrl = self.control & CTRL == CTRL || (any_ctrl && !alt_gr);
        let alt = self.control & ALT == ALT || (any_alt && !alt_gr);
        let shift = self.control & SHIFT_PRESSED != 0;
        let mut csi = Csi {
            modifiers: u8::from(shift) | (u8::from(alt) << 1) | (u8::from(ctrl) << 2),
            ..Default::default()
        };

        if mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL) {
            if mode.contains(TermMode::REPORT_EVENT_TYPES) {
                csi.event = if !down {
                    3
                } else if repeat {
                    2
                } else {
                    0
                };
            }
            let functional = kitty_key(record);
            let disambiguate = mode.contains(TermMode::DISAMBIGUATE_ESC_CODES);
            if disambiguate
                && let KittyKey::Code(code) = functional
                && (code == 27
                    || (code <= 127 && csi.modifiers != 0)
                    || (57399..=57427).contains(&code))
            {
                csi.code = code;
            }
            if all_keys
                || (disambiguate && matches!(functional, KittyKey::Text) && csi.modifiers > 1)
                || csi.event == 3
            {
                match functional {
                    KittyKey::Code(code) => csi.code = code,
                    KittyKey::Text => csi.code = record.layout.base.map_or(0, u32::from),
                    KittyKey::Legacy => {}
                }
                // A keypad key can already have a CSI code from disambiguation
                // alone. TerminalInput only attaches text in this branch.
                if mode.contains(TermMode::REPORT_ASSOCIATED_TEXT)
                    && csi.event != 3
                    && !character.is_control()
                {
                    csi.text = Some(character);
                }
            }
            if mode.contains(TermMode::REPORT_ALTERNATE_KEYS) && csi.code != 0 {
                if matches!(functional, KittyKey::Text) && shift {
                    csi.shifted = record.layout.shifted;
                }
                csi.alternate = us_key(record).filter(|&code| code != csi.code);
            }
            if all_keys || matches!(csi.code, 2..=31 | 127..=159 | 0xe000..=0xf8ff) {
                if self.control & CAPSLOCK_ON != 0 {
                    csi.modifiers |= 64;
                }
                if self.control & NUMLOCK_ON != 0 {
                    csi.modifiers |= 128;
                }
            }
            if csi.code != 0 {
                return csi.format(mode, 'u');
            }
        }

        let ansi = !mode.contains(TermMode::VT52);
        let extended = mode.intersects(
            TermMode::DISAMBIGUATE_ESC_CODES
                | TermMode::REPORT_EVENT_TYPES
                | TermMode::REPORT_ALL_KEYS_AS_ESC,
        );
        let prefix = if ansi && alt { "\x1b" } else { "" };
        let ss3 = if mode.contains(TermMode::EIGHT_BIT_CONTROLS) {
            "\u{8f}"
        } else {
            "\x1bO"
        };
        match key {
            VK_BACK => {
                let back = if ctrl == mode.contains(TermMode::BACKARROW) {
                    '\x7f'
                } else {
                    '\x08'
                };
                format!("{prefix}{back}")
            }
            VK_TAB if shift => format!("{prefix}{}Z", mode.csi()),
            VK_TAB => format!("{prefix}\t"),
            // Keypad application encoding is disabled in the 1.25 stable build.
            VK_RETURN => {
                let enter = if ctrl {
                    "\n"
                } else if mode.contains(TermMode::LINE_FEED_NEW_LINE) {
                    "\r\n"
                } else {
                    "\r"
                };
                format!("{prefix}{enter}")
            }
            VK_PAUSE => "\x1a".into(),
            VK_F3 if ansi && extended => {
                csi.code = 13;
                csi.format(mode, '~')
            }
            VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN | VK_CLEAR | VK_HOME | VK_END | VK_F1 | VK_F2
            | VK_F3 | VK_F4 => {
                let suffix = match key {
                    VK_LEFT => 'D',
                    VK_UP => 'A',
                    VK_RIGHT => 'C',
                    VK_DOWN => 'B',
                    VK_CLEAR => 'E',
                    VK_HOME => 'H',
                    VK_END => 'F',
                    _ => char::from(b'P' + (key.0 - VK_F1.0) as u8),
                };
                if !ansi {
                    format!("\x1b{suffix}")
                } else if extended
                    || csi.modifiers != 0
                    || (key.0 < VK_F1.0 && !mode.contains(TermMode::APP_CURSOR))
                {
                    csi.format(mode, suffix)
                } else {
                    format!("{ss3}{suffix}")
                }
            }
            VK_F11 if !ansi => "\x1b".into(),
            VK_F12 if !ansi => "\x08".into(),
            VK_F13 if !ansi => "\n".into(),
            _ => {
                if ansi && let Some(code) = tilde_key(key) {
                    csi.code = code;
                    return csi.format(mode, '~');
                }
                if !down {
                    return String::new();
                }
                let text = if character != '\0' && !(ctrl && key == VK_SPACE) {
                    if ctrl {
                        ctrl_char(character)
                    } else {
                        character
                    }
                } else if (ctrl || alt)
                    && let Some(unmodified) = record.layout.unmodified
                {
                    let mapped = if ctrl {
                        ctrl_char(unmodified)
                    } else {
                        unmodified
                    };
                    if ctrl && mapped >= ' ' && (VK_2.0..=VK_Z.0).contains(&key.0) {
                        ctrl_char(char::from(key.0 as u8))
                    } else {
                        mapped
                    }
                } else {
                    return String::new();
                };
                format!("{prefix}{text}")
            }
        }
    }
}

fn ctrl_char(character: char) -> char {
    match character {
        '@'..='~' => char::from(character as u8 & 31),
        ' ' | '2' => '\0',
        '/' => '\x1f',
        '?' | '8' => '\x7f',
        '3'..='7' => char::from(character as u8 - b'3' + 27),
        _ => character,
    }
}

fn tilde_key(key: VIRTUAL_KEY) -> Option<u32> {
    match key {
        VK_INSERT => Some(2),
        VK_DELETE => Some(3),
        VK_PRIOR => Some(5),
        VK_NEXT => Some(6),
        _ => [
            15, 17, 18, 19, 20, 21, 23, 24, 25, 26, 28, 29, 31, 32, 33, 34,
        ]
        .get(key.0.checked_sub(VK_F5.0)? as usize)
        .copied(),
    }
}

#[derive(Clone, Copy)]
enum KittyKey {
    Text,
    Legacy,
    Code(u32),
}

fn kitty_key(record: Record) -> KittyKey {
    let enhanced = record.enhanced();
    KittyKey::Code(match record.key {
        VK_ESCAPE => 27,
        VK_RETURN if enhanced => 57414,
        VK_RETURN => 13,
        VK_TAB => 9,
        VK_BACK => 127,
        VK_CAPITAL => 57358,
        VK_SCROLL => 57359,
        VK_NUMLOCK => 57360,
        VK_SNAPSHOT => 57361,
        VK_PAUSE => 57362,
        VK_APPS => 57363,
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_HOME | VK_END
        | VK_INSERT | VK_DELETE
            if enhanced =>
        {
            return KittyKey::Legacy;
        }
        VK_LEFT => 57417,
        VK_RIGHT => 57418,
        VK_UP => 57419,
        VK_DOWN => 57420,
        VK_PRIOR => 57421,
        VK_NEXT => 57422,
        VK_HOME => 57423,
        VK_END => 57424,
        VK_INSERT => 57425,
        VK_DELETE => 57426,
        VK_DECIMAL => 57409,
        VK_DIVIDE => 57410,
        VK_MULTIPLY => 57411,
        VK_SUBTRACT => 57412,
        VK_ADD => 57413,
        VK_SEPARATOR => 57416,
        VK_CLEAR => return KittyKey::Legacy,
        VK_MEDIA_PLAY_PAUSE => 57430,
        VK_MEDIA_STOP => 57432,
        VK_MEDIA_NEXT_TRACK => 57435,
        VK_MEDIA_PREV_TRACK => 57436,
        VK_VOLUME_DOWN => 57438,
        VK_VOLUME_UP => 57439,
        VK_VOLUME_MUTE => 57440,
        VK_SHIFT if record.scan == 0x36 => 57447,
        VK_SHIFT | VK_LSHIFT => 57441,
        VK_RSHIFT => 57447,
        VK_CONTROL if enhanced => 57448,
        VK_CONTROL | VK_LCONTROL => 57442,
        VK_RCONTROL => 57448,
        VK_MENU if enhanced => 57449,
        VK_MENU | VK_LMENU => 57443,
        VK_RMENU => 57449,
        VK_LWIN => 57444,
        VK_RWIN => 57450,
        key if (VK_F1.0..=VK_F12.0).contains(&key.0) => return KittyKey::Legacy,
        key if (VK_F13.0..=VK_F24.0).contains(&key.0) => 57376 + u32::from(key.0 - VK_F13.0),
        key if (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&key.0) => {
            57399 + u32::from(key.0 - VK_NUMPAD0.0)
        }
        _ => return KittyKey::Text,
    })
}

// Kitty's second alternate number is the physical position on a US keyboard,
// independent of the layout that produced the text.
fn us_key(record: Record) -> Option<u32> {
    if !matches!(record.scan & 0xff00, 0 | 0xe000) {
        return None;
    }
    let scan = record.scan & 0xff;
    if record.enhanced() || record.scan & 0xff00 == 0xe000 {
        return Some(match scan {
            0x10 => 57436,
            0x19 => 57435,
            0x1c => 57414,
            0x1d => 57448,
            0x20 => 57440,
            0x22 => 57430,
            0x24 => 57432,
            0x2e => 57438,
            0x30 => 57439,
            0x35 => 57410,
            0x37 => 57361,
            0x38 => 57449,
            0x46 => 3,
            0x5b => 57444,
            0x5c => 57450,
            0x5d => 57363,
            _ => return None,
        });
    }
    let row = |first, keys: &[u8]| keys.get((scan - first) as usize).copied().map(u32::from);
    Some(match scan {
        0x01..=0x0f => return row(1, b"\x1b1234567890-=\x7f\t"),
        0x10..=0x1c => return row(0x10, b"qwertyuiop[]\r"),
        0x1d => 57442,
        0x1e..=0x29 => return row(0x1e, b"asdfghjkl;'\x60"),
        0x2a => 57441,
        0x2b..=0x35 => return row(0x2b, b"\\zxcvbnm,./"),
        0x36 => 57447,
        0x37 => 57411,
        0x38 => 57443,
        0x39 => 32,
        0x3a => 57358,
        0x45 => 57360,
        0x46 => 57359,
        0x47 => 57423,
        0x48 => 57419,
        0x49 => 57421,
        0x4a => 57412,
        0x4b => 57417,
        0x4d => 57418,
        0x4e => 57413,
        0x4f => 57424,
        0x50 => 57420,
        0x51 => 57422,
        0x52 => 57425,
        0x53 => 57426,
        0x54 => 57361,
        0x56 => 92,
        0x64..=0x6e => 57376 + u32::from(scan - 0x64),
        0x76 => 57387,
        _ => return None,
    })
}
