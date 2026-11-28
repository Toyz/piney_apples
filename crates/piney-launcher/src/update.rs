//! Whether a newer piney-apples is out: one read of GitHub's latest
//! release at start, on a thread of its own, when Settings allows it (on
//! by default). Nothing else is sent; no account, no download, no install:
//! the Library says the version is out and opens its release page, and
//! the player puts the new program where the old one is.

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use semver::Version;

/// The newest published release (GitHub leaves out drafts and pre-releases).
const LATEST: &str = "https://api.github.com/repos/Toyz/piney_apples/releases/latest";
const WAIT: Duration = Duration::from_secs(10);

/// A release newer than this program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// Its page, where the downloads are.
    pub url: String,
}

/// The release GitHub's answer `json` names, when it is newer than
/// `current`; Err when the answer cannot be read.
pub fn newer(current: &str, json: &str) -> Result<Option<Release>, String> {
    let current = Version::parse(current).map_err(|e| format!("this version, {current}: {e}"))?;
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let field = |k: &str| v.get(k).and_then(serde_json::Value::as_str);
    let tag = field("tag_name").ok_or("no tag_name in the answer")?;
    let version = Version::parse(tag.trim_start_matches('v')).map_err(|e| format!("tag {tag}: {e}"))?;
    let flagged = |k: &str| v.get(k).and_then(serde_json::Value::as_bool).unwrap_or(false);
    if flagged("draft") || flagged("prerelease") || version <= current {
        return Ok(None);
    }
    let url = field("html_url").map_or_else(|| format!("{}/tag/{tag}", crate::report::RELEASES), str::to_string);
    Ok(Some(Release { version, url }))
}

/// GitHub's answer for the latest release.
fn fetch() -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(WAIT)
        .user_agent(format!("piney-apples/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())?;
    let answer = client
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?;
    answer.text().map_err(|e| e.to_string())
}

/// The check, started: its one answer comes on the receiver.
pub fn start() -> Receiver<Result<Option<Release>, String>> {
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new().name("update check".into()).spawn(move || {
        let _ = tx.send(fetch().and_then(|json| newer(env!("CARGO_PKG_VERSION"), &json)));
    });
    if let Err(e) = spawned {
        let (tx, rx) = channel();
        let _ = tx.send(Err(e.to_string()));
        return rx;
    }
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, draft: bool, pre: bool) -> String {
        format!(
            r#"{{"tag_name":"{tag}","draft":{draft},"prerelease":{pre},"html_url":"https://github.com/Toyz/piney_apples/releases/tag/{tag}"}}"#
        )
    }

    #[test]
    fn only_a_newer_published_release() {
        let got = newer("0.1.0", &answer("v0.1.1", false, false)).unwrap().unwrap();
        assert_eq!(got.version, Version::new(0, 1, 1));
        assert_eq!(got.url, "https://github.com/Toyz/piney_apples/releases/tag/v0.1.1");
        assert_eq!(newer("0.1.0", &answer("v0.2.0", false, false)).unwrap().unwrap().version, Version::new(0, 2, 0));
        assert_eq!(newer("0.1.0", &answer("v0.1.0", false, false)), Ok(None));
        assert_eq!(newer("0.2.0", &answer("v0.1.9", false, false)), Ok(None));
        assert_eq!(newer("0.1.0", &answer("v0.1.1", true, false)), Ok(None));
        assert_eq!(newer("0.1.0", &answer("v0.1.1", false, true)), Ok(None));
        // A tag without its v, and an answer with no page.
        assert!(newer("0.1.0", &answer("0.1.1", false, false)).unwrap().is_some());
        let bare = newer("0.1.0", r#"{"tag_name":"v0.3.0"}"#).unwrap().unwrap();
        assert_eq!(bare.url, "https://github.com/Toyz/piney_apples/releases/tag/v0.3.0");
    }

    #[test]
    fn an_unreadable_answer_is_an_error() {
        assert!(newer("0.1.0", "not json").is_err());
        assert!(newer("0.1.0", r#"{"message":"API rate limit exceeded"}"#).is_err());
        assert!(newer("0.1.0", &answer("nightly", false, false)).is_err());
    }
}
