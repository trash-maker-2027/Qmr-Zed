---
title: Building QMR Zed for Linux
description: "Guide to building zed for linux for QMR Zed development."
---

# Building QMR Zed for Linux

## Repository

Clone the [QMR Zed repository](https://github.com/trash-maker-2027/Qmr-Zed) and use the `dev` branch. GPUI is a pinned dependency from [QMR GPUI](https://github.com/trash-maker-2027/Qmr-GPUI); it isn't a directory in this workspace.

## Dependencies

- Install [rustup](https://www.rust-lang.org/tools/install)

- Install the necessary system libraries:

  ```sh
  script/linux
  ```

  If you prefer to install the system libraries manually, you can find the list of required packages in the `script/linux` file.

## Building from source

Once the dependencies are installed, you can build QMR Zed using [Cargo](https://doc.rust-lang.org/cargo/).

For a debug build of the editor:

```sh
cargo run --locked -p zed --bin qmrzed
```

And to run the tests:

```sh
cargo test --locked --workspace
```

In release mode, the primary user interface is the `cli` crate. You can run it in development with:

```sh
cargo run --locked -p cli --bin cli -- --version
```

## Installing a development build

You can install a local build on your machine with:

```sh
./script/install-linux
```

This builds a release bundle from the checkout, installs it under `~/.local`, and creates a channel-specific shortcut in `~/.local/bin`. For a dev build, run `qmrzed-dev`.

## Wayland & X11

QMR Zed supports both X11 and Wayland. By default, we pick whichever we can find at runtime. If you're on Wayland and want to run in X11 mode, use the environment variable `WAYLAND_DISPLAY=''`.

## Packaging QMR Zed

[`script/bundle-linux`](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/script/bundle-linux) builds the CLI, editor, desktop entry, icon, licenses and remote server. Set `ZED_RELEASE_CHANNEL` to choose the channel. Use the version in `crates/zed/Cargo.toml`. Keep the fork's release asset names and bundle layout:

- The stable bundle is `qmrzed.app`. Other channels add a suffix, for example `qmrzed-preview.app`.
- Keep `bin/qmrzed` and `libexec/qmrzed-editor` in the same bundle. The CLI uses a relative path to find the editor.
- Use the matching desktop ID, command and URL scheme for each channel. Don't overwrite the upstream editor's `zed` shortcut or register the upstream protocol.
- If you package the application independently, build the CLI with the `no-bundled-uninstall` feature so your package manager handles uninstallation.

The editor can start external processes for terminals, language servers and other tools. See [Privacy and network access](../privacy.md) when designing a sandbox or default network policy.

## Flatpak

> QMR Zed's current Flatpak integration exits the sandbox on startup. Workflows that rely on Flatpak's sandboxing may not work as expected.

To build & install the Flatpak package locally follow the steps below:

1. Install Flatpak for your distribution as outlined [here](https://flathub.org/setup).
2. Run the `script/flatpak/deps` script to install the required dependencies.
3. Run `script/flatpak/bundle-flatpak`.
4. Now the package has been installed and has a bundle available at `target/release/{app-id}.flatpak`.

## Memory profiling

[`heaptrack`](https://github.com/KDE/heaptrack) is quite useful for diagnosing memory leaks. To install it:

```sh
$ sudo apt install heaptrack heaptrack-gui
$ cargo install cargo-heaptrack
```

Then, to build and run QMR Zed with the profiler attached:

```sh
cargo heaptrack -b qmrzed
```

When this zed instance is exited, terminal output will include a command to run `heaptrack_interpret` to convert the `*.raw.zst` profile to a `*.zst` file which can be passed to `heaptrack_gui` for viewing.

## Perf recording

Find the PID of `qmrzed-editor` (or `qmrzed` in a development checkout). Record a short CPU profile while reproducing the performance issue:

```sh
perf record -g --call-graph dwarf -p <pid>
perf report
```

Stop recording with Ctrl+C. Use the matching unstripped local binary for symbols. Profiles can include sensitive paths and code. Review the data before sharing it and include the exact build revision in any report.

## Troubleshooting

### Cargo errors claiming that a dependency is using unstable features

Try `cargo clean` and `cargo build`.
