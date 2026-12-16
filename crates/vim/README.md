# Vim mode in QMR Zed

Vim mode follows Vim and Neovim conventions and integrates with the editor's language servers and workspace. See the [Vim guide](../../docs/src/vim.md) for the supported behavior.

## Testing against Neovim

Use `NeovimBackedTestContext` to compare behavior with Neovim.

For example, the following test checks that QMR Zed and Neovim have the same behavior when running `*` in visual mode:

```rust
#[gpui::test]
async fn test_visual_star_hash(cx: &mut gpui::TestAppContext) {
    let mut cx = NeovimBackedTestContext::new(cx).await;

    cx.set_shared_state("ˇa.c. abcd a.c. abcd").await;
    cx.simulate_shared_keystrokes(["v", "3", "l", "*"]).await;
    cx.assert_shared_state("a.c. abcd ˇa.c. abcd").await;
}
```

To keep CI runs fast, by default the neovim tests use a cached JSON file that records what neovim did (see crates/vim/test_data),
but while developing this test you'll need to run it with the neovim flag enabled:

```sh
cargo test -p vim --features neovim test_visual_star_hash
```

This will run your keystrokes against a headless neovim and cache the results in the test_data directory. Note that neovim must be installed and reachable on your $PATH in order to run the feature.


## Testing editor-specific behavior

Use `VimTestContext` to test QMR Zed features without a Neovim equivalent, such as language server integration.
