//! Manual update check against the public AnywhereMCP GitHub releases.
use anyhow::{Context, Result, bail};
use reqwest::header::{ACCEPT, USER_AGENT};
use serde_json::{Value, json};
use std::time::Duration;

const RELEASES_URL: &str =
    "https://api.github.com/repos/farrashaykar/AnywhereMCP/releases?per_page=30";

#[derive(Debug, PartialEq, Eq)]
enum Pre {
    Numeric(u64),
    Text(String),
}

#[derive(Debug, PartialEq, Eq)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<Vec<Pre>>,
}

fn parse_version(raw: &str) -> Result<Version> {
    let raw = raw.trim();
    let raw = raw
        .strip_prefix('v')
        .or_else(|| raw.strip_prefix('V'))
        .unwrap_or(raw);
    let raw = raw.split('+').next().unwrap_or(raw);
    let (core, pre) = match raw.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (raw, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    ensure_parts(&parts)?;
    let number = |part: &str| -> Result<u64> {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            bail!("Invalid version tag");
        }
        part.parse::<u64>().context("Invalid version tag")
    };
    let pre = match pre {
        Some(pre) => {
            if pre.is_empty() {
                bail!("Invalid version tag");
            }
            let mut identifiers = Vec::new();
            for item in pre.split('.') {
                if item.is_empty() {
                    bail!("Invalid version tag");
                }
                if item.bytes().all(|byte| byte.is_ascii_digit()) {
                    identifiers.push(Pre::Numeric(
                        item.parse::<u64>().context("Invalid version tag")?,
                    ));
                } else {
                    identifiers.push(Pre::Text(item.to_owned()));
                }
            }
            Some(identifiers)
        }
        None => None,
    };
    Ok(Version {
        major: number(parts[0])?,
        minor: number(parts[1])?,
        patch: number(parts[2])?,
        pre,
    })
}

fn ensure_parts(parts: &[&str]) -> Result<()> {
    if parts.len() != 3 {
        bail!("Invalid version tag");
    }
    Ok(())
}

fn compare(left: &Version, right: &Version) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    left.major
        .cmp(&right.major)
        .then(left.minor.cmp(&right.minor))
        .then(left.patch.cmp(&right.patch))
        .then(match (&left.pre, &right.pre) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(left), Some(right)) => {
                for (a, b) in left.iter().zip(right) {
                    let order = match (a, b) {
                        (Pre::Numeric(a), Pre::Numeric(b)) => a.cmp(b),
                        (Pre::Numeric(_), Pre::Text(_)) => Ordering::Less,
                        (Pre::Text(_), Pre::Numeric(_)) => Ordering::Greater,
                        (Pre::Text(a), Pre::Text(b)) => a.cmp(b),
                    };
                    if order != Ordering::Equal {
                        return order;
                    }
                }
                left.len().cmp(&right.len())
            }
        })
}

struct Release {
    tag: String,
    url: Option<String>,
    name: Option<String>,
    prerelease: bool,
    version: Version,
}

fn pick_latest(releases: &Value) -> Result<Release> {
    let items = releases.as_array().context("Unexpected update response")?;
    let mut latest: Option<Release> = None;
    for item in items {
        if item["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let Some(tag) = item["tag_name"].as_str() else {
            continue;
        };
        let Ok(version) = parse_version(tag) else {
            continue;
        };
        let release = Release {
            tag: tag.to_owned(),
            url: item["html_url"].as_str().map(str::to_owned),
            name: item["name"].as_str().map(str::to_owned),
            prerelease: item["prerelease"].as_bool().unwrap_or(false),
            version,
        };
        if latest.as_ref().is_none_or(|current| {
            compare(&release.version, &current.version) == std::cmp::Ordering::Greater
        }) {
            latest = Some(release);
        }
    }
    latest.context("No published releases found")
}

pub async fn check() -> Result<Value> {
    let current = env!("CARGO_PKG_VERSION");
    let current_version = parse_version(current).context("Invalid current version")?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()?;
    let response = client
        .get(RELEASES_URL)
        .header(USER_AGENT, "AnywhereMCP")
        .header(ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .context("Could not reach the update server. Check your internet connection.")?;
    if !response.status().is_success() {
        bail!(
            "The update server returned HTTP {}.",
            response.status().as_u16()
        );
    }
    let releases: Value = response
        .json()
        .await
        .context("Could not read the update response")?;
    let latest = pick_latest(&releases)?;
    Ok(json!({
        "current": current,
        "latest": latest.tag,
        "update_available": compare(&latest.version, &current_version) == std::cmp::Ordering::Greater,
        "release_url": latest.url,
        "release_name": latest.name,
        "prerelease": latest.prerelease,
        "checked_at": crate::store::now(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compares_release_versions_with_semver_rules() {
        let order =
            |a: &str, b: &str| compare(&parse_version(a).unwrap(), &parse_version(b).unwrap());
        assert_eq!(order("v1.0.2", "1.0.1"), std::cmp::Ordering::Greater);
        assert_eq!(order("1.0.2", "v1.0.2"), std::cmp::Ordering::Equal);
        assert_eq!(order("2.0.0-beta.1", "1.0.2"), std::cmp::Ordering::Greater);
        assert_eq!(
            order("2.0.0-beta.2", "2.0.0-beta.1"),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            order("2.0.0-beta.10", "2.0.0-beta.2"),
            std::cmp::Ordering::Greater
        );
        assert_eq!(order("2.0.0", "2.0.0-beta.9"), std::cmp::Ordering::Greater);
        assert_eq!(order("1.2.3+build", "1.2.3"), std::cmp::Ordering::Equal);
        assert!(parse_version("nightly").is_err());
        assert!(parse_version("1.2").is_err());
    }

    #[test]
    fn picks_highest_published_release_and_ignores_drafts() {
        let releases = json!([
            {"tag_name": "v1.0.2", "html_url": "https://example.test/1.0.2", "draft": false, "prerelease": false},
            {"tag_name": "v2.0.0-beta.2", "html_url": "https://example.test/beta2", "draft": false, "prerelease": true},
            {"tag_name": "v9.9.9", "draft": true, "prerelease": false},
            {"tag_name": "docs-tag", "draft": false, "prerelease": false}
        ]);
        let latest = pick_latest(&releases).unwrap();
        assert_eq!(latest.tag, "v2.0.0-beta.2");
        assert!(latest.prerelease);
        assert_eq!(latest.url.as_deref(), Some("https://example.test/beta2"));
    }
}
