use super::*;
use crate::{
    Context, InteractiveElement, IntoElement, KeyBinding, KeyDownEvent, Keystroke, Render,
    TestAppContext, div,
};
use std::time::Duration;

actions!(native_keyboard_test, [Consume, Pass]);

struct KeyView {
    focus: FocusHandle,
    _subscription: Subscription,
}

impl Render for KeyView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("NativeKeys")
            .track_focus(&self.focus)
            .on_action(|_: &Consume, window, _| {
                // An action can write directly (e.g. SendText); earlier modifier
                // transitions must already have reached their receiver.
                assert!(
                    !window
                        .windows_keyboard
                        .queue
                        .iter()
                        .any(|(press, _)| { press.destination.get() == Destination::Forward })
                );
            })
            .on_action(|_: &Pass, window, _| {
                assert!(window.forward_windows_key());
            })
            .on_key_down(|_, window, cx| {
                if window.forward_windows_key() {
                    cx.stop_propagation();
                }
            })
    }
}

fn event(vk: u16, kind: WindowsKeyKind, time: u32) -> WindowsKeyEvent {
    WindowsKeyEvent {
        kind,
        virtual_key: if matches!(kind, WindowsKeyKind::Character(_)) {
            0
        } else {
            vk
        },
        scan_code: vk,
        control_key_state: 8,
        time,
        layout: 0,
        repeat_count: 1,
        was_down: false,
        composing: false,
    }
}

fn key_down(key: &str) -> PlatformInput {
    PlatformInput::KeyDown(KeyDownEvent {
        keystroke: Keystroke::parse(key).expect("test shortcut"),
        is_held: false,
        prefer_character_input: false,
    })
}

fn record_events(
    window: &mut Window,
    focus: &FocusHandle,
    events: Rc<RefCell<Vec<WindowsKeyEvent>>>,
) -> Subscription {
    window.on_windows_keyboard(
        focus,
        |_| true,
        |event| event.virtual_key != 17,
        move |event, _| {
            if let Some(event) = event {
                events.borrow_mut().push(event);
            }
        },
    )
}

fn chord(window: &mut Window, cx: &mut App, name: &str, code: u16, time: u32) {
    assert_eq!(
        window.dispatch_windows_keyboard(
            event(code, WindowsKeyKind::Down, time),
            Some(key_down(name)),
            cx
        ),
        WindowsKeyResult::Translate
    );
    window.dispatch_windows_keyboard(
        event(code, WindowsKeyKind::Character(code & 31), time + 1),
        None,
        cx,
    );
    window.dispatch_windows_keyboard(event(code, WindowsKeyKind::Up, time + 2), None, cx);
}

#[gpui::test]
fn deferred_characters_and_releases_follow_shortcut_ownership(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("ctrl-k", Pass, Some("NativeKeys")),
            KeyBinding::new("ctrl-k ctrl-s", Consume, Some("NativeKeys")),
            KeyBinding::new("ctrl-k ctrl-k ctrl-f", Consume, Some("NativeKeys")),
        ])
    });
    let (_view, cx) = cx.add_window_view(|window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let subscription = record_events(window, &focus, events.clone());
        KeyView {
            focus,
            _subscription: subscription,
        }
    });
    cx.update(|window, cx| {
        window.dispatch_windows_keyboard(event(17, WindowsKeyKind::Down, 0), None, cx);
        chord(window, cx, "ctrl-k", 75, 1);
        assert!(window.has_pending_keystrokes());
        window.dispatch_windows_keyboard(event(17, WindowsKeyKind::Up, 3), None, cx);
        assert_eq!(events.borrow().len(), 1);
        let result = window.dispatch_windows_keyboard(
            event(83, WindowsKeyKind::Down, 4),
            Some(key_down("ctrl-s")),
            cx,
        );
        assert_eq!(result, WindowsKeyResult::Handled);
        window.dispatch_windows_keyboard(event(83, WindowsKeyKind::Up, 5), None, cx);
        assert_eq!(
            events.take(),
            [
                event(17, WindowsKeyKind::Down, 0),
                event(17, WindowsKeyKind::Up, 3)
            ],
            "a matched action must not send its prefix"
        );

        window.dispatch_windows_keyboard(event(17, WindowsKeyKind::Down, 6), None, cx);
        chord(window, cx, "ctrl-k", 75, 7);
        chord(window, cx, "ctrl-k", 75, 10);
        window.dispatch_windows_keyboard(event(17, WindowsKeyKind::Up, 13), None, cx);
        assert_eq!(events.borrow().len(), 1);
        chord(window, cx, "ctrl-b", 66, 14);
        let replay = events.take();
        assert_eq!(
            replay.iter().map(|e| e.time).collect::<Vec<_>>(),
            (6..=16).collect::<Vec<_>>()
        );
        assert_eq!(
            replay
                .iter()
                .filter(|e| e.kind == WindowsKeyKind::Character(11) && e.virtual_key == 75)
                .count(),
            2
        );
        chord(window, cx, "ctrl-k", 75, 30);
        assert!(events.borrow().is_empty());
    });
    cx.background_executor.advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(
        events.take().iter().map(|e| e.time).collect::<Vec<_>>(),
        [30, 31, 32]
    );
}

#[gpui::test]
fn focus_change_discards_text_but_routes_release_to_original_owner(cx: &mut TestAppContext) {
    let original = Rc::new(RefCell::new(Vec::new()));
    let replacement = Rc::new(RefCell::new(Vec::new()));
    let (_view, cx) = cx.add_window_view(|window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let subscription = record_events(window, &focus, original.clone());
        KeyView {
            focus,
            _subscription: subscription,
        }
    });
    cx.update(|window, cx| {
        let down = WindowsKeyEvent {
            virtual_key: b'Y' as u16,
            ..event(0x15, WindowsKeyKind::Down, 1)
        };
        let result = window.dispatch_windows_keyboard(down, Some(key_down("ctrl-y")), cx);
        assert_eq!(result, WindowsKeyResult::Translate);
        let other = cx.focus_handle();
        let _subscription = record_events(window, &other, replacement.clone());
        window.focus(&other, cx);
        let result = window.dispatch_windows_keyboard(
            event(0x15, WindowsKeyKind::Character(25), 2),
            None,
            cx,
        );
        assert_eq!(result, WindowsKeyResult::Handled);
        // Switching from QWERTY to QWERTZ changes the virtual key, not the scan code.
        let up = WindowsKeyEvent {
            virtual_key: b'Z' as u16,
            layout: 1,
            ..event(0x15, WindowsKeyKind::Up, 3)
        };
        window.dispatch_windows_keyboard(up, None, cx);
        assert_eq!(original.take(), [down, up]);
        assert!(replacement.borrow().is_empty());
        assert!(!window.forward_windows_key());
    });
}

#[gpui::test]
fn ime_confirmation_cannot_become_a_standalone_return(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::new()));
    let (_view, cx) = cx.add_window_view(|window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let subscription = record_events(window, &focus, events.clone());
        KeyView {
            focus,
            _subscription: subscription,
        }
    });
    cx.update(|window, cx| {
        let enter = WindowsKeyEvent {
            scan_code: 28,
            control_key_state: 0,
            ..event(13, WindowsKeyKind::Down, 1)
        };
        let character = WindowsKeyEvent {
            kind: WindowsKeyKind::Character(13),
            virtual_key: 0,
            ..enter
        };
        let release = WindowsKeyEvent {
            kind: WindowsKeyKind::Up,
            ..enter
        };
        let repeat = WindowsKeyEvent {
            was_down: true,
            ..enter
        };

        let text = event(0, WindowsKeyKind::Character('中' as u16), 2);
        for messages in [
            &[character, release][..],
            &[release, character],
            &[release],
            &[character, repeat, character, release],
        ] {
            window.dispatch_windows_keyboard(
                WindowsKeyEvent {
                    composing: true,
                    ..enter
                },
                Some(key_down("enter")),
                cx,
            );
            // The composition can finish before the character, the keyup, or
            // an autorepeat, and some IMEs never generate a character at all.
            window.dispatch_windows_keyboard(text, None, cx);
            for message in messages {
                let result = window.dispatch_windows_keyboard(*message, None, cx);
                assert_eq!(result, WindowsKeyResult::Continue);
            }
            assert_eq!(events.take(), [text]);

            window.dispatch_windows_keyboard(enter, Some(key_down("enter")), cx);
            window.dispatch_windows_keyboard(character, None, cx);
            // If the next press overtook the IME translation, both CRs can
            // arrive together. Only one belongs to the native receiver.
            if messages == [release] {
                assert_eq!(
                    window.dispatch_windows_keyboard(character, None, cx),
                    WindowsKeyResult::Continue
                );
            }
            window.dispatch_windows_keyboard(repeat, Some(key_down("enter")), cx);
            window.dispatch_windows_keyboard(character, None, cx);
            window.dispatch_windows_keyboard(release, None, cx);
            let translated = WindowsKeyEvent {
                virtual_key: 13,
                ..character
            };
            assert_eq!(
                events.take(),
                [enter, translated, repeat, translated, release]
            );
            window.dispatch_windows_keyboard(character, None, cx);
            assert_eq!(events.take(), [character]);
        }
    });
}

#[gpui::test]
fn composition_and_cancelled_prefixes_do_not_forward_keys(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        cx.bind_keys([KeyBinding::new(
            "ctrl-k ctrl-s",
            Consume,
            Some("NativeKeys"),
        )])
    });
    let (_view, cx) = cx.add_window_view(|window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let subscription = record_events(window, &focus, events.clone());
        KeyView {
            focus,
            _subscription: subscription,
        }
    });
    cx.update(|window, cx| {
        let ime = WindowsKeyEvent {
            composing: true,
            ..event(13, WindowsKeyKind::Down, 1)
        };
        assert_eq!(
            window.dispatch_windows_keyboard(ime, Some(key_down("enter")), cx),
            WindowsKeyResult::Continue
        );
        window.dispatch_windows_keyboard(event(13, WindowsKeyKind::Up, 2), None, cx);
        assert!(events.borrow().is_empty());
        chord(window, cx, "ctrl-k", 75, 3);
        assert!(window.has_pending_keystrokes());
        window.cancel_windows_keyboard(cx);
        assert!(!window.has_pending_keystrokes());
        assert!(events.borrow().is_empty());
        chord(window, cx, "ctrl-k", 75, 7);
    });
    // The prefix has neither a binding on its own nor printable text.
    cx.background_executor.advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(
        events.take().iter().map(|e| e.time).collect::<Vec<_>>(),
        [7, 8, 9]
    );
}
