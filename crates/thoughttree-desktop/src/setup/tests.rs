use super::*;
use std::{fs, os::unix::fs::PermissionsExt};

fn executable(path: &Path, script: &str) {
    fs::write(path, format!("#!/bin/sh\n{script}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn cancelling_setup_stops_the_login_spawned_by_an_external_adapter() {
    use tokio::{io::AsyncReadExt, net::UnixListener};

    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let adapter = dir.path().join("codex-acp");
    // Only the nested login owns the socket. Killing the adapter alone leaves it open.
    executable(
        &adapter,
        r#"
case "$*" in
  "cli login status") echo "Not logged in" >&2; exit 1 ;;
  "cli login") /usr/bin/nc -d -U "$0.sock" & wait ;;
  *) exit 2 ;;
esac"#,
    );
    fs::write(
        dir.path().join("config.json"),
        serde_json::json!({"provider_paths":{"codex":adapter}}).to_string(),
    )
    .unwrap();
    let (desktop, _) = Desktop::open(dir.path().to_owned()).unwrap();
    desktop.runtime().block_on(async {
        let listener = UnixListener::bind(adapter.with_extension("sock")).unwrap();
        let job = desktop.setup_provider(AgentProvider::Codex, SetupAction::SignIn);
        let (mut login, _) = timeout(Duration::from_secs(5), listener.accept())
            .await
            .expect("the nested login must start")
            .unwrap();
        drop(job);
        let count = timeout(Duration::from_secs(3), login.read(&mut [0]))
            .await
            .expect("the nested login survived cancellation")
            .unwrap();
        assert_eq!(count, 0, "the login socket must close");
    });
}

#[test]
fn login_checks_before_and_after_browser_and_never_relays_private_output() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = dir.path().join("codex-acp");
    executable(
        &adapter,
        r#"
case "$*" in
  "cli login status") test -f "$0.signed-in" && { echo "Logged in using ChatGPT" >&2; exit 0; }
                      echo "Not logged in" >&2
                      exit 1 ;;
  "cli login") test ! -f "$0.signed-in" && touch "$0.signed-in" ;;
  *) exit 2 ;;
esac"#,
    );
    let (progress, _) = async_channel::unbounded();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let provider = AgentProvider::Codex;
        assert_eq!(
            connect(&provider, &adapter, false, &progress)
                .await
                .unwrap(),
            SetupStatus::SignedOut
        );
        assert!(!adapter.with_extension("signed-in").exists());
        assert_eq!(
            connect(&provider, &adapter, true, &progress).await.unwrap(),
            SetupStatus::Ready
        );
        assert_eq!(
            connect(&provider, &adapter, true, &progress).await.unwrap(),
            SetupStatus::Ready
        );
        executable(&adapter, "echo private-account-data >&2; exit 2");
        let err = connect(&provider, &adapter, true, &progress)
            .await
            .unwrap_err();
        assert!(!err.contains("private-account-data"));
        executable(
            &adapter,
            r#"if test "$*" = "auth status"; then exit 1; fi
exit 0"#,
        );
        assert!(
            connect(&AgentProvider::ClaudeCode, &adapter, true, &progress)
                .await
                .is_err()
        );
    });
}

#[test]
fn corrupted_downloads_never_replace_a_working_install_and_retry_is_possible() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("codex");
    let source = root.path().join("download");
    let sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    fs::write(&source, b"ab").unwrap();
    assert!(install::verify(&source, sha).is_err());
    fs::write(&source, b"abc").unwrap();
    install::verify(&source, sha).unwrap();

    let staged = root.path().join("staged");
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("codex-acp"), b"new").unwrap();
    assert!(install::activate(&staged, &target, &AgentProvider::Codex).is_err());
    assert!(!target.exists());
    fs::write(staged.join("codex"), b"cli").unwrap();
    install::activate(&staged, &target, &AgentProvider::Codex).unwrap();
    assert_eq!(fs::read(target.join("codex-acp")).unwrap(), b"new");
    fs::create_dir(&staged).unwrap();
    fs::write(staged.join("codex-acp"), b"another").unwrap();
    fs::write(staged.join("codex"), b"cli").unwrap();
    assert!(install::activate(&staged, &target, &AgentProvider::Codex).is_err());
    assert_eq!(fs::read(target.join("codex-acp")).unwrap(), b"new");
}
