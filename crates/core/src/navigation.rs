//! Navigation policy for the embedded platform pages.
//!
//! Decides, from the target URL and the kind of navigation alone (like a browser's address
//! bar, nothing from the page is read), whether a navigation stays in the embedded view or
//! goes to the system browser.
//!
//! Only **link clicks** to foreign sites leave the app. Redirects, form submissions and
//! script navigations always stay, because login flows (Google, Apple, Facebook) and
//! Cloudflare challenges work that way, often across several foreign hosts. Clicks on
//! links inside those login pages stay as well (e.g. "Forgot email?" or a switch to
//! accounts.google.de).

use crate::Platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationKind {
    /// The user clicked a link (also middle-click / "open in new window").
    LinkClick,
    /// Anything else: redirect, form submission, reload, back/forward, script navigation.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Load in the embedded view.
    Stay,
    /// Do not load here; open in the system browser (or mail client for `mailto:`).
    OpenExternally,
    /// Do not load anywhere.
    Block,
}

/// Login providers and bot checks that must work inside the embedded view.
/// Each entry matches the host itself and all subdomains.
const AUTH_AND_CHALLENGE_DOMAINS: &[&str] = &[
    // Apple
    "appleid.apple.com",
    "idmsa.apple.com",
    "account.apple.com",
    "iforgot.apple.com",
    // Facebook
    "facebook.com",
    // Cloudflare challenges
    "challenges.cloudflare.com",
];

/// Google sign-in runs on country domains too (accounts.google.de, accounts.google.co.uk …).
/// After the prefix only a real top-level suffix may follow, so `accounts.google.evil.com`
/// does not count.
fn is_google_auth_host(host: &str) -> bool {
    ["accounts.google.", "consent.google.", "accounts.youtube."]
        .iter()
        .filter_map(|prefix| host.strip_prefix(prefix))
        .any(is_google_tld)
}

/// `com`, a two-letter country code (`de`), or `co.`/`com.` + country code (`co.uk`, `com.br`).
fn is_google_tld(suffix: &str) -> bool {
    let is_cc = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_lowercase());
    suffix == "com"
        || is_cc(suffix)
        || ["co.", "com."]
            .iter()
            .any(|second| suffix.strip_prefix(second).is_some_and(is_cc))
}

fn matches_domain(host: &str, domain: &str) -> bool {
    host == domain
        || host
            .strip_suffix(domain)
            .is_some_and(|rest| rest.ends_with('.'))
}

/// True if the host belongs to the platform or to a login/challenge provider.
pub fn is_allowed_host(platform: Platform, host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    platform
        .own_domains()
        .iter()
        .chain(AUTH_AND_CHALLENGE_DOMAINS)
        .any(|domain| matches_domain(&host, domain))
        || is_google_auth_host(&host)
}

pub fn decide(platform: Platform, kind: NavigationKind, url: &str) -> Decision {
    let scheme = url
        .split_once(':')
        .map(|(scheme, _)| scheme.to_ascii_lowercase())
        .unwrap_or_default();
    match scheme.as_str() {
        "http" | "https" => {}
        // Internal documents a page may create for itself.
        "about" | "data" | "blob" => return Decision::Stay,
        "mailto" if kind == NavigationKind::LinkClick => return Decision::OpenExternally,
        _ => return Decision::Block,
    }
    if kind == NavigationKind::Other {
        return Decision::Stay;
    }
    match host_of(url) {
        Some(host) if is_allowed_host(platform, host) => Decision::Stay,
        Some(_) => Decision::OpenExternally,
        None => Decision::Block,
    }
}

/// Host part of an http(s) URL, without user info and port. Only the host is ever logged.
pub fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = if host.starts_with('[') {
        host.split_inclusive(']').next()?
    } else {
        host.split(':').next()?
    };
    (!host.is_empty()).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::{Decision::*, NavigationKind::*, *};
    use Platform::*;

    #[test]
    fn own_site_stays() {
        assert_eq!(decide(Chesscom, LinkClick, "https://www.chess.com/play/online"), Stay);
        assert_eq!(decide(Chesscom, LinkClick, "https://chess.com/"), Stay);
        assert_eq!(decide(Lichess, LinkClick, "https://lichess.org/@/someone"), Stay);
    }

    #[test]
    fn foreign_link_clicks_open_externally() {
        assert_eq!(decide(Chesscom, LinkClick, "https://www.youtube.com/watch?v=x"), OpenExternally);
        assert_eq!(decide(Lichess, LinkClick, "https://github.com/lichess-org"), OpenExternally);
        // The other platform is foreign, too.
        assert_eq!(decide(Lichess, LinkClick, "https://www.chess.com/"), OpenExternally);
    }

    #[test]
    fn lookalike_domains_are_foreign() {
        assert_eq!(decide(Chesscom, LinkClick, "https://notchess.com/"), OpenExternally);
        assert_eq!(decide(Chesscom, LinkClick, "https://chess.com.evil.example/"), OpenExternally);
        assert_eq!(decide(Lichess, LinkClick, "https://lichess.org.example/"), OpenExternally);
    }

    #[test]
    fn redirects_and_script_navigations_always_stay() {
        // The user's chess.com Google login ran this way.
        assert_eq!(decide(Chesscom, Other, "https://accounts.google.com/o/oauth2/auth?x=1"), Stay);
        assert_eq!(decide(Chesscom, Other, "https://some-sso.example/login"), Stay);
    }

    #[test]
    fn login_and_challenge_pages_stay_on_click() {
        for url in [
            "https://accounts.google.com/signin",
            "https://accounts.google.de/AccountChooser",
            "https://accounts.google.co.uk/",
            "https://consent.google.com/",
            "https://appleid.apple.com/auth/authorize",
            "https://idmsa.apple.com/",
            "https://www.facebook.com/login.php",
            "https://m.facebook.com/",
            "https://challenges.cloudflare.com/cdn-cgi/challenge-platform/h/b",
        ] {
            assert_eq!(decide(Chesscom, LinkClick, url), Stay, "{url}");
            assert_eq!(decide(Lichess, LinkClick, url), Stay, "{url}");
        }
    }

    #[test]
    fn google_lookalikes_do_not_count() {
        assert_eq!(decide(Chesscom, LinkClick, "https://accounts.google."), OpenExternally);
        assert_eq!(decide(Chesscom, LinkClick, "https://accounts.google.evil.com/"), OpenExternally);
        assert_eq!(decide(Chesscom, LinkClick, "https://accounts.google.co.evil/"), OpenExternally);
        assert_eq!(decide(Chesscom, LinkClick, "https://accounts.google.com.br/"), Stay);
        assert_eq!(decide(Chesscom, LinkClick, "https://www.google.com/search?q=x"), OpenExternally);
        assert_eq!(decide(Chesscom, LinkClick, "https://myaccounts.google.com.evil/"), OpenExternally);
    }

    #[test]
    fn schemes() {
        assert_eq!(decide(Lichess, Other, "about:blank"), Stay);
        assert_eq!(decide(Lichess, Other, "blob:https://lichess.org/abc"), Stay);
        assert_eq!(decide(Lichess, LinkClick, "mailto:contact@lichess.org"), OpenExternally);
        assert_eq!(decide(Lichess, Other, "mailto:x@y"), Block);
        assert_eq!(decide(Lichess, LinkClick, "intent://scan"), Block);
        assert_eq!(decide(Lichess, LinkClick, "file:///etc/passwd"), Block);
    }

    #[test]
    fn host_extraction() {
        assert_eq!(host_of("https://www.chess.com/login?code=secret"), Some("www.chess.com"));
        assert_eq!(host_of("https://user:pw@lichess.org:443/x#y"), Some("lichess.org"));
        assert_eq!(host_of("http://[::1]:8080/a"), Some("[::1]"));
        assert_eq!(host_of("about:blank"), None);
        assert!(is_allowed_host(Chesscom, "WWW.CHESS.COM."));
    }
}
