//! Stage verified upstream components privately, then publish the pair in one rename.
use std::{
    fs::{self, File},
    io,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Stdio,
    time::Duration,
};

use async_channel::Sender;
use sha2::{Digest, Sha256};
use thoughttree_core::acp::process::managed_provider_directory;
use tokio::{process::Command, time::timeout};

use super::{AgentProvider, SetupStatus};

struct Download {
    url: &'static str,
    sha256: &'static str,
}

const ADAPTER: Download = Download {
    url: "https://registry.npmjs.org/@agentclientprotocol/codex-acp/-/codex-acp-2.14.1.tgz",
    sha256: "405dabd67d753b37ebff047ec634ba8df9e603d2549351498d0557d32a42be1e",
};

#[cfg(target_arch = "aarch64")]
const BUN: Download = Download {
    url: "https://registry.npmjs.org/@oven/bun-darwin-aarch64/-/bun-darwin-aarch64-1.4.1.tgz",
    sha256: "2df30c775e9c77870b89d5a4a8d8db42557c2918c192d56f37b987717388d7d9",
};
#[cfg(target_arch = "x86_64")]
const BUN: Download = Download {
    url: "https://registry.npmjs.org/@oven/bun-darwin-x64/-/bun-darwin-x64-1.4.1.tgz",
    sha256: "01b6d400cc95abb79a6e0c6d49851c59a4274fa5f1505b1208c1a37221225a4c",
};

#[cfg(target_arch = "aarch64")]
const CODEX: Download = Download {
    url: "https://github.com/openai/codex/releases/download/rust-v0.177.3/codex-aarch64-apple-darwin.tar.gz",
    sha256: "f6b0aa9a547a3e51c160103e7bc75d5070842e8986d9b134b52d25ee4b70ba34",
};
#[cfg(target_arch = "x86_64")]
const CODEX: Download = Download {
    url: "https://github.com/openai/codex/releases/download/rust-v0.177.3/codex-x86_64-apple-darwin.tar.gz",
    sha256: "01a5ec94887b2ae908799de10a68f9f7e5555e725a970e7b255f3eb74adcbef4",
};

#[cfg(target_arch = "aarch64")]
const CLAUDE: Download = Download {
    url: "https://downloads.claude.ai/claude-code-releases/2.1.332/darwin-arm64/claude",
    sha256: "5b8214f8f082f3187420b27b4063b9b4f4d9412cd66ea436d6d1966ad582700f",
};
#[cfg(target_arch = "x86_64")]
const CLAUDE: Download = Download {
    url: "https://downloads.claude.ai/claude-code-releases/2.1.332/darwin-x64/claude",
    sha256: "3ceb285194091d45b150561ac5d58ab5a58cddcdc6d086f883039a652c037cfa",
};

pub(super) async fn install(
    provider: &AgentProvider,
    progress: &Sender<SetupStatus>,
) -> Result<(), String> {
    let home = dirs::home_dir().ok_or("Cannot find your home folder.")?;
    let target = managed_provider_directory(&home, provider);
    let parent = target.parent().ok_or("Invalid installation folder.")?;
    let disk = |e: io::Error| format!("Cannot prepare the installation folder. {e}");
    fs::create_dir_all(parent).map_err(disk)?;
    let temp = tempfile::tempdir_in(parent).map_err(disk)?;
    let stage = temp.path().join("install");
    fs::create_dir(&stage).map_err(disk)?;
    match provider {
        AgentProvider::Codex => {
            let _ = progress.try_send(SetupStatus::Working("Downloading Codex…"));
            let member = format!("codex-{}-apple-darwin", std::env::consts::ARCH);
            CODEX
                .extract(temp.path(), &member, &stage.join("codex"))
                .await?;
            let _ = progress.try_send(SetupStatus::Working("Preparing the Codex adapter…"));
            ADAPTER
                .extract(
                    temp.path(),
                    "package/dist/index.js",
                    &temp.path().join("adapter.mjs"),
                )
                .await?;
            let bun = temp.path().join("bun");
            BUN.extract(temp.path(), "package/bin/bun", &bun).await?;
            // No package manager, project configuration or code from the Vault.
            run(
                Command::new(bun)
                    .env_clear()
                    .env("HOME", temp.path())
                    .env("PATH", "/usr/bin:/bin")
                    .current_dir(temp.path())
                    .args([
                        "build",
                        "adapter.mjs",
                        "--compile",
                        "--no-compile-autoload-dotenv",
                        "--no-compile-autoload-bunfig",
                        "--outfile",
                        "install/codex-acp",
                    ])
                    .stdout(Stdio::null()),
                "build the Codex adapter",
            )
            .await?;
        }
        AgentProvider::ClaudeCode => {
            let _ = progress.try_send(SetupStatus::Working("Downloading Claude Code…"));
            CLAUDE.download(&stage.join("claude")).await?;
        }
    }
    activate(&stage, &target, provider)
        .map_err(|e| format!("Cannot install {}. {e}", provider.display_name()))
}

pub(super) fn activate(stage: &Path, target: &Path, provider: &AgentProvider) -> io::Result<()> {
    for entry in [provider.descriptor().executable_name]
        .into_iter()
        .chain((provider == &AgentProvider::Codex).then_some("codex"))
    {
        let path = stage.join(entry);
        let info = path.symlink_metadata()?;
        if !info.is_file() || info.len() == 0 {
            return Err(io::Error::other("Incomplete Provider download."));
        }
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    fs::rename(stage, target)
}

impl Download {
    async fn download(&self, to: &Path) -> Result<(), String> {
        run(
            Command::new("/usr/bin/curl")
                .args([
                    "-q",
                    "--fail",
                    "--silent",
                    "--location",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "--max-redirs",
                    "5",
                    "--connect-timeout",
                    "15",
                    "--max-filesize",
                    "500000000",
                    "--output",
                ])
                .arg(to)
                .arg(self.url)
                .stdout(Stdio::null()),
            "download the Provider. Check your connection and retry",
        )
        .await?;
        let path = to.to_owned();
        let digest = self.sha256;
        tokio::task::spawn_blocking(move || verify(&path, digest))
            .await
            .map_err(|_| "Download verification stopped.")?
            .map_err(|e| format!("Download verification failed. {e}"))
    }

    async fn extract(&self, dir: &Path, member: &str, to: &Path) -> Result<(), String> {
        let archive = dir.join("download.tgz");
        self.download(&archive).await?;
        let file = File::create_new(to).map_err(|e| e.to_string())?;
        // Stream only the named member. Archive entries cannot choose destination paths.
        run(
            Command::new("/usr/bin/tar")
                .arg("-xOf")
                .arg(archive)
                .arg(member)
                .stdout(file),
            "unpack the Provider",
        )
        .await?;
        fs::set_permissions(to, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())
    }
}

pub(super) fn verify(path: &Path, expected: &str) -> io::Result<()> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hash)?;
    if format!("{:x}", hash.finalize()) != expected {
        return Err(io::Error::other(
            "Checksum mismatch. Nothing was installed.",
        ));
    }
    Ok(())
}

async fn run(command: &mut Command, action: &str) -> Result<(), String> {
    let result = timeout(
        Duration::from_secs(600),
        command
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status(),
    )
    .await;
    match result {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(Err(e)) => Err(format!("Could not {action}. {e}")),
        Ok(Ok(_)) => Err(format!("Could not {action}.")),
        Err(_) => Err("Installation timed out. Check your connection and try again.".into()),
    }
}
