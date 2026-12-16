#!/bin/sh

# Keep all preferences, projects, extensions and remote servers.
set -eu
case "${HOME:-}" in /*) ;; *) echo "HOME must be an absolute path." >&2; exit 1 ;; esac
case "${QMR_ZED_CHANNEL:-${ZED_CHANNEL:-stable}}" in
    stable) suffix=""; label="" ;;
    preview) suffix=-preview; label=Preview ;;
    nightly) suffix=-nightly; label=Nightly ;;
    dev) suffix=-dev; label=Dev ;;
    *) echo "Unknown QMR Zed release channel." >&2; exit 1 ;;
esac
command_name="qmrzed$suffix"
app_id="io.github.Sanstoolow0513.QMRZed${label:+-$label}"
case "$(uname -s)" in
    Linux)
        app="$HOME/.local/$command_name.app"
        cli="$app/bin/qmrzed"
        desktop="share/applications/$app_id.desktop"
        if [ ! -L "$app" ] && [ -f "$cli" ] && [ -f "$app/$desktop" ] && [ -f "$app/libexec/qmrzed-editor" ]; then
            rm -rf "$app"
            launcher="$HOME/.local/$desktop"
            if [ -f "$launcher" ] && grep -Fxq "TryExec=$cli" "$launcher"; then
                rm -f "$launcher"
            fi
        else
            echo "No QMR Zed installation found at $app" >&2
            exit 1
        fi
        ;;
    Darwin)
        app="/Applications/QMR Zed${label:+ $label}.app"
        cli="$app/Contents/MacOS/cli"
        if [ ! -L "$app" ] && [ -f "$cli" ] &&
            [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")" = "$app_id" ]; then
            rm -rf "$app"
        else
            echo "No QMR Zed installation found at $app" >&2
            exit 1
        fi
        link="/usr/local/bin/$command_name"
        if [ -L "$link" ] && [ "$(readlink "$link")" = "$cli" ]; then
            rm -f "$link" || echo "Remove the remaining symlink manually: $link" >&2
        fi
        ;;
    *) echo "Unsupported platform." >&2; exit 1 ;;
esac
link="$HOME/.local/bin/$command_name"
if [ -L "$link" ] && [ "$(readlink "$link")" = "$cli" ]; then
    rm -f "$link"
fi
echo "Uninstalled $app. Your settings and data have been kept."
