---
title: Themes - QMR Zed
description: Browse, install, and create themes for QMR Zed. Includes built-in themes and community theme extensions.
---

# Themes

QMR Zed comes with a number of built-in themes, with more themes available as extensions.

By default, QMR Zed follows your system appearance. **QMR Index Light** uses
off-white backgrounds and green accents in the editor, sidebar, and terminal.
**Claude Dark** is the default dark theme. Your existing theme choices take
precedence. You can still select **Claude Light** in the Theme Selector.

## Selecting a Theme

See what themes are installed and preview them via the Theme Selector, which you can open from the command palette with the {#action theme_selector::Toggle} (bound to {#kb theme_selector::Toggle}) action.

Navigating through the theme list by moving up and down will change the theme in real time and hitting enter will save the selected one to your settings file.

## Installing New Themes

To install more themes, open {#action zed::Extensions}, select **Zed Marketplace**, and filter by theme. See [installing extensions](./extensions/installing-extensions.md).

Preview community themes for the upstream Zed editor at [zed-themes.com](https://zed-themes.com), a third-party gallery.

## Build Your Theme

You can use the upstream [Zed Theme Builder](https://zed.dev/theme-builder) to design a custom theme based on an existing one.

Export the JSON for [local use](./themes.md#local-themes) or include it in a [theme extension](./extensions/themes.md).

## Configuring a Theme

Your selected theme is stored in your settings file.
You can open your settings file from the command palette with {#action zed::OpenSettingsFile} (bound to {#kb zed::OpenSettingsFile}).

By default, QMR Zed maintains two themes: one for light mode and one for dark mode.
You can set the mode to `"dark"` or `"light"` to ignore the current system mode.

```json [settings]
{
  "theme": {
    "mode": "system",
    "light": "QMR Index Light",
    "dark": "Claude Dark"
  }
}
```

### Toggle Theme Mode from the Keyboard

Use {#kb theme::ToggleMode} to switch the current theme mode between light and dark.

If your settings currently use a static theme value, like:

```json [settings]
{
  "theme": "Any Theme"
}
```

the first toggle converts it to dynamic theme selection with default themes in
the requested mode. For example, switching to dark mode produces:

```json [settings]
{
  "theme": {
    "mode": "dark",
    "light": "QMR Index Light",
    "dark": "Claude Dark"
  }
}
```

You can set `light` and `dark` to different themes after the first toggle.

After that, toggling updates only `theme.mode`.
If `light` and `dark` are the same theme, the first toggle may not produce a visible UI change until you set different values for `light` and `dark`.

## Theme Overrides

To override specific attributes of a theme, use the `theme_overrides` setting.
This setting can be used to configure theme-specific overrides.

For example, add the following to your `settings.json` if you wish to override the background color of the editor and display comments and doc comments as italics:

```json [settings]
{
  "theme_overrides": {
    "One Dark": {
      "editor.background": "#333",
      "syntax": {
        "comment": {
          "font_style": "italic"
        },
        "comment.doc": {
          "font_style": "italic"
        }
      },
      "accents": [
        "#ff0000",
        "#ff7f00",
        "#ffff00",
        "#00ff00",
        "#0000ff",
        "#8b00ff"
      ]
    }
  }
}
```

To see a comprehensive list of captures (like `comment` and `comment.doc`) see [Language Extensions: Syntax highlighting](./extensions/languages.md#syntax-highlighting).

To see a list of available theme attributes look at the JSON file for your theme.
For example, see [the bundled Claude themes](https://github.com/trash-maker-2027/Qmr-Zed/blob/dev/assets/themes/claude/claude.json).

## Local Themes {#local-themes}

Put theme files in the `themes` folder under [your QMR Zed settings directory](./installation.md#data-directories).

For example, to create a new theme called `my-cool-theme`, create a file called `my-cool-theme.json` in that directory.
It will be available in the theme selector the next time QMR Zed loads.
