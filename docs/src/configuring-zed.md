---
title: Configuring QMR Zed - Settings and Preferences
description: Configure QMR Zed with the Settings Editor, JSON files, and project-specific overrides. Covers all settings options.
---

# Configuring QMR Zed

This guide explains how QMR Zed's settings system works, including the Settings Editor, JSON configuration files, and project-specific settings.

For visual customization (themes, fonts, icons), see [Appearance](./appearance.md).

## Settings Editor

The **Settings Editor** ({#kb zed::OpenSettings}) is the primary way to configure QMR Zed. It provides a searchable interface where you can browse available settings, see their current values, and make changes.

To open it:

- Press {#kb zed::OpenSettings}
- Or run {#action zed::OpenSettings} from the command palette

Search by name, description or JSON key. Prefix a key with # to match a path, such as `#terminal.shell`. The Settings Editor saves changes to the selected file.

- Select **User** for global preferences or a project for its `.zed/settings.json`. A project inherits settings even before you create the file. If a subdirectory has its own settings, you can select it separately. Set file scanning rules and terminal preferences at the project root. Subdirectories can override editor settings and read-only file patterns.
- Use the reset arrow to remove an override from the selected file and inherit the value again. If a platform, release channel or active profile overrides a setting, the editor names that source and keeps your edits in the base file.
- Open **Languages & Tools**, then choose **Configure** next to a language to edit only that language. Search for `#languages.Rust.tab_size` to find the Rust configuration. Use `#tab_size` for the shared value.
- For lists, maps and other structured values, choose **Edit in settings.json**. QMR Zed selects the value if it exists. Otherwise, it takes you to the nearest existing object and offers to copy the key. Opening the file does not add the setting.

For example, on the [Network page in Windows](./images/settings-network.png), you can switch **Read SSH Config** on or off directly. Choose **Edit in settings.json** next to **SSH Connections** to edit individual hosts.

## Settings Files

### User Settings

Your user settings apply globally across all projects. Open the file with {#kb zed::OpenSettingsFile} or run {#action zed::OpenSettingsFile} from the command palette.

Find `settings.json` in the [settings directory](./installation.md#data-directories) for your platform. A custom `--user-data-dir` takes precedence.

The syntax is JSON with support for `//` comments.

### Default Settings

To see all available settings with their default values, run {#action zed::OpenDefaultSettings} from the command palette. This opens a read-only reference you can use when editing your own settings.

### Project Settings

Override user settings for a specific project by creating a `.zed/settings.json` file in your project root. Run {#action zed::OpenProjectSettings} to create this file.

Project settings take precedence over user settings for that project only.

```json [settings]
// .zed/settings.json
{
  "tab_size": 2,
  "formatter": "prettier",
  "format_on_save": "on"
}
```

You can also add settings files in subdirectories for more granular control.

**Limitation:** Not all settings can be set at the project level. Settings that affect the editor globally (like `theme` or `vim_mode`) only work in user settings. Projects can configure editor behavior, language tools, file scanning and [terminal settings](./terminal.md#working-directory). Some project settings require a trusted project.

## How Settings Merge

Settings are applied in layers:

1. **Default settings** — QMR Zed's built-in defaults
2. **User settings** — Your global preferences
3. **Project settings** — Project-specific overrides

Later layers override earlier ones. For object settings like `terminal`, properties merge rather than replace the whole object.

Within user settings, QMR Zed applies the current release channel, then the platform (`windows`, `linux` or `macos`), then the active settings profile. A profile with `"base": "default"` skips your user settings and their channel and platform overrides. The Settings Editor shows the base value and identifies the active override. Edit **General → Scoped Settings** to change an override instead.

## Per-file Settings

QMR Zed has some compatibility support for Emacs and Vim [modelines](./modelines.md), so you can set some settings per-file.

## Per-Release Channel Overrides

Use top-level channel keys to apply settings to specific builds: `stable`, `preview`, `nightly` or `dev`.

```json [settings]
{
  "theme": "One Dark",
  "vim_mode": false,
  "nightly": {
    "theme": "Rosé Pine",
    "vim_mode": true
  },
  "preview": {
    "theme": "Catppuccin Mocha"
  }
}
```

With this configuration:

- **Stable** uses One Dark with vim mode off
- **Preview** uses Catppuccin Mocha with vim mode off
- **Nightly** uses Rosé Pine with vim mode on

Changes to a base value apply to all channels that do not override it.

## Settings Deep Links

QMR Zed supports deep links that open specific settings directly:

```
qmrzed://settings/theme
qmrzed://settings/vim_mode
qmrzed://settings/buffer_font_size
qmrzed://settings/terminal.shell.with_arguments.program
qmrzed://settings/languages.Rust.format_on_save
qmrzed://settings/languages.C%23.tab_size
```

Hover over a setting and choose **Copy Link** to use the current build's protocol. For example, Preview uses `qmrzed-preview://`. The link includes the language for a language-specific setting. QMR Zed still reads legacy `zed://` links but does not register that protocol.

## Example Configuration

```json [settings]
{
  "theme": {
    "mode": "system",
    "light": "One Light",
    "dark": "One Dark"
  },
  "buffer_font_family": "JetBrains Mono",
  "buffer_font_size": 14,
  "tab_size": 2,
  "format_on_save": "on",
  "autosave": "on_focus_change",
  "vim_mode": false,
  "terminal": {
    "font_family": "JetBrains Mono",
    "font_size": 14
  },
  "languages": {
    "Python": {
      "tab_size": 4
    }
  }
}
```

## What's Next

- [Appearance](./appearance.md) — Themes, fonts, and visual customization
- [Key bindings](./key-bindings.md) — Customize keyboard shortcuts
- [Workspace Terminals](./workspace-terminals.md) — Configure project switching and terminal sessions
- [All Settings](./reference/all-settings.md) — Complete settings reference
