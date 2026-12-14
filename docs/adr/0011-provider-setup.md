# ADR 0011 — Install Providers on demand on macOS

## Decision

Start with Codex, the default Provider. Let a user install and connect either Provider from Welcome or Settings. Keep the existing Claude ACP adapter in the bundle. This supersedes the manual-install requirement and the restriction on checking authentication in [ADR 0001](0001-user-installed-acp-adapters.md). Keep its rule against bundling additional adapters.

A separately published adapter would need its own build pipeline, signing identity, distribution rights review and release process. Instead, the desktop service downloads pinned files directly from upstream only when requested. ThoughtTree does not redistribute the downloaded files. No system package manager, global Node installation, administrator access or Project data is needed.

## Components and trust

The [Codex ACP 2.14.1 release](https://github.com/agentclientprotocol/codex-acp/releases/tag/v2.14.1) lacks a standalone Mac asset. Use its published JavaScript entry, a temporary Bun 1.4.1 executable and [Codex CLI 0.177.3](https://github.com/openai/codex/releases/tag/rust-v0.177.3). Build a standalone adapter in a private staging directory with an isolated home and automatic project configuration disabled. Keep only the adapter and sibling CLI. Claude Code uses the native executable from [Anthropic's 2.1.332 manifest](https://downloads.claude.ai/claude-code-releases/2.1.332/manifest.json).

- Version URLs and SHA-256 values live in `crates/thoughttree-desktop/src/setup/install.rs`. Review changes to both architectures together. Verify npm tarballs against registry integrity metadata and vendor binaries against their release digests before updating pins.
- Use HTTPS, check each file before extraction or execution and extract named archive members only. Activate the complete directory in one rename. A failed or cancelled download leaves an existing installation alone.
- The Apple silicon downloads total about 142 MB for Codex or 384 MB for Claude Code. Allow additional temporary space for unpacking. Managed files live under `~/Library/Application Support/ThoughtTree/adapters/{codex,claude-code}/`. Environment overrides, custom paths and existing automatic discovery take precedence.
- Pins apply at install time. An app update does not replace a working Provider. To replace or roll back a managed installation, quit the app, move the relevant managed directory aside, reopen and install with the desired app version. Keep the previous directory until the new one works. Restore it with the app closed if needed. Leave user-installed tools and account files alone.

## Sign-in and recovery

The Provider owns the browser flow and credentials. Use [Codex login and status](https://developers.openai.com/codex/cli/reference/) with the same CLI as chat, or [Claude Code auth login and status](https://code.claude.com/docs/en/cli-reference). Check first, launch login only on request and recheck after it finishes. Discard login output. Do not copy tokens or read credential files.

An installed executable can still be signed out. Ready means the account check passed. It cannot guarantee model access or a successful Turn. Keep manual paths and existing chat available if an older adapter cannot report account status. Setup never blocks Vault selection or recovery.

On macOS each account check and sign-in runs in its own process group. Cancelling setup, changing the Provider path or reaching the timeout stops the group, including the login CLI started by an external adapter. ThoughtTree discards pending results.

[Issue #11](https://github.com/davidchris/thoughttree/issues/11) needs a migration that preserves terminal-free setup before the bundled adapter can be removed. This decision does not remove it. App signing, notarization and updates have separate release requirements in [#39](https://github.com/davidchris/thoughttree/issues/39).
