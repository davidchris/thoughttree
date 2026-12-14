//! User-initiated Provider setup. Only the Provider handles credentials.

use std::{
    io,
    path::Path,
    process::{Output, Stdio},
    time::Duration,
};

use async_channel::Sender;
use thoughttree_core::acp::process::{
    adapter_command, find_provider_executable, find_sidecar_path, sibling_codex,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::{Child, Command},
    time::timeout,
};

use crate::{AgentProvider, Desktop};

#[cfg(target_os = "macos")]
mod install;
#[cfg(all(test, target_os = "macos"))]
mod tests;

/// Operations offered by Welcome and Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupAction {
    Install,
    Check,
    SignIn,
}

/// Progress and terminal outcomes for one setup attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupStatus {
    Working(&'static str),
    SignedOut,
    Ready,
    Failed(String),
}

/// Dropping this handle cancels the operation, including its running subprocess.
pub struct SetupJob {
    updates: async_channel::Receiver<SetupStatus>,
    task: tokio::task::JoinHandle<()>,
}

impl SetupJob {
    /// Wait for progress or the final outcome.
    pub async fn next(&self) -> SetupStatus {
        self.updates.recv().await.unwrap_or_else(|_| {
            SetupStatus::Failed("Setup stopped unexpectedly. Please try again.".into())
        })
    }
}

impl Drop for SetupJob {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Desktop {
    /// Start setup independently of the Vault. Opening a Project never requires login.
    pub fn setup_provider(&self, provider: AgentProvider, action: SetupAction) -> SetupJob {
        let custom = self.config().provider_paths.get(&provider).cloned();
        let (progress, updates) = async_channel::unbounded();
        let task = self.runtime().spawn(async move {
            let result = setup(&provider, custom.as_deref(), action, &progress).await;
            let _ = progress.try_send(result.unwrap_or_else(SetupStatus::Failed));
        });
        SetupJob { updates, task }
    }
}

async fn setup(
    provider: &AgentProvider,
    custom: Option<&str>,
    action: SetupAction,
    progress: &Sender<SetupStatus>,
) -> Result<SetupStatus, String> {
    if provider.descriptor().requires_sidecar && find_sidecar_path().is_none() {
        return Err("The Claude adapter is missing. Reinstall ThoughtTree from the DMG.".into());
    }
    let resolve = || find_provider_executable(provider, custom);
    if action == SetupAction::Install && resolve().is_none() {
        #[cfg(target_os = "macos")]
        install::install(provider, progress).await?;
        #[cfg(not(target_os = "macos"))]
        return Err("Automatic installation is available on macOS only.".into());
    }
    let executable = resolve().ok_or("Provider not found. Check the path in Settings.")?;
    let status = connect(
        provider,
        &executable,
        action == SetupAction::SignIn,
        progress,
    )
    .await?;
    if resolve().as_deref() != Some(&executable) {
        return Err("The Provider changed. Check the connection again.".into());
    }
    Ok(status)
}

fn auth_command(provider: &AgentProvider, path: &Path, login: bool) -> Command {
    let mut command = match provider {
        AgentProvider::Codex => {
            // External adapters resolve their own dependency or CODEX_PATH. Only
            // launch the sibling CLI directly when chat also selects it.
            let mut command = match sibling_codex(path) {
                Some(cli) if std::env::var_os("CODEX_PATH").is_none() => adapter_command(&cli),
                _ => {
                    let mut adapter = adapter_command(path);
                    adapter.arg("cli");
                    adapter
                }
            };
            command.arg("login");
            if !login {
                command.arg("status");
            }
            command
        }
        AgentProvider::ClaudeCode => {
            let mut command = adapter_command(path);
            command.args(["auth", if login { "login" } else { "status" }]);
            command
        }
    };
    #[cfg(unix)]
    command.process_group(0);
    command.stdin(Stdio::null()).kill_on_drop(true);
    command
}

// An external adapter can launch another CLI for login or status. Keep the
// group leader unreaped until its output is drained so its ID cannot be reused.
struct AuthChild(Child);

#[cfg(unix)]
impl Drop for AuthChild {
    fn drop(&mut self) {
        use rustix::process::{kill_process_group, Pid, Signal};
        // Tokio clears the ID after a successful wait. Only interrupt pending work.
        if let Some(id) = self
            .0
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .and_then(Pid::from_raw)
        {
            let _ = kill_process_group(id, Signal::KILL);
        }
    }
}

async fn run_auth(provider: &AgentProvider, path: &Path, login: bool) -> io::Result<Output> {
    async fn drain(pipe: Option<impl AsyncRead + Unpin>) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            pipe.read_to_end(&mut bytes).await?;
        }
        Ok(bytes)
    }

    // Login may print a private URL. Only capture output from status checks.
    let stream = || if login { Stdio::null() } else { Stdio::piped() };
    let mut child = AuthChild(
        auth_command(provider, path, login)
            .stdout(stream())
            .stderr(stream())
            .spawn()?,
    );
    let (stdout, stderr) =
        futures::future::try_join(drain(child.0.stdout.take()), drain(child.0.stderr.take()))
            .await?;
    let status = child.0.wait().await?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

async fn signed_in(provider: &AgentProvider, path: &Path) -> Result<bool, String> {
    let output = timeout(Duration::from_secs(15), run_auth(provider, path, false))
        .await
        .map_err(|_| "Account check timed out. Check the executable in Settings.")?
        .map_err(|_| "Could not start the Provider. Check the executable in Settings.")?;
    // A legacy adapter might exit successfully on EOF without supporting 'cli'.
    let contains = |text: &str| {
        [&output.stdout, &output.stderr].iter().any(|bytes| {
            String::from_utf8_lossy(bytes)
                .lines()
                .any(|line| line.starts_with(text))
        })
    };
    match (provider, output.status.code()) {
        (AgentProvider::Codex, Some(0)) if contains("Logged in") => Ok(true),
        (AgentProvider::Codex, Some(1)) if contains("Not logged in") => Ok(false),
        (AgentProvider::ClaudeCode, Some(0)) => Ok(true),
        (AgentProvider::ClaudeCode, Some(1)) => Ok(false),
        _ => Err(
            "Could not check the account. Check the Provider version and path in Settings.".into(),
        ),
    }
}

async fn connect(
    provider: &AgentProvider,
    path: &Path,
    login: bool,
    progress: &Sender<SetupStatus>,
) -> Result<SetupStatus, String> {
    let _ = progress.try_send(SetupStatus::Working("Checking account…"));
    if signed_in(provider, path).await? {
        return Ok(SetupStatus::Ready);
    }
    if !login {
        return Ok(SetupStatus::SignedOut);
    }
    let _ = progress.try_send(SetupStatus::Working("Complete sign-in in your browser…"));
    let login_result = timeout(Duration::from_secs(300), run_auth(provider, path, true))
        .await
        .map_err(|_| "Sign-in timed out. Try again.")?
        .map_err(|_| "Could not start sign-in. Check the Provider in Settings.")?;
    if !login_result.status.success() || !signed_in(provider, path).await? {
        return Err("Sign-in did not finish. Check your browser and try again.".into());
    }
    Ok(SetupStatus::Ready)
}
