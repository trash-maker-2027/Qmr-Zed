---
title: Developing Extensions
description: "Develop compatible Zed extensions for languages, themes, icons, and snippets."
---

# Developing Extensions {#developing-extensions}

QMR Zed supports extensions built for the upstream Zed extension API. Each extension has an `extension.toml` manifest at the root of its source tree.

## Extension Features {#extension-features}

Extensions can provide:

- [Languages](./languages.md)
- [Themes](./themes.md)
- [Icon Themes](./icon-themes.md)
- [Snippets](./snippets.md)

The Extensions page assigns categories based on the features an extension provides. An extension can appear in more than one category.

See [publishing to the upstream registry](../extensions.md#publishing-to-the-upstream-registry) if you want to distribute an extension.

## Developing an Extension Locally

Before starting to develop an extension for QMR Zed, be sure to [install Rust via rustup](https://www.rust-lang.org/tools/install).

> QMR Zed uses the `wasm32-wasip2` Rust target to compile extensions. If Rust is installed via rustup, QMR Zed will install the target automatically. If Rust is installed another way (e.g., via Homebrew or Nix), you must make the `wasm32-wasip2` target available yourself — for example, by adding it to the `targets` of a Nix rust-overlay or fenix toolchain.

Extensions that provide grammars additionally require the [wasi-sdk](https://github.com/WebAssembly/wasi-sdk) to compile Tree-sitter parsers. When you build an extension, QMR Zed can download it. To use an existing installation, set the `WASI_SDK_PATH` environment variable to its root directory (the one containing `bin/clang`).

Install a local development extension to test it in QMR Zed before publishing.

From the extensions page, click the `Install Dev Extension` button (or the {#action zed::InstallDevExtension} action) and select the directory containing your extension.

For troubleshooting, run {#action zed::OpenLog} or close the application and run `qmrzed --foreground` in a terminal.

If you already have the published version of the extension installed, the published version will be uninstalled prior to the installation of the dev extension. After successful installation, the `Extensions` page will indicate that the upstream extension is "Overridden by dev extension".

## Directory Structure of a Zed Extension

A Zed extension is a Git repository that contains an `extension.toml`. This file must contain some
basic information about the extension:

```toml
id = "my-extension"
name = "My extension"
version = "0.0.1"
schema_version = 1
authors = ["Your Name <you@example.com>"]
description = "Example extension"
repository = "https://github.com/your-name/my-zed-extension"
```

In addition to this, there are several other optional files and directories that can be used to add functionality to a Zed extension. An example directory structure of an extension that provides all capabilities is as follows:

```
my-extension/
  extension.toml
  Cargo.toml
  src/
    lib.rs
  languages/
    my-language/
      config.toml
      highlights.scm
  themes/
    my-theme.json
  snippets/
    snippets.json
    rust.json
```

## Rust and WebAssembly

> Themes, snippets, and grammar definitions can be supplied without Rust. Language server integrations use the upstream Zed Rust extension API.

Procedural parts of extensions are written in Rust and compiled to WebAssembly. To develop an extension that includes custom code, include a `Cargo.toml` like this:

```toml
[package]
name = "my-extension"
version = "0.0.1"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
zed_extension_api = "=0.7.0"
```

Use a version of [`zed_extension_api`](https://crates.io/crates/zed_extension_api) supported by the QMR Zed channel you target.
The [extension host](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/crates/extension_host/src/wasm_host/wit.rs) accepts WebAssembly API versions from `0.0.1` through `0.7.0` on Stable and Preview, and through `0.8.0` on Nightly and Dev.
Upstream Zed release numbers don't map to QMR Zed releases. Test the extension on each target channel.

In the `src/lib.rs` file in your Rust crate you will need to define a struct for your extension and implement the `Extension` trait, as well as use the `register_extension!` macro to register your extension:

```rs
use zed_extension_api as zed;

struct MyExtension {
    // ... state
}

impl zed::Extension for MyExtension {
    // ...
}

zed::register_extension!(MyExtension);
```

> Since your extension will be compiled to WebAssembly, some Rust features might not work like you would expect them to. For example, `cfg` - directives will not work and `std::env::var` will also not yield the expected results. Instead, use the [`zed_extension_api::current_platform`](https://docs.rs/zed_extension_api/latest/zed_extension_api/fn.current_platform.html) method to get information about the current environment and familiarize yourself with the [`Worktree` struct and its methods](https://docs.rs/zed_extension_api/latest/zed_extension_api/struct.Worktree.html) for reading environment variables and finding binaries in the user's `PATH`.

### Debugging your Rust extension

The editor forwards `stdout` and `stderr` from the extension. To see `println!` or `dbg!` output, close QMR Zed and run `qmrzed --foreground` in your terminal.
