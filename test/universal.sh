#!/usr/bin/env bash
# Run after building the host and cross-target binaries and both Claude adapters.
set -euo pipefail

app="$(./scripts/build-gpui.sh --debug --universal --no-build)"
for binary in thoughttree-gpui claude-agent-acp; do
    lipo "$app/Contents/MacOS/$binary" -verify_arch arm64
    lipo "$app/Contents/MacOS/$binary" -verify_arch x86_64
    lipo -archs "$app/Contents/MacOS/$binary"
done
codesign --verify --deep --strict "$app"
"$app/Contents/MacOS/claude-agent-acp" --version
