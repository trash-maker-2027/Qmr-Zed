---
title: Getting Started with QMR Zed
description: Open a workspace, choose your language and keymap, and use the terminal in QMR Zed.
---

# Getting Started

QMR Zed is an independent fork of [Zed](https://github.com/zed-industries/zed).
Use it for local editing, Git, terminals, and [remote development](./remote-development.md).
QMR Zed does not include the upstream account, shared editing, or built-in AI services.

Start with [Installation](./installation.md). The interface defaults to
Simplified Chinese. In Settings, choose **English** or **简体中文** as the
display language and restart the app.

## Quick Start

### Welcome Page

When you open QMR Zed without a folder, you see the welcome page in the main editor area. The welcome page offers quick actions to open a folder, clone a repository, or view documentation. Once you open a folder or file, the welcome page disappears. If you split the editor into multiple panes, the welcome page appears only in the center pane when empty—other panes show a standard empty state.

To reopen the welcome page, close all items in the center pane or use the command palette to search for "Welcome".

### 1. Open a Project

Open a folder from the command line:

```sh
qmrzed ~/projects/my-app
```

You can also run {#action workspace::Open} in the command palette.
New projects normally appear in the workspace sidebar. To open a separate
window, use `qmrzed -n ~/projects/my-app`. See [Windows & Projects](./windows-and-projects.md).

### 2. Learn the Essential Commands

| Action          | Shortcut                      |
| --------------- | ----------------------------- |
| Command palette | {#kb command_palette::Toggle} |
| Go to file      | {#kb file_finder::Toggle}     |
| Find in project | {#kb pane::DeploySearch}      |
| Open settings   | {#kb zed::OpenSettings}       |

If you forget a shortcut, search for the action in the [command palette](./command-palette.md).

### Panel Layout

Use the [Workspace Terminals](./workspace-terminals.md) settings to place the workspace sidebar and terminal panel on either side of the editor.

### 3. Configure Your Editor

Run {#action zed::OpenSettings} and search for a setting.

Common first changes:

- **Theme**: Run {#action theme_selector::Toggle}.
- **Font**: Search for [`buffer_font_family`](./reference/all-settings.md#buffer-font-family) in Settings
- **Format on save**: Search for `format_on_save` and set to `on`

### 4. Set Up Your Language

For languages that require an extension, open {#action zed::Extensions}.
Choose **Zed Marketplace** to search online, then **Install**. Opening
the extension page alone only shows [local extensions](./extensions/installing-extensions.md).

See [Languages](./languages.md) for language-specific setup instructions.

### 5. Open Workspace Terminals

Use the **+** beside a project in the workspace sidebar to create a terminal. Switch between projects and terminals without losing live shell sessions. See [Workspace Terminals](./workspace-terminals.md) for settings and shortcuts.

## Coming from Another Editor?

We have dedicated guides for switching from other editors:

- [VS Code](./migrate/vs-code.md) — Import settings, map keybindings, find equivalent features
- [IntelliJ IDEA](./migrate/intellij.md) — Adapt to QMR Zed's approach to navigation and refactoring
- [PyCharm](./migrate/pycharm.md) — Set up Python development in QMR Zed
- [WebStorm](./migrate/webstorm.md) — Configure JavaScript/TypeScript workflows
- [RustRover](./migrate/rustrover.md) — Rust development in QMR Zed

You can also enable familiar keybindings:

- **Vim**: Enable `vim_mode` in settings. See [Vim Mode](./vim.md).
- **Helix**: Enable `helix_mode` in settings. See [Helix Mode](./helix.md).

## Feedback

Use the [QMR Zed issue tracker](https://github.com/trash-maker-2027/Qmr-Zed/issues)
for bug reports and feature requests. See [Privacy and network access](./privacy.md)
before sharing logs.
