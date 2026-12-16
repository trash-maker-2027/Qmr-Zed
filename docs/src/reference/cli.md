---
title: CLI Reference
description: "Reference for QMR Zed's command-line interface (CLI), including opening files and directories, integrating with tools, and controlling QMR Zed from scripts."
---

# CLI Reference

Use QMR Zed's command-line interface (CLI) to open files and directories, integrate with other tools, and control QMR Zed from scripts.

## Installation

- **Windows:** Use `qmrzed` in the installation's `bin` directory. Reopen the terminal after setup.
- **Linux:** Add `~/.local/bin` to your PATH after [installation](../installation.md). Use `qmrzed-preview` for the preview channel.
- **macOS:** For a local app bundle, choose **Install CLI** from the application menu to install a channel-specific shortcut under `/usr/local/bin`.

## Usage

```sh
qmrzed [OPTIONS] [PATHS]...
```

## Opening Files and Directories

Open a file:

```sh
qmrzed myfile.txt
```

Open a directory as a workspace:

```sh
qmrzed ~/projects/myproject
```

Open multiple files or directories:

```sh
qmrzed file1.txt file2.txt ~/projects/myproject
```

Open a file at a specific line and column:

```sh
qmrzed myfile.txt:42        # Open at line 42
qmrzed myfile.txt:42:10     # Open at line 42, column 10
```

## Options

### `-w`, `--wait`

Wait for all opened files to be closed before the CLI exits. When opening a directory, waits until the window is closed.

This is useful for integrating QMR Zed with tools that expect an editor to block until editing is complete (e.g., `git commit`):

```sh
export EDITOR="qmrzed --wait"
git commit  # Opens QMR Zed and waits for you to close the commit message file
```

### `-n`, `--new`

Open paths in a new workspace window, even if the paths are already open in an existing window:

```sh
qmrzed -n ~/projects/myproject
```

### `-a`, `--add`

Add paths to the currently focused workspace instead of opening a new window. When multiple workspace windows are open, files open in the focused window:

```sh
qmrzed -a newfile.txt
```

### `-r`, `--reuse`

Reuse an existing window, replacing its current workspace with the new paths:

```sh
qmrzed -r ~/projects/different-project
```

### `-e`, `--existing`

Open paths in an existing QMR Zed window instead of creating a new one:

```sh
qmrzed -e myfile.txt
```

By default (without `-n`, `-a`, `-r`, or `-e`), directories open in the current window's sidebar. You can change this default with the `cli_default_open_behavior` setting. See [Windows & Projects](../windows-and-projects.md) for more details.

### `--diff <OLD_PATH> <NEW_PATH>`

Compare two files or directories. Repeat the option to open several comparisons:

```sh
qmrzed --diff file1.txt file2.txt
qmrzed --diff old.rs new.rs --diff old2.rs new2.rs
```

### `--foreground`

Run QMR Zed in the foreground, keeping the terminal attached. Useful for debugging:

```sh
qmrzed --foreground
```

### `--user-data-dir <DIR>` {#--user-data-dir-dir}

Use a custom directory for all user data (database, extensions, logs) instead of the default location:

```sh
qmrzed --user-data-dir ~/.qmrzed-custom
```

This also isolates settings and workspace history. See [default directories](../installation.md#data-directories).

### `-v`, `--version`

Print the QMR Zed version and editor path, then exit:

```sh
qmrzed --version
```

### `--completions <SHELL>`

Generate shell completions for the `qmrzed` CLI:

#### Bash

Add to `~/.bashrc`:

```bash
eval "$(qmrzed --completions bash)"
```

#### Elvish

Add to `~/.config/elvish/rc.elv`:

```elvish
set edit:completion:arg-completer[qmrzed] = { |@args|
    eval (qmrzed --completions elvish | slurp)
    $edit:completion:arg-completer[qmrzed] $@args
}
```

#### Fish

Add to `~/.config/fish/config.fish`:

```fish
qmrzed --completions fish | source
```

#### Nushell

Add to `~/.config/nushell/config.nu`:

```nu
mkdir ($nu.data-dir | path join "vendor/autoload")
^qmrzed --completions nushell | save --force ($nu.data-dir | path join "vendor/autoload/qmrzed.nu")
```

#### PowerShell

Add to `$PROFILE`:

```powershell
(& qmrzed --completions powershell) | Out-String | Invoke-Expression
```

#### Zsh

Add to `~/.zshrc`:

```zsh
eval "$(qmrzed --completions zsh)"
```

### `--uninstall`

[Uninstall the bundle that contains this CLI](../uninstall.md) while keeping user data.
This works only for Linux and macOS bundles installed in the default location.
Don't combine it with `--editor`.

```sh
qmrzed --uninstall
```

### `--editor <PATH>`

Specify a custom path to a QMR Zed application or editor binary. The legacy
`--zed` spelling is accepted for compatibility.

```sh
qmrzed --editor "/Applications/QMR Zed.app" myfile.txt
```

### `--dev-container`

Open a project in a development container when a `.devcontainer/` configuration is available.

### `--system-specs`

Print instructions for requesting system information from the editor.

## Reading from Standard Input

Read content from stdin by passing `-` as the path:

```sh
echo "Hello, World!" | qmrzed -
cat myfile.txt | qmrzed -
ps aux | qmrzed -
```

This creates a temporary file with the stdin content and opens it in QMR Zed.

## URL Handling

The CLI accepts `qmrzed://`, `file://`, and `ssh://` URLs. Use `qmrzed-preview://` for links registered by a preview installation. Legacy `zed://` links for supported local actions still work when passed directly to this CLI; the installer doesn't take over the upstream protocol.

```sh
qmrzed qmrzed://settings
qmrzed file:///Users/whatever/.zshrc
qmrzed ssh://me@example.com/abs/path
qmrzed ssh://me@example.com:/abs/path
qmrzed ssh://me@example.com/~/project
qmrzed ssh://me@example.com:~/project
```

## Using QMR Zed as Your Default Editor

Set QMR Zed as your default editor for Git and other tools:

```sh
export EDITOR="qmrzed --wait"
export VISUAL="qmrzed --wait"
```

Add these lines to your shell configuration file (e.g., `~/.bashrc`, `~/.zshrc`).

## macOS: Switching Release Channels

On macOS, you can launch a specific release channel by passing the channel name as the first argument:

```sh
qmrzed --stable myfile.txt
qmrzed --preview myfile.txt
qmrzed --nightly myfile.txt
```

## WSL Integration (Windows)

On Windows, the CLI supports opening paths from WSL distributions. This is handled automatically when launching QMR Zed from within WSL.

## Exit Codes

| Code | Meaning                           |
| ---- | --------------------------------- |
| `0`  | Success                           |
| `1`  | Error (details printed to stderr) |

When using `--wait`, the exit code reflects whether the files were saved before closing.
