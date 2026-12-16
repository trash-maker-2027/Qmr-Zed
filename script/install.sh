#!/bin/sh

# Installs a QMR Zed release or a local bundle. Do not write into an upstream installation.
set -eu

fail() {
    printf '%s\n' "$*" >&2
    exit 1
}

main() {
    case "${HOME:-}" in /*) ;; *) fail "HOME must be an absolute path." ;; esac
    channel="${QMR_ZED_CHANNEL:-${ZED_CHANNEL:-stable}}"
    case "$channel" in
        stable) suffix=""; label="" ;;
        preview) suffix=-preview; label=Preview ;;
        nightly) suffix=-nightly; label=Nightly ;;
        dev) suffix=-dev; label=Dev ;;
        *) fail "Unknown QMR Zed release channel: $channel" ;;
    esac
    command_name="qmrzed$suffix"
    app_id="io.github.Sanstoolow0513.QMRZed${label:+-$label}"
    local_dir="$HOME/.local"
    shortcut="$local_dir/bin/$command_name"
    archive="${QMR_ZED_BUNDLE_PATH:-${ZED_BUNDLE_PATH:-}}"
    platform="$(uname -s)"
    case "$platform" in
        Linux)
            app="$local_dir/$command_name.app"
            cli="$app/bin/qmrzed"
            ;;
        Darwin)
            app="/Applications/QMR Zed${label:+ $label}.app"
            cli="$app/Contents/MacOS/cli"
            [ -n "$archive" ] || fail "Set QMR_ZED_BUNDLE_PATH to a local QMR Zed DMG for macOS."
            ;;
        *) fail "Unsupported platform: $platform" ;;
    esac
    if [ -L "$shortcut" ] || [ -e "$shortcut" ]; then
        [ "$(readlink "$shortcut")" = "$cli" ] || fail "Not replacing an unrelated file: $shortcut"
    fi

    mkdir -p "$local_dir/bin"
    temp="$(mktemp -d "$local_dir/.qmrzed-install.XXXXXX")"
    trap 'rm -rf "$temp"' EXIT
    case "$platform" in
        Linux) install_linux ;;
        Darwin) install_macos ;;
    esac
    if [ ! -L "$shortcut" ]; then
        ln -s "$cli" "$shortcut"
    fi
    printf 'Installed QMR Zed. Run "%s" or add ~/.local/bin to your PATH.\n' "$shortcut"
}

download_linux() {
    version="${QMR_ZED_VERSION:-${ZED_VERSION:-latest}}"
    releases="https://github.com/trash-maker-2027/Qmr-Zed/releases"
    case "$version" in
        latest)
            [ "$channel" = stable ] || fail "Set QMR_ZED_VERSION to a tagged preview, or use a local bundle."
            endpoint="$releases/latest/download"
            ;;
        *[!0-9a-zA-Z.-]*) fail "Invalid QMR Zed version: $version" ;;
        *) endpoint="$releases/download/v${version#v}" ;;
    esac
    asset="zed-linux-$(uname -m).tar.gz"
    archive="$temp/$asset"
    curl -fsSL "$endpoint/$asset" -o "$archive"
    curl -fsSL "$endpoint/SHA256SUMS.txt" -o "$temp/SHA256SUMS.txt"
    expected="$(awk -v name="$asset" '$2 == name || $2 == "*" name { print $1 }' "$temp/SHA256SUMS.txt")"
    actual="$(sha256sum "$archive" | cut -d' ' -f1)"
    [ -n "$expected" ] && [ "$actual" = "$expected" ] || fail "Checksum mismatch for $asset"
}

render_linux_launcher() {
    # GUI launchers may not inherit ~/.local/bin in PATH. Use the absolute CLI path.
    QMR_APP_DIR="$app" awk '
        BEGIN {
            app = ENVIRON["QMR_APP_DIR"]
            exec = app "/bin/qmrzed"
            gsub(/%/, "%%", exec)
            gsub(/["\x60$\\]/, "\\\\\\\\&", exec)
        }
        /^TryExec=/ { print "TryExec=" app "/bin/qmrzed"; next }
        /^Exec=qmrzed / { print "Exec=\"" exec "\"" substr($0, 12); next }
        /^Icon=/ { print "Icon=" app "/share/icons/hicolor/512x512/apps/qmrzed.png"; next }
        { print }
    ' "$1"
}

check_linux_installation() {
    if [ -L "$app" ] || [ -e "$app" ]; then
        [ ! -L "$app" ] && [ -f "$cli" ] && [ -f "$app/libexec/qmrzed-editor" ] &&
            [ -f "$app/$desktop" ] && [ ! -L "$app/$desktop" ] ||
            fail "Not replacing an unrelated installation: $app"
    fi
    if [ -L "$launcher" ] || [ -e "$launcher" ]; then
        if [ -L "$launcher" ] || [ ! -f "$launcher" ] || [ ! -f "$app/$desktop" ] ||
            ! render_linux_launcher "$app/$desktop" > "$temp/previous.desktop" ||
            ! cmp -s "$temp/previous.desktop" "$launcher"; then
            fail "Not replacing an unrelated or customized launcher: $launcher"
        fi
    fi
}

install_linux() {
    folder="$command_name.app"
    desktop="share/applications/$app_id.desktop"
    launcher="$local_dir/$desktop"
    check_linux_installation
    [ -n "$archive" ] || download_linux
    mkdir "$temp/unpack"
    tar -xzf "$archive" -C "$temp/unpack" "$folder"
    bundle="$temp/unpack/$folder"
    [ ! -L "$bundle" ] && [ -x "$bundle/bin/qmrzed" ] && [ -x "$bundle/libexec/qmrzed-editor" ] &&
        [ -f "$bundle/$desktop" ] && [ ! -L "$bundle/$desktop" ] || fail "Not a QMR Zed $channel bundle."
    mkdir -p "$local_dir/share/applications"
    render_linux_launcher "$bundle/$desktop" > "$temp/launcher.desktop"
    # Keep a copy for checking ownership on uninstall, including custom edits
    # that leave TryExec unchanged.
    cp "$temp/launcher.desktop" "$bundle/$desktop"
    check_linux_installation
    if [ -d "$app" ]; then
        mv "$app" "$temp/old"
    fi
    if ! mv "$bundle" "$app"; then
        if [ -d "$temp/old" ]; then mv "$temp/old" "$app"; fi
        fail "Could not install $app"
    fi
    if ! mv -fT "$temp/launcher.desktop" "$launcher"; then
        mv "$app" "$bundle"
        if [ -d "$temp/old" ]; then mv "$temp/old" "$app"; fi
        fail "Could not install $launcher"
    fi
}

install_macos() {
    hdiutil attach -quiet -readonly "$archive" -mountpoint "$temp/mount"
    trap 'hdiutil detach -quiet "$temp/mount" && rm -rf "$temp"' EXIT
    bundle="$temp/mount/${app##*/}"
    [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$bundle/Contents/Info.plist")" = "$app_id" ] ||
        fail "Not a QMR Zed $channel bundle."
    [ ! -L "$app" ] && [ ! -e "$app" ] || fail "$app already exists. Replace it in Finder."
    ditto "$bundle" "$app"
}

main "$@"
