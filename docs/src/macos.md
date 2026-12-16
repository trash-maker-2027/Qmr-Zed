---
title: QMR Zed on macOS
description: Build a local macOS app bundle, set up the CLI, and troubleshoot startup problems.
---

# QMR Zed on macOS

There is no published macOS installer in the fork's release workflow. Follow
[Building on macOS](./development/macos.md) to build a local app bundle.
A package for upstream Zed does not install QMR Zed.

## Installing the CLI

In the app, open the command palette and choose **CLI: Install CLI Binary**.
The link under `/usr/local/bin` uses the channel name, such as `qmrzed`
for stable or `qmrzed-dev` for a development build. The app requests
administrator authorization if needed to create or update a link in that
directory. If you move the app, run the command again. It won't replace a
file or a link to another channel.

### Can't install CLI {#cant-install-cli}

If your account cannot write to `/usr/local/bin`, create a link in your own
directory instead. For a development bundle in `/Applications`:

```sh
mkdir -p "$HOME/.local/bin"
ln -s "/Applications/QMR Zed Dev.app/Contents/MacOS/cli" "$HOME/.local/bin/qmrzed-dev"
```

Add `$HOME/.local/bin` to PATH and open a new shell. If a link already
exists, check its target instead of overwriting another installation.

## Troubleshooting

QMR Zed uses Metal for rendering. To start a local development bundle with a
fresh profile and read its logs, run:

```sh
qmrzed-dev --foreground --user-data-dir "$(mktemp -d)"
```

See [Troubleshooting](./troubleshooting.md) and [Uninstall](./uninstall.md#macos).
