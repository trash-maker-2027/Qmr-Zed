//! Native Windows keyboard data, separate from layout-normalized GPUI key bindings.

/// A Windows key message before GPUI normalizes modifiers or filters control characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsKeyEvent {
    /// Whether this message is a key transition or a translated UTF-16 code unit.
    pub kind: WindowsKeyKind,
    /// VK from the key message, or the originating VK for an associated character.
    pub virtual_key: u16,
    /// Hardware scan code, with the extended-key flag in `control_key_state`.
    pub scan_code: u16,
    /// Win32 KEY_EVENT_RECORD control state, including lock keys and left/right modifiers.
    pub control_key_state: u32,
    /// Message timestamp in milliseconds, before any multi-stroke shortcut delay.
    pub time: u32,
    /// Keyboard layout (HKL) active on the input thread at the time of the message.
    pub layout: usize,
    /// Low word of the key message's lParam.
    pub repeat_count: u16,
    /// Whether the key was down before this message.
    pub was_down: bool,
    /// Windows is building a character via an IME or Alt+numpad sequence.
    pub composing: bool,
}

/// Native Windows keyboard message type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowsKeyKind {
    /// WM_KEYDOWN or WM_SYSKEYDOWN.
    Down,
    /// WM_KEYUP or WM_SYSKEYUP.
    Up,
    /// One UTF-16 code unit from WM_CHAR, including control characters.
    Character(u16),
    /// A dead key consumed by Windows; wait for the resulting character.
    Dead,
}

#[cfg(test)]
mod tests;

use super::{App, FocusHandle, FocusId, PlatformInput, Subscription, Window};
use collections::{HashMap, HashSet, VecDeque};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// Stopping shortcut propagation does not necessarily mean that the platform
/// should skip TranslateMessage: Enter and Ctrl+J still need WM_CHAR.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowsKeyResult {
    /// Leave translation and default window handling to the platform.
    #[default]
    Continue,
    /// Consumed locally, or forwarded directly without translating.
    Handled,
    /// Invoke TranslateMessage once, but do not dispatch the key a second time.
    Translate,
}

/// Alternative to the normal input callback for keyboard messages on Windows.
pub type WindowsKeyboardCallback =
    Box<dyn FnMut(WindowsKeyEvent, Option<PlatformInput>) -> WindowsKeyResult>;

struct Receiver {
    focus: FocusId,
    accepts: Box<dyn Fn(&App) -> bool>,
    translate: fn(&WindowsKeyEvent) -> bool,
    deliver: Box<dyn Fn(Option<WindowsKeyEvent>, &mut App)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Destination {
    Local,
    Pending,
    Forward,
}

// Each press has its own identity even for repeated identical keystrokes.
// Translation, release and shortcut replay all refer to that same press.
pub(super) struct Press {
    focus_generation: u64,
    receiver: Rc<Receiver>,
    down: WindowsKeyEvent,
    destination: Cell<Destination>,
}

impl Press {
    fn new(
        focus_generation: u64,
        receiver: Rc<Receiver>,
        down: WindowsKeyEvent,
        destination: Destination,
    ) -> Rc<Self> {
        Rc::new(Self {
            focus_generation,
            receiver,
            down,
            destination: Cell::new(destination),
        })
    }
}

pub(super) struct PendingWindowsKey(Option<Rc<Press>>);

impl std::fmt::Debug for PendingWindowsKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PendingWindowsKey")
    }
}

impl Drop for PendingWindowsKey {
    fn drop(&mut self) {
        // A completed binding consumes all of its prefix, including characters
        // and releases that arrived while waiting for the next key.
        if let Some(press) = self.0.take()
            && press.destination.get() == Destination::Pending
        {
            press.destination.set(Destination::Local);
        }
    }
}

#[derive(Default)]
pub(super) struct WindowsKeyboard {
    receivers: Rc<RefCell<HashMap<FocusId, Rc<Receiver>>>>,
    pub(super) current: Option<Rc<Press>>,
    held: HashMap<(u16, u16, bool), Rc<Press>>,
    translations: VecDeque<Rc<Press>>,
    // The translated WM_CHAR can arrive after both WM_IME_ENDCOMPOSITION and
    // WM_KEYUP. Keep the position until a native press there completes, not
    // the receiver or a pending key press.
    ime_positions: HashSet<(u16, bool)>,
    // A modifier can be released while a shortcut is pending. Defer subsequent
    // events too so replay cannot move its release ahead of the original press.
    queue: VecDeque<(Rc<Press>, WindowsKeyEvent)>,
}

impl WindowsKeyboard {
    pub(super) fn defer_current(&self) -> PendingWindowsKey {
        if let Some(press) = &self.current {
            press.destination.set(Destination::Pending);
        }
        PendingWindowsKey(self.current.clone())
    }

    pub(super) fn replay(
        &mut self,
        pending: &mut VecDeque<PendingWindowsKey>,
        consumed: usize,
        cx: &mut App,
    ) {
        // A replay can represent a matched chord, not just a single keystroke.
        self.current = pending
            .drain(..consumed.min(pending.len()))
            .next_back()
            .and_then(|mut origin| origin.0.take());
        // Resolve earlier presses in order while this one still blocks the queue.
        self.flush(cx);
        if let Some(press) = &self.current {
            press.destination.set(Destination::Local);
        }
    }

    fn receiver(&self, focus: Option<FocusId>, cx: &App) -> Option<Rc<Receiver>> {
        self.receivers
            .borrow()
            .get(&focus?)
            .cloned()
            .filter(|receiver| (receiver.accepts)(cx))
    }

    fn registered(&self, receiver: &Rc<Receiver>) -> bool {
        // Do not keep a RefCell borrow across a callback that can unsubscribe.
        self.receivers
            .borrow()
            .get(&receiver.focus)
            .is_some_and(|registered| Rc::ptr_eq(registered, receiver))
    }

    pub(super) fn flush(&mut self, cx: &mut App) {
        while let Some((press, _)) = self.queue.front() {
            if press.destination.get() == Destination::Pending {
                break;
            }
            if let Some((press, event)) = self.queue.pop_front()
                && press.destination.get() == Destination::Forward
                && self.registered(&press.receiver)
            {
                (press.receiver.deliver)(Some(event), cx);
            }
        }
    }

    fn send(&mut self, press: Rc<Press>, event: WindowsKeyEvent, cx: &mut App) {
        self.queue.push_back((press, event));
        self.flush(cx);
    }
}

impl WindowsKeyEvent {
    fn position(&self) -> (u16, bool) {
        (self.scan_code, self.control_key_state & 0x100 != 0)
    }

    fn physical_key(&self) -> (u16, u16, bool) {
        let (scan, extended) = self.position();
        // The virtual key can change with the layout while the key is held.
        let fallback = if scan == 0 { self.virtual_key } else { 0 };
        (fallback, scan, extended)
    }
}

impl Window {
    /// Opt a focus handle into native keyboard messages. The receiver should use
    /// a weak reference to the view and discard events if its session changes.
    /// A None event cancels incomplete input when the window loses activation.
    pub fn on_windows_keyboard(
        &mut self,
        focus: &FocusHandle,
        accepts: impl Fn(&App) -> bool + 'static,
        translate: fn(&WindowsKeyEvent) -> bool,
        deliver: impl Fn(Option<WindowsKeyEvent>, &mut App) + 'static,
    ) -> Subscription {
        let focus = focus.id;
        let receiver = Rc::new(Receiver {
            focus,
            accepts: Box::new(accepts),
            translate,
            deliver: Box::new(deliver),
        });
        let receivers = self.windows_keyboard.receivers.clone();
        receivers.borrow_mut().insert(focus, receiver.clone());
        Subscription::new(move || {
            let mut receivers = receivers.borrow_mut();
            if receivers
                .get(&focus)
                .is_some_and(|registered| Rc::ptr_eq(registered, &receiver))
            {
                receivers.remove(&focus);
            }
        })
    }

    /// Claim the original physical key in a key-down listener or a pass-through
    /// action. Returns false for ordinary programmatic or nested dispatch.
    pub fn forward_windows_key(&self) -> bool {
        let Some(press) = &self.windows_keyboard.current else {
            return false;
        };
        if Some(press.receiver.focus) != self.focus {
            return false;
        }
        press.destination.set(Destination::Forward);
        true
    }

    pub(super) fn cancel_windows_keyboard(&mut self, cx: &mut App) {
        self.windows_keyboard.queue.clear();
        if let Some(receiver) = self.windows_keyboard.receiver(self.focus, cx) {
            (receiver.deliver)(None, cx);
            self.clear_pending_keystrokes(cx);
        }
        self.windows_keyboard.held.clear();
        self.windows_keyboard.translations.clear();
        self.windows_keyboard.ime_positions.clear();
    }

    pub(super) fn dispatch_windows_keyboard(
        &mut self,
        mut event: WindowsKeyEvent,
        input: Option<PlatformInput>,
        cx: &mut App,
    ) -> WindowsKeyResult {
        use WindowsKeyResult::{Continue, Handled, Translate};

        let position = event.position();
        if matches!(
            event.kind,
            WindowsKeyKind::Character(_) | WindowsKeyKind::Dead
        ) {
            let matching = self
                .windows_keyboard
                .translations
                .iter()
                .position(|press| press.down.position() == position);
            if let Some(press) =
                matching.and_then(|index| self.windows_keyboard.translations.remove(index))
            {
                if press.focus_generation == self.focus_generation
                    && Some(press.receiver.focus) == self.focus
                    && (press.receiver.accepts)(cx)
                {
                    event.virtual_key = press.down.virtual_key;
                    self.windows_keyboard.send(press, event, cx);
                }
                // A translated character must never fall through to another view.
                return Handled;
            }
            // An actual translation has priority even if the IME didn't post
            // a character. The text handler filters any unclaimed confirmation CR.
            if self.windows_keyboard.ime_positions.contains(&position) {
                return Continue;
            }
            if let Some(receiver) = self.windows_keyboard.receiver(self.focus, cx) {
                let press =
                    Press::new(self.focus_generation, receiver, event, Destination::Forward);
                self.windows_keyboard.send(press, event, cx);
                return Handled;
            }
            return Continue;
        }

        let physical_key = event.physical_key();
        if event.kind == WindowsKeyKind::Up {
            let owner = self.windows_keyboard.held.remove(&physical_key);
            // A layout or IME may consume a dead key without ever posting a
            // character. Do not attribute a later use of the scan code to it.
            self.windows_keyboard
                .translations
                .retain(|press| press.down.physical_key() != physical_key);
            let handled = input.is_some_and(|input| !self.dispatch_event(input, cx).propagate);
            if let Some(press) = owner {
                self.windows_keyboard.ime_positions.remove(&position);
                self.windows_keyboard.send(press, event, cx);
                return Handled;
            }
            return if handled { Handled } else { Continue };
        }

        let Some(receiver) = self.windows_keyboard.receiver(self.focus, cx) else {
            return if input.is_some_and(|input| !self.dispatch_event(input, cx).propagate) {
                Handled
            } else {
                Continue
            };
        };

        if event.composing {
            self.windows_keyboard.ime_positions.insert(position);
            return Continue;
        }

        if event.was_down {
            match self.windows_keyboard.held.get(&physical_key) {
                Some(press) if !Rc::ptr_eq(&press.receiver, &receiver) => return Handled,
                None if self.windows_keyboard.ime_positions.contains(&position) => return Continue,
                _ => {}
            }
        }

        // GPUI may coalesce left/right modifier changes or have no normalized
        // name for a key. Such messages still belong to the native receiver.
        let implicit = !matches!(input, Some(PlatformInput::KeyDown(_)));
        let press = Press::new(
            self.focus_generation,
            receiver,
            event,
            if implicit {
                Destination::Forward
            } else {
                Destination::Local
            },
        );
        let previous = self.windows_keyboard.current.replace(press.clone());
        let handled = input.is_some_and(|input| !self.dispatch_event_inner(input, cx).propagate);
        self.windows_keyboard.current = previous;
        self.windows_keyboard.flush(cx);
        if press.destination.get() == Destination::Local {
            return if handled { Handled } else { Continue };
        }

        let translate = (press.receiver.translate)(&event);
        self.windows_keyboard
            .held
            .insert(physical_key, press.clone());
        if translate {
            self.windows_keyboard.translations.push_back(press.clone());
        }
        self.windows_keyboard.send(press, event, cx);
        if translate { Translate } else { Handled }
    }
}
