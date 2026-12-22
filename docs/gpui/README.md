# Native GPUI desktop frontend

The `thoughttree-gpui` executable uses GPUI (`gpui-pre` 0.3.7) and gpui-component 0.7 native components.
It gets its provider, Vault, attachment, and recovery services from `thoughttree-desktop` and `thoughttree-core`.
It is the only desktop frontend. The Tauri application had its final release in v0.6.0 and then left the repository ([ADR 0010](../adr/0010-gpui-only-desktop-frontend.md)).

The [parity matrix](parity.md) records the acceptance requirements and their verification status.
Unchecked rows are not verified. Screenshots alone cannot establish full feature parity.
The [capture record](screenshots/README.md) contains the available running-app screenshots and manual drop confirmations.

## Build and start on macOS

Install the current stable Rust toolchain and Xcode command-line tools.
GPUI uses the macOS GPU and window system, so the application needs a graphical session.
Build from the repository root:

```sh
cargo run --locked -p thoughttree-gpui
```

Pass a project path to open it at startup:

```sh
cargo run --locked -p thoughttree-gpui -- /absolute/path/project.thoughttree
```

The application uses the existing ThoughtTree configuration directory by default.
Set `THOUGHTTREE_CONFIG_DIR` to use a separate configuration.
Set `THOUGHTTREE_LOCAL_STATE_DIR` to isolate recovery snapshots and other local state.
These overrides are useful for isolated tests and development sessions.

To create a local macOS application bundle:

```sh
scripts/build-gpui.sh --debug
open target/debug/bundle/ThoughtTree.app
```

The bundle has the name `ThoughtTree` and the identifier `com.david.thoughttree`, the same identifier as the Tauri app.
Its version is the `thoughttree-gpui` crate version, which the script reads with `cargo metadata` and `jq`. All crates share the workspace version in the root `Cargo.toml`.

Omit `--debug` for an optimized release build.
Use `--debug --no-build` to package an existing debug executable after `cargo build`.
The script respects `CARGO_TARGET_DIR` and uses an ad-hoc signature for local execution.
It does not notarize the app.
After a release build, `scripts/build-dmg.sh` packages the bundle as the release DMG.

## Provider setup

Use Settings to select the notes directory, default provider, executable paths, models, and reasoning effort.
Welcome and Settings offer **Install**, **Sign in** and **Check** on macOS. Existing Provider paths still work.
Installation runs in the desktop service and stores verified downloads under
`~/Library/Application Support/ThoughtTree/adapters/`. See [ADR 0011](../adr/0011-provider-setup.md)
for the version pins, discovery order and the sign-in boundary. You can skip connection and choose a Vault immediately.

Claude Code still requires the bundled ACP adapter. For a development build, run

```sh
bun run build:sidecar
scripts/build-gpui.sh --debug --no-build
```

`bun run build:sidecar` writes `binaries/claude-agent-acp-<target triple>`.
The bundle script copies the current architecture's sidecar when it exists.
On macOS, a debug `cargo run` also finds it there. Release builds use only the sidecar next to the executable.
Building the bundle does not download or sign in to a Provider. Codex uses its discovered ACP adapter directly.

## Update checks

**Settings → Check for updates** queries GitHub Releases only on request. The app checks the tag and compatible DMG names, then opens the release page on request. No downloaded executable runs from this check.

For [#66](https://github.com/davidchris/thoughttree/issues/66), prefer [Sparkle 2](https://sparkle-project.org/documentation/) for verified installation and relaunch. Extending the GitHub check into an installer would require maintaining replacement, rollback and signature verification ourselves. A release must embed the update public key and use a signed appcast before the first upgrade test. Keep private keys in the trusted release environment. Respect the existing close checks for edits, pending saves and active Turns. Verify the upgrade with two published builds and test rejection of an invalid signature.

## Isolated comparison fixture

The [fixture guide](fixtures/README.md) describes the authored project and its node IDs.
Copy it before interacting with autosave:

```sh
GPUI_DEMO_DIR="$(mktemp -d /tmp/thoughttree-gpui-demo.XXXXXX)"
cp -R docs/gpui/fixtures/. "$GPUI_DEMO_DIR/"
THOUGHTTREE_CONFIG_DIR="$GPUI_DEMO_DIR/config" \
THOUGHTTREE_LOCAL_STATE_DIR="$GPUI_DEMO_DIR/state" \
  target/debug/thoughttree-gpui "$GPUI_DEMO_DIR/parity.thoughttree"
```

Select the copied fixture directory as the notes directory.
Use Reload file after copying if the file card reports a changed modification time.

The optional `scripts/gpui-fixture-agent.py` adapter provides deterministic ACP responses for local verification.
It identifies its responses as fixture data and does not contact a model.
Configure its absolute path as the Codex executable in the isolated Settings.
Set `CODEX_PATH` to the same path when summaries also need the fixture adapter.
Do not present fixture responses as live provider verification.

## Rendering

Markdown, tables, code, links, and selection use native GPUI text elements.
Mermaid uses the Rust `mermaid-rs-renderer` parser and SVG renderer.
TeX uses RaTeX, a Rust port of KaTeX. It parses and lays out each formula with the Markdown parse, off the UI thread.
Inline formulas flow inside the text line and align with its baseline. Display formulas are centered and scroll horizontally when they are wider than the panel.
Formulas are vector outlines sized to the surrounding font and color. GPUI rasterizes them, and Mermaid SVGs, at twice their logical size.
The interface does not use a browser or WebView.

Copy returns the exact source Markdown. In a focused rich answer, Cmd/Ctrl+A selects the whole answer. Cmd/Ctrl+C copies its source.
Mouse selections copy selected text through the native text component.
Selected text has a translucent accent tint in answers and text inputs.
This replaces the browser's selection-length heuristic with an explicit whole-answer selection.
Wide code lines wrap inside the panel. Copy preserves their original whitespace and line breaks.
Selections that include a formula copy its TeX source with its delimiters, for example `$E=mc^2$` or a `$$` block.
Diagrams use native image blocks with their source retained in the answer.

Malformed or unsupported diagrams and display formulas show a rendering error with the exact source. An invalid inline formula shows its TeX source as text.
This fallback keeps source content available. It does not count as successful diagram or math rendering.
Native tests render 23 Mermaid diagram families, including flowcharts, sequence diagrams, class diagrams, state diagrams, ER diagrams, and charts.
The Rust renderer has its own parser and layout engine. These representative tests do not establish exhaustive Mermaid syntax compatibility.
Remote images use a bounded HTTP client that reaches only public addresses, including after redirects. Answer text cannot load arbitrary local files or contact local and private-network services.
SVGs cannot load external resources or execute scripts. Bounded embedded raster images support C4 person symbols.

## Linux baseline

Linux CI checks the native frontend with Clippy. Linux desktop execution and packaging remain unverified.
A Vulkan-capable graphics driver and a graphical X11 or Wayland session are required.
The initial Debian or Ubuntu dependency baseline is:

```sh
sudo apt-get install build-essential clang cmake pkg-config libfontconfig-dev \
  libglib2.0-dev libssl-dev libwayland-dev libx11-xcb-dev \
  libxkbcommon-x11-dev libvulkan1 libzstd-dev xdg-desktop-portal
```

This baseline follows the relevant packages in [Zed's Linux setup script](https://github.com/zed-industries/zed/blob/main/script/linux).
Distribution versions can require additional packages. No Linux packaging claim is made here.
On Linux, `scripts/build-gpui.sh` builds the executable and copies an existing matching sidecar beside it.

## Checks and evidence

Local macOS verification on 2026-10-03 passed:

- Full Rust workspace: 346 tests passed, with one existing ignored core test.
- Native GPUI: 111 tests passed, included in the workspace total.
- Existing TypeScript frontend: 345 tests passed across 28 files.
- Workspace formatting and Clippy with warnings denied.
- TypeScript type checking, ESLint with no warnings, and the core/Tauri dependency boundary check.
- Locked offline native executable build and local macOS debug bundle creation.
- Strict bundle signature verification and property-list validation.

At [commit b4d01c2](https://github.com/davidchris/thoughttree/commit/b4d01c280dfa3dacb1b7f86ded5ae8273da16dd2), Linux CI, GPUI macOS CI, frontend checks, and CodeQL passed.

The [capture record](screenshots/README.md) contains ten paired states from the running applications.
The [matrix](parity.md) records evidence for all 124 requirements.
On 2026-10-04, the user confirmed real Finder file and image drops and supplied the [final screenshots](screenshots/README.md#finder-drop-checks).

Run focused native checks first:

```sh
cargo test -p thoughttree-gpui-model -p thoughttree-desktop -p thoughttree-gpui
cargo clippy -p thoughttree-gpui --all-targets -- -D warnings
```

Before submitting the change, run the repository checks from `CLAUDE.md`, including the full workspace suite.
The HTTP client integration test uses a local TCP listener and needs an environment that permits loopback sockets.
Native interaction tests use GPUI's test platform. Screenshots need a graphical session.

Store screenshots from the running applications with their fixture, window size, action sequence, and observed result.
The matrix separates visual evidence from behavior such as save conflicts, late events, and permission response routing.
