//! User-initiated release checks. Never execute a downloaded app from release metadata.

use std::time::Duration;

use semver::Version;
use serde_json::Value;

#[derive(Default)]
pub(crate) enum UpdateCheck {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Version),
    Failed(&'static str),
}

impl UpdateCheck {
    pub(crate) fn check() -> Self {
        let response =
            ureq::get("https://api.github.com/repos/davidchris/thoughttree/releases/latest")
                .header(
                    "User-Agent",
                    concat!("ThoughtTree/", env!("CARGO_PKG_VERSION")),
                )
                .config()
                .https_only(true)
                .timeout_global(Some(Duration::from_secs(15)))
                .build()
                .call()
                .and_then(|mut response| {
                    response
                        .body_mut()
                        .with_config()
                        .limit(1024 * 1024)
                        .read_to_vec()
                });
        let Ok(body) = response else {
            return Self::Failed("Could not reach GitHub. Try again later.");
        };
        let Ok(release) = serde_json::from_slice(&body) else {
            return Self::Failed("Could not read the latest release.");
        };
        let current =
            Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo validates the version");
        match available(&release, &current, std::env::consts::ARCH) {
            Ok(Some(version)) => Self::Available(version),
            Ok(None) => Self::Current,
            Err(message) => Self::Failed(message),
        }
    }
}

fn available(
    release: &Value,
    current: &Version,
    arch: &str,
) -> Result<Option<Version>, &'static str> {
    let version = release["tag_name"]
        .as_str()
        .and_then(|tag| tag.strip_prefix('v'))
        .and_then(|value| Version::parse(value).ok())
        .ok_or("Could not read the release version.")?;
    if version <= *current || !version.pre.is_empty() {
        return Ok(None);
    }
    let assets = release["assets"]
        .as_array()
        .ok_or("Missing release files.")?;
    if ![arch, "universal"].iter().any(|target| {
        let name = format!("ThoughtTree_{version}_{target}.dmg");
        assets.iter().any(|asset| asset["name"] == name)
    }) {
        return Err("The latest release has no compatible Mac download.");
    }
    Ok(Some(version))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_newer_compatible_release_is_offered() {
        let version = Version::new(0, 9, 0);
        let release =
            json!({"tag_name":"v0.10.0", "assets":[{"name":"ThoughtTree_0.10.0_aarch64.dmg"}]});
        assert_eq!(
            available(&release, &version, "aarch64").unwrap(),
            Some(Version::new(0, 10, 0))
        );
        assert!(available(&release, &version, "x86_64").is_err());
        let universal =
            json!({"tag_name":"v0.10.0", "assets":[{"name":"ThoughtTree_0.10.0_universal.dmg"}]});
        assert_eq!(
            available(&universal, &version, "x86_64").unwrap(),
            Some(Version::new(0, 10, 0))
        );
        assert_eq!(
            available(&universal, &Version::new(0, 10, 0), "aarch64").unwrap(),
            None
        );
        assert_eq!(
            available(&universal, &Version::new(1, 0, 0), "aarch64").unwrap(),
            None
        );
        assert!(available(&json!({"tag_name":"invalid"}), &version, "aarch64").is_err());
    }
}
