# Extension testing in QMR Zed

The [test extension](test-extension) exercises the
[Zed extension API](../crates/extension_api) in tests and benchmarks.
QMR Zed doesn't install it on startup.

See [upstream Zed](https://github.com/zed-industries/zed/tree/main/extensions)
for extension source examples. Built-in languages are in
[crates/languages/src](../crates/languages/src).

- [Install and update extensions manually](../docs/src/extensions/installing-extensions.md)
- [Build and load a development extension](../docs/src/extensions/developing-extensions.md)
- [Capabilities and one-time approvals](../docs/src/extensions/capabilities.md)

QMR Zed can query the [upstream registry](https://github.com/zed-industries/extensions)
when you select **Zed Marketplace**. The registry is not run by this fork.
