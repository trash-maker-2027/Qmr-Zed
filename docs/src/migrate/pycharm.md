---
title: How to Migrate from PyCharm to QMR Zed
description: "Guide for migrating from PyCharm to QMR Zed, including settings and keybindings."
---

# How to Migrate from PyCharm to QMR Zed

This guide covers how to set up QMR Zed if you're coming from PyCharm, including keybindings, settings, and the differences you should expect.

## Install QMR Zed

Follow the [installation guide](../installation.md), then run `qmrzed .` to
open a directory from your terminal. You can use QMR Zed without a Zed
account. Your existing editor and its settings are not replaced.

## Set Up the JetBrains Keymap

If you're coming from PyCharm, the fastest way to feel at home is to use the JetBrains keymap. Choose it in the Settings Editor:

1. Open Settings with `Cmd+,` (macOS) or `Ctrl+,` (Linux/Windows)
2. Search for `Base Keymap`
3. Select `JetBrains`

This maps familiar shortcuts like `Shift Shift` for Search Everywhere, `Cmd+O` for Go to Class, and `Cmd+Shift+A` for Find Action.

In editors, the JetBrains keymap also makes `Alt+Left` / `Alt+Right` and `Shift+Alt+Left` / `Shift+Alt+Right` move and select by subword, so identifiers like `camelCase` and `snake_case` behave like PyCharm's CamelHumps navigation.

## Set Up Editor Preferences

You can configure most settings in the Settings Editor ({#kb zed::OpenSettings}). For advanced settings, run {#action zed::OpenSettingsFile} from the Command Palette to edit your settings file directly.

Settings PyCharm users typically configure first:

| QMR Zed Setting         | What it does                                                                    |
| ----------------------- | ------------------------------------------------------------------------------- |
| `format_on_save`        | Auto-format when saving. Set to `"on"` to enable.                               |
| `soft_wrap`             | Wrap long lines. Options: `"none"`, `"editor_width"`, `"preferred_line_length"` |
| `preferred_line_length` | Column width for wrapping and rulers. Default is 80, PEP 8 recommends 79.       |
| `inlay_hints`           | Show parameter names and type hints inline, like PyCharm's hints.               |
| `relative_line_numbers` | Useful if you're coming from IdeaVim.                                           |

QMR Zed also supports per-project settings. Create a `.zed/settings.json` file in your project root to override global settings for that project, similar to how you might use `.idea` folders in PyCharm.

> **Tip:** If you're joining an existing project, check `format_on_save` before making your first commit. Otherwise you might accidentally reformat an entire file when you only meant to change one line.

## Open or Create a Project

After setup, press `Cmd+Shift+O` (with JetBrains keymap) to open a folder. This becomes your workspace in QMR Zed. Unlike PyCharm, there's no project configuration wizard, no interpreter selection dialog, and no project structure setup required.

To start a new project, create a directory using your terminal or file manager, then open it in QMR Zed. The editor will treat that folder as the root of your project.

You can also launch QMR Zed from the terminal inside any folder with:
`qmrzed .`

Once inside a project:

- Use `Cmd+Shift+O` or `Cmd+E` to jump between files quickly (like PyCharm's "Recent Files")
- Use `Cmd+Shift+A` or `Shift Shift` to open the Command Palette (like PyCharm's "Search Everywhere")
- Use `Cmd+O` to search for symbols (like PyCharm's "Go to Symbol")

Open buffers appear as tabs across the top. The Project Panel shows your file tree and Git status. Toggle it with `Cmd+1` (just like PyCharm's Project tool window).

## Differences in Keybindings

If you chose the JetBrains keymap during onboarding, most of your shortcuts should already feel familiar. Here's a quick reference for how QMR Zed compares to PyCharm.

### Common Shared Keybindings

| Action                        | Shortcut                   |
| ----------------------------- | -------------------------- |
| Search Everywhere             | `Shift Shift`              |
| Find Action / Command Palette | `Cmd + Shift + A`          |
| Go to File                    | `Cmd + Shift + O`          |
| Go to Symbol                  | `Cmd + O`                  |
| Recent Files                  | `Cmd + E`                  |
| Go to Definition              | `Cmd + B`                  |
| Find Usages                   | `Alt + F7`                 |
| Rename Symbol                 | `Shift + F6`               |
| Reformat Code                 | `Cmd + Alt + L`            |
| Toggle Project Panel          | `Cmd + 1`                  |
| Toggle Terminal               | `Alt + F12`                |
| Duplicate Line                | `Cmd + D`                  |
| Delete Line                   | `Cmd + Backspace`          |
| Move Line Up/Down             | `Shift + Alt + Up/Down`    |
| Expand/Shrink Selection       | `Alt + Up/Down`            |
| Move by subword               | `Alt + Left/Right`         |
| Select by subword             | `Shift + Alt + Left/Right` |
| Comment Line                  | `Cmd + /`                  |
| Go Back / Forward             | `Cmd + [` / `Cmd + ]`      |
| Toggle Breakpoint             | `Ctrl + F8`                |

### Different Keybindings (PyCharm → QMR Zed)

| Action                 | PyCharm     | QMR Zed (JetBrains keymap) |
| ---------------------- | ----------- | -------------------------- |
| File Structure         | `Cmd + F12` | `Cmd + F12` (outline)      |
| Navigate to Next Error | `F2`        | `F2`                       |
| Stop                   | `Cmd + F2`  | `Ctrl + F2`                |

### Unique to QMR Zed

| Action            | Shortcut                   | Notes                          |
| ----------------- | -------------------------- | ------------------------------ |
| Toggle Right Dock | `Cmd + R`                  | Project and Git panels         |
| Split Panes       | `Cmd + K`, then arrow keys | Create splits in any direction |

### How to Customize Keybindings

- Open the Command Palette (`Cmd+Shift+A` or `Shift Shift`)
- Run {#action zed::OpenKeymap}

This opens a list of all available bindings. You can override individual shortcuts or remove conflicts.

QMR Zed also supports key sequences (multi-key shortcuts).

## Differences in User Interfaces

### No Indexing

If you've used PyCharm on large projects, you know the wait: "Indexing..." can take anywhere from 30 seconds to several minutes depending on project size and dependencies. PyCharm builds a comprehensive index of your entire codebase to power its code intelligence, and it re-indexes when dependencies change or when you install new packages.

QMR Zed doesn't index. You open a folder and start working immediately. File search and navigation stay fast regardless of project size, without waiting through indexing pauses.

PyCharm's index powers features like finding all usages across your entire codebase, understanding class hierarchies, and detecting unused imports project-wide. QMR Zed delegates this work to language servers, which may not analyze as deeply or as broadly.

**How to adapt:**

- For project-wide symbol search, use `Cmd+O` / Go to Symbol (relies on your language server)
- For finding files by name, use `Cmd+Shift+O` / Go to File
- For text search across files, use `Cmd+Shift+F`—this is fast even on large codebases
- For deep static analysis, consider running tools like `mypy`, `pylint`, or `ruff check` from the terminal

### LSP vs. Native Language Intelligence

PyCharm has its own language analysis engine built specifically for Python. This engine understands your code deeply: it resolves types without annotations, tracks data flow, knows about Django models and Flask routes, and offers specialized refactorings.

QMR Zed uses the Language Server Protocol (LSP) for code intelligence. For Python, QMR Zed provides several language servers out of the box:

- **basedpyright** (default) — Fast type checking and completions
- **Ruff** (default) — Linting and formatting
- **ty** — Up-and-coming language server from Astral, built for speed
- **Pyright** — Microsoft's type checker
- **PyLSP** — Plugin-based server with tool integrations

The LSP experience for Python is strong. basedpyright provides accurate completions, type checking, and navigation. Ruff handles formatting and linting with excellent performance.

Where you might notice differences:

- Framework-specific intelligence (Django ORM, Flask routes) isn't built-in
- Some complex refactorings (extract method with proper scope analysis) may be less sophisticated
- Auto-import suggestions depend on what the language server knows about your environment

**How to adapt:**

- Use `Alt+Enter` for available code actions—the list will vary by language server
- Ensure your virtual environment is selected so the language server can resolve your dependencies
- Use Ruff for fast, consistent formatting (it's enabled by default)
- For code inspection similar to PyCharm's "Inspect Code," run `ruff check .` or check the Diagnostics panel (`Cmd+6`)—basedpyright and Ruff together catch many of the same issues

### Virtual Environments and Interpreters

In PyCharm, you select a Python interpreter through a GUI, and PyCharm manages the connection between your project and that interpreter. It shows available packages, lets you install new ones, and keeps track of which environment each project uses.

QMR Zed handles virtual environments through its [toolchain system](../toolchains.md):

- QMR Zed automatically discovers virtual environments in common locations (`.venv`, `venv`, `.env`, `env`)
- When a virtual environment is detected, the terminal auto-activates it
- Language servers are automatically configured to use the discovered environment
- You can manually select a toolchain if auto-detection picks the wrong one

**How to adapt:**

- Create your virtual environment with `python -m venv .venv` or `uv sync`
- Open the folder in QMR Zed—it will detect the environment automatically
- If you need to switch environments, use the toolchain selector
- For conda environments, ensure they're activated in your shell before launching QMR Zed

> **Tip:** If basedpyright shows import errors for packages you've installed, check that QMR Zed has selected the correct virtual environment. Use the toolchain selector to verify or change the active environment.

### No Project Model

PyCharm manages projects through `.idea` folders containing XML configuration files, interpreter assignments, and run configurations. This model lets PyCharm remember your interpreter choice, manage dependencies through the UI, and persist complex run/debug setups.

QMR Zed has no project model. A project is a folder. There's no wizard, no interpreter selection screen, no project structure configuration.

This means:

- Run your Python commands in the workspace terminal. Keep reusable commands from PyCharm run configurations in your project scripts.
- Interpreter management is external. QMR Zed discovers environments but doesn't create them.
- Dependencies are managed through pip, uv, poetry, or conda—not through the editor.
- There's no Python Console (interactive REPL) panel. Use `python` or `ipython` in the terminal instead.

**How to adapt:**

- Create a `.zed/settings.json` in your project root for project-specific settings
- Open the workspace terminal with {#kb:jetbrains workspace_terminal::Toggle} and run commands such as `python main.py` or `pytest`.

### No Framework Integration

PyCharm Professional's value for web development comes largely from its framework integration. Django templates are understood and navigable. Flask routes are indexed. SQLAlchemy models get special treatment. Template variables autocomplete.

QMR Zed has none of this. The language server sees Python code as Python code—it doesn't understand that `@app.route` defines an endpoint or that a Django model class creates database tables.

**How to adapt:**

- Use grep and file search liberally. `Cmd+Shift+F` with a regex can find route definitions, model classes, or template usages.
- Rely on your language server's "find references" (`Alt+F7`) for navigation—it works, just without framework context
- Consider using framework-specific CLI tools (`python manage.py`, `flask routes`) from QMR Zed's terminal

> **Tip:** For database work, pick up a dedicated tool like DataGrip, DBeaver, or TablePlus. Many developers who switch to QMR Zed keep DataGrip around specifically for SQL.

### Tool Windows vs. Docks

PyCharm organizes auxiliary views into numbered tool windows (Project = 1, Python Console = 4, Terminal = Alt+F12, etc.). QMR Zed uses a similar concept called "docks":

| PyCharm Tool Window | QMR Zed Equivalent | Shortcut (JetBrains keymap) |
| ------------------- | ------------------ | --------------------------- |
| Project (1)         | Project Panel      | `Cmd + 1`                   |
| Git (9 or Cmd+0)    | Git Panel          | `Cmd + 0`                   |
| Terminal (Alt+F12)  | Workspace terminal | `Alt + F12`                 |
| Structure (7)       | Outline Panel      | `Cmd + 7`                   |
| Problems (6)        | Diagnostics        | `Cmd + 6`                   |

QMR Zed has three dock positions: left, bottom, and right. Panels can be moved between docks by dragging or through settings.

## Running tests

Run the project’s test command in a [workspace terminal](../workspace-terminals.md).

### Extensions

Open {#action zed::Extensions} to view installed extensions. To search for
a language or theme online, choose **Zed Marketplace**. Installation and
updates are [manual](../extensions/installing-extensions.md).
Run project commands and tests in a [workspace terminal](../workspace-terminals.md).

### What's Not in QMR Zed

To set expectations clearly, here's what PyCharm offers that QMR Zed doesn't have:

- **Scientific Mode** — Use [Jupyter kernels](../repl.md) to execute cells, or a dedicated environment for data exploration.
- **Database tools** — Use DataGrip, DBeaver, or TablePlus
- **Django/Flask template navigation** — Use file search and grep
- **Visual package manager** — Use pip, uv, or poetry from the terminal
- **Remote interpreters** — QMR Zed has remote development, but it works differently
- **Profiler integration** — Use cProfile, py-spy, or similar tools externally

## Advanced Config and Productivity Tweaks

**Format on Save:**

```json
"format_on_save": "on"
```

**Enable direnv support (useful for Python projects using direnv):**

```json
"load_direnv": "shell_hook"
```

**Customize virtual environment detection** (requires manual JSON editing):

```json
{
  "terminal": {
    "detect_venv": {
      "on": {
        "directories": [".venv", "venv", ".env", "env"],
        "activate_script": "default"
      }
    }
  }
}
```

**Configure basedpyright type checking strictness:**

If you find basedpyright too strict or too lenient, configure it in your project's `pyrightconfig.json`:

```json
{
  "typeCheckingMode": "basic"
}
```

Options are `"off"`, `"basic"`, `"standard"` (default), `"strict"`, or `"all"`.

## Next Steps

Now that you're set up, here are some resources to help you get the most out of QMR Zed:

- [All Settings](../reference/all-settings.md) — Customize settings, themes, and editor behavior
- [Key Bindings](../key-bindings.md) — Learn how to customize and extend your keymap
- [Python in QMR Zed](../languages/python.md) — Python-specific setup and configuration
