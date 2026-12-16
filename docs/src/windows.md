---
title: QMR Zed on Windows
description: Install the QMR Zed Windows build and troubleshoot SSH, terminal, and graphics problems.
---

# QMR Zed on Windows

Use [the fork's installer](./installation.md#windows), not a package for
upstream Zed. You can also [build the editor from source](./development/windows.md).

## Uninstall

See [Uninstall QMR Zed](./uninstall.md#windows).

## Remote Development (SSH)

QMR Zed supports remote development on Windows through both SSH and WSL. You can connect to remote servers via SSH or work with files inside WSL distributions directly from QMR Zed.

For detailed instructions on setting up and using remote development features, including SSH configuration, WSL setup, and troubleshooting, see the [Remote Development documentation](./remote-development.md).

## Troubleshooting

### QMR Zed fails to start or shows a blank window

- Check that your hardware and operating system version are compatible with QMR Zed. See our [installation guide](./installation.md) for more information.
- Update your GPU drivers from your GPU vendor (Intel/AMD/NVIDIA/Qualcomm).
- Ensure hardware acceleration is enabled in Windows and not blocked by third‑party software.
- Try launching QMR Zed with no extensions or custom settings to isolate conflicts.

### Terminal issues

If activation scripts don’t run, update to the latest version and verify your shell profile files are not exiting early. For Git operations, confirm Git Bash or PowerShell is available and on PATH.

### SSH remoting problems

When prompted for credentials, use the graphical askpass dialog. If it doesn’t appear, check for credential manager conflicts and that GUI prompts aren’t blocked by your terminal.

### Graphics issues

#### QMR Zed fails to open / degraded performance

QMR Zed requires a DirectX 11 compatible GPU to run. If QMR Zed fails to open, your GPU may not meet the minimum requirements.

To check if your GPU supports DirectX 11, run the following command:

```
dxdiag
```

This will open the DirectX Diagnostic Tool, which shows the DirectX version your GPU supports under `System` → `System Information` → `DirectX Version`.

If you're running QMR Zed inside a virtual machine, it will use the emulated adapter provided by your VM. While QMR Zed will work in this environment, performance may be degraded.
