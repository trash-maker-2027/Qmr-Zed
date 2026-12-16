---
title: Diff
description: Configure Diff language support in QMR Zed.
---

# Diff

Diff support is available natively in QMR Zed.

- Tree-sitter: [tree-sitter/tree-sitter-diff](https://github.com/tree-sitter/tree-sitter-diff)

## Configuration

QMR Zed will not attempt to format diff files and has [`remove_trailing_whitespace_on_save`](../reference/all-settings.md#remove-trailing-whitespace-on-save) and [`ensure_final_newline_on_save`](../reference/all-settings.md#ensure-final-newline-on-save) set to false.

QMR Zed will automatically recognize files with `patch` and `diff` extensions as Diff files. To recognize other extensions, add them to `file_types` in your QMR Zed settings.json:

```json [settings]
  "file_types": {
    "Diff": ["dif"]
  },
```
