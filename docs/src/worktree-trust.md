---
title: Trusted worktrees
description: Review settings and language tools before trusting a folder in QMR Zed.
---

# Trusted worktrees

A worktree is a folder or a single file opened as a project. QMR Zed opens a
worktree when you run `qmrzed some/path`, drag a folder into the window, or open
your settings file.

> Note: This is broader than a [Git worktree](./git.md#git-worktrees). A Git worktree is a linked checkout managed by Git; QMR Zed's trust model applies to every opened file or folder root, including Git worktrees.

A project can configure a language server or formatter in `.zed/settings.json`.
Review those settings before trusting a new worktree. In Restricted Mode, use
the warning icon in the title bar or {#action workspace::ToggleWorktreeSecurity}
to review the worktree and decide whether to trust it.

Trust decisions are saved between restarts. Use {#action workspace::ClearTrustedWorktrees}
to clear them and restart the editor. Trust is tracked per host, so local and
remote projects are evaluated separately.

## What is restricted

Restricted Mode prevents project settings from being applied and project
language servers from being installed or started. Global tools can still run.

QMR Zed also blocks [dev containers](./dev-containers.md), including
`initializeCommand` on the host, until you trust the project.

Links in a Markdown preview, including links to images that failed to load,
require trust in the worktree containing the Markdown file. You can still jump
to a heading in the same document.

Trusting a worktree does not change [extension capabilities](./extensions/capabilities.md).
[Automatic installation and updates](./extensions/installing-extensions.md#updates) use your user settings.

## Configuring broad worktree trust

By default, QMR Zed does not trust new worktrees. Users must trust each new worktree individually. Though not recommended, users can trust all worktrees with this setting ([how to edit](./configuring-zed.md#settings-files)):

```json [settings]
"session": {
  "trust_all_worktrees": true
}
```

Auto-trusted worktrees are not persisted between restarts; only manually trusted worktrees are. This ensures users make new trust decisions if they later disable `trust_all_worktrees`.

## Trust hierarchy

- **Single file:** Opening a file outside the project may create a separate
  worktree. For example, {#action zed::OpenSettingsFile} can open a settings
  file that has its own language server.
- **Directory:** Trusting a directory allows its project-specific tools to
  run. The editor also trusts single-file worktrees on the same host.
- **Parent directory:** Choosing to trust all subdirectories applies to both
  existing and future projects under that parent. Only select it for a tree
  whose contents you trust.
