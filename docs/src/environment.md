---
title: Environment Variables - QMR Zed
description: How QMR Zed detects and uses environment variables. Shell integration, dotenv support, and troubleshooting.
---

# Environment Variables

Multiple features in QMR Zed are affected by environment variables:

- [Built-in terminal](./terminal.md)
- Look-up of language servers
- Language servers

To make the best use of these features, it helps to understand where QMR Zed gets environment variables and how it uses them.

## Where does QMR Zed get its environment variables from?

How QMR Zed starts affects which environment variables it can use. That includes launching from the macOS Dock, a Linux window manager, or the `qmrzed` CLI.

### Launched from the CLI

On macOS, `qmrzed` passes the shell environment along with the request to open a project. On Linux and FreeBSD, it does so when standard output is a terminal. For example:

```sh
export MY_ENV_VAR=hello
qmrzed .
```

You can now use `MY_ENV_VAR` in the project's built-in terminal.

On Windows, a newly launched editor inherits the environment of the process that started it. The CLI doesn't send a new copy of the environment to an already running editor.

### Launched via window manager, Dock, or launcher

When QMR Zed has been launched via the macOS Dock, or a GNOME or KDE icon on Linux, or an application launcher like Alfred or Raycast, it has no surrounding shell environment from which to inherit its environment variables.

To still have a useful environment, QMR Zed spawns a login shell in the user's home directory and reads its environment. This environment is then set on the QMR Zed _process_, so all QMR Zed windows and projects inherit it.

Since that can lead to problems for users who need different environment variables per project (for example with `direnv`, `asdf`, or `mise`), QMR Zed spawns another login shell when opening a project. This second shell runs in the project's directory. The environment from that shell is _not_ set on the process, because opening a new project would otherwise change the environment for all QMR Zed windows. Instead, that environment is stored and passed along when opening terminals, or spawning language servers.

## Where and how are environment variables used?

There are two sets of environment variables:

1. Environment variables of the QMR Zed process
2. Environment variables stored per project

The variables from (1) are always used, since they are stored on the process itself and every spawned process (terminals, language servers, ...) will inherit them by default.

The variables from (2) are used explicitly, depending on the feature.

### Built-in terminal

Built-in terminals are spawned with a combined environment. In order of precedence (low to high):

- the QMR Zed process environment
- if the project was opened from the CLI: the CLI environment
- if the project was not opened from the CLI: the project environment variables obtained by running a login shell in the project's root folder
- optional, explicitly configured environment in settings

### Look-up of language servers

For some languages the language server adapters lookup the binary in the user's `$PATH`. Examples:

- Go
- Zig
- Rust (if [configured to do so](./languages/rust.md#binary))
- C
- TypeScript

For this look-up, QMR Zed uses the following environment:

- if the project was opened from the CLI: the CLI environment
- if the project was not opened from the CLI: the project environment variables obtained by running a login shell in the project's root folder

### Language servers

After looking up a language server, QMR Zed starts it.

These language server processes always inherit QMR Zed's process environment. But, depending on the language server look-up, additional environment variables might be set or overwrite the process environment.

- If the language server was found in the project environment's `$PATH`, then that project environment is passed along to the language server process. Where the project environment comes from depends on how the project was opened (via CLI or not). See the previous section on language server look-up.
- If the language server was not found in the project environment, QMR Zed tries to install and start it globally. In that case, the process inherits QMR Zed's process environment and, if the project was opened via CLI, the CLI environment.
