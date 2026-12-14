#!/usr/bin/env bash
# Install the latest published macOS bundle without building from source.
set -euo pipefail

repo=davidchris/thoughttree
directory="${1:-/Applications}"
app="$directory/ThoughtTree.app"

fail() { echo "$*" >&2; exit 1; }
bundle_id() { plutil -extract CFBundleIdentifier raw -o - "$1/Contents/Info.plist"; }

case "$(uname -sm)" in
    "Darwin arm64") arch=aarch64 ;;
    "Darwin x86_64") arch=x86_64 ;;
    *) fail "ThoughtTree requires macOS." ;;
esac
command -v gh >/dev/null || fail "Install the GitHub CLI (gh) and run gh auth login."
[[ -d "$directory" && -w "$directory" ]] || fail "Cannot install into $directory."
if [[ -L "$app" || ( -e "$app" && "$(bundle_id "$app")" != com.david.thoughttree ) ]]; then
    fail "Refusing to replace $app. Expected a ThoughtTree application bundle."
fi

# Stage on the destination volume so both moves are renames.
stage="$(mktemp -d "$directory/.thoughttree.XXXXXX")"
mount="$stage/disk"
cleanup() {
    if [[ -d "$stage/previous.app" && ! -e "$app" ]]; then
        mv "$stage/previous.app" "$app" || return 1
    fi
    if [[ -d "$mount" ]]; then
        hdiutil detach -quiet "$mount" || return 1
    fi
    rm -rf "$stage"
}
trap cleanup EXIT

release="$(gh release view --repo "$repo" --json tagName,assets --jq '
    .tagName as $tag | ("ThoughtTree_" + ($tag | ltrimstr("v")) + "_") as $prefix |
    (.assets | map(select(.name == ($prefix + "universal.dmg"))) | first) //
    (.assets | map(select(.name == ($prefix + "'"$arch"'.dmg"))) | first) |
    [$tag, .name, .digest] | @tsv')"
read -r tag asset digest <<< "$release"
[[ "$digest" =~ ^sha256:[0-9a-f]{64}$ ]] || fail "No compatible DMG with a checksum in the latest release for $arch."
echo "Downloading ThoughtTree $tag..."
gh release download "$tag" --repo "$repo" --pattern "$asset" --output "$stage/app.dmg"
[[ "sha256:$(shasum -a 256 < "$stage/app.dmg" | cut -d ' ' -f 1)" == "$digest" ]] || fail "DMG checksum mismatch."

hdiutil attach -quiet -readonly -nobrowse -mountpoint "$mount" "$stage/app.dmg"
ditto "$mount/ThoughtTree.app" "$stage/ThoughtTree.app"
[[ "$(bundle_id "$stage/ThoughtTree.app")" == com.david.thoughttree ]] || fail "Unexpected bundle identifier."
codesign --verify --deep --strict "$stage/ThoughtTree.app"

if [[ -e "$app" ]]; then
    mv "$app" "$stage/previous.app"
fi
mv "$stage/ThoughtTree.app" "$directory/"
echo "Installed ThoughtTree $tag in $directory."
