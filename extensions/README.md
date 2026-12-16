# Extension sources in QMR Zed

These directories contain source examples inherited from
[upstream Zed](https://github.com/zed-industries/zed/tree/main/extensions) and
fixtures for testing the [Zed extension API](../crates/extension_api).
Keep the original authors and licenses when modifying an extension.

Built-in languages are in [crates/languages/src](../crates/languages/src).
An extension's presence here does not install it on startup.

- [Install and update extensions manually](../docs/src/extensions/installing-extensions.md)
- [Build and load a development extension](../docs/src/extensions/developing-extensions.md)
- [Capabilities and one-time approvals](../docs/src/extensions/capabilities.md)

QMR Zed can query the [upstream registry](https://github.com/zed-industries/extensions)
when you select **Zed Marketplace**. The registry is not run by this fork.
