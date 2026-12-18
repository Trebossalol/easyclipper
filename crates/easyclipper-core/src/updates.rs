//! GitHub Releases update check (lightweight; no auto-download).

use serde::Deserialize;
use thiserror::Error;
use tracing::info;

/// Crate / app version embedded at compile time.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Default public repo for release checks.
pub const DEFAULT_RELEASES_REPO: &str = "Trebossalol/easyclipper";

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("update check failed: {0}")]
    Message(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCheckResult {
    pub current: String,
    pub latest: Option<String>,
    pub html_url: Option<String>,
    pub update_available: bool,
    pub note: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Compare local [`APP_VERSION`] to the latest GitHub Release tag.
///
/// Network failures become a soft `update_available: false` result with a note
/// (UI can show “Prüfung fehlgeschlagen” without blocking startup).
pub async fn check_github_releases(repo: &str) -> UpdateCheckResult {
    match fetch_latest(repo).await {
        Ok(release) => {
            let latest = strip_v(&release.tag_name);
            let current = APP_VERSION.to_string();
            let update_available = is_newer(&latest, &current);
            info!(
                current = %current,
                latest = %latest,
                update_available,
                "GitHub Releases check"
            );
            UpdateCheckResult {
                current: current.clone(),
                latest: Some(latest.clone()),
                html_url: Some(release.html_url),
                update_available,
                note: if update_available {
                    format!("Update verfügbar: {latest} (aktuell {current})")
                } else {
                    format!("Aktuell ({current})")
                },
            }
        }
        Err(err) => UpdateCheckResult {
            current: APP_VERSION.to_string(),
            latest: None,
            html_url: None,
            update_available: false,
            note: format!("Update-Prüfung fehlgeschlagen: {err}"),
        },
    }
}

async fn fetch_latest(repo: &str) -> Result<GhRelease, UpdateError> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let client = reqwest::Client::builder()
        .user_agent(format!("easyclipper/{APP_VERSION}"))
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| UpdateError::Message(e.to_string()))?;
    let response = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| UpdateError::Message(e.to_string()))?;
    if !response.status().is_success() {
        return Err(UpdateError::Message(format!(
            "HTTP {}",
            response.status()
        )));
    }
    let release: GhRelease = response
        .json()
        .await
        .map_err(|e| UpdateError::Message(e.to_string()))?;
    if release.draft || release.prerelease {
        return Err(UpdateError::Message(
            "latest release is draft/prerelease".into(),
        ));
    }
    Ok(release)
}

fn strip_v(tag: &str) -> String {
    tag.trim()
        .trim_start_matches(['v', 'V'])
        .to_string()
}

/// Semver-ish compare: `a` newer than `b` when major/minor/patch tuples differ upward.
pub fn is_newer(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

fn parse_semver(raw: &str) -> (u64, u64, u64) {
    let cleaned = strip_v(raw);
    let mut parts = cleaned.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|s| {
            let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse().ok()
        })
        .unwrap_or(0);
    (major, minor, patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_compare() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
    }
}
