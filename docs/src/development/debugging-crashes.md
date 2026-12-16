---
title: Debugging QMR Zed crashes
description: Collect local diagnostics and inspect a crash without uploading reports.
---

# Debugging crashes

Start with {#action zed::OpenLog} or the [log directory](../installation.md#data-directories).
QMR Zed doesn't upload logs, crash reports or minidumps. For a reproducible
issue, run the editor under a debugger with symbols from the same build.

## Local minidumps

Set `ZED_GENERATE_MINIDUMPS=1` in the environment before starting the
editor to enable the local crash handler. On supported platforms it writes
a compressed `.dmp` in the logs directory when a crash is captured.
Decompress a copy locally, substituting the path to the captured file:

```sh
zstd -d path/to/session.dmp -o minidump.dmp
```

A dump may contain private file contents and credentials from process memory.
Keep it local. When filing a [QMR Zed issue](https://github.com/trash-maker-2027/Qmr-Zed/issues/new/choose),
describe the reproduction steps and include only the diagnostics you have reviewed.
