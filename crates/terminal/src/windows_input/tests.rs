use super::*;
use collections::BTreeMap;
use futures::channel::mpsc::unbounded;
use serde::Deserialize;
use vte::ansi::{Processor, StdSyncHandler};

use crate::{
    AlternateScroll, PtyEvent, TerminalBackendEvent, TerminalBounds, new_term, pty_term_config,
};

#[derive(Deserialize)]
struct Reference {
    before_each: Vec<Call>,
    cases: BTreeMap<String, Vec<(Call, Vec<String>)>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Call {
    Output(String, String),
    Key(String, u16, u16, u32),
}

fn combine_adjacent_output(steps: &[(Call, Vec<String>)]) -> Vec<(Call, Vec<String>)> {
    let mut combined: Vec<(Call, Vec<String>)> = Vec::new();
    for (call, writes) in steps {
        if let Call::Output(_, chunk) = call
            && let Some((Call::Output(_, previous), replies)) = combined.last_mut()
        {
            previous.push_str(chunk);
            replies.extend_from_slice(writes);
        } else {
            combined.push((call.clone(), writes.clone()));
        }
    }
    combined
}

#[test]
fn windows_terminal_reference() {
    let reference: Reference =
        serde_json::from_str(include_str!("../../docs/windows-keyboard-cases.json"))
            .expect("invalid Windows Terminal fixture");
    for (name, steps) in &reference.cases {
        let combined = combine_adjacent_output(steps);
        for (steps, split) in [(steps, false), (steps, true), (&combined, false)] {
            let (sender, mut receiver) = unbounded();
            let mut config = pty_term_config(100, Default::default());
            config.kitty_keyboard = true;
            config.windows_input = true;
            let term = new_term(
                &config,
                TerminalBounds::default(),
                sender,
                AlternateScroll::Off,
                0,
            );
            let mut term = term.lock();
            let mut parser = Processor::<StdSyncHandler>::new();
            let mut keyboard = WindowsInput::default();
            let setup = reference.before_each.iter().map(|call| (call, &[][..]));
            let steps = steps
                .iter()
                .map(|(call, expected)| (call, expected.as_slice()));
            for (index, (call, expected)) in setup.chain(steps).enumerate() {
                let mut writes = Vec::new();
                match call {
                    Call::Output(kind, text) => {
                        assert_eq!(kind, "out");
                        let chunk_size = if split { 1 } else { usize::MAX };
                        for bytes in text.as_bytes().chunks(chunk_size) {
                            parser.advance(&mut *term, bytes);
                        }
                        while let Ok(PtyEvent::Event(event, _)) = receiver.try_recv() {
                            if let TerminalBackendEvent::PtyWrite(reply) = event {
                                writes.push(reply);
                            }
                        }
                    }
                    Call::Key(kind, value, scan, control) => {
                        let event = reference_key(kind, *value, *scan, *control, index);
                        if let Some(record) = keyboard.prepare(event) {
                            let encoded = record.encode(*term.mode(), &mut keyboard.vt);
                            if !encoded.is_empty() {
                                writes.push(encoded);
                            }
                        }
                    }
                }
                assert_eq!(
                    writes, expected,
                    "{name}, step {index}: {call:?}, byte split: {split}"
                );
            }
        }
    }
}

#[test]
fn vt52_requires_an_explicit_return_to_ansi() {
    let mut terminal = simulated_session();
    output(&terminal, b"\x1b[?2l\x1bc\x1b[?2h\x1b[?9001h\x1b[>31u");
    let up = message(VK_UP, 72, ENHANCED_KEY, WindowsKeyKind::Down);
    terminal.windows_key(up);
    assert_eq!(terminal.take_pty_write_log().concat(), b"\x1bA");
    output(&terminal, b"\x1b<");
    terminal.windows_key(up);
    assert_eq!(terminal.take_pty_write_log().concat(), b"\x1b[A");
}

fn simulated_session() -> crate::Terminal {
    // Reuse the display-only write log and enable only the input capabilities
    // under test. Production display-only sessions never enable these modes.
    let mut terminal = crate::tests::make_display_only_terminal();
    assert!(!terminal.windows_keyboard_enabled());
    terminal.term_config.windows_input = true;
    terminal.term_config.kitty_keyboard = true;
    crate::apply_config(&terminal.term, &terminal.term_config);
    terminal
}

fn output(terminal: &crate::Terminal, bytes: &[u8]) {
    Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), bytes);
}

fn message(
    key: VIRTUAL_KEY,
    scan_code: u16,
    control_key_state: u32,
    kind: WindowsKeyKind,
) -> WindowsKeyEvent {
    WindowsKeyEvent {
        kind,
        virtual_key: key.0,
        scan_code,
        control_key_state,
        layout: unsafe { GetKeyboardLayout(0) }.0 as usize,
        time: 123,
        repeat_count: 1,
        was_down: false,
        composing: false,
    }
}

#[test]
fn multi_unit_key_uses_translated_text_not_a_null_keydown() {
    let key = VK_X;
    for text in ["😃", "´x", "a😃b"] {
        let mut buffer: Vec<_> = text.encode_utf16().collect();
        let count = buffer.len();
        buffer.push(0xffff);
        let units = translated_units(count as i32, &buffer);
        assert_eq!(units.len(), count);
        assert_eq!(key_transition_unit(key, units, 0, true), None);
        assert_eq!(key_transition_unit(key, units, 0, false), Some(0));
        assert_eq!(
            translation_for_key(key, units, 0),
            Some(WindowsKeyTranslation::Text(count))
        );
        for win32 in [false, true] {
            let mut terminal = simulated_session();
            if win32 {
                output(&terminal, b"\x1b[?9001h");
            }
            let press = message(key, 45, 0, WindowsKeyKind::Down);
            terminal.windows_key(press);
            assert!(terminal.take_pty_write_log().is_empty());
            for &unit in units {
                terminal.windows_key(WindowsKeyEvent {
                    kind: WindowsKeyKind::Character(unit),
                    ..press
                });
            }
            let bytes = terminal.take_pty_write_log().concat();
            if win32 {
                let expected: String = units
                    .iter()
                    .map(|unit| format!("\x1b[88;45;{unit};1;0;1_"))
                    .collect();
                assert_eq!(bytes, expected.as_bytes());
            } else {
                assert_eq!(bytes, text.as_bytes());
            }
        }
    }
    assert!(translated_units(0, &[65, 66]).is_empty());
    assert_eq!(translated_units(-1, &[0x00b4, 66]), &[0x00b4]);
    assert_eq!(translation_for_key(VK_2, &[0], LEFT_CTRL_PRESSED), None);
}

#[test]
fn printable_altgr_text_survives_delayed_right_alt() {
    for protocol in ["\x1b[?9001l", "\x1b[?9001h\x1b[>3u"] {
        for delay in [0, 85] {
            let mut terminal = simulated_session();
            output(&terminal, protocol.as_bytes());
            let alt_gr = LEFT_CTRL_PRESSED | RIGHT_ALT_PRESSED;
            terminal.windows_key(reference_key(
                "down",
                VK_CONTROL.0,
                29,
                LEFT_CTRL_PRESSED,
                0,
            ));
            terminal.windows_key(reference_key(
                "down",
                VK_MENU.0,
                56,
                alt_gr | ENHANCED_KEY,
                delay,
            ));
            // Replay translated characters rather than depending on the host's
            // layout to map an AltGr chord to a particular printable character.
            for unit in "@{x".encode_utf16() {
                terminal.windows_key(reference_key("char", unit, 16, alt_gr, delay + 1));
            }
            assert_eq!(terminal.take_pty_write_log().concat(), b"@{x");
        }
    }
}

#[test]
fn key_ownership_and_protocol_are_independent() {
    let mut first = simulated_session();
    let mut second = simulated_session();
    let (sender, receiver) = async_channel::bounded(1);
    first.init_command_startup_tx = Some(sender);
    output(&first, b"\x1b[?9001h\x1b[?1004h");
    first.focus_in();
    let shift = message(VK_SHIFT, 42, SHIFT_PRESSED, WindowsKeyKind::Down);
    let enter = message(VK_RETURN, 28, SHIFT_PRESSED, WindowsKeyKind::Down);
    let cr = WindowsKeyEvent {
        kind: WindowsKeyKind::Character(13),
        ..enter
    };
    let release = WindowsKeyEvent {
        kind: WindowsKeyKind::Up,
        ..enter
    };
    assert_eq!(WindowsInput::translation(&shift), None);
    assert_eq!(
        WindowsInput::translation(&enter),
        Some(WindowsKeyTranslation::Control(13))
    );
    let ctrl_enter = message(VK_RETURN, 28, LEFT_CTRL_PRESSED, WindowsKeyKind::Down);
    assert_eq!(
        WindowsInput::translation(&ctrl_enter),
        Some(WindowsKeyTranslation::Control(10))
    );
    first.windows_key(shift);
    assert!(!first.keyboard_input_sent());
    assert!(receiver.try_recv().is_err());
    assert!(first.events.is_empty());
    first.windows_key(enter);
    assert!(first.keyboard_input_sent());
    assert!(receiver.try_recv().is_ok());
    assert_eq!(first.pending_cwd_boundary, Some(0));
    assert_eq!(first.events.len(), 2);
    // Change the protocol between keydown and WM_CHAR without rendering.
    output(&first, b"\x1b[>1u");
    first.windows_key(cr);
    output(&first, b"\x1b[<u");
    first.windows_key(release);
    assert_eq!(first.events.len(), 2);
    first.focus_out();
    assert_eq!(
        first.take_pty_write_log().concat(),
        b"\x1b[I\x1b[16;42;0;1;16;1_\x1b[13;2u\x1b[13;28;13;0;16;1_\x1b[O"
    );
    for event in [shift, enter, cr, release] {
        second.windows_key(event);
    }
    assert_eq!(second.take_pty_write_log().concat(), b"\r");
    first.windows_key(shift);
    assert_eq!(first.take_pty_write_log().concat(), b"\x1b[16;42;0;1;16;1_");
}

#[test]
fn vi_mode_finishes_pressed_modifiers_without_accepting_new_keys() {
    let mut terminal = simulated_session();
    output(&terminal, b"\x1b[?9001h");
    terminal.windows_key(message(
        VK_CONTROL,
        29,
        LEFT_CTRL_PRESSED,
        WindowsKeyKind::Down,
    ));
    terminal.vi_mode_enabled = true;
    terminal.windows_key(message(VK_F3, 61, LEFT_CTRL_PRESSED, WindowsKeyKind::Down));
    terminal.windows_key(message(VK_CONTROL, 29, 0, WindowsKeyKind::Up));
    assert_eq!(
        terminal.take_pty_write_log().concat(),
        b"\x1b[17;29;0;1;8;1_\x1b[17;29;0;0;0;1_"
    );
    assert!(!terminal.keyboard_input_sent());
}

#[test]
fn paste_filters_controls_and_uses_live_bracketed_mode() {
    let mut terminal = simulated_session();
    output(&terminal, b"\x1b[?9001h\x1b[?2004h");
    terminal.paste("a\r\nb\nc\rd\t中\x00\x03\x1b[201~\x7f\u{85}\u{9b}!");
    assert_eq!(
        terminal.take_pty_write_log(),
        vec!["\x1b[200~a\rb\rc\rd\t中[201~!\x1b[201~".as_bytes()]
    );
    output(&terminal, b"\x1b[?2004l");
    terminal.paste("a\r\nb\n");
    terminal.paste("\x07");
    assert_eq!(terminal.take_pty_write_log(), vec![b"a\rb\r".to_vec()]);
    terminal.input(b"\x1b[13;2u".as_slice());
    assert_eq!(terminal.take_pty_write_log().concat(), b"\x1b[13;2u");
}

#[test]
fn synthetic_chords_are_atomic_and_reuse_held_modifiers() {
    let mut terminal = simulated_session();
    output(&terminal, b"\x1b[?9001h");
    let chord = gpui::Keystroke::parse("shift-enter").expect("valid key");
    assert!(terminal.try_keystroke(&chord, false));
    let writes = terminal.take_pty_write_log();
    assert_eq!(writes.len(), 1);
    let text = String::from_utf8(writes.concat()).expect("Win32 reports are ASCII");
    assert!(text.starts_with("\x1b[16;42;0;1;"));
    assert!(text.ends_with(";1_"));
    assert_eq!(text.matches(";1_").count(), 4);
    terminal.windows_key(message(VK_SHIFT, 42, SHIFT_PRESSED, WindowsKeyKind::Down));
    assert_eq!(terminal.take_pty_write_log().len(), 1);
    assert!(terminal.try_keystroke(&chord, false));
    let bytes = terminal.take_pty_write_log().concat();
    let text = String::from_utf8(bytes).expect("Win32 reports are ASCII");
    assert_eq!(text.matches(";1_").count(), 2);
    assert!(!text.contains("\x1b[16;"));
    assert!(text.contains("\x1b[13;28;13;1;"));
    assert!(text.contains("\x1b[13;28;13;0;"));
}

#[test]
fn display_only_does_not_advertise_conpty_capabilities() {
    let (sender, mut receiver) = unbounded();
    let term = new_term(
        &pty_term_config(10, Default::default()),
        TerminalBounds::default(),
        sender,
        AlternateScroll::On,
        0,
    );
    Processor::<StdSyncHandler>::new().advance(&mut *term.lock(), b"\x1b[?9001h\x1b[?9001$p");
    assert!(!term.lock().mode().contains(TermMode::WIN32_INPUT));
    let PtyEvent::Event(TerminalBackendEvent::PtyWrite(report), _) =
        receiver.try_recv().expect("mode reply")
    else {
        panic!("expected a DECRQM reply");
    };
    assert_eq!(report, "\x1b[?9001;0$y");
}

#[test]
fn synchronization_delays_screen_but_not_keyboard_negotiation() {
    let mut terminal = simulated_session();
    let mut parser = Processor::<StdSyncHandler>::new();
    parser.advance(&mut *terminal.term.lock(), b"\x1b[?2026h\x1b[?9001h");
    assert!(terminal.term.lock().mode().contains(TermMode::SYNC_UPDATE));
    terminal.windows_key(message(VK_F3, 61, LEFT_CTRL_PRESSED, WindowsKeyKind::Down));
    assert_eq!(
        terminal.take_pty_write_log().concat(),
        b"\x1b[114;61;0;1;8;1_"
    );
    parser.stop_sync(&mut *terminal.term.lock());
    let mode = *terminal.term.lock().mode();
    assert!(!mode.contains(TermMode::SYNC_UPDATE));
    assert!(mode.contains(TermMode::WIN32_INPUT));
}

#[test]
fn locks_repeats_and_extended_bits_are_preserved() {
    let mut terminal = simulated_session();
    output(&terminal, b"\x1b[?9001h");
    let key = WindowsKeyEvent {
        was_down: true,
        repeat_count: 7,
        ..message(
            VK_F3,
            61,
            CAPSLOCK_ON | NUMLOCK_ON | RIGHT_CTRL_PRESSED | ENHANCED_KEY,
            WindowsKeyKind::Down,
        )
    };
    terminal.windows_key(key);
    terminal.windows_key(key);
    terminal.windows_key(WindowsKeyEvent {
        kind: WindowsKeyKind::Up,
        control_key_state: ENHANCED_KEY,
        ..key
    });
    assert_eq!(
        terminal.take_pty_write_log().concat(),
        b"\x1b[114;61;0;1;420;1_\x1b[114;61;0;1;420;1_\x1b[114;61;0;0;256;1_"
    );
}

// The reference used the ASCII layer of 00000804. Prefer it (or US)
// without changing the developer's active keyboard or loading a layout.
fn reference_layout() -> usize {
    static LAYOUT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *LAYOUT.get_or_init(|| {
        let mut layouts = [HKL::default(); 32];
        unsafe { GetKeyboardLayoutList(Some(&mut layouts)) };
        [0x08040804, 0x04090409]
            .into_iter()
            .find(|&preferred| layouts.iter().any(|layout| layout.0 as usize == preferred))
            .unwrap_or_else(|| unsafe { GetKeyboardLayout(0) }.0 as usize)
    })
}

fn reference_key(kind: &str, value: u16, scan: u16, control: u32, index: usize) -> WindowsKeyEvent {
    let (key, kind) = match kind {
        "down" => (value, WindowsKeyKind::Down),
        "up" => (value, WindowsKeyKind::Up),
        "char" => (0, WindowsKeyKind::Character(value)),
        _ => panic!("unknown input {kind}"),
    };
    WindowsKeyEvent {
        time: index as u32,
        layout: reference_layout(),
        ..message(VIRTUAL_KEY(key), scan, control, kind)
    }
}

// Run inside the test's own pseudoconsole, never against the developer's console.
fn assert_console_records<'a>(
    expected: impl IntoIterator<Item = &'a str>,
) -> windows::core::Result<()> {
    use windows::Win32::{
        Foundation::WAIT_OBJECT_0,
        System::{
            Console::{
                ENABLE_EXTENDED_FLAGS, GetStdHandle, INPUT_RECORD, KEY_EVENT, ReadConsoleInputW,
                STD_INPUT_HANDLE, SetConsoleMode,
            },
            Threading::WaitForSingleObject,
        },
    };
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE)? };
    unsafe { SetConsoleMode(input, ENABLE_EXTENDED_FLAGS)? };
    println!("QMR_READY");
    for report in expected {
        loop {
            assert_eq!(
                unsafe { WaitForSingleObject(input, 5000) },
                WAIT_OBJECT_0,
                "waiting for {report:?}"
            );
            let mut records = [INPUT_RECORD::default()];
            let mut count = 0;
            unsafe { ReadConsoleInputW(input, &mut records, &mut count)? };
            if count == 0 || u32::from(records[0].EventType) != KEY_EVENT {
                continue;
            }
            // KEY_EVENT discriminates the two unions; the console uses UTF-16.
            let key = unsafe { records[0].Event.KeyEvent };
            let actual = format!(
                "\x1b[{};{};{};{};{};{}_",
                key.wVirtualKeyCode,
                key.wVirtualScanCode,
                unsafe { key.uChar.UnicodeChar },
                u8::from(key.bKeyDown.as_bool()),
                key.dwControlKeyState,
                key.wRepeatCount
            );
            assert_eq!(actual, report);
            break;
        }
    }
    Ok(())
}

const CHILD: &str = "QMR_TEST_CONPTY_KEY_READER";

async fn conpty_reader(
    cx: &mut gpui::TestAppContext,
    test: &str,
) -> (
    gpui::Entity<crate::Terminal>,
    async_channel::Receiver<Option<std::process::ExitStatus>>,
) {
    use crate::{TerminalBuilder, TerminalMode};
    use futures::StreamExt as _;
    use gpui::AppContext as _;
    use util::{paths::PathStyle, shell::Shell};

    // Spawn the same test executable so no external shell, editor or Codex
    // installation is needed to verify the receiving side of ConPTY.
    cx.executor().allow_parking();
    let (sender, receiver) = async_channel::bounded(1);
    let program = std::env::current_exe()
        .expect("test executable")
        .to_string_lossy()
        .into_owned();
    let builder = cx
        .update(|cx| {
            TerminalBuilder::new(
                None,
                TerminalMode::interactive_with_completion(sender),
                Shell::WithArguments {
                    program,
                    args: vec![
                        "--exact".into(),
                        format!("windows_input::tests::{test}"),
                        "--nocapture".into(),
                    ],
                    title_override: None,
                },
                collections::HashMap::from_iter([(CHILD.to_owned(), "1".to_owned())]),
                Default::default(),
                AlternateScroll::On,
                None,
                vec![],
                std::time::Duration::ZERO,
                false,
                0,
                cx,
                vec![],
                PathStyle::local(),
            )
        })
        .await
        .expect("create pseudoconsole");
    let terminal = cx.new(|cx| builder.subscribe(cx));
    let mut events = cx.events::<crate::Event, _>(&terminal);
    while !terminal.update(cx, |terminal, _| {
        assert!(
            terminal.child_exited.is_none(),
            "{}",
            terminal.get_content()
        );
        terminal.get_content().contains("QMR_READY")
    }) {
        events.next().await.expect("test reader ready");
    }
    (terminal, receiver)
}

#[gpui::test]
async fn conpty_round_trip(cx: &mut gpui::TestAppContext) {
    let reference: Reference =
        serde_json::from_str(include_str!("../../docs/windows-keyboard-cases.json"))
            .expect("invalid Windows Terminal fixture");
    let steps = [
        "shift-enter",
        "enter-ctrl-enter-ctrl-j",
        "escape-b-shift-f3-alt-bracket",
        "right-control-f3-and-keypad-enter",
        "shortcuts-text-comparison",
        "tab-backspace-explicit-nul",
        "modifier-release-order",
    ]
    .into_iter()
    .flat_map(|name| &reference.cases[name]);
    if std::env::var_os(CHILD).is_some() {
        assert_console_records(steps.flat_map(|(_, reports)| reports).map(String::as_str))
            .expect("console input");
        return;
    }

    let (terminal, receiver) = conpty_reader(cx, "conpty_round_trip").await;
    terminal.update(cx, |terminal, _| {
        assert!(terminal.term.lock().mode().contains(TermMode::WIN32_INPUT));
        for (index, (call, _)) in steps.enumerate() {
            if let Call::Key(kind, value, scan, control) = call {
                terminal.windows_key(reference_key(kind, *value, *scan, *control, index));
            }
        }
    });
    let status = receiver.recv().await.expect("reader completed");
    assert!(
        status.is_some_and(|status| status.success()),
        "{}",
        terminal.update(cx, |terminal, _| terminal.get_content())
    );
}

#[gpui::test]
async fn conpty_preserves_mixed_reply_and_key_order(cx: &mut gpui::TestAppContext) {
    use alacritty_terminal::event::{Event, EventListener as _};
    use alacritty_terminal::term::ClipboardType;
    use std::sync::Arc;
    use vte::ansi::{Handler as _, Rgb};

    // Tag each response with a different function key. Unlike real OSC/CSI
    // replies, these records reach the reader unchanged on both ConPTY builds.
    const REPORTS: [&str; 7] = [
        "\x1b[112;59;0;1;0;1_",
        "\x1b[113;60;0;1;0;1_",
        "\x1b[114;61;0;1;0;1_",
        "\x1b[115;62;0;1;0;1_",
        "\x1b[116;63;0;1;0;1_",
        "\x1b[117;64;0;1;0;1_",
        "\x1b[118;65;0;1;0;1_",
    ];
    if std::env::var_os(CHILD).is_some() {
        assert_console_records(REPORTS).expect("mixed replies");
        return;
    }

    let (terminal, receiver) =
        conpty_reader(cx, "conpty_preserves_mixed_reply_and_key_order").await;
    terminal.update(cx, |terminal, _| {
        let listener = {
            let mut term = terminal.term.lock();
            term.set_color(0, Rgb::default());
            term.event_listener().clone()
        };
        listener.send_event(Event::ColorRequest(0, Arc::new(|_| REPORTS[0].into())));
        listener.send_event(Event::PtyWrite(REPORTS[1].into()));
        terminal.windows_key(message(VK_F3, 61, 0, WindowsKeyKind::Down));
        listener.send_event(Event::TextAreaSizeRequest(Arc::new(|_| REPORTS[3].into())));
        listener.send_event(Event::PtyWrite(REPORTS[4].into()));
        listener.send_event(Event::ClipboardLoad(
            ClipboardType::Clipboard,
            Arc::new(|_| REPORTS[5].into()),
        ));
        terminal.write_to_pty(REPORTS[6].as_bytes());
    });
    let status = receiver.recv().await.expect("reader completed");
    assert!(
        status.is_some_and(|status| status.success()),
        "{}",
        terminal.update(cx, |terminal, _| terminal.get_content())
    );
}

#[gpui::test]
async fn conpty_exit_finishes_synchronized_output(cx: &mut gpui::TestAppContext) {
    use futures::StreamExt as _;

    const FINISH: &str = "\x1b[114;61;0;1;0;1_";
    if std::env::var_os(CHILD).is_some() {
        assert_console_records([FINISH]).expect("exit signal");
        return;
    }

    let (terminal, receiver) = conpty_reader(cx, "conpty_exit_finishes_synchronized_output").await;
    let mut events = cx.events::<crate::Event, _>(&terminal);
    terminal.update(cx, |terminal, cx| {
        // Inject the incomplete update without relying on the host to forward
        // DECSET 2026, or on exiting within the parser's 150 ms timeout.
        terminal.write_raw_output(b"\x1b[?2026hfinal output", cx);
        assert!(terminal.term.lock().mode().contains(TermMode::SYNC_UPDATE));
        terminal.write_to_pty(FINISH.as_bytes());
    });
    assert!(
        receiver
            .recv()
            .await
            .expect("reader completed")
            .is_some_and(|status| status.success())
    );
    while terminal.update(cx, |terminal, _| terminal.has_active_pty_resources()) {
        events.next().await.expect("PTY drained");
    }
    terminal.update(cx, |terminal, _| {
        assert!(!terminal.term.lock().mode().contains(TermMode::SYNC_UPDATE));
        assert!(terminal.get_content().contains("final output"));
    });
}
