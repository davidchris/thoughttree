#!/usr/bin/env bash
# Live macOS smoke test. Keep both installs outside /Applications.
set -euo pipefail

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
directory="$tmp/Test Applications"
app="$directory/ThoughtTree.app"
mkdir "$directory"
tag="$(gh release view --repo davidchris/thoughttree --json tagName --jq .tagName)"

just install "$directory"
[[ "$(plutil -extract CFBundleShortVersionString raw -o - "$app/Contents/Info.plist")" == "${tag#v}" ]]
[[ -x "$app/Contents/MacOS/thoughttree-gpui" && -x "$app/Contents/MacOS/claude-agent-acp" ]]

touch "$app/obsolete"
just install "$directory"
[[ ! -e "$app/obsolete" ]]
codesign --verify --deep --strict "$app"
[[ "$(ls -A "$directory")" == ThoughtTree.app ]]

ln -s "$app" "$tmp/ThoughtTree.app"
if just install "$tmp"; then
    echo "Installer replaced a symlink" >&2
    exit 1
fi
[[ -L "$tmp/ThoughtTree.app" ]]
echo "ThoughtTree $tag installation checks passed."
