#!/bin/sh
set -eu

target=$1
link=$2
previous=$3

# This runs again after the authorization dialog. Never replace a new owner.
if [ -L "$link" ]; then
    current=$(/usr/bin/readlink "$link")
    if [ "$current" = "$target" ]; then
        exit 0
    fi
    if [ -z "$previous" ] || [ "$current" != "$previous" ]; then
        echo "The CLI link changed: $link" >&2
        exit 1
    fi
    /bin/rm "$link" || exit 77
elif [ -e "$link" ]; then
    echo "Not replacing an existing file: $link" >&2
    exit 1
else
    /bin/mkdir -p "${link%/*}" || exit 77
fi

/bin/ln -s "$target" "$link" || exit 77
