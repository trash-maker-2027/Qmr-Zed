# Zlog

Use the `ZED_LOG` environment variable to control logging output for QMR Zed
applications and libraries. The variable accepts a comma-separated list of
directives that specify logging levels for different modules (crates). The
general format is for instance:

```
ZED_LOG=info,project=debug,extension_host=off
```

- Levels can be one of: `off`/`none`, `error`, `warn`, `info`, `debug`, or
  `trace`.
- When `ZED_LOG` is unset, QMR Zed checks `RUST_LOG`. The default level is `info`.
