# Changelog

## 0.8.0

- **Guided Provider setup on macOS** — Welcome and Settings now let you install and sign in to Codex and Claude Code directly, without a global Node.js, npm, or Homebrew installation. Private managed installations live under `~/Library/Application Support/ThoughtTree/adapters/`, while existing installations and custom paths keep priority.
- **Check for updates** — Settings now includes a manual **Check for updates** action that checks GitHub for a newer compatible macOS release and opens the download page.
- **Pinch-to-zoom on the Graph canvas** — Trackpad pinch gestures zoom the Graph anchored at the cursor.
- **Right-click menu at the cursor** — Context menus on the Graph canvas now open at the pointer location instead of a centered dialog.
- **Visible text selection in the Panel** — Selected text in the side panel now uses a clear highlight color.
- **Command-line installation** — Added `just install` to verify and install or update `/Applications/ThoughtTree.app` from the latest GitHub release on Apple silicon, plus a Homebrew Cask definition (`Casks/thoughttree.rb`) and universal build script support.

## 0.7.3

- Codex model discovery and chat now use the `codex` executable installed next to `codex-acp`. Updating that CLI lets ThoughtTree pick up newly available models. An explicit `CODEX_PATH` still takes priority, and the adapter uses its bundled CLI when neither is available.
- **Refresh models** in Settings now shows progress, the model count, and whether the list changed. If the refresh fails, the previous list stays available and the error appears next to the provider.

## 0.7.2

- Upgraded the Rust ACP SDK (`agent-client-protocol`) from 2.1.0 to 5.8.0 (`agent-client-protocol-schema` 1.24.0).
- Migrated the bundled Claude sidecar from the deprecated `@zed-industries/claude-code-acp` 0.16.2 to `@agentclientprotocol/claude-agent-acp` 0.114.0, renamed the sidecar binary to `claude-agent-acp`, and disabled Bun `.env`/`bunfig.toml` autoloading in the compiled sidecar.
- Verified live ACP integration with `@agentclientprotocol/codex-acp` 2.13.0 and `@agentclientprotocol/claude-agent-acp` 0.114.0.

## 0.7.1

- Security: the app no longer approves a tool request automatically unless the request names its files and every file is in your notes directory. With Claude Code, this stops a shell command or a read outside the notes directory from running without a prompt. An approval now applies to one request only, not to the rest of the session.
- Security: automatic node headings deny every tool request.
- Security: an installed app runs only the Claude adapter inside its bundle. It no longer searches parent folders for a development build.
- Security: saving a Project can replace only a `.thoughttree` file, never a note.
- Older Projects (format v1 and v2) with malformed node data now open instead of closing the app, and their links stay connected after a save.
- A Project with one invalid node position now opens. The node loses only its position.
- If a response fails after you delete its node, undo works again.
- A click on the connect handle without a drag no longer shows a cycle error or makes an empty node.
- Save and New keep the dots in a name. "notes.v2" is saved as "notes.v2.thoughttree", not "notes.thoughttree".
- With several Node versions installed through nvm, the app uses the newest one.
- The app reports its real version to providers and image hosts.
- The Claude adapter in the app is pinned to version 0.16.2, with all its dependencies locked.
- The graph does less work on each refresh and redraw when no response is streaming.
- Removed the Tauri app (`src/`, `src-tauri/`) from the repository. The native app is the only desktop app. `packages/graph-model` stays, so a test can prove that v0.6.0 opens Projects the native app saves.
- `bun run build:sidecar` now writes the Claude sidecar to `binaries/` instead of `src-tauri/binaries/`. Run it again in an existing clone. `src-tauri/` holds only old build output and can be deleted.

## 0.7.0

- The desktop app is now the native app. It replaces the Tauri app on macOS. Your projects and settings carry over. Linux and Windows users stay on v0.6.0.
- Releases now ship one macOS arm64 DMG, `ThoughtTree_0.7.0_aarch64.dmg`. The app has an ad-hoc signature and is not notarized, so macOS blocks the first launch until you choose Open Anyway in System Settings > Privacy & Security. Releases no longer include Tauri builds.

## 0.6.0

- Final Tauri release. macOS moves to the native app from v0.7.0. Linux and Windows stay on v0.6.0 until native builds exist. v0.6.0 gets no further security or dependency fixes.
- Fixed Codex startup from macOS desktop launches where Node was missing from PATH.
- Fixed ignored model and reasoning effort choices with current Codex ACP adapters.
- Codex model menus now use live discovery, with current Astra, Sol, Terra, Luna, GPT-5.5, and Spark fallbacks.
- Codex is the default provider for new configurations. Automatic node headings now use the default provider.
- Removed Gemini execution, installation settings, and provider choices. Saved messages remain readable.
- Assistant replies now separate progress commentary from the final answer with a horizontal rule when tool calls or thinking split the message. Applies to Codex and Claude Code.
- Updated the ACP client library to 2.x. Codex turns no longer log `failed to decode ... usage_update` errors, and context usage is logged per turn. Model discovery and switching work on both the config-option API (Codex) and the legacy `models` API (Claude Code sidecar).

- Guarded saves now serialize local writers across revision validation and atomic replacement to prevent lost updates.
- Building the core crate now requires Rust 1.89 or later.

### Added

- Layered Tidy - Tidy graph now places a Synthesizer node below all of its parents, between them, and keeps the Graph components it joins together. Separate Graph components are packed into a block instead of one long row. Siblings keep their left-to-right order unless a swap removes an edge crossing. Edges attach to whichever sides of two nodes face each other.
- Lineage highlight - Selecting one node marks its ancestors and the edges among them and into it. Selecting several nodes or clearing the selection removes it.
- Turn provenance for live replies - Every assistant reply now records which files the agent read, edited, searched, or otherwise touched, plus the tool activity of the Turn. Open the reply in the side panel and expand "Provenance" to see them. Files inside the notes directory show their Vault path; files outside it show only a name. A cancelled or failed Turn still records what happened before it stopped.
- File nodes - Link a file from your notes directory into the graph by dropping it on the canvas or with right-click → "Add file…". The card shows a type badge, name, size, and a preview (image thumbnail or text excerpt). Connect it to a user node and the file becomes context for everything downstream.
- Images (PNG, JPG, GIF, WebP) are sent inline, read fresh from disk at send time. Limits: 5 MB per image, 8000 px on the longest side, 20 images per prompt; a larger image is refused before any request is made. Every other file type is sent as a pointer the agent reads from disk itself, with no size limit.
- A "changed on disk" badge appears when the file differs from what the node last saw; Refresh adopts the current version. A missing file blocks sending on that branch.
- Project file format v5 - Projects are now saved as v5. Older ThoughtTree builds refuse v5 files so linked files cannot be dropped silently; v3 and v4 files still open and migrate. See `docs/adr/0008-project-file-v5-for-file-nodes.md`.

## 0.5.0

- New Look - Dark teal-black theme with a single mint accent across the canvas, side panel, dialogs, and palette. Tokens live in `design/tokens.css`
- Role by Shape - User nodes show a filled mint dot, assistant nodes an outlined one. Streaming pulses the dot; nodes waiting on an ancestor dim
- Landscape Nodes - Canvas nodes are now 170×120 (1:√2, like DIN A paper) instead of squares. Tidy graph spacing adjusted to match
- Icon Toolbar - Toolbar buttons carry icons and collapse to icons only in narrow windows, so actions no longer overlap
- Cmd+, Settings - Opens Settings with the standard macOS shortcut
- New App Icon - Mint tree on teal-black; reduced mark used for the favicon and toolbar
- Local Project writes share an advisory lock outside the Vault and recheck revisions before atomic replacement. External writers can bypass this protection.
- Conflicts offer comparison, reload with a recovery snapshot, or a separate copy. Existing Projects cannot be overwritten without their loaded revision.
- Independent recovery snapshots preserve completed ThoughtTree edits. The toolbar and opening screen can reopen snapshots as unsaved Projects.
- Core Vault reads and writes reject file symlinks that escape the root. Desktop relative paths retain notes-directory boundary checks.
- Desktop and local Vault writes run on a blocking pool.

## 0.4.1

- Security - Restored the notes-directory boundary for project load and save commands
- Downloads - Changed the README links to the canonical GitHub repository and release page

## 0.4.0

- Codex Support - Added Codex as a second agent provider alongside Claude Code, with model selection when starting a session
- Cmd+K Node Search - Jump straight to any node in large graphs with a searchable command palette

## 0.3.3

- Faster Streaming - Agent responses now batch rapid token updates, keeping the canvas more responsive during long generations
- ACP Stability - Claude Code sessions now manage subprocess lifecycle more reliably and time out stalled initialization instead of hanging indefinitely
- Safer Summary Generation - Background summaries now keep stricter read-only tool permissions
- Dependency Updates - Updated Tauri and related dependencies with current security fixes
- Build Reliability - CI now checks TypeScript, Rust formatting, Clippy, and backend tests before changes can land

## 0.3.2

- Multi-Parent Context Fix - Synthesizer nodes (multiple parents) now include all parent threads in conversation context; previously extra parent edges were silently dropped
- Agent Node Side Panel - Double-click and `E` shortcut on agent nodes now open the side panel
- @-Mention Positioning - File autocomplete now appears at the cursor instead of the bottom of the textarea
- Summary Hardening - More robust summary generation and graph state/generation flows
- Project File Format v3 - Save format bumped to v3; existing v2 files migrate automatically on load
- Internal Refactor - Graph state rewritten on a functional GraphModel + ReactFlow projection layer (no user-visible change)
- Security - Patched cargo `time` advisory, cleared bun audit findings, added 7-day release-age gate on dependency bumps
- Build - Synced `@tauri-apps/api` and `@tauri-apps/cli` to 2.10 to match Rust `tauri` crate (fixes release CI mismatch)

## 0.3.0

- Image Support - Paste or drag-drop images into conversations, with automatic resizing for API limits
- Side Panel File Mentions - @ autocomplete for file references now available in side panel
- Fixed Node Sizing - Nodes are always 120x120 with corrected hit-boxes for panning
- Side Panel Editing - Double-click on nodes opens side panel instead of inline editing
- CI/CD Pipelines - GitHub Actions workflows for multi-platform release builds and PR tests
- Build Optimizations - Cargo release profile with LTO, symbol stripping, and cross-platform sidecar builds

## 0.2.2

- Parallel Streaming - Multiple simultaneous generations with lineage-based blocking
- Edit Shortcut - Press E to enter edit mode when previewing a user node

## 0.2.1

- Security Hardening - CSP enabled, path validation, traversal protection
- Preview Toggle - Shortcut changed from P to spacebar

## 0.2.0

- Copy as Markdown - Copy button for side panel content
- Generate from Side Panel - Generate responses directly while editing in side panel

## 0.1.0

- External Links - Open hyperlinks from agent responses in default browser
- Date-Aware Agent - Current date injected into prompts (updates on regeneration)
- Canvas Panning - Improved panning UX with spacebar-to-pan support
- LaTeX Rendering - Mathematical expression support in side panel
- Project Wizard - Cmd-O shortcut with recent projects for quick selection
- Auto-Layout - Button to automatically align and structure nodes
- Node Snapping - New nodes align and snap to originating node; drag to reposition
- Mermaid Diagrams - Render diagrams with hidden system prompt for Claude
- Sticky Note Nodes - Square, editable nodes with side panel expansion
- Collapsible Nodes - Collapse to preview mode showing first few words
- Reply from Node - Context menu to create follow-up messages from any node
- Side Panel Preview - Overlay view for scrolling long agent responses
- File Mentions - @ autocomplete to reference files
- Auto-Resize Input - Text box grows while typing
- Sharp Text Zoom - Fixed pixelation when zoomed in
- Markdown in Nodes - Render markdown content in conversation nodes
