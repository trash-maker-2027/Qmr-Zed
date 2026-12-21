---
title: Dev Containers - QMR Zed
description: Open projects in dev containers with QMR Zed. Reproducible development environments using devcontainer.json configuration.
---

# Dev Containers

Dev Containers provide a consistent, reproducible development environment by defining your project's dependencies, tools, and settings in a container configuration.

If your repository includes a `.devcontainer/devcontainer.json` file, QMR Zed can open a project inside a development container.

## Requirements

- Docker or Podman must be installed and available in your `PATH`. If you use `podman`, you must set the `use_podman` setting in your QMR Zed settings.json to true.
- Your project must contain a `.devcontainer/devcontainer.json` directory/file.

By default QMR Zed builds dev container images with BuildKit when the `docker buildx` plugin is available. If your Docker-compatible engine lacks an integrated BuildKit (for example, Apple Container accessed through a Docker-API bridge), set `"dev_container_use_buildkit": false` in your settings.json to use the classic Docker builder instead.

## Using Dev Containers in QMR Zed

### Automatic prompt

When you open a project that contains the `.devcontainer/devcontainer.json` directory/file, QMR Zed will display a prompt asking whether to open the project inside the dev container. Choosing "Open in Container" will:

1. Build the dev container image (if needed).
2. Launch the container.
3. Reopen the project connected to the container environment.

### Worktree trust

A dev container can run commands on your machine (`initializeCommand`) and mount host folders.
QMR Zed asks you to [trust the worktree](./worktree-trust.md) before starting a container.
Choose "Stay in Restricted Mode" to keep the container and its initialization commands from running.

### Manual open

If you dismiss the prompt or want to reopen the project inside a container later, you can use QMR Zed's command palette to run the "Project: Open Remote" command and select the option to open the project in a dev container.
Alternatively, you can reach for the Remote Projects modal (through the {#kb projects::OpenRemote} binding) and choose the "Connect Dev Container" option.

## Editing the dev container configuration

If you modify `.devcontainer/devcontainer.json`, QMR Zed does not currently rebuild or reload the container automatically. After changing configuration:

- Remove the existing container manually (e.g., via `docker rm -f <container>`).
- Reopen the project in the container.

## Working in a Dev Container

In a connected workspace, language servers and project terminals run in the container.
Files are linked from your workspace into the container according to the dev container specification.

## Extensions

When you start a dev container for a trusted project, QMR Zed installs
missing extensions listed in `customizations.zed.extensions` on your computer.
It ignores VS Code extension IDs under `customizations.vscode`. To opt out of
a particular extension, set its ID to `false` in `auto_install_extensions`.

This `devcontainer.json` requests the Ruby extension:

```json
{
  "image": "mcr.microsoft.com/devcontainers/base:ubuntu",
  "customizations": { "zed": { "extensions": ["ruby"] } }
}
```

Language extensions and their dependencies [sync automatically](./extensions/installing-extensions.md#remote-projects)
to the container, including development extensions.

## Known Limitations

> **Note:** This feature is still in development.

- **Configuration changes:** Updates to `devcontainer.json` do not trigger automatic rebuilds or reloads; containers must be manually restarted.

## See also

- [Remote Development](./remote-development.md) for connecting to remote servers over SSH.
