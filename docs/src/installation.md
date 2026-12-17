---
title: Installing QMR Zed
description: Install QMR Zed on Windows or Linux and locate its CLI, settings, and application data.
---

# Installing QMR Zed

Download a stable or preview build from [QMR Zed releases](https://github.com/trash-maker-2027/Qmr-Zed/releases).
The installer, packages, and remote servers published by the upstream Zed
project are for a different application.

## Windows

Run `QMRZed-x86_64.exe`. The installer adds `QMRZed.exe`, a `qmrzed` command
in its `bin` directory, and Explorer integration. Reopen your terminal after
installation. If the command isn't found, check the installation directory's
`bin` entry in your PATH.

See [Windows](./windows.md) for graphics, shell, and SSH troubleshooting.

## Linux

The x86_64 client archive is named `zed-linux-x86_64.tar.gz` for compatibility
with the fork's release workflow. The stable bundle extracts to `qmrzed.app`
and the preview to `qmrzed-preview.app`. The CLI and editor must stay together
inside that bundle.

From a checkout of the matching QMR Zed version, use the installer with your
downloaded archive:

```sh
QMR_ZED_BUNDLE_PATH="$HOME/Downloads/zed-linux-x86_64.tar.gz" sh script/install.sh
```

For a preview, set `QMR_ZED_CHANNEL=preview` as well. Without a local archive,
`sh script/install.sh` downloads the latest stable release from the fork and
compares its SHA-256 checksum with `SHA256SUMS.txt`. For a tagged preview,
use the public version from the release page. For example:

```sh
QMR_ZED_CHANNEL=preview QMR_ZED_VERSION=2026.12.19pre1 sh script/install.sh
```

Previews published before `2026.12.19pre1` keep their original tags, such as
`v2026.12.13-pre.3`.

The installer stops if a different application or a customized desktop entry
already uses the same launcher path. Keep a copy of your changes before moving
that entry out of the way.

Add `~/.local/bin` to your PATH. Run `qmrzed` for stable or `qmrzed-preview`
for preview. See [Linux](./linux.md) for troubleshooting.

## Other platforms

The fork's release workflow publishes x86_64 builds for Windows and Linux.
For other platforms, see [Building from source](./development.md).

## Data directories

| Platform | Settings directory        | Application data                       |
| -------- | ------------------------- | -------------------------------------- |
| Windows  | `%APPDATA%\QMRZed`        | `%LOCALAPPDATA%\QMRZed`                |
| Linux    | `$XDG_CONFIG_HOME/qmrzed` | `$XDG_DATA_HOME/qmrzed`                |
| macOS    | `~/.config/qmrzed`        | `~/Library/Application Support/QMRZed` |

The usual Linux defaults are `~/.config/qmrzed` and `~/.local/share/qmrzed`.
Use {#action zed::OpenSettingsFile} to find your active settings file.
The default log file is `logs/QMRZed.log` under application data, or
`~/Library/Logs/QMRZed/QMRZed.log` on macOS.

Stable and preview use the same user directories by default. To try a build
with separate settings, extensions, and workspace history, supply a different
directory with [`--user-data-dir`](./reference/cli.md#--user-data-dir-dir).
Project settings remain in `.zed/settings.json`.
