---
title: Profiling QMR Zed
description: Inspect task timings, sample CPU usage, and collect local traces when developing QMR Zed.
---

# Profiling QMR Zed

Start with the built-in performance profiler to see which tasks block the editor.
To find functions that use the most CPU, sample a release build. Keep profiles
local and use symbols from the same build when resolving function names.

## Task timings

1. Enable the performance profiler in your [settings](./configuring-zed.md):

   ```json [settings]
   {
     "instrumentation": {
       "performance_profiler": { "enabled": true }
     }
   }
   ```

2. Run {#action zed::OpenPerformanceProfiler} from the command palette.
3. Reproduce the slowdown. Compare foreground tasks with work on the background executor.
4. Choose **Save** to write the captured timings to a local JSON file. The suggested file name is `performance_profile.miniprof.json`.

Recording tasks can increase memory use. Turn off the setting when you're done.

If you need to convert an existing trace to Tracy's format, the [upstream Zed fork of Tracy](https://github.com/zed-industries/tracy)
contains the `tracy-import-miniprofiler` tool. Build the importer from its source
and open the output locally with a matching profiler version:

```sh
tracy-import-miniprofiler performance_profile.miniprof.json output.tracy
```

## CPU sampling

A sampling profiler such as [samply](https://github.com/mstange/samply) can
show a flame chart without adding instrumentation. Record a short session that
includes the slowdown. Look for functions with high cumulative time on the
main thread.

## Tracing individual functions

Use the [Tracy profiler](https://github.com/wolfpld/tracy) when you need
timings for specific functions. Annotate a function with
`#[ztracing::instrument(skip_all)]` or use a span around a block:

```rust
let span = ztracing::debug_span!("layout", block_height = block.height());
let _entered = span.enter();
```

Build and run the editor from the repository root with tracing enabled:

```sh
ZTRACING=1 cargo run --release -p zed --bin qmrzed --features tracy
```

In PowerShell, set `$env:ZTRACING = "1"` in a separate session and
run the same Cargo command without the `ZTRACING=1` prefix. Close that session
before returning to builds without tracing.

In Tracy, select the local editor process under **Discovered clients**.
Select a slow call in the flame chart to inspect its callers and duration.

## Logging slow operations

To record a local warning when a scope takes longer than a threshold, keep the
timer alive for the duration of that scope:

```rust
let _timer = zlog::time!("my_function_name").warn_if_gt(std::time::Duration::from_millis(100));
```
