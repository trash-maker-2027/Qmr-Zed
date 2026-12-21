---
title: Developing QMR Zed
description: Build the editor, understand its crates and GPUI dependency, and test local changes.
---

# Developing QMR Zed

Start with [Windows](./development/windows.md), [Linux](./development/linux.md),
[macOS](./development/macos.md), or [FreeBSD](./development/freebsd.md).
Use the [QMR Zed repository](https://github.com/trash-maker-2027/Qmr-Zed) for editor changes. Start a branch from
`origin/dev` and target the fork's `dev` branch. Don't send fork changes to the
upstream Zed repository.

## Architecture {#birds-eye-view-of-zed}

See the [glossary](./development/glossary.md) for terms used in the code. Cargo
retains the original package name `zed`; the editor executable is `qmrzed`.
To work on the UI framework, follow the [two-repository workflow](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/README.md#qmr-zed-与-qmr-gpui).

- [`gpui`](https://github.com/trash-maker-2027/Qmr-GPUI) is a GPU-accelerated UI framework which provides all of the building blocks for QMR Zed. **We recommend familiarizing yourself with the root level GPUI documentation.**
- [`editor`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/editor) contains the core `Editor` type that drives both the code editor and all various input fields within QMR Zed. It also handles a display layer for LSP features such as Inlay Hints or code completions.
- [`project`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/project) manages files and navigation within the filetree. It is also QMR Zed's side of communication with LSP.
- [`workspace`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/workspace) handles local state serialization and groups projects together.
- [`vim`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/vim) is a thin implementation of Vim workflow over `editor`.
- [`lsp`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/lsp) handles communication with external LSP server.
- [`language`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/language) drives `editor`'s understanding of language - from providing a list of symbols to the syntax map.
- [`remote`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/remote) connects to a matching [`remote_server`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/remote_server) over SSH, WSL or container transports.
- [`rpc`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/rpc) and [`proto`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/proto) provide the remote project protocol. Keep existing field numbers stable.
- [`extension_host`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/extension_host) loads compatible extensions. Automatic installation, remote sync and extension permissions are described in [Privacy and network access](./privacy.md).
- [`theme`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/theme) defines the theme system and provides a default theme.
- [`ui`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/ui) is a collection of UI components and common patterns used throughout QMR Zed.
- [`cli`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/cli) is the CLI crate which invokes the `qmrzed` binary.
- [`zed`](https://github.com/trash-maker-2027/Qmr-Zed/tree/dev/crates/zed) is where all things come together, and the `main` entry point for QMR Zed.

## Local testing

```sh
cargo check --locked --workspace --all-targets
cargo test --locked -p zed
cargo run --locked -p zed --bin qmrzed -- --user-data-dir ./target/qmr-dev-data
```

A separate data directory keeps the development build's settings and workspace
history apart from your normal installation. You don't need an account,
a collaboration backend, or upstream credentials to run the editor.

## Performance Measurements

QMR Zed includes a frame time measurement system that can be used to profile how long it takes to render each frame. This is particularly useful when comparing rendering performance between different versions or when optimizing frame rendering code.

### Using ZED_MEASUREMENTS

To enable performance measurements, set the `ZED_MEASUREMENTS` environment variable:

```sh
export ZED_MEASUREMENTS=1
```

When enabled, QMR Zed will print frame rendering timing information to stderr, showing how long each frame takes to render.

### Performance Comparison Workflow

Here's a typical workflow for comparing frame rendering performance between different versions:

1. **Enable measurements:**

   ```sh
   export ZED_MEASUREMENTS=1
   ```

2. **Test the first version:**

   - Checkout the commit you want to measure
   - Run QMR Zed in release mode and use it for 5-10 seconds: `cargo run --locked --release -p zed --bin qmrzed &> version-a`

3. **Test the second version:**

   - Checkout another commit you want to compare
   - Run QMR Zed in release mode and use it for 5-10 seconds: `cargo run --locked --release -p zed --bin qmrzed &> version-b`

4. **Generate comparison:**

   ```sh
   script/histogram version-a version-b
   ```

The `script/histogram` tool can accept as many measurement files as you like and will generate a histogram visualization comparing the frame rendering performance data between the provided versions.

### Using `util_macros::perf`

For benchmarking unit tests, annotate them with the `#[perf]` attribute from the `util_macros` crate. Then run `cargo
perf-test -p $CRATE` to benchmark them. See the rustdoc documentation on `crates/util_macros` and `tooling/perf` for
in-depth examples and explanations.

## ETW Profiling on Windows

QMR Zed supports performance profiling with Event Tracing for Windows (ETW) to capture detailed performance data, including CPU, GPU, memory, disk, and file I/O activity. Data is saved to an `.etl` file, which can be opened in standard profiling tools for analysis.

ETW recordings may contain personally identifiable or security-sensitive information, such as paths to files and registry keys accessed, as well as process names. Please keep this in mind when sharing traces with others.

### Recording a trace

Open the command palette and run one of the following:

- `zed: record etw trace`: records CPU, GPU, memory, and I/O activity
- `zed: record etw trace with heap tracing`: includes heap allocation data for the QMR Zed process

QMR Zed will request administrator permission. Once granted, recording will begin.

### Saving or canceling

While a trace is recording, open the command palette and run one of the following:

- `zed: save etw trace`: stops recording and saves the trace to disk
- `zed: cancel etw trace`: stops recording without saving

## Contributor links

- [Contributing to QMR Zed](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/CONTRIBUTING.md)
- [Code of conduct](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/CODE_OF_CONDUCT.md)
- [Release notes](./development/release-notes.md)
