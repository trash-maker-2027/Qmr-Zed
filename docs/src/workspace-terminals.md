---
title: Workspace Terminals
description: Open, organize, and restore terminal sessions in the QMR Zed workspace sidebar.
---

# Workspace Terminals

Use the workspace sidebar to keep projects and terminal sessions in one window.
Open it with {#action multi_workspace::ToggleWorkspaceSidebar}. Select a project
or terminal to switch to it. The **+** button beside a project creates a terminal
in that project. **Add Project**, on the right of the sidebar's search field,
opens the recent-project picker. The toggle on the left of the search field
hides the sidebar. When it is hidden, the toggle stays in the window's title bar
on the same side.

Projects are numbered in sidebar order. Filtering the list keeps the same
numbers. If you narrow the sidebar or increase the UI font size, the numbers
disappear to leave room for project and branch names. Click the branch name
next to a project to open the branch picker.

The sidebar highlights the current project. A colored line marks the visible
terminal, even when you move the keyboard selection to another row.

![Numbered projects with the active pwsh session under atlas in QMR Index Light](./images/workspace-index.png)

Terminal titles wrap to two lines. Hover over a title to see it in full.
You can search for any part of the title, including text beyond the ellipsis.
On Windows, the sidebar shortens shell paths to `pwsh` or `cmd`. A local
terminal shows the OpenAI icon for Codex or the OpenCode icon for OpenCode
when the sidebar detects one of those agents running under its shell.

Terminals you create before opening a project appear under **Ungrouped**.
Opening or adding a folder keeps those shells running. Select a session under
**Ungrouped** to return to it, or use the **+** beside a project for a shell in
that project.

The workspace terminal panel fills the central area when no files or other
content are open. Opening a file restores the terminal's saved dock width and
the editor beside it.

Click the visible terminal's row in the sidebar to hide the panel. Click it
again to show the same session, or click another row to switch sessions in the
same panel. Hiding or switching terminals keeps their processes running.
To end a session, hover over its row or select it with the keyboard, then
click **×**.

Right-click a terminal row and choose **Rename**, or use
{#action workspace_terminal::RenameTerminal} in the terminal. Edit the name in
the sidebar. Clear it to restore the title set by the shell.

The file tree, Git panel and **Workspace Terminals** buttons sit on the right
side of the window title bar. Click a button to open its panel, then click it
again to hide it. Open Outline, Project Search and Project Diagnostics from
**More** in the same row. In the Settings Editor, use **Window & Layout → More Menu**
to show or hide these menu items. The `close_panel_on_toggle` setting applies to
a panel's focus toggle, not to clicks on a title bar button or a terminal row.
Use {#action workspace_terminal::ToggleSearch} to search the terminal's output.

{#action workspace_sidebar::ToggleTerminalSwitcher} switches between terminal
sessions. Closing a terminal does not delete its Git worktree or project files.
Switching projects keeps open terminal sessions alive. After restarting the
application, restoring a saved terminal starts a new shell using its recorded
working directory and title; it does not resume the old process.

## Settings

Open the Settings Editor and select **Workspace Terminals**. You can change the
sidebar position, width and automatic opening, and the terminal panel's position,
size, startup command and bell notifications.

Or add this to your settings.json:

```json [settings]
{
  "workspace_sidebar": {
    "auto_open": true,
    "position": "left",
    "default_width": 300
  },
  "workspace_terminal": {
    "dock": "left",
    "flexible": true,
    "default_width": 640,
    "init_command": "",
    "notify_on_bell": "primary_screen",
    "play_sound_on_bell": "never"
  }
}
```

The sidebar and terminal panel can each dock on the left or right. A legacy
`"workspace_terminal": { "dock": "bottom" }` setting opens on the left.
The sidebar width is limited to 200–800 pixels. Turn off **Flexible Panel Sizing**
to set an initial fixed width of at least 300 pixels. A saved size takes
precedence. Leave the startup command empty to start only the configured shell.
Remote terminal sessions continue to use their project's remote connection.

[See a 640-pixel fixed panel with the interface in Simplified Chinese](./images/workspace-terminals-zh-CN.png).

### Bell notifications {#bell-notifications}

The **Terminal → System Bell** setting (`terminal.bell`) asks the operating
system to ring on each BEL character when set to `system`. It defaults to `off`.

**Workspace Terminals → Bell Notifications** controls a separate sound and
popups. A foreground terminal that you can see does not create a notification.
Each terminal creates one notification until you read it.

- **Notification Popups**: Choose the primary display, all displays or no popup.
  If the foreground sidebar shows the terminal list, QMR Zed skips the popup.
  Choosing **Never** leaves the unread indicator in place.
- **Notification Sound**: **Always** plays once per new notification. **When Hidden**
  also requires the terminal list to be hidden in the foreground. **Never**
  turns off this sound.
- **Output Audio Device**: Choose the output for the notification sound. This
  does not change the system bell. Reopen the list to detect new devices.

To mute both sounds, turn **System Bell** off and set **Notification Sound** to
**Never**.

## Upgrading from the Agent Panel

QMR Zed migrates the former `agent.threads_sidebar` settings and terminal-related
panel settings to `workspace_sidebar` and `workspace_terminal`. Explicit new
settings take precedence. Saved terminal identifiers, titles, paths and panel
selection remain compatible with the previous version.

On upgrade, saved shell sessions from the former terminal panel and editor tabs
appear under their respective projects with their recorded directory and custom
title. Select a migrated session to start a new shell. Migration runs once for
each saved session. In a remote project, a legacy terminal with a recorded
local working directory reopens on your machine.

The editor toolbar shows the current line and column and the file's language
beside the existing editor controls. Click the position to jump to a line, or
the language to change the file's language mode. Encoding and line endings are
available in the editor settings menu. Existing `status_bar` settings for the
position and language buttons still control those buttons; the old global
status bar visibility setting no longer creates a bottom bar.

QMR Zed does not include Agents, inline assistants, AI edit predictions, model
providers or MCP servers. Old AI settings cannot enable them. Existing Agent
conversation files are left on disk and are not loaded. Programs you choose to
run in a terminal are unaffected.

See [Windows & Projects](./windows-and-projects.md) for project management and
[Terminal](./terminal.md) for shell configuration.
