---
title: Update QMR Zed
description: Check for QMR Zed updates, switch between stable and preview releases, and control automatic downloads.
---

# Update QMR Zed

On x86_64 Windows and Linux, stable and preview builds check
[QMR Zed releases](https://github.com/trash-maker-2027/Qmr-Zed/releases) at
startup and every hour. QMR Zed downloads a newer package in the background
and verifies its SHA-256 checksum before offering to install it. You decide
when to close the editor.

## Check for updates {#check-for-updates}

1. Open **Settings → General → Application Updates** and choose **Check Now**, or run {#action auto_update::Check} from the command palette.
2. If **Automatic Updates** is off, choose **Download** to get the new version.
3. On Windows, choose **Quit and Install** and follow the installer. On Linux, choose **Install and Restart** to install in `~/.local`. Save any changes when prompted.

To check your installed version, run {#action zed::About} or `qmrzed --version`.

If a later check fails while the editor is open, you can still install the
verified package for the selected channel. QMR Zed checks the file again
before installing it.

If the Windows installer doesn't start, choose **Quit and Install** again.
On Linux, if the update was installed but the editor didn't restart, choose
**Restart Now**. You can also open **Help → QMR Zed Releases** and follow
the [manual installation instructions](./installation.md).

## Choose a channel {#choose-a-channel}

Under **Application Updates**, set **Update Channel** to **Stable Releases**
or **Preview Releases**. Each channel checks only its own releases. By default,
stable builds check for stable releases and preview builds check for previews
such as `2026.12.19pre1`.

Changing channels takes effect without a restart. QMR Zed never offers a
downgrade. If the latest release on the selected channel is older, wait for
a newer one or [install that channel separately](./installation.md).
The two channels have separate installations but share user settings by default.

Turn off **Automatic Updates** to stop background checks and downloads.
You can still check manually. Development and nightly builds have automatic
updates off by default.

Or add this to your user `settings.json` to get previews automatically:

```json [settings]
{
  "auto_update": true,
  "update_channel": "preview"
}
```

Use `"stable"` for stable releases. Remove `update_channel` to follow the
installed channel again. Project settings can't change either option.

## Read release notes {#read-release-notes}

To read the bundled release notes without visiting GitHub, use
{#action auto_update::ViewReleaseNotesLocally}. A development build may not
have release notes for its version. {#action auto_update::ViewReleaseNotes}
opens the corresponding release or development history in your browser.

[Extension updates](./extensions/installing-extensions.md) are separate.
