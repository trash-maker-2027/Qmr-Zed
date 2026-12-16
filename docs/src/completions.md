---
title: Code Completions - QMR Zed
description: Configure language server completions in QMR Zed.
---

# Completions

QMR Zed uses language servers for code completion. Some servers are built in; others require a [language extension](./extensions/installing-extensions.md).

## Language Server Code Completions {#code-completions}

An available language server can suggest variables, functions, and other symbols in the current file. To turn off suggestions while typing, add the following to your settings:

```json [settings]
"show_completions_on_input": false
```

Run {#action editor::ShowCompletions} from the command palette to request suggestions manually.

> On macOS, if `ctrl-space` switches input sources instead of opening completions,
> open **System Settings** > **Keyboard** > **Keyboard Shortcuts** >
> **Input Sources** and uncheck **Select the previous input source**.

For more information, see:

- [Configuring Supported Languages](./configuring-languages.md)
- [Supported languages](./languages.md)
