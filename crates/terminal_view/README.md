# Terminal View

## Design Notes

QMR Zed's integrated terminal spans two crates:

- [`terminal`](../terminal/src/terminal.rs) manages the terminal emulator, PTY event loop, and input mappings.
- [`terminal_view`](src/terminal_view.rs) renders a terminal in GPUI. [`WorkspaceTerminalPanel`](src/workspace_terminal_panel.rs) manages the terminals in a workspace.

Creating a PTY can fail. `TerminalBuilder::new` creates the handles before the caller creates a GPUI entity. `TerminalBuilder::subscribe` then connects the terminal to its entity context.

## Backend Boundary

`terminal.rs` exposes backend-neutral domain types such as terminal content, cells, modes, points, ranges, scroll commands, vi motions, hyperlinks, and search matches. UI code should depend on those types instead of importing backend-specific terminal types directly.

The current implementation is still Alacritty-backed, but the abstraction boundary keeps backend details concentrated in the terminal crate:

- `terminal_view` renders `TerminalContent` and dispatches backend-neutral actions.
- Panels and tools use terminal-domain types for mode, cursor, range, hyperlink, and search behavior.
- Backend-specific conversions stay near the terminal event loop and render snapshot code.

This keeps the user-facing terminal behavior unchanged while making future backend experiments reviewable as backend implementations instead of UI-wide refactors.

## Input

For the native Windows keyboard path and its Windows Terminal reference cases,
see [Windows 键盘输入设计](../terminal/docs/windows-keyboard.md).

There are currently many distinct paths for getting keystrokes to the terminal:

1. Terminal specific characters and bindings. Things like ctrl-a mapping to ASCII control character 1, ANSI escape codes associated with the function keys, etc. These are caught with a raw key-down handler in the element and are processed immediately. This is done with the `try_keystroke()` method on Terminal

2. GPU Action handlers. GPUI clobbers a few vital keys by adding bindings to them in the global context. These keys are synthesized and then dispatched through the same `try_keystroke()` API as the above mappings

3. IME text. When the special character mappings fail, we pass the keystroke back to GPUI to hand it to the IME system. This comes back to us in the `View::replace_text_in_range()` method, and we then send that to the terminal directly, bypassing `try_keystroke()`.

4. Pasted text has a separate pathway.

Generally, there's a distinction between 'keystrokes that need to be mapped' and 'strings which need to be written'. I've attempted to unify these under the '.try_keystroke()' API and the `.input()` API (which try_keystroke uses) so we have consistent input handling across the terminal
