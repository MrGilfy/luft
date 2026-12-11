//! The update hint of the Windows version: whether GitHub's latest release of Luft is newer
//! than this one, checked at most once a day. Nothing is downloaded or installed; the hint links
//! to the release page. The Flatpak and the Linux packages leave updates to their package
//! manager and never check.

use std::{
    cmp::Ordering,
    fs, io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

/// GitHub's latest release of Luft: never a draft or a prerelease.
pub const LATEST_RELEASE_API: &str = "https://api.github.com/repos/MrGilfy/luft/releases/latest";
/// Where a release's page lives; the hint opens nothing else.
const RELEASES_PAGE: &str = "https://github.com/MrGilfy/luft/releases";
/// At most one check in this many seconds.
pub const CHECK_EVERY_S: i64 = 24 * 60 * 60;

/// A release version: three numbers, as in `0.2.0` or the tag `v0.2.0`. Anything else, such as
/// a prerelease suffix, is no version for the hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u64, u64, u64);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
        let mut parts = text.split('.');
        let mut next = || -> Option<u64> {
            let part = parts.next()?;
            // Plain digits only: no sign, no suffix, no leading zeros beyond a single 0.
            if part.is_empty() || part.len() > 9 || !part.bytes().all(|b| b.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
                return None;
            }
            part.parse().ok()
        };
        let version = Self(next()?, next()?, next()?);
        parts.next().is_none().then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// The newer version a release tag names, if it is newer than `current`.
pub fn newer(tag: &str, current: &str) -> Option<Version> {
    let (latest, current) = (Version::parse(tag)?, Version::parse(current)?);
    (latest.cmp(&current) == Ordering::Greater).then_some(latest)
}

/// Whether a check is due: never checked, a day since the last one, or a last check in the
/// future (the clock was turned back), which would otherwise block checks until that day.
pub fn due(last_check: Option<i64>, now: i64) -> bool {
    match last_check {
        None => true,
        Some(last) => now < last || now - last >= CHECK_EVERY_S,
    }
}

/// The page of a release, built from its version: never an address from the answer.
pub fn release_page(version: Version) -> String {
    format!("{RELEASES_PAGE}/tag/v{version}")
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// What the last check found, kept between starts (`update-check.toml` in the config folder):
/// when it ran and the latest release's tag, so the hint shows on every start of that day.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckState {
    /// Seconds since 1970 (UTC) of the last answer or failure.
    pub checked_at: Option<i64>,
    /// The latest release's tag as GitHub named it, if there was one.
    pub latest: Option<String>,
}

impl CheckState {
    /// A missing or broken file is a state without a check.
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = toml::to_string(self).map_err(io::Error::other)?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number_not_by_text() {
        assert_eq!(newer("v0.2.0", "0.1.0"), Some(Version(0, 2, 0)));
        assert_eq!(newer("0.10.0", "0.9.3"), Some(Version(0, 10, 0)));
        assert_eq!(newer("1.0.0", "0.99.99"), Some(Version(1, 0, 0)));
        assert_eq!(newer("0.1.1", "0.1.0"), Some(Version(0, 1, 1)));
        assert_eq!(newer("v0.1.0", "0.1.0"), None);
        assert_eq!(newer("0.0.9", "0.1.0"), None);
        assert_eq!(newer("0.9.0", "0.10.0"), None);
    }

    #[test]
    fn only_plain_release_versions_count() {
        for tag in ["", "v", "0.2", "0.2.0.1", "0.2.0-beta.1", "0.2.0+build", "latest", "v 0.2.0", "-1.0.0", "01.0.0", "0.2.x", "99999999999.0.0"] {
            assert_eq!(Version::parse(tag), None, "{tag}");
        }
        assert_eq!(Version::parse(" V1.2.3 "), Some(Version(1, 2, 3)));
        assert_eq!(newer("0.2.0", "not a version"), None);
        assert_eq!(Version(0, 2, 0).to_string(), "0.2.0");
    }

    #[test]
    fn a_check_is_due_once_a_day() {
        let day = CHECK_EVERY_S;
        let last = 1_765_400_000;
        assert!(due(None, last));
        assert!(!due(Some(last), last));
        assert!(!due(Some(last), last + day - 1));
        assert!(due(Some(last), last + day));
        assert!(due(Some(last), last + 3 * day));
        // The clock was turned back: check, rather than wait until the stored day comes again.
        assert!(due(Some(last), last - 60));
    }

    #[test]
    fn the_release_page_comes_from_the_version() {
        assert_eq!(release_page(Version(0, 2, 0)), "https://github.com/MrGilfy/luft/releases/tag/v0.2.0");
    }

    #[test]
    fn the_check_state_survives_a_restart_and_a_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/update-check.toml");
        assert_eq!(CheckState::load(&path), CheckState::default());
        let state = CheckState { checked_at: Some(1_765_400_000), latest: Some("v0.2.0".into()) };
        state.save(&path).unwrap();
        assert_eq!(CheckState::load(&path), state);
        fs::write(&path, "checked_at = \"yesterday\"").unwrap();
        assert_eq!(CheckState::load(&path), CheckState::default());
    }
}
