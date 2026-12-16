---
title: Uninstall QMR Zed
description: Remove the fork's application files without deleting projects or upstream Zed data.
---

# Uninstall QMR Zed

Close QMR Zed before uninstalling it. Select the same channel that you
installed. The fork does not use the upstream `zed` command to uninstall.

## Windows

Open **Settings → Apps → Installed apps**, select **QMR Zed** or
**QMR Zed Preview**, and choose **Uninstall**.

## Linux

For an installation made with this fork's `script/install.sh`, run:

```sh
qmrzed --uninstall
```

Use `qmrzed-preview --uninstall` for preview. The script removes the matching
application bundle, its CLI link, and the unmodified desktop entry. It leaves
customized entries, settings, extensions, projects, and other channels alone.
A portable CLI can't uninstall the default installation. If you extracted
a portable archive, remove only the bundle you extracted. Use your package
manager to remove a package-managed installation.

## macOS

Move the local **QMR Zed** app bundle to the Trash. If you installed a CLI
symlink, verify its target with `readlink` before removing it.

## User data

The [data directories](./installation.md#data-directories) may contain unsaved
buffers, settings, and extensions shared across channels. Back them up before
removing anything. Check for a custom `--user-data-dir` and do not delete
your project's `.zed` directory or files belonging to a separate Zed installation.

The remote server under `~/.qmrzed_server` on a remote host is separate from
the desktop app. Other QMR Zed connections may still be using it.
