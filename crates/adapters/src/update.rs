//! The Windows version's daily question to GitHub's documented REST API: which release of Luft
//! is the latest (`GET /repos/{owner}/{repo}/releases/latest`, which never returns a draft or a
//! prerelease). One request, a short timeout, no data besides the User-Agent.

use std::time::Duration;

use serde::Deserialize;

use crate::http::tls;

/// Only the app's name and version.
const USER_AGENT: &str = concat!("Luft/", env!("CARGO_PKG_VERSION"));
/// The answer is a few kB; more is not a release.
const MAX_BODY: u64 = 1024 * 1024;

/// Why a check found nothing. Only for the log, which names the host and nothing else.
#[derive(Debug, PartialEq, Eq)]
pub enum CheckError {
    /// No answer: no network, a timeout, TLS.
    NoAnswer,
    /// An HTTP status other than 200 and 404, or an answer that is no release.
    Status(u16),
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// The latest release's tag, `None` when there is none (404: no release yet, or the repository
/// is not public).
pub fn latest_release(api: &str) -> Result<Option<String>, CheckError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls())
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent
        .get(api)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|_| CheckError::NoAnswer)?;
    let status = response.status().as_u16();
    let body = if status == 200 {
        response.body_mut().with_config().limit(MAX_BODY).read_to_string().map_err(|_| CheckError::NoAnswer)?
    } else {
        String::new()
    };
    tag_from(status, &body)
}

/// Reads GitHub's answer.
fn tag_from(status: u16, body: &str) -> Result<Option<String>, CheckError> {
    match status {
        200 => {
            let release: Release = serde_json::from_str(body).map_err(|_| CheckError::Status(status))?;
            Ok((!release.draft && !release.prerelease).then_some(release.tag_name))
        }
        404 => Ok(None),
        _ => Err(CheckError::Status(status)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_tag_of_a_release() {
        let body = r#"{"tag_name":"v0.2.0","name":"Luft 0.2.0","draft":false,"prerelease":false,"html_url":"https://example.org/"}"#;
        assert_eq!(tag_from(200, body), Ok(Some("v0.2.0".into())));
    }

    #[test]
    fn no_release_drafts_and_prereleases_are_nothing() {
        assert_eq!(tag_from(404, r#"{"message":"Not Found"}"#), Ok(None));
        assert_eq!(tag_from(200, r#"{"tag_name":"v0.3.0","draft":true}"#), Ok(None));
        assert_eq!(tag_from(200, r#"{"tag_name":"v0.3.0-rc1","prerelease":true}"#), Ok(None));
    }

    #[test]
    fn other_answers_are_errors() {
        assert_eq!(tag_from(403, ""), Err(CheckError::Status(403)));
        assert_eq!(tag_from(200, "<html>"), Err(CheckError::Status(200)));
        assert_eq!(tag_from(200, r#"{"name":"no tag"}"#), Err(CheckError::Status(200)));
    }

    #[test]
    fn the_user_agent_is_only_name_and_version() {
        assert_eq!(USER_AGENT, format!("Luft/{}", env!("CARGO_PKG_VERSION")));
    }
}
