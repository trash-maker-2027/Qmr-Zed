---
title: How to Migrate from WebStorm to QMR Zed
description: "Guide for migrating from WebStorm to QMR Zed, including settings and keybindings."
---

# How to Migrate from WebStorm to QMR Zed

This guide covers how to set up QMR Zed if you're coming from WebStorm, including keybindings, settings, and the differences you should expect as a JavaScript/TypeScript developer.

## Install QMR Zed

Follow the [installation guide](../installation.md), then run `qmrzed .` to
open a directory from your terminal. You can use QMR Zed without a Zed
account. Your existing editor and its settings are not replaced.

## Set Up the JetBrains Keymap

If you're coming from WebStorm, the fastest way to feel at home is to use the JetBrains keymap. Choose it in the Settings Editor:

1. Open Settings with {#kb zed::OpenSettings}
2. Search for `Base Keymap`
3. Select `JetBrains`

This maps familiar shortcuts like {#kb:jetbrains project_symbols::Toggle} for Go to Class and {#kb:jetbrains command_palette::Toggle} for Find Action.

In editors, the JetBrains keymap also makes `Alt+Left` / `Alt+Right` and `Shift+Alt+Left` / `Shift+Alt+Right` move and select by subword, so identifiers like `camelCase` and `snake_case` behave like WebStorm's CamelHumps navigation.

## Set Up Editor Preferences

You can configure most settings in the Settings Editor ({#kb zed::OpenSettings}). For advanced settings, run {#action zed::OpenSettingsFile} from the Command Palette to edit your settings file directly.

Settings WebStorm users typically configure first:

| QMR Zed Setting         | What it does                                                                    |
| ----------------------- | ------------------------------------------------------------------------------- |
| `format_on_save`        | Auto-format when saving. Set to `"on"` to enable.                               |
| `soft_wrap`             | Wrap long lines. Options: `"none"`, `"editor_width"`, `"preferred_line_length"` |
| `preferred_line_length` | Column width for wrapping and rulers. Default is 80.                            |
| `inlay_hints`           | Show parameter names and type hints inline, like WebStorm's hints.              |
| `relative_line_numbers` | Useful if you're coming from IdeaVim.                                           |

QMR Zed also supports per-project settings. Create a `.zed/settings.json` file in your project root to override global settings for that project, similar to how you might use `.idea` folders in WebStorm.

> **Tip:** If you're joining an existing project, check `format_on_save` before making your first commit. Otherwise you might accidentally reformat an entire file when you only meant to change one line.

## Open or Create a Project

After setup, use {#kb:jetbrains file_finder::Toggle} to open a folder. This becomes your workspace in QMR Zed. Unlike WebStorm, there's no project configuration wizard, no framework selection dialog, and no project structure setup required.

To start a new project, create a directory using your terminal or file manager, then open it in QMR Zed. The editor will treat that folder as the root of your project. For new projects, you'd typically run `npm init`, `pnpm create`, or your framework's CLI tool first, then open the resulting folder in QMR Zed.

You can also launch QMR Zed from the terminal inside any folder with:
`qmrzed .`

Once inside a project:

- Use {#kb:jetbrains file_finder::Toggle} to jump between files quickly (like WebStorm's "Recent Files")
- Use {#kb:jetbrains command_palette::Toggle} to open the Command Palette (like WebStorm's "Search Everywhere")
- Use {#kb:jetbrains project_symbols::Toggle} to search for symbols (like WebStorm's "Go to Symbol")

Open buffers appear as tabs across the top. The Project Panel shows your file tree and Git status. Toggle it with {#kb:jetbrains project_panel::ToggleFocus} (just like WebStorm's Project tool window).

## Differences in Keybindings

If you chose the JetBrains keymap during onboarding, most of your shortcuts should already feel familiar. Here's a quick reference of common actions and their keybindings with the JetBrains keymap active.

### Common Shared Keybindings

| Action                        | QMR Zed Keybinding                                                                                    |
| ----------------------------- | ----------------------------------------------------------------------------------------------------- |
| Search Everywhere             | {#kb:jetbrains command_palette::Toggle}                                                               |
| Find Action / Command Palette | {#kb:jetbrains command_palette::Toggle}                                                               |
| Go to File                    | {#kb:jetbrains file_finder::Toggle}                                                                   |
| Go to Symbol                  | {#kb:jetbrains project_symbols::Toggle}                                                               |
| Recent Files                  | {#kb:jetbrains file_finder::Toggle}                                                                   |
| Go to Definition              | {#kb:jetbrains editor::GoToDefinition}                                                                |
| Find Usages                   | {#kb:jetbrains editor::FindAllReferences}                                                             |
| Rename Symbol                 | {#kb:jetbrains editor::Rename}                                                                        |
| Reformat Code                 | {#kb:jetbrains editor::Format}                                                                        |
| Toggle Project Panel          | {#kb:jetbrains project_panel::ToggleFocus}                                                            |
| Toggle Terminal               | {#kb:jetbrains workspace_terminal::Toggle}                                                            |
| Duplicate Line                | {#kb:jetbrains editor::DuplicateSelection}                                                            |
| Delete Line                   | {#kb:jetbrains editor::DeleteLine}                                                                    |
| Move Line Up/Down             | {#kb:jetbrains editor::MoveLineUp} / {#kb:jetbrains editor::MoveLineDown}                             |
| Expand/Shrink Selection       | {#kb:jetbrains editor::SelectLargerSyntaxNode} / {#kb:jetbrains editor::SelectSmallerSyntaxNode}      |
| Move by subword               | {#kb:jetbrains editor::MoveToPreviousSubwordStart} / {#kb:jetbrains editor::MoveToNextSubwordEnd}     |
| Select by subword             | {#kb:jetbrains editor::SelectToPreviousSubwordStart} / {#kb:jetbrains editor::SelectToNextSubwordEnd} |
| Comment Line                  | {#kb:jetbrains editor::ToggleComments}                                                                |
| Go Back / Forward             | {#kb:jetbrains pane::GoBack} / {#kb:jetbrains pane::GoForward}                                        |

### Different Keybindings (WebStorm → QMR Zed)

| Action                 | WebStorm    | QMR Zed (JetBrains keymap) |
| ---------------------- | ----------- | -------------------------- |
| File Structure         | `Cmd + F12` | `Cmd + F12` (outline)      |
| Navigate to Next Error | `F2`        | `F2`                       |

### Unique to QMR Zed

| Action            | Keybinding                       | Notes                                                         |
| ----------------- | -------------------------------- | ------------------------------------------------------------- |
| Toggle Right Dock | {#kb workspace::ToggleRightDock} | Project and Git panels                                        |
| Split Pane Right  | {#kb pane::SplitRight}           | Use other arrow keys to create splits in different directions |

### How to Customize Keybindings

- Open the Command Palette ({#kb:jetbrains command_palette::Toggle})
- Run {#action zed::OpenKeymap}

This opens a list of all available bindings. You can override individual shortcuts or remove conflicts.

QMR Zed also supports key sequences (multi-key shortcuts).

## Differences in User Interfaces

### No Indexing

If you've used WebStorm on large projects, you know the wait. Opening a project with many dependencies can mean watching "Indexing..." for anywhere from 30 seconds to several minutes. WebStorm indexes your entire codebase and `node_modules` to power its code intelligence, and re-indexes when dependencies change.

QMR Zed doesn't index. You open a folder and start coding immediately—no progress bars, no "Indexing paused" banners. File search and navigation stay fast regardless of project size or how many `node_modules` dependencies you have.

WebStorm's index enables features like finding all usages across your entire codebase, tracking import hierarchies, and flagging unused exports project-wide. QMR Zed relies on language servers for this analysis, which may not cover as much ground.

**How to adapt:**

- Search symbols across the project with {#kb:jetbrains project_symbols::Toggle} (powered by the TypeScript language server)
- Find files by name with {#kb:jetbrains file_finder::Toggle}
- Use {#kb pane::DeploySearch} for text search—it stays fast even in large monorepos
- Run `tsc --noEmit` or `eslint .` from the terminal when you need deeper project-wide analysis

### LSP vs. Native Language Intelligence

WebStorm has its own JavaScript and TypeScript analysis engine built by JetBrains. This engine understands your code deeply: it resolves types, tracks data flow, knows about framework-specific patterns, and offers specialized refactorings.

QMR Zed uses the Language Server Protocol (LSP) for code intelligence. For JavaScript and TypeScript, QMR Zed supports:

- **vtsls** (default) — Fast TypeScript language server with excellent performance
- **typescript-language-server** — The standard TypeScript LSP implementation
- **ESLint** — Linting integration
- **Prettier** — Code formatting (built-in)

The TypeScript LSP experience is well-supported. You get accurate completions, type checking, go-to-definition, and find-references. The experience is comparable to VS Code, which uses the same underlying TypeScript services.

Where you might notice differences:

- Framework-specific intelligence (Angular templates, Vue SFCs) may be less integrated
- Some complex refactorings (extract component with proper imports) may be less sophisticated
- Auto-import suggestions depend on what the language server knows about your project

**How to adapt:**

- Use {#kb:jetbrains editor::ToggleCodeActions} for available code actions—the list will vary by language server
- Ensure your `tsconfig.json` is properly configured so the language server understands your project structure
- Use Prettier for consistent formatting (it's enabled by default for JS/TS)
- For code inspection similar to WebStorm's "Inspect Code," check the Diagnostics panel ({#kb:jetbrains diagnostics::Deploy})—ESLint and TypeScript together catch many of the same issues

### No Project Model

WebStorm manages projects through `.idea` folders containing XML configuration files, framework detection, and run configurations. This model lets WebStorm remember your project settings, manage npm scripts through the UI, and persist run/debug setups.

QMR Zed takes a different approach: a project is just a folder. There's no setup wizard, no framework detection dialog, no project structure to configure.

What this means in practice:

- Keep reusable commands from WebStorm run configurations in your project scripts.
- npm scripts live in the terminal. Run `npm run dev`, `pnpm build`, or `yarn test` directly—there's no dedicated npm panel.
- No framework detection. QMR Zed treats React, Angular, Vue, and vanilla JS/TS the same way.

**How to adapt:**

- Create a `.zed/settings.json` in your project root for project-specific settings
- Open the workspace terminal with {#kb:jetbrains workspace_terminal::Toggle} and run scripts such as `npm run dev`, `npm run build`, or `npm test`.

### No Framework Integration

WebStorm's value for web development comes largely from its framework integration. React components get special treatment. Angular has dedicated tooling. Vue single-file components are fully understood. The npm tool window shows all your scripts.

QMR Zed has none of this built-in. The TypeScript language server sees your code as TypeScript—it doesn't understand that a function is a React component or that a file is an Angular service.

**How to adapt:**

- Use grep and file search liberally. {#kb pane::DeploySearch} with a regex can find component definitions, route configurations, or API endpoints.
- Rely on your language server's "find references" ({#kb:jetbrains editor::FindAllReferences}) for navigation—it works, just without framework context
- Consider using framework-specific CLI tools (`ng`, `next`, `vite`) from QMR Zed's terminal
- For React, JSX/TSX syntax and TypeScript types still provide good intelligence

> **Tip:** For projects with complex configurations, keep your framework's documentation handy. QMR Zed's speed comes with less hand-holding for framework-specific features.

### Tool Windows vs. Docks

WebStorm organizes auxiliary views into numbered tool windows. QMR Zed uses a similar concept called "docks":

| WebStorm Tool Window | QMR Zed Equivalent | QMR Zed Keybinding                         |
| -------------------- | ------------------ | ------------------------------------------ |
| Project              | Project Panel      | {#kb:jetbrains project_panel::ToggleFocus} |
| Git                  | Git Panel          | {#kb:jetbrains git_panel::ToggleFocus}     |
| Terminal             | Workspace terminal | {#kb:jetbrains workspace_terminal::Toggle} |
| Structure            | Outline Panel      | {#kb:jetbrains outline_panel::ToggleFocus} |
| Problems             | Diagnostics        | {#kb:jetbrains diagnostics::Deploy}        |

QMR Zed has three dock positions: left, bottom, and right. Panels can be moved between docks by dragging or through settings.

Run npm commands in the workspace terminal.

## Running tests

Run the project’s test command in a [workspace terminal](../workspace-terminals.md).

### Extensions

Open {#action zed::Extensions} to view installed extensions. To search for
a language or theme online, choose **Zed Marketplace**. Installation and
updates are [manual](../extensions/installing-extensions.md).
Run project commands and tests in a [workspace terminal](../workspace-terminals.md).

### What's Not in QMR Zed

To set expectations clearly, here's what WebStorm offers that QMR Zed doesn't have:

- **npm tool window** — Use the workspace terminal instead
- **HTTP Client** — Use tools like Postman, Insomnia, or curl
- **Database tools** — Use DataGrip, DBeaver, or TablePlus
- **Framework-specific tooling** (Angular schematics, React refactorings) — Use CLI tools
- **Visual package.json editor** — Edit the file directly
- **Built-in REST client** — Use external tools or extensions
- **Profiler integration** — Use Chrome DevTools or Node.js profiling tools

## Advanced Config and Productivity Tweaks

QMR Zed exposes advanced settings for power users who want to fine-tune their environment.

Here are a few useful tweaks for JavaScript/TypeScript developers:

**Format on Save:**

```json
"format_on_save": "on"
```

**Configure Prettier as the default formatter** (requires manual JSON editing):

```json
{
  "formatter": {
    "external": {
      "command": "prettier",
      "arguments": ["--stdin-filepath", "{buffer_path}"]
    }
  }
}
```

**Enable ESLint code actions** (requires manual JSON editing):

```json
{
  "lsp": {
    "eslint": {
      "settings": {
        "codeActionOnSave": {
          "rules": ["import/order"]
        }
      }
    }
  }
}
```

**Configure TypeScript strict mode hints:**

In your `tsconfig.json`, enable strict mode for better type checking:

```json
{
  "compilerOptions": {
    "strict": true,
    "noUncheckedIndexedAccess": true
  }
}
```

**Enable direnv support (useful for projects using direnv for environment variables):**

```json
"load_direnv": "shell_hook"
```

## Next Steps

Now that you're set up, here are some resources to help you get the most out of QMR Zed:

- [All Settings](../reference/all-settings.md) — Customize settings, themes, and editor behavior
- [Key Bindings](../key-bindings.md) — Learn how to customize and extend your keymap
- [JavaScript in QMR Zed](../languages/javascript.md) — JavaScript-specific setup and configuration
- [TypeScript in QMR Zed](../languages/typescript.md) — TypeScript-specific setup and configuration
