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

check_invoking_cli() {
    # The standalone script selects a channel. A bundled CLI must additionally
    # prove that it belongs to the specific bundle we are going to remove.
    if [ "$#" -ne 0 ]; then
        expected="$(cd -P "$app" && pwd -P)/${cli#"$app"/}"
        if [ "$#" -ne 1 ] || [ -L "$cli" ] || [ "$1" != "$expected" ]; then
            echo "This CLI does not belong to $app. Remove its own bundle or use your package manager." >&2
            exit 1
        fi
    fi
}

case "$(uname -s)" in
    Linux)
        app="$HOME/.local/$command_name.app"
        cli="$app/bin/qmrzed"
        desktop="share/applications/$app_id.desktop"
        if [ ! -L "$app" ] && [ -f "$cli" ] && [ -f "$app/$desktop" ] && [ -f "$app/libexec/qmrzed-editor" ]; then
            check_invoking_cli "$@"
            launcher="$HOME/.local/$desktop"
            if [ ! -L "$launcher" ] && [ -f "$launcher" ] && [ ! -L "$app/$desktop" ] &&
                grep -Fxq "TryExec=$cli" "$launcher" && cmp -s "$app/$desktop" "$launcher"; then
                rm -f "$launcher"
            fi
            rm -rf "$app"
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
            check_invoking_cli "$@"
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
