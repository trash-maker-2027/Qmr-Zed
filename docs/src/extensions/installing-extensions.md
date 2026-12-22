---
title: Installing Extensions
description: Install extensions from Zed Marketplace, control automatic updates, and use extensions in remote projects.
---

# Installing Extensions {#installing-extensions}

Open {#action zed::Extensions} from the command palette or press
{#kb zed::Extensions}. QMR Zed opens **Zed Marketplace**. You don't need a Zed account.

## Browse and install

1. Search by extension name or filter by category. **Not Installed (Online)**
   excludes extensions you already have. **Installed** searches your local index.
2. Choose **Install**. QMR Zed downloads the latest compatible version and
   loads it without a separate trust prompt.
3. Choose **Uninstall** to remove an extension. For extensions set to install at
   startup, also disable automatic installation to prevent reinstallation.

To try a local extension, choose **Install Dev Extension** and select its
[source folder](./developing-extensions.md). Building it may require additional
tools and dependencies.

## Updates

At startup QMR Zed installs missing extensions listed in `auto_install_extensions`
and checks for compatible updates to installed marketplace extensions. It doesn't
replace development extensions. [Editor updates](../update.md) are separate.

In **Settings → General → Extensions**, open **Auto-Install Extensions** or
**Auto-Update Extensions**. Both use extension IDs. For example, to skip HTML,
install Ruby and keep the current version of Emmet, add this to your settings:

```json [settings]
{
  "auto_install_extensions": { "html": false, "ruby": true },
  "auto_update_extensions": { "emmet": false }
}
```

You can also choose **Upgrade** on an extension card. To install a specific
version, open the card menu and choose **Install Another Version...**. A
successful installation disables automatic updates for that extension. Set
its entry in `auto_update_extensions` to `true` to resume them.

Opening a file can suggest an extension for its language. **Download and
Install** installs it. **Don't Suggest Again** dismisses that recommendation.
Turn off `suggest_extensions` to stop suggestions. This doesn't disable
automatic installation.

## Running extensions

Existing and new extensions run under the same [capability and tool
settings](./capabilities.md). You don't need to reinstall older extensions.
Install only extensions you trust: they can access the network, install npm
packages and run external programs by default.

## Remote projects

When you open a remote workspace, reconnect, or change a relevant extension,
QMR Zed automatically syncs language extensions and their dependencies. This
includes development extensions. The remote host receives extension IDs,
versions and any missing runtime files. Review development extensions before
connecting to a host. QMR Zed retries failed syncs with increasing delays.

The first sync creates a random cache key for this workspace in your local
workspace database. The remote server uses the same cache when you reopen
the workspace from **Recent Projects**. If the server is too old to support
separate workspace caches, update it before syncing.

The next sync removes extensions you uninstalled locally from this workspace,
even after the remote server restarts. It leaves other workspaces, older
shared caches, modified folders, and extension work files alone. Deleting
the local workspace record also discards its key. Reopening it then starts
a new cache without deleting the old one.

## Installation location

Look in the `extensions` subdirectory of
[QMR Zed's application data](../installation.md#data-directories).
The `installed` directory holds the extensions; `work` contains files the
extensions create, such as downloaded language servers.
