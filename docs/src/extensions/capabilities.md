---
title: Extension Capabilities
description: Control extension commands, downloads and npm operations in QMR Zed.
---

# Extension Capabilities

QMR Zed uses the same permissions for existing, new and development
extensions. It doesn't require an approval record for a particular version.

## Default behavior {#default-behavior}

Extensions can make HTTP requests, look up GitHub releases, download files,
use npm and start programs such as language servers. External programs can
make their own network requests. File downloads through the extension API stay
inside the extension's work folder. The `download_file` rules below don't
restrict general HTTP requests. [Worktree trust](../worktree-trust.md) still
controls project settings and tools.

Under **Settings → General → Managed Tool Permissions**, set **Command Execution**
to ask before running managed commands or **Downloads and Updates** to ask
before managing the runtime. Extensions use the same rules as built-in tools.
For example, to ask only for managed npm installs, add this to your settings:

```json [settings]
{
  "experimental": {
    "permissions": {
      "resources": [
        {
          "resource": "npm",
          "commands": [{ "command": "install", "permission": "prompt" }]
        }
      ]
    }
  }
}
```

The default is `allowed` for commands and `automatic` for management. Choosing
**Always** on a prompt saves the decision for that operation and runtime
across requesters, not just for one extension or package. On a remote host,
an overriding rule can prevent QMR Zed from offering **Always**.

## Restricting capabilities

Use **Settings → General → Extensions → Extension Capabilities** or edit
`granted_extension_capabilities` in your settings. An API call that doesn't
match a granted capability fails instead of asking for an exception.

Restrictions apply to the next API call, including calls from extensions
that are already running. They don't terminate programs that were started
earlier.

For remote projects, the editor includes the active profile's capabilities
in the settings it sends to the host. Explicit settings on the host take
precedence. A profile change alone doesn't re-upload extension files.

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
