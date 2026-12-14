#!/usr/bin/env bash
# Build the native desktop executable and a local macOS application bundle.
set -euo pipefail

GPUI_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GPUI_PROFILE=release
GPUI_BUILD=true
GPUI_UNIVERSAL=false
for argument in "$@"; do
    case "$argument" in
        --debug) GPUI_PROFILE=debug ;;
        --no-build) GPUI_BUILD=false ;;
        --universal) GPUI_UNIVERSAL=true ;;
        --help|-h)
            echo "Usage: scripts/build-gpui.sh [--debug] [--no-build] [--universal]"
            echo "--no-build packages an existing executable in the selected profile."
            exit 0 ;;
        *) echo "Unknown option: $argument" >&2; exit 2 ;;
    esac
done

cd "$GPUI_ROOT"
GPUI_TARGET="${CARGO_TARGET_DIR:-$GPUI_ROOT/target}"
if [[ "$GPUI_TARGET" != /* ]]; then GPUI_TARGET="$GPUI_ROOT/$GPUI_TARGET"; fi
GPUI_HOST="$(rustc -vV | sed -n 's/^host: //p')"
if $GPUI_UNIVERSAL; then
    case "$GPUI_HOST" in
        aarch64-apple-darwin) GPUI_OTHER=x86_64-apple-darwin ;;
        x86_64-apple-darwin) GPUI_OTHER=aarch64-apple-darwin ;;
        *) echo "Universal builds require a Mac." >&2; exit 1 ;;
    esac
fi
if $GPUI_BUILD; then
    build=(cargo build --locked -p thoughttree-gpui)
    if [[ "$GPUI_PROFILE" == release ]]; then build+=(--release); fi
    "${build[@]}"
    if $GPUI_UNIVERSAL; then "${build[@]}" --target "$GPUI_OTHER"; fi
fi
GPUI_BINARY="$GPUI_TARGET/$GPUI_PROFILE/thoughttree-gpui"
if [[ ! -x "$GPUI_BINARY" ]]; then
    echo "Native executable not found: $GPUI_BINARY" >&2
    exit 1
fi

GPUI_SIDECAR="$GPUI_ROOT/binaries/claude-agent-acp-$GPUI_HOST"
if [[ "$(uname -s)" != Darwin ]]; then
    if [[ -x "$GPUI_SIDECAR" ]]; then
        cp "$GPUI_SIDECAR" "$GPUI_TARGET/$GPUI_PROFILE/claude-agent-acp"
    fi
    echo "$GPUI_BINARY"
    exit 0
fi

GPUI_BUNDLE="$GPUI_TARGET/$GPUI_PROFILE/bundle/ThoughtTree.app"
mkdir -p "$GPUI_BUNDLE/Contents/MacOS" "$GPUI_BUNDLE/Contents/Resources"
cp "$GPUI_ROOT/crates/thoughttree-gpui/resources/icon.icns" "$GPUI_BUNDLE/Contents/Resources/icon.icns"
if $GPUI_UNIVERSAL; then
    lipo -create "$GPUI_BINARY" "$GPUI_TARGET/$GPUI_OTHER/$GPUI_PROFILE/thoughttree-gpui" \
        -output "$GPUI_BUNDLE/Contents/MacOS/thoughttree-gpui"
    lipo -create "$GPUI_SIDECAR" "$GPUI_ROOT/binaries/claude-agent-acp-$GPUI_OTHER" \
        -output "$GPUI_BUNDLE/Contents/MacOS/claude-agent-acp"
else
    cp "$GPUI_BINARY" "$GPUI_BUNDLE/Contents/MacOS/thoughttree-gpui"
    if [[ -x "$GPUI_SIDECAR" ]]; then
        cp "$GPUI_SIDECAR" "$GPUI_BUNDLE/Contents/MacOS/claude-agent-acp"
    else
        echo "Claude sidecar absent. Run bun run build:sidecar, then package again to include it." >&2
    fi
fi
GPUI_VERSION="$(cargo metadata --format-version 1 --no-deps \
    | jq -er '.packages[] | select(.name == "thoughttree-gpui") | .version')"
cat > "$GPUI_BUNDLE/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>ThoughtTree</string>
<key>CFBundleDisplayName</key><string>ThoughtTree</string>
<key>CFBundleIdentifier</key><string>com.david.thoughttree</string>
<key>CFBundleExecutable</key><string>thoughttree-gpui</string>
<key>CFBundleIconFile</key><string>icon.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$GPUI_VERSION</string>
<key>CFBundleVersion</key><string>$GPUI_VERSION</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict></plist>
PLIST
plutil -lint "$GPUI_BUNDLE/Contents/Info.plist" > /dev/null
# Local development identity only. This does not notarize a release.
codesign --force --deep --sign - "$GPUI_BUNDLE"
echo "$GPUI_BUNDLE"
