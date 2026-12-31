//! Download only the exact Windows asset published for the selected release.
//! Neither a cached release page nor a URL in preferences is an install source.
use super::{is_newer, REPOSITORY};
use reqwest::{blocking::Client, redirect::Policy, Url};
use serde_json::Value;
use std::{io::Read, time::Duration};

const MAX_EXE: u64 = 160 * 1024 * 1024;
const MAX_METADATA: u64 = 2 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Network,
    Release,
    Integrity,
    Cancelled,
}

#[derive(Debug)]
struct Asset {
    url: String,
    size: u64,
    digest: String,
}

fn asset(body: &[u8], current: &str, version: &str) -> Result<Asset, Failure> {
    let data: Value = serde_json::from_slice(body).map_err(|_| Failure::Release)?;
    if version.split('.').count() != 3
        || !version.split('.').all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
        || !is_newer(version, current)
        || data["tag_name"] != format!("v{version}")
        || data["draft"] != false
        || data["prerelease"] != false
    {
        return Err(Failure::Release);
    }
    let name = format!("OrbitReader-{version}.exe");
    let url = format!("https://github.com/{REPOSITORY}/releases/download/v{version}/{name}");
    let mut files = data["assets"].as_array().ok_or(Failure::Release)?.iter().filter(|a| a["name"] == name);
    let file = files.next().ok_or(Failure::Release)?;
    let digest = file["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")).ok_or(Failure::Integrity)?;
    let size = file["size"].as_u64().ok_or(Failure::Release)?;
    if files.next().is_some()
        || file["browser_download_url"] != url
        || !(1..=MAX_EXE).contains(&size)
        || digest.len() != 64
        || !digest.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(Failure::Integrity);
    }
    Ok(Asset { url, size, digest: digest.to_ascii_lowercase() })
}

fn delivery(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(url.host_str(), Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com"))
}

fn checked(mut input: impl Read, file: &Asset, mut progress: impl FnMut(u64, u64) -> bool) -> Result<Vec<u8>, Failure> {
    let mut bytes = Vec::with_capacity(file.size as usize);
    let mut buf = [0; 65536];
    loop {
        if !progress(bytes.len() as u64, file.size) {
            return Err(Failure::Cancelled);
        }
        let n = input.read(&mut buf).map_err(|_| Failure::Network)?;
        if n == 0 {
            break;
        }
        if (bytes.len() + n) as u64 > file.size {
            return Err(Failure::Integrity);
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    if bytes.len() as u64 != file.size || !bytes.starts_with(b"MZ") || crate::books::digest(&bytes) != file.digest {
        return Err(Failure::Integrity);
    }
    Ok(bytes)
}

/// Re-check the latest stable version on GitHub immediately before downloading.
/// A newer release appearing since the notification requires a fresh check.
pub fn download(current: &str, version: &str, mut progress: impl FnMut(u64, u64) -> bool) -> Result<Vec<u8>, Failure> {
    let client = Client::builder()
        .user_agent("OrbitReader-update")
        .https_only(true)
        .timeout(Duration::from_secs(180))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() <= 2 && delivery(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|_| Failure::Network)?;
    let metadata = client
        .get(format!("https://api.github.com/repos/{REPOSITORY}/releases/latest"))
        .timeout(Duration::from_secs(20))
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|_| Failure::Network)?;
    if metadata.status() != 200 || metadata.url().host_str() != Some("api.github.com") {
        return Err(Failure::Release);
    }
    let mut body = Vec::new();
    metadata.take(MAX_METADATA + 1).read_to_end(&mut body).map_err(|_| Failure::Network)?;
    if body.len() as u64 > MAX_METADATA {
        return Err(Failure::Release);
    }
    let file = asset(&body, current, version)?;
    if !progress(0, file.size) {
        return Err(Failure::Cancelled);
    }
    let response = client.get(&file.url).send().map_err(|_| Failure::Network)?;
    if response.status() != 200 || response.content_length().is_some_and(|len| len != file.size) {
        return Err(Failure::Integrity);
    }
    checked(response, &file, progress)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release() -> Value {
        json!({
            "tag_name":"v1.2.3","draft":false,"prerelease":false,
            "assets":[{"name":"OrbitReader-1.2.3.apk"}, {
                "name":"OrbitReader-1.2.3.exe","size":4,
                "browser_download_url":format!("https://github.com/{REPOSITORY}/releases/download/v1.2.3/OrbitReader-1.2.3.exe"),
                "digest":format!("sha256:{}", crate::books::digest(b"MZok"))
            }]
        })
    }

    #[test]
    fn only_a_verified_complete_download_is_returned() {
        let file = asset(release().to_string().as_bytes(), "1.2.2", "1.2.3").unwrap();
        assert_eq!(checked(&b"MZok"[..], &file, |_, _| true).unwrap(), b"MZok");
        for input in ["MZ", "MZno", "MZok!"] {
            assert_eq!(checked(input.as_bytes(), &file, |_, _| true), Err(Failure::Integrity));
        }
        assert_eq!(checked(&b"MZok"[..], &file, |_, _| false), Err(Failure::Cancelled));
    }

    #[test]
    fn reject_other_releases_untrusted_hosts_and_missing_hashes() {
        let parse = |v: Value| asset(v.to_string().as_bytes(), "1.2.2", "1.2.3");
        for key in ["draft", "prerelease"] {
            let mut v = release();
            v[key] = true.into();
            assert!(parse(v).is_err());
        }
        for key in ["name", "digest", "browser_download_url", "size"] {
            let mut v = release();
            v["assets"][1][key] = Value::Null;
            assert!(parse(v).is_err());
        }
        assert!(asset(release().to_string().as_bytes(), "1.2.3", "1.2.3").is_err());
        assert!(asset(release().to_string().as_bytes(), "1.2.2", "1.2.4").is_err());
        assert!(delivery(&Url::parse("https://release-assets.githubusercontent.com/a?signature=1").unwrap()));
        for url in [
            "http://objects.githubusercontent.com",
            "https://objects.githubusercontent.com.invalid",
            "https://localhost",
        ] {
            assert!(!delivery(&Url::parse(url).unwrap()));
        }
    }

    #[test]
    #[ignore = "fetches the latest public Windows release into memory"]
    fn live_download_without_installing() {
        let release = super::super::check("0.0.0").unwrap().unwrap();
        download("0.0.0", &release.version, |_, _| true).unwrap();
    }
}
