---
title: Icon Themes
description: "QMR Zed comes with a built-in icon theme, with more icon themes available as extensions."
---

# Icon Themes

QMR Zed defaults to **Claude Icons**, with colored file and folder icons in the
Project Panel. Icon colors adapt to the current interface theme, including when
you manually select a light or dark theme. **Zed (Default)** remains available,
along with icon themes from extensions.

## Selecting an Icon Theme

See what icon themes are installed and preview them via the Icon Theme Selector, which you can open from the command palette with {#action icon_theme_selector::Toggle}.

Navigating through the icon theme list by moving up and down will change the icon theme in real time and hitting enter will save it to your settings file.

## Installing more Icon Themes

To install additional icon themes, open {#action zed::Extensions}, choose **Zed Marketplace**, and filter by icon theme. See [installing extensions](./extensions/installing-extensions.md).

## Configuring Icon Themes

Your selected icon theme is stored in your settings file.
You can open your settings file from the command palette with {#action zed::OpenSettingsFile} (bound to {#kb zed::OpenSettingsFile}).

Just like with themes, QMR Zed allows for configuring different icon themes for light and dark mode.
You can set the mode to `"light"` or `"dark"` to ignore the current system mode.

```json [settings]
{
  "icon_theme": {
    "mode": "system",
    "light": "Light Icon Theme",
    "dark": "Dark Icon Theme"
  }
}
```

## Icon Theme Development

See: [Developing QMR Zed Icon Themes](./extensions/icon-themes.md)
