# Terminal parser dependencies

The workspace uses these library sources instead of downloading a modified
fork at build time. They are not workspace members. The pinned upstream files
are copied from `src/` and the license files only; binaries, examples, external
test data and release tooling are not included. The four original Rust
directory modules in Alacritty use the equivalent `name.rs` layout here.

| Library | Source | License |
| --- | --- | --- |
| `alacritty_terminal` 0.26.1-dev | [zed-industries/alacritty@4c129667ce56611becdc82de6e28218c80e2e88f](https://github.com/zed-industries/alacritty/tree/4c129667ce56611becdc82de6e28218c80e2e88f/alacritty_terminal) | [Apache-2.0](alacritty_terminal/LICENSE-APACHE) |
| `vte` 0.15.0 | [alacritty/vte@3b3da71c34cc1256c7e20981cf03f8eb95e08ffc](https://github.com/alacritty/vte/tree/3b3da71c34cc1256c7e20981cf03f8eb95e08ffc), crates.io SHA-256 `a5924018406ce0063cd67f8e008104968b74b563ee1b85dde3ed1f7cb87d3dbd` | [Apache-2.0](vte/LICENSE-APACHE) or [MIT](vte/LICENSE-MIT) |

The manifests omit the upstream readme paths. Alacritty's edition and minimum
Rust version are taken from the pinned parent workspace. The workspace patch
for VTE keeps the terminal and ANSI renderer on the same copy as Alacritty.
Alacritty also depends on `../vte` directly so its standalone tests use the
patched parser outside the workspace. Alacritty's crate-level license is a
symlink upstream. Copy the pinned repository's root `LICENSE-APACHE` as a
regular file here, not the link text.

## Local changes

- `vte/src/{lib,params,ansi}.rs`: distinguish omitted parameters from zero,
  reject subparameters in keyboard mode commands, dispatch DECSTR, S7C1T,
  S8C1T and the ANSI return from VT52. With a Windows input handler,
  synchronized output delays rendering instead of delaying input negotiation.
  Repeated start sequences do not extend the deadline of an open update.
- `alacritty_terminal/src/term.rs` and `src/event.rs`: opt-in ConPTY modes, replies and Kitty
  screen stacks, and access to the session's event listener for ordered replies.
  Let the listener capture the visible frame before each new synchronized update.
  When a keyboard stack overflows, remove its oldest keyboard entry, not an
  unrelated title entry.
- `alacritty_terminal/src/event_loop.rs`: wake the renderer when a complete
  frame is available even if the next update began in the same read. Check
  deadlines on busy PTYs and finish any open update after the final read.

When refreshing, use the original versions for a three-way comparison of
those files. Keep `Config::windows_input` off for non-ConPTY sessions. Run
`cargo test --locked -p terminal -p terminal_view -p gpui -p gpui_windows --lib -- windows_ translated_text_precedes`
on Windows. The [reference cases](../crates/terminal/docs/windows-keyboard.md)
exercise the patched parser without requiring Windows Terminal at runtime.
