---
title: Remote Development in QMR Zed
description: Connect QMR Zed to a project over SSH or WSL and manage tools on the remote host.
---

# Remote Development

Remote development keeps the interface local while running language servers and terminals on the machine that holds your project files.

Run project commands in a [workspace terminal](./workspace-terminals.md) connected to the remote host.

## Overview

For an SSH project, QMR Zed runs the system SSH client and communicates with a matching headless server on the remote host. The editor handles input, syntax highlighting, recent projects, and unsaved changes locally. No Zed account or collaboration relay is involved.

On Windows you can also [open a WSL project](#wsl-support) without configuring SSH.

## Setup

1. [Install QMR Zed](./installation.md). Check that you can log in to your host with `ssh` from a terminal.
1. Use {#kb projects::OpenRemote} to open the "Remote Projects" dialog.
1. Click "Connect New Server" and enter the command you use to SSH into the server. See [Supported SSH options](#supported-ssh-options) for options you can pass.
1. QMR Zed connects with your local `ssh` executable and starts the [remote server](#initializing-the-remote-server).
1. Select a project directory on the remote host. For large repositories, opening a subdirectory reduces the number of files to index.

You can also open a remote file or directory from the terminal:

```sh
qmrzed ssh://me@example.com:2222/home/me/project
qmrzed ssh://me@example.com:~/project
qmrzed ssh://me@example.com:/absolute/path
```

For a link to a remote project, use `qmrzed://ssh/me@example.com/home/me/project`.

## Supported platforms

[QMR Zed releases](https://github.com/trash-maker-2027/Qmr-Zed/releases) include remote servers for x86_64 Linux and Windows. Other targets require a compatible server built from the same source revision. Upstream Zed binaries are not interchangeable with QMR Zed servers.

## Configuration

The list of remote servers is stored in your settings file {#kb zed::OpenSettings}. You can edit this list using the Remote Projects dialog {#kb projects::OpenRemote}, which provides some robustness - for example it checks that the connection can be established before writing it to the settings file.

```json [settings]
{
  "ssh_connections": [
    {
      "host": "192.168.1.10",
      "projects": [{ "paths": ["~/code/example"] }]
    }
  ]
}
```

QMR Zed uses the SSH configuration in `~/.ssh/config`. To override options for a specific connection:

```json [settings]
{
  "ssh_connections": [
    {
      "host": "192.168.1.10",
      "projects": [{ "paths": ["~/code/example"] }],
      // any argument to pass to the ssh master process
      "args": ["-i", "~/.ssh/work_id_file"],
      "port": 22, // defaults to 22
      // defaults to your username on your local machine
      "username": "me"
    }
  ]
}
```

Two other options are available for each connection: `upload_binary_over_ssh` and `nickname`:

```json [settings]
{
  "ssh_connections": [
    {
      "host": "192.168.1.10",
      "projects": [{ "paths": ["~/code/example"] }],
      // The server is normally downloaded on the remote host.
      // When this is true, it'll be downloaded to your laptop and uploaded over SSH.
      // This is useful when your remote server has restricted internet access.
      "upload_binary_over_ssh": true,
      // Shown in the Remote Projects dialog to distinguish hosts.
      "nickname": "lil-linux"
    }
  ]
}
```

For commands such as `qmrzed ssh://192.168.1.10/~/.vimrc`, the first entry matching the host, username, and port supplies additional options.

Use a key or the interactive password prompt. Avoid putting passwords in a URL or a settings file.

## Remote Development on Windows (SSH)

QMR Zed on Windows supports SSH remoting and will prompt for credentials when needed.

If you encounter authentication issues, confirm that your SSH key agent is running (e.g., ssh-agent or your Git client's agent) and that ssh.exe is on PATH.

### Troubleshooting SSH on Windows

When prompted for credentials, use the graphical askpass dialog. If it doesn't appear, check for credential manager conflicts and that GUI prompts aren't blocked by your terminal.

## WSL Support

On Windows, QMR Zed can open folders inside WSL.

### Opening a local folder in WSL

To open a local folder inside a WSL container, use the {#action projects::OpenFolderInWsl} action and select the folder you want to open. You will be presented with a list of available WSL distributions to open the folder in.

### Opening a folder already in WSL

To open a folder that's already located inside of a WSL container, use the {#action projects::OpenWsl} action and select the WSL distribution. The distribution will be added to the `Remote Projects` window where you will be able to open the folder.

## Port forwarding

If you'd like to be able to connect to ports on your remote server from your local machine, you can configure port forwarding in your settings file. This is particularly useful for developing websites so you can load the site in your browser while working.

```json [settings]
{
  "ssh_connections": [
    {
      "host": "192.168.1.10",
      "port_forwards": [{ "local_port": 8080, "remote_port": 80 }]
    }
  ]
}
```

This will cause requests from your local machine to `localhost:8080` to be forwarded to the remote machine's port 80. Under the hood this uses the `-L` argument to ssh.

By default these ports are bound to localhost, so other computers in the same network as your development machine cannot access them. You can set the local_host to bind to a different interface, for example, 0.0.0.0 will bind to all local interfaces.

```json [settings]
{
  "ssh_connections": [
    {
      "host": "192.168.1.10",
      "port_forwards": [
        {
          "local_port": 8080,
          "remote_port": 80,
          "local_host": "0.0.0.0"
        }
      ]
    }
  ]
}
```

These ports also default to the `localhost` interface on the remote host. If you need to change this, you can also set the remote host:

```json [settings]
{
  "ssh_connections": [
    {
      "host": "192.168.1.10",
      "port_forwards": [
        {
          "local_port": 8080,
          "remote_port": 80,
          "remote_host": "docker-host"
        }
      ]
    }
  ]
}
```

## Settings and extensions {#zed-settings}

- Configure UI preferences such as fonts in your [local settings](./installation.md#data-directories).
- Put paths to language servers and remote proxy settings in the settings file on the server.
- Put shared project settings such as indentation and formatting in `.zed/settings.json` or `.editorconfig`. Both sides can read project settings; their user settings files remain separate.

To transfer language extensions and their dependencies, open {#action zed::Extensions} in the remote project and choose **Sync to Remote**. This includes development extensions. Opening a project or reconnecting doesn't send an extension list or start a sync. See [remote project extensions](./extensions/installing-extensions.md#remote-projects).

## Proxy Configuration

The remote server will not use your local machine's proxy configuration because they may be under different network policies. If your remote server requires a proxy to access the internet, you must configure it on the remote server itself.

The remote server can use proxy environment variables when downloading tools such as language servers.

If needed, you can set these environment variables in the server's shell configuration (e.g., `~/.bashrc`):

```bash
export http_proxy="http://proxy.example.com:8080"
export https_proxy="http://proxy.example.com:8080"
export no_proxy="localhost,127.0.0.1"
```

Alternatively, set `proxy` in the remote user's [QMR Zed settings file](./installation.md#data-directories):

```json
{
  "proxy": "http://proxy.example.com:8080"
}
```

See the [proxy documentation](./reference/all-settings.md#network-proxy) for supported proxy types and additional configuration options.

## Initializing the remote server

On the first connection, verify the host key and respond to any SSH prompts. The client looks for the matching server under `~/.qmrzed_server` on the remote host. It does not install into the upstream editor's directory.

If the server isn't present, QMR Zed tries to fetch the matching version from [this fork's releases](https://github.com/trash-maker-2027/Qmr-Zed/releases). By default the remote host downloads it. Set `"upload_binary_over_ssh": true` on the connection to download it locally and transfer it over SSH instead. A locally built editor may have no corresponding published release.

To deploy manually, decompress the matching `zed-remote-server-linux-x86_64.gz` or extract `zed-remote-server-windows-x86_64.zip`. Use the executable name `qmrzed-remote-server-{channel}-{version}` under `~/.qmrzed_server`, adding `.exe` on Windows. Use the exact version expected by the client, including build metadata when present. Make the file executable on Linux.

You can also build the server from a matching checkout on the target platform:

```sh
cargo build --locked --release --package remote_server
```

For the static Linux build, see the musl target and flags in [the QMR Zed Linux bundle script](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/script/bundle-linux).

## Maintaining the SSH connection

After initialization, QMR Zed reuses the SSH control connection to run the development server.

Each connection tries to run the development server in proxy mode. This mode will start the daemon if it is not running, and reconnect to it if it is. This way when your connection drops and is restarted, you can continue to work without interruption.

If reconnection fails, reopen the project. By default, the editor persists unsaved changes locally.

For connection errors, run {#action zed::OpenLog}. If you [report a problem](https://github.com/trash-maker-2027/Qmr-Zed/issues/new/choose), remove private hostnames, paths, and credentials from any included logs.

## Supported SSH Options

QMR Zed multiplexes the editor protocol and terminals over the SSH connection. In addition to `~/.ssh/config`, you can pass options when creating a connection.

When typing in the "Connect New Server" dialog, you can use bash-style quoting to pass options containing a space. Once you have created a server it will be added to the `"ssh_connections": []` array in your settings file. You can edit the settings file directly to make changes to SSH connections.

Supported options:

- `-p` / `-l` - these are equivalent to passing the port and the username in the host string.
- `-L` / `-R` for port forwarding
- `-i` - to use a specific key file
- `-o` - to set custom options
- `-J` / `-w` - to proxy the SSH connection
- `-F` for specifying an `ssh_config`
- And also... `-4`, `-6`, `-A`, `-B`, `-C`, `-D`, `-I`, `-K`, `-P`, `-X`, `-Y`, `-a`, `-b`, `-c`, `-i`, `-k`, `-l`, `-m`, `-o`, `-p`, `-w`, `-x`, `-y`

The editor sets some options itself, including `-t` or `-T`, and won't accept them in a connection string.

## Known Limitations

- The local `qmrzed` command isn't installed in remote terminals by the remote server.

## See also

- Run shell commands in a [workspace terminal](./workspace-terminals.md).
- Open an existing [Git worktree](./git.md#git-worktrees) by selecting its directory on the remote host.
- [Configuring QMR Zed](./configuring-zed.md): Manage shared and project settings,
  including `.zed/settings.json`.
- [Privacy and network access](./privacy.md)
