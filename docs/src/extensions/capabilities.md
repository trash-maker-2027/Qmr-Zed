---
title: Extension Capabilities
description: "Restrict extension capabilities and review requests to run external tools."
---

# Extension Capabilities

QMR Zed supports the upstream Zed extension API's capability declarations.
Extensions can make HTTP requests, look up GitHub releases and download
files without a prompt. The `download_file` API still checks the allowed
host and path and restricts writes to the extension's work directory.
The download rules don't restrict general HTTP requests.

## One-time approvals

The host asks before an extension performs a managed npm operation or
starts an external program.
The first npm request can also require a separate Node.js version check, even
when reading a local package's metadata. A version manager can download a
runtime when invoked with `--version`. Refusing that check stops the request.

Declining a request prevents that operation. An earlier approval, including
a saved approval from an older build, doesn't authorize the next request.

These checks apply to operations performed through the editor. An external
program can access the network independently once it starts. Only approve
commands you trust. See [Privacy and network access](../privacy.md).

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
