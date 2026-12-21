---
title: Troubleshooting
description: Find QMR Zed logs, isolate a startup problem and diagnose extension or language server failures.
---

# Troubleshooting

Start with the steps for [Windows](./windows.md), [Linux](./linux.md), or
[macOS](./macos.md) if the editor doesn't start. To report an issue, use the
[QMR Zed issue tracker](https://github.com/trash-maker-2027/Qmr-Zed/issues/new/choose).
Include the problem, the steps to reproduce it, and the expected behavior.

## Retrieve version and system information

Open the command palette with {#kb command_palette::Toggle} and run:

- {#action zed::About} to check your build.
- {#action zed::CopySystemSpecsIntoClipboard} to copy the editor version, OS, and hardware information.
- {#action zed::CopyInstalledExtensionsIntoClipboard} to copy the installed extensions and versions.

Review any information before you share it. QMR Zed doesn't upload logs,
diagnostics or crash reports automatically.

## QMR Zed log {#zed-log}

Run {#action zed::OpenLog} to see recent entries. If the editor won't start,
open the [log file](./installation.md#data-directories) directly. For a live
log, close the editor and start it with `qmrzed --foreground` in a terminal.
Logs may contain private paths, hostnames, or other project information.

## Startup and workspace issues

Try starting with a new, empty [data directory](./reference/cli.md#--user-data-dir-dir):

```sh
qmrzed --user-data-dir ./qmrzed-test-data
```

If that works, compare your normal settings and installed extensions.
The `db` directory in your [application data](./installation.md#data-directories)
holds workspace state and can include unsaved edits. Back it up before
attempting recovery. Don't remove another installation's database.

## Extensions

If the marketplace is unavailable, choose **Installed** to search local
extensions. For [remote projects](./extensions/installing-extensions.md#remote-projects),
check that the remote server supports workspace-specific caches. QMR Zed retries
failed syncs automatically. If a tool can't start, check [extension capabilities
and managed tool permissions](./extensions/capabilities.md).

## Language server issues

For stale diagnostics or navigation errors, run {#action editor::RestartLanguageServer}.
Check [worktree trust](./worktree-trust.md) and the
[language server configuration](./configuring-languages.md) for the current project.

## Performance issues (profiling)

Record a short profile during the slow operation. See
[Windows ETW](./development.md#etw-profiling-on-windows),
[Linux perf](./development/linux.md#perf-recording), or
[macOS sampling](./development/macos.md#sampling-a-build).
Keep private data out of public reports. See [debugging crashes](./development/debugging-crashes.md)
for local minidumps.
