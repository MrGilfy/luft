//! The chess platforms the app connects to.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Chesscom,
    Lichess,
}

impl Platform {
    pub const ALL: [Platform; 2] = [Platform::Chesscom, Platform::Lichess];

    /// Stable identifier, used for directory names and settings keys.
    pub fn id(self) -> &'static str {
        match self {
            Platform::Chesscom => "chesscom",
            Platform::Lichess => "lichess",
        }
    }

    /// Start page of the embedded site.
    pub fn home_url(self) -> &'static str {
        match self {
            Platform::Chesscom => "https://www.chess.com/",
            Platform::Lichess => "https://lichess.org/",
        }
    }

    /// Hosts that belong to the platform itself (the host or any subdomain of it).
    pub fn own_domains(self) -> &'static [&'static str] {
        match self {
            Platform::Chesscom => &["chess.com"],
            Platform::Lichess => &["lichess.org"],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Platform;

    #[test]
    fn ids_are_stable() {
        assert_eq!(Platform::Chesscom.id(), "chesscom");
        assert_eq!(Platform::Lichess.id(), "lichess");
    }
}
