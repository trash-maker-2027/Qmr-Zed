---
title: Building QMR Zed for FreeBSD
description: "Guide to building zed for freebsd for QMR Zed development."
---

# Building QMR Zed for FreeBSD

FreeBSD is not currently a supported platform, so this guide is a work in progress.

## Repository

Clone the [QMR Zed repository](https://github.com/trash-maker-2027/Qmr-Zed) and use the `dev` branch. GPUI is a pinned dependency from [QMR GPUI](https://github.com/trash-maker-2027/Qmr-GPUI); it isn't a directory in this workspace.

## Dependencies

- Install the necessary system packages and rustup:

  ```sh
  script/freebsd
  ```

  If preferred, you can inspect [`script/freebsd`](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/script/freebsd) and perform the steps manually.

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

## Troubleshooting

### Cargo errors claiming that a dependency is using unstable features

Try `cargo clean` and `cargo build`.
