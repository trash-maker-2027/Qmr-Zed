# QMR Zed documentation

These guides describe this fork. They build on the
[upstream Zed documentation](https://github.com/zed-industries/zed/tree/main/docs).
Use relative links for QMR Zed features. Label links to upstream specifications,
registries and issue reports, and don't embed third-party scripts or media.

## Build locally

Use mdBook 0.4.40, as required by the local renderer. From the repository root:

```sh
cargo install mdbook --version 0.4.40 --locked
script/generate-action-metadata
mdbook build docs
mdbook serve docs
```

On Windows with PowerShell 7.4 or later, generate the same action manifest with:

```powershell
cargo run --locked -p zed --bin qmrzed -- --dump-all-actions > crates/docs_preprocessor/actions.json
```

Regenerate the manifest after changing registered actions. It is a local build
input, not a file to commit. Set `CI=1` for a build that fails if it is absent.

## Editing

- Add pages to [src/SUMMARY.md](src/SUMMARY.md).
- Use single-line `title` and `description` fields in the front matter.
- Use `{#action namespace::Name}` and `{#kb namespace::Name}` for commands
  and shortcuts. The preprocessor checks the manifest for the current platform.
  For an OS-specific menu item unavailable on other platforms, describe its
  menu location.
- Mark settings and keymap examples with `json [settings]` and `json [keymap]`
  so the preprocessor can check them against the schemas.
- Run `npx prettier --write src/` and `npx prettier --check src/` from this directory.

The [preprocessor](../crates/docs_preprocessor) validates examples and builds
the HTML output. Each page embeds the Markdown needed by the copy button;
viewing or copying a page does not require a hosted documentation API.
The table of contents scripts and styles are adapted from
[mdbook-pagetoc](https://crates.io/crates/mdbook-pagetoc).
