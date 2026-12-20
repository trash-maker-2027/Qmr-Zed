---
title: Installing Extensions
description: Search installed extensions locally, browse the upstream Zed marketplace on demand, and copy language extensions to remote projects.
---

# Installing Extensions {#installing-extensions}

Open {#action zed::Extensions} from the command palette or press
{#kb zed::Extensions}. The initial **Installed** view searches only local
extensions. You don't need a Zed account.

## Browse and install

1. Choose **Zed Marketplace** to query the upstream registry, or
   **Not Installed (Online)** to exclude local extensions from the results.
2. Search by name or filter by category. Searches and filter changes in these
   views send queries to the registry.
3. Choose **Install**, review the permissions, then choose **Trust and Install**.
   Canceling stops installation before the package is downloaded. The download
   can redirect to a separate file host.
4. Choose **Installed** to return to local search. Use **Uninstall** on an
   extension you no longer want.

To try a local extension, choose **Install Dev Extension** and select its
[source directory](./developing-extensions.md). Building an extension may
require additional tools and dependencies.

## Updates

Use **Zed Marketplace** to check for updates and **Upgrade** on an individual
extension. To see the published versions of an extension, open its menu and
choose **Install Another Version...**.

When you open a file, QMR Zed may recommend an extension based on the
file name or language. The suggestion is local. **Download and Install**
contacts Zed Marketplace. Choose **Don't Suggest Again** to dismiss that
recommendation or turn off `suggest_extensions` to disable suggestions.

QMR Zed doesn't periodically check for extension updates or install recommended
extensions when a project opens. [Editor updates](../update.md) are separate.
Old `auto_install_extensions` and
`auto_update_extensions` settings and extension lists in development
container configurations don't trigger installation.

## Running extensions

Approval covers HTTP requests, downloads, managed npm operations and external
programs (including language servers) for that version across local projects.
It survives restarts. Updating or switching versions asks again. Uninstalling
removes the approval. To grant this approval to an older installation, reinstall
it from the marketplace. See
[Capabilities](./capabilities.md) and [Privacy and network access](../privacy.md).

## Remote projects

In a remote workspace, choose **Sync to Remote** to send installed language
extensions and their dependencies to that host. This includes development
extensions. Review local sources before sharing them with the remote host.
Connecting, reconnecting, or editing an extension doesn't start a sync.

Sync again after changing local extensions, including when you replace a
development extension with a marketplace version. If an extension changes
during a sync and the upload fails, wait for the change to finish and choose
**Sync to Remote** again.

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
