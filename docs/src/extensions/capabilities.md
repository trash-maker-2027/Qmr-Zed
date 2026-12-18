---
title: Extension Capabilities
description: "Restrict extension capabilities and review permissions when installing a version."
---

# Extension Capabilities

QMR Zed supports the upstream Zed extension API's capability declarations.

## Approval for each marketplace version

**Trust and Install** allows the selected extension version to make HTTP
requests, look up GitHub releases, download files, use managed npm and run
external programs across local projects. The approval survives restarts.
Updates and version changes require a new confirmation. Uninstalling removes
the approval. The editor also checks the installed WebAssembly module against
the SHA-256 digest saved at installation. Replacing the module does not transfer
approval, even when the version number stays the same. Development extensions,
remote hosts and installations without a matching approval still ask for
individual operations.

Download host and path rules, extension work directory boundaries, command
and package restrictions, and explicit resource denials still apply. General
HTTP requests aren't limited by the `download_file` rules. Only install
extensions you trust. See [Privacy and network access](../privacy.md).

## Restricting capabilities

As a user, you have the option of restricting the capabilities that are granted to extensions.

This is controlled via the `granted_extension_capabilities` setting.

Restrictions apply to the next API call, including calls from extensions
that are already running. They don't terminate programs that were started
earlier.

For remote projects, the editor includes the active profile's capabilities
in the settings it sends to the host. Explicit settings on the host take
precedence. Switching profiles doesn't upload extensions.

For example, to restrict downloads to files from GitHub, set `host` for the `download_file` capability:

```diff
{
  "granted_extension_capabilities": [
    { "kind": "process:exec", "command": "*", "args": ["**"] },
-   { "kind": "download_file", "host": "*", "path": ["**"] },
+   { "kind": "download_file", "host": "github.com", "path": ["**"] },
    { "kind": "npm:install", "package": "*" }
  ]
}
```

To deny all operations governed by the capabilities below, set an empty list:

```json
{
  "granted_extension_capabilities": []
}
```

> Note that this will likely make many extensions non-functional, at least in their default configuration.

## Capabilities

### `process:exec`

The `process:exec` capability grants extensions the ability to invoke commands using [`zed_extension_api::process::Command`](https://docs.rs/zed_extension_api/latest/zed_extension_api/process/struct.Command.html).

#### Examples

To allow any command to be executed with any arguments:

```toml
{ kind = "process:exec", command = "*", args = ["**"] }
```

To allow a specific command (e.g., `gem`) to be executed with any arguments:

```toml
{ kind = "process:exec", command = "gem", args = ["**"] }
```

### `download_file`

The `download_file` capability grants extensions the ability to download files using [`zed_extension_api::download_file`](https://docs.rs/zed_extension_api/latest/zed_extension_api/fn.download_file.html).

#### Examples

To allow any file to be downloaded:

```toml
{ kind = "download_file", host = "*", path = ["**"] }
```

To allow any file to be downloaded from `github.com`:

```toml
{ kind = "download_file", host = "github.com", path = ["**"] }
```

To allow any file to be downloaded from a specific GitHub repository:

```toml
{ kind = "download_file", host = "github.com", path = ["example-owner", "example-repo", "**"] }
```

### `npm:install`

The `npm:install` capability grants extensions the ability to install npm packages using [`zed_extension_api::npm_install_package`](https://docs.rs/zed_extension_api/latest/zed_extension_api/fn.npm_install_package.html).

#### Examples

To allow any npm package to be installed:

```toml
{ kind = "npm:install", package = "*" }
```

To allow a specific npm package (e.g., `typescript`) to be installed:

```toml
{ kind = "npm:install", package = "typescript" }
```
