use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::process::Command;
use tracing::{info, warn};

use crate::types::{AgentProvider, ProviderDescriptor, ProviderPaths, ReasoningEffort};

/// Target triple of the development sidecar that `bun run build:sidecar`
/// names; empty where the development lookup is not supported.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const DEV_SIDECAR_TRIPLE: &str = "aarch64-apple-darwin";
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const DEV_SIDECAR_TRIPLE: &str = "x86_64-apple-darwin";
#[cfg(not(target_os = "macos"))]
const DEV_SIDECAR_TRIPLE: &str = "";

/// Find the bundled claude-agent-acp sidecar binary. Only debug builds look
/// for the development build: an installed app's ancestors include
/// `/Applications`, `~/Downloads` and a DMG mount.
pub fn find_sidecar_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dev_triple = if cfg!(debug_assertions) {
        DEV_SIDECAR_TRIPLE
    } else {
        ""
    };
    find_sidecar_from(exe.parent()?, dev_triple)
}

/// The sidecar next to the executable (an app bundle), else the development
/// build in `binaries/` or `target/` of an ancestor directory.
fn find_sidecar_from(exe_dir: &Path, target_triple: &str) -> Option<PathBuf> {
    let sidecar = exe_dir.join("claude-agent-acp");
    if sidecar.exists() {
        return Some(sidecar);
    }
    if target_triple.is_empty() {
        return None;
    }
    exe_dir.ancestors().take(10).find_map(|dir| {
        [
            dir.join(format!("binaries/claude-agent-acp-{target_triple}")),
            dir.join("target/debug/claude-agent-acp"),
            dir.join("target/release/claude-agent-acp"),
        ]
        .into_iter()
        .find(|path| path.exists())
    })
}

/// Ordered executable candidates for a provider. Pure: environment inputs
/// (env override value, home dir, nvm node dirs) are passed in, existence is
/// checked by the caller.
///
/// Precedence: env override > custom path > known paths > home-relative
/// paths > nvm-managed node bins.
pub fn candidate_paths(
    descriptor: &ProviderDescriptor,
    custom_path: Option<&str>,
    env_override_value: Option<&str>,
    home: Option<&Path>,
    nvm_node_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(env_path) = env_override_value {
        candidates.push(PathBuf::from(env_path));
    }

    if let Some(custom) = custom_path {
        candidates.push(PathBuf::from(custom));
    }

    candidates.extend(descriptor.known_paths.iter().map(PathBuf::from));

    if let Some(home) = home {
        candidates.extend(
            descriptor
                .home_relative_paths
                .iter()
                .map(|relative| home.join(relative)),
        );
        candidates.extend(
            nvm_node_dirs
                .iter()
                .map(|node_dir| node_dir.join("bin").join(descriptor.executable_name)),
        );
    }

    candidates
}

/// Per-user installation directory. User-selected and external installs win.
#[cfg(target_os = "macos")]
pub fn managed_provider_directory(home: &Path, provider: &AgentProvider) -> PathBuf {
    home.join("Library/Application Support/ThoughtTree/adapters")
        .join(provider.descriptor().id)
}

/// Find a provider's executable: first candidate path that exists.
/// Security: the executable is found only in known installation paths, never
/// through a PATH/`which` lookup. The child still inherits a PATH; see
/// `adapter_command`.
pub fn find_provider_executable(
    provider: &AgentProvider,
    custom_path: Option<&str>,
) -> Option<PathBuf> {
    let descriptor = provider.descriptor();

    let env_override_value = descriptor
        .env_override
        .and_then(|var| std::env::var(var).ok());

    let home = dirs::home_dir();

    let found = candidate_paths(
        descriptor,
        custom_path,
        env_override_value.as_deref(),
        home.as_deref(),
        &[],
    )
    .into_iter()
    .find(|path| path.is_file())
    .or_else(|| {
        // nvm-managed npm globals: iterate known Node versions (no globbing).
        // Listing the versions dir costs a read_dir, so only scan it after
        // every other candidate missed.
        nvm_node_dirs(home.as_deref()?)
            .into_iter()
            .map(|dir| dir.join("bin").join(descriptor.executable_name))
            .find(|path| path.is_file())
    });
    #[cfg(target_os = "macos")]
    let found = found.or_else(|| {
        let path =
            managed_provider_directory(home.as_deref()?, provider).join(descriptor.executable_name);
        path.is_file().then_some(path)
    });
    match &found {
        Some(path) => {
            // Log canonical path for debugging, but return original path for execution
            // (Homebrew symlinks point to wrapper scripts that must be executed directly)
            if let Ok(canonical) = std::fs::canonicalize(path) {
                info!(
                    "Found {} executable at {:?} (resolves to: {:?})",
                    descriptor.display_name, path, canonical
                );
            } else {
                info!("Found {} executable at {:?}", descriptor.display_name, path);
            }
        }
        None => warn!(
            "{} executable not found in any known location",
            descriptor.display_name
        ),
    }
    found
}

/// Spawn the claude-agent-acp sidecar
pub async fn spawn_claude_code_acp(
    notes_directory: &Path,
    custom_path: Option<&str>,
    effort: Option<ReasoningEffort>,
) -> anyhow::Result<tokio::process::Child> {
    let sidecar_path = find_sidecar_path().ok_or_else(|| {
        anyhow::anyhow!(
            "claude-agent-acp sidecar not found.\n\
             For development: run 'bun run build:sidecar' first.\n\
             For users: the app bundle may be corrupted."
        )
    })?;

    // Find Claude Code CLI for the sidecar to use
    let claude_cli_path = resolve_adapter_path(&AgentProvider::ClaudeCode, custom_path)?;

    info!(
        "Spawning claude-agent-acp sidecar: {:?} in {:?}",
        sidecar_path, notes_directory
    );
    info!("Using Claude Code CLI at: {:?}", claude_cli_path);

    let mut command = Command::new(&sidecar_path);
    command
        .current_dir(notes_directory)
        .env("CLAUDE_CODE_EXECUTABLE", &claude_cli_path);
    if let Some(effort) = effort {
        command.env("CLAUDE_CODE_EFFORT_LEVEL", effort.as_str());
    }

    let child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| anyhow::anyhow!("Failed to spawn sidecar: {e}"))?;

    Ok(child)
}

/// Resolve a provider's adapter executable, or fail with its install hint
fn resolve_adapter_path(
    provider: &AgentProvider,
    custom_path: Option<&str>,
) -> anyhow::Result<PathBuf> {
    let descriptor = provider.descriptor();
    find_provider_executable(provider, custom_path).ok_or_else(|| {
        anyhow::anyhow!(
            "{} not found.\n{}",
            descriptor.display_name,
            descriptor.install_hint
        )
    })
}

/// `-c` config overrides, passed to every Codex adapter. Legacy adapters read
/// them as arguments; `spawn_plain_adapter` also copies them into CODEX_CONFIG
/// for current adapters. Missing preferences preserve CLI defaults.
fn codex_config_args(model_id: Option<&str>, effort: Option<ReasoningEffort>) -> Vec<String> {
    let mut args = Vec::new();

    if let Some(id) = model_id {
        args.extend(["-c".to_string(), format!("model={id}")]);
    }

    if let Some(effort) = effort {
        args.extend([
            "-c".to_string(),
            format!("model_reasoning_effort={}", effort.as_str()),
        ]);
    }

    args
}

/// Node versions installed by nvm, newest first.
fn nvm_node_dirs(home: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(home.join(".nvm/versions/node")) else {
        return Vec::new();
    };
    let mut dirs: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    sort_newest_first(&mut dirs);
    dirs
}

/// Compare `v22.1.0` as numbers, so it sorts before `v10.0.0` and `v9.0.0`.
fn sort_newest_first(dirs: &mut [PathBuf]) {
    dirs.sort_by_cached_key(|dir| {
        let name = dir.file_name().and_then(|name| name.to_str()).unwrap_or("");
        let version: Vec<u64> = name
            .trim_start_matches('v')
            .split('.')
            .map(|part| part.parse().unwrap_or(0))
            .collect();
        std::cmp::Reverse(version)
    });
}

/// Construct an adapter command shared by session startup and version probes.
pub fn adapter_command(path: &Path) -> Command {
    adapter_command_with_path(path, std::env::var_os("PATH").as_deref())
}

fn adapter_command_with_path(path: &Path, inherited_path: Option<&std::ffi::OsStr>) -> Command {
    let mut command = Command::new(path);
    let mut paths = Vec::new();
    if let Some(parent) = path.parent().filter(|parent| parent.is_absolute()) {
        paths.push(parent.to_path_buf());
    }
    if let Some(inherited) = inherited_path {
        paths.extend(std::env::split_paths(inherited).filter(|p| p.is_absolute()));
    }
    paths.extend([
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ]);
    if let Some(home) = dirs::home_dir() {
        paths.extend(nvm_node_dirs(&home).into_iter().map(|dir| dir.join("bin")));
    }
    // GUI launches may have no PATH at all; keep system tools available too.
    paths.extend([PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
    if let Ok(path) = std::env::join_paths(paths) {
        command.env("PATH", path);
    }
    command
}

/// The adapter's bundled CLI can lag behind the user's installed model catalog.
/// Only look alongside the resolved adapter, never in the Vault or on PATH.
pub fn sibling_codex(adapter: &Path) -> Option<PathBuf> {
    let cli = adapter.parent()?.join("codex");
    if !cli.is_absolute() || !cli.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if cli.metadata().ok()?.permissions().mode() & 0o111 == 0 {
            return None;
        }
    }
    Some(cli)
}

/// Spawn a provider's ACP adapter over stdio — no sidecar. Extra args carry
/// per-spawn config such as the model override.
pub async fn spawn_plain_adapter(
    provider: &AgentProvider,
    notes_directory: &Path,
    custom_path: Option<&str>,
    args: &[String],
) -> anyhow::Result<tokio::process::Child> {
    let descriptor = provider.descriptor();
    let adapter_path = resolve_adapter_path(provider, custom_path)?;

    info!(
        "Spawning {} adapter: {:?} in {:?} with args {:?}",
        descriptor.display_name, adapter_path, notes_directory, args
    );

    let mut command = adapter_command(&adapter_path);
    if matches!(provider, AgentProvider::Codex) {
        if std::env::var_os("CODEX_PATH").is_none() {
            if let Some(cli) = sibling_codex(&adapter_path) {
                command.env("CODEX_PATH", cli);
            }
        }
        let mut config = match std::env::var("CODEX_CONFIG") {
            Ok(value) => serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&value)
                .map_err(|_| anyhow::anyhow!("CODEX_CONFIG must be a JSON object"))?,
            Err(std::env::VarError::NotPresent) => serde_json::Map::new(),
            Err(_) => return Err(anyhow::anyhow!("CODEX_CONFIG must contain valid Unicode")),
        };
        for pair in args.as_chunks::<2>().0 {
            if pair[0] == "-c" {
                if let Some((key, value)) = pair[1].split_once('=') {
                    config.insert(
                        key.to_string(),
                        serde_json::Value::String(value.to_string()),
                    );
                }
            }
        }
        if !config.is_empty() {
            command.env("CODEX_CONFIG", serde_json::to_string(&config)?);
        }
    }
    let child = command
        .args(args)
        .current_dir(notes_directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| anyhow::anyhow!("Failed to spawn {}: {e}", descriptor.display_name))?;

    Ok(child)
}

/// Spawn an ACP-compatible agent subprocess based on provider
pub async fn spawn_agent_subprocess(
    provider: &AgentProvider,
    notes_directory: &Path,
    paths: &ProviderPaths,
    model_id: Option<&str>,
    effort: Option<ReasoningEffort>,
) -> anyhow::Result<tokio::process::Child> {
    let custom_path = paths.get(provider).map(String::as_str);
    match provider {
        AgentProvider::ClaudeCode => {
            spawn_claude_code_acp(notes_directory, custom_path, effort).await
        }
        AgentProvider::Codex => {
            // Apply both legacy CLI flags and current JSON configuration.
            spawn_plain_adapter(
                provider,
                notes_directory,
                custom_path,
                &codex_config_args(model_id, effort),
            )
            .await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn executable(path: &Path, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(path, script).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn adapter_starts_with_desktop_path_and_sibling_node_runtime() {
        let dir = tempfile::tempdir().unwrap();
        let adapter = dir.path().join("codex-acp");
        executable(&adapter, "#!/usr/bin/env node\n");
        executable(&dir.path().join("node"), "#!/bin/sh\necho ACP_READY\n");
        let output = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(async {
                adapter_command_with_path(&adapter, Some(std::ffi::OsStr::new("/usr/bin:/bin")))
                    .output()
                    .await
            })
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "ACP_READY");
    }

    #[cfg(unix)]
    #[test]
    fn codex_spawn_applies_model_and_effort_to_current_adapter() {
        let dir = tempfile::tempdir().unwrap();
        let adapter = dir.path().join("codex-acp");
        let cli = dir.path().join("codex");
        executable(&cli, "#!/bin/sh\nexit 0\n");
        executable(
            &adapter,
            "#!/bin/sh\nprintf '%s' \"$CODEX_PATH\" >&2\nprintf '%s' \"$CODEX_CONFIG\"\n",
        );
        let mut paths = ProviderPaths::default();
        paths.set(
            &AgentProvider::Codex,
            Some(adapter.to_string_lossy().into_owned()),
        );
        let output = tokio::runtime::Runtime::new().unwrap().block_on(async {
            spawn_agent_subprocess(
                &AgentProvider::Codex,
                dir.path(),
                &paths,
                Some("gpt-5.6-sol"),
                Some(ReasoningEffort::Medium),
            )
            .await
            .unwrap()
            .wait_with_output()
            .await
            .unwrap()
        });
        let config: serde_json::Value = serde_json::from_slice(&output.stdout)
            .expect("modern adapter must receive CODEX_CONFIG, not just ignored CLI flags");
        assert_eq!(config["model"], "gpt-5.6-sol");
        assert_eq!(config["model_reasoning_effort"], "medium");
        let expected = std::env::var_os("CODEX_PATH")
            .map(PathBuf::from)
            .unwrap_or(cli);
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            expected.to_string_lossy()
        );
    }

    #[test]
    fn development_run_finds_the_sidecar_that_build_sidecar_writes() {
        let repo = tempfile::tempdir().unwrap();
        let exe_dir = repo.path().join("target/debug");
        std::fs::create_dir_all(&exe_dir).unwrap();
        let triple = "aarch64-apple-darwin";
        assert_eq!(find_sidecar_from(&exe_dir, triple), None);

        // scripts/build-sidecar.sh writes binaries/claude-agent-acp-<triple>.
        let built = repo
            .path()
            .join("binaries/claude-agent-acp-aarch64-apple-darwin");
        std::fs::create_dir_all(built.parent().unwrap()).unwrap();
        std::fs::write(&built, "").unwrap();
        assert_eq!(find_sidecar_from(&exe_dir, triple), Some(built));

        // A bundle's sidecar next to the executable wins.
        let bundled = exe_dir.join("claude-agent-acp");
        std::fs::write(&bundled, "").unwrap();
        assert_eq!(find_sidecar_from(&exe_dir, triple), Some(bundled));
    }

    #[test]
    fn nvm_versions_sort_newest_first_by_number() {
        let mut dirs = ["v10.1.0", "v22.0.0", "v9.11.2", "v22.10.0"].map(PathBuf::from);
        super::sort_newest_first(&mut dirs);
        assert_eq!(
            dirs,
            ["v22.10.0", "v22.0.0", "v10.1.0", "v9.11.2"].map(PathBuf::from)
        );
    }

    fn claude_descriptor() -> &'static crate::types::ProviderDescriptor {
        AgentProvider::ClaudeCode.descriptor()
    }

    #[test]
    fn test_candidate_paths_full_precedence() {
        let home = PathBuf::from("/home/tester");
        let nvm_dirs = vec![PathBuf::from("/home/tester/.nvm/versions/node/v20.0.0")];

        let paths = candidate_paths(
            claude_descriptor(),
            Some("/custom/claude"),
            Some("/env/claude"),
            Some(&home),
            &nvm_dirs,
        );

        let expected: Vec<PathBuf> = [
            "/env/claude",
            "/custom/claude",
            "/opt/homebrew/bin/claude",
            "/usr/local/bin/claude",
            "/home/tester/.claude/local/claude",
            "/home/tester/.local/bin/claude",
            "/home/tester/.bun/bin/claude",
            "/home/tester/.npm-global/bin/claude",
            "/home/tester/.nvm/versions/node/v20.0.0/bin/claude",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();

        assert_eq!(paths, expected);
    }

    #[test]
    fn test_candidate_paths_without_env_override_starts_with_custom() {
        let paths = candidate_paths(claude_descriptor(), Some("/custom/claude"), None, None, &[]);
        assert_eq!(paths[0], PathBuf::from("/custom/claude"));
        assert_eq!(paths[1], PathBuf::from("/opt/homebrew/bin/claude"));
    }

    #[test]
    fn test_candidate_paths_without_custom_or_home_uses_known_paths_only() {
        let paths = candidate_paths(claude_descriptor(), None, None, None, &[]);
        assert_eq!(paths[0], PathBuf::from("/opt/homebrew/bin/claude"));
        assert_eq!(paths.len(), claude_descriptor().known_paths.len());
    }

    #[test]
    fn test_codex_args_pass_model_as_config_override() {
        let args = codex_config_args(Some("gpt-5.5"), None);
        assert_eq!(args, vec!["-c".to_string(), "model=gpt-5.5".to_string()]);
    }

    #[test]
    fn test_codex_args_pass_model_and_effort_as_config_overrides() {
        let args = codex_config_args(Some("gpt-5.5"), Some(ReasoningEffort::XHigh));
        assert_eq!(
            args,
            vec![
                "-c".to_string(),
                "model=gpt-5.5".to_string(),
                "-c".to_string(),
                "model_reasoning_effort=xhigh".to_string(),
            ]
        );
    }

    #[test]
    fn test_codex_args_pass_effort_without_model_as_config_override() {
        let args = codex_config_args(None, Some(ReasoningEffort::Medium));
        assert_eq!(
            args,
            vec![
                "-c".to_string(),
                "model_reasoning_effort=medium".to_string(),
            ]
        );
    }

    #[test]
    fn test_codex_args_empty_without_model_so_adapter_default_applies() {
        assert!(codex_config_args(None, None).is_empty());
    }

    #[test]
    fn test_codex_candidate_paths_target_adapter_binary() {
        let home = PathBuf::from("/home/tester");
        let nvm_dirs = vec![PathBuf::from("/home/tester/.nvm/versions/node/v20.0.0")];

        let paths = candidate_paths(
            AgentProvider::Codex.descriptor(),
            None,
            None,
            Some(&home),
            &nvm_dirs,
        );

        let expected: Vec<PathBuf> = [
            "/opt/homebrew/bin/codex-acp",
            "/usr/local/bin/codex-acp",
            "/home/tester/.bun/bin/codex-acp",
            "/home/tester/.npm-global/bin/codex-acp",
            "/home/tester/.nvm/versions/node/v20.0.0/bin/codex-acp",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();

        assert_eq!(paths, expected);
    }
}
