//! New versions of Orbit Reader: the latest release on GitHub. Only the
//! public release list is read; nothing about the reader is sent.

use crate::trouble::{Code, Trouble};
use serde_json::Value;

pub mod windows;

/// Where the releases are published.
pub const REPOSITORY: &str = "a0gzy/Orbit-Reader";

/// The page with all releases, for "open GitHub".
pub fn releases_page() -> String {
    format!("https://github.com/{REPOSITORY}/releases")
}

/// A release newer than the running app.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// Version without the "v" of the tag, e.g. "0.4.0".
    pub version: String,
    /// Page of the release on GitHub.
    pub url: String,
    /// What changed, as written in the release (may be empty).
    pub notes: String,
}

/// "v1.2.3", "1.2" or "1.2.3-beta" as numbers; None when it is no version.
fn numbers(version: &str) -> Option<Vec<u64>> {
    let core = version.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['-', '+']).next()?;
    let parts: Option<Vec<u64>> = core.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|p| !p.is_empty())
}

/// Whether `candidate` is a later version than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (Some(mut a), Some(mut b)) = (numbers(candidate), numbers(current)) else {
        return false;
    };
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a > b
}

/// Reads the reply of the GitHub API for the latest release.
pub fn parse_latest(body: &str, current: &str) -> Result<Option<Release>, Trouble> {
    let strange = || Trouble::new(Code::GithubStrange);
    let value: Value = serde_json::from_str(body).map_err(|e| strange().because(e))?;
    let tag = value["tag_name"].as_str().ok_or_else(|| strange().because("no version in it"))?;
    if value["draft"] == true || value["prerelease"] == true || !is_newer(tag, current) {
        return Ok(None);
    }
    Ok(Some(Release {
        version: tag.trim_start_matches(['v', 'V']).to_owned(),
        url: value["html_url"].as_str().map(str::to_owned).unwrap_or_else(releases_page),
        notes: plain_notes(value["body"].as_str().unwrap_or("")),
    }))
}

/// Release notes without Markdown marks and the generated changelog link,
/// for a plain text label.
fn plain_notes(body: &str) -> String {
    body.lines()
        .filter(|line| !line.contains("Full Changelog"))
        .map(|line| {
            line.trim_start_matches('#')
                .trim()
                .replace("**", "")
                .replace('`', "")
                .trim_start_matches("* ")
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

/// The latest release on GitHub when it is newer than `current`, else None.
pub fn check(current: &str) -> Result<Option<Release>, Trouble> {
    let offline = |e| Trouble::new(Code::GithubOffline).because(crate::http::cause(e));
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("OrbitReader-update-check")
        .build()
        .map_err(|e| e.to_string())?;
    let reply = client
        .get(format!("https://api.github.com/repos/{REPOSITORY}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(offline)?;
    if reply.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !reply.status().is_success() {
        return Err(Trouble::new(Code::GithubRefused).with("status", reply.status().as_u16()));
    }
    let body = reply.text().map_err(offline)?;
    parse_latest(&body, current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_numbers() {
        assert!(is_newer("v0.4.0", "0.3.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0", "0.99.0"));
        assert!(!is_newer("v0.3.0", "0.3.0"));
        assert!(!is_newer("0.3", "0.3.0"));
        assert!(!is_newer("0.2.9", "0.3.0"));
        assert!(!is_newer("nightly", "0.3.0"));
    }

    #[test]
    fn latest_release_is_read() {
        let body = r###"{"tag_name":"v0.4.0","html_url":"https://github.com/a0gzy/Orbit-Reader/releases/tag/v0.4.0","body":"## Fixes\n**Full Changelog**: https://x","draft":false,"prerelease":false}"###;
        let found = parse_latest(body, "0.3.0").unwrap().unwrap();
        assert_eq!(found.version, "0.4.0");
        assert!(found.url.ends_with("/v0.4.0"));
        assert_eq!(found.notes, "Fixes");
        assert_eq!(parse_latest(body, "0.4.0").unwrap(), None);
        let pre = body.replace("\"prerelease\":false", "\"prerelease\":true");
        assert_eq!(parse_latest(&pre, "0.3.0").unwrap(), None);
        assert!(["{}", "<html>"].iter().all(|body| parse_latest(body, "0.3.0").unwrap_err().code == Code::GithubStrange));
    }
}
