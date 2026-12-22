# Extension testing in QMR Zed

The [test extension](test-extension) exercises the
[Zed extension API](../crates/extension_api) in tests and benchmarks.
QMR Zed doesn't install it on startup.

See [upstream Zed](https://github.com/zed-industries/zed/tree/main/extensions)
for extension source examples. Built-in languages are in
[crates/languages/src](../crates/languages/src).

- [Install extensions and configure automatic updates](../docs/src/extensions/installing-extensions.md)
- [Build and load a development extension](../docs/src/extensions/developing-extensions.md)
- [Capabilities and managed tool permissions](../docs/src/extensions/capabilities.md)

By default, QMR Zed queries the [upstream registry](https://github.com/zed-industries/extensions)
at startup to install HTML if missing and check for extension updates.
The Extensions page opens **Zed Marketplace** by default. This fork does
not run the registry.

Development extensions have the same default permissions as installed
marketplace extensions. They can use the network, install npm packages and
run external programs. Language extensions and their dependencies also
sync automatically to remote workspaces, including development versions.
