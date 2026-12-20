---
title: Privacy and network access
description: What QMR Zed keeps on your computer, when extensions can connect, and which other tools use the network.
---

# Privacy and network access

QMR Zed does not provide Zed account sign-in, channels, calls, shared editing,
or screen sharing. You don't need an account to work with local files.
Authentication for Git hosts, SSH, containers, and remote kernels is separate.

## Local data

The editor stores settings, workspace history, unsaved buffers, extensions,
and logs in [QMR Zed's own directories](./installation.md#data-directories).
An explicit `--user-data-dir` overrides these locations. The editor still reads
`.zed/settings.json` in trusted projects for compatibility.

The application does not generate installation or system identifiers for Zed
telemetry, send usage events, or upload crash reports. It can keep diagnostic
logs locally. If you enable local minidumps, treat them as private: they can
contain data from process memory. This change doesn't erase files or credentials
left by earlier installations.

## Application updates {#application-updates}

On x86_64 Windows and Linux, stable and preview builds check the fork's
public GitHub releases at startup and every hour. When a newer version is
available, QMR Zed fetches the checksums and editor package from GitHub.
These requests use the editor's HTTP client without a GitHub token.
Turn off **Settings → General → Application Updates → Automatic Updates**
to stop these background requests. You can still
[check manually](./update.md#check-for-updates).

## Extensions

Opening [Extensions](./extensions/installing-extensions.md) searches the local
index. Choosing **Zed Marketplace** or **Not Installed (Online)** queries
the upstream registry. While that view is selected, searches and category
changes send filters to the registry. Choose **Installed** to return to local
search. Installing, checking versions, or upgrading an extension contacts the
registry and may download files from another host.

When you choose **Trust and Install**, you allow that version of the extension
to use HTTP, follow redirects, download files, perform managed npm operations
and launch external programs without further prompts across local projects.
External programs can make their own network requests. The approval survives
restarts. Updates require confirmation and uninstalling removes the approval.
Development extensions, remote hosts and previously installed extensions without
a saved approval still ask per operation.

In a remote workspace, **Sync to Remote** sends a workspace-specific cache
key, the list of language extensions and their dependencies, and any missing
packages to that remote host. This includes development extensions. The
key isn't shared with the marketplace. Connecting or reconnecting doesn't
start a sync.

## Other connections

This is not an offline mode for the entire application. Built-in language tools
can download dependencies or start processes. The [optional JSON package
version server](./languages/json.md#optional-package-version-server) requires
explicit configuration. Git integrations can contact
hosting providers. Remote development can download the matching server from
the fork's GitHub releases. Terminals, remote kernels, and links you open can
contact other services. Review [worktree trust](./worktree-trust.md) and the
tools configured for your project before opening unfamiliar code.

Feedback actions open the fork's GitHub issue forms. Review any logs or system
information you choose to include before submitting.
