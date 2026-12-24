//! Platform-conventional locations for configuration and data (XDG on Linux, AppData on Windows).

use std::path::{Path, PathBuf};

use crate::Platform;

/// Directory name of the app (`~/.config/luft`, `~/.local/share/luft` on Linux). Changing it
/// moves the data.
#[cfg(not(windows))]
const APP_NAME: &str = "Luft";

/// Added to the directory names by a development build.
const DEV: &str = "-dev";

/// The app id (`tauri.conf.json`). On Windows the folders carry it, because those are the ones
/// the uninstaller clears when "Delete application data" is ticked.
#[cfg(windows)]
const APP_ID: &str = "io.github.mrgilfy.luft";

#[derive(Clone, Debug)]
pub struct AppPaths {
    config_dir: PathBuf,
    data_dir: PathBuf,
}

impl AppPaths {
    /// Resolves the directories for the current user: XDG on Linux (`~/.config/luft`,
    /// `~/.local/share/luft`), `%APPDATA%\io.github.mrgilfy.luft` and
    /// `%LOCALAPPDATA%\io.github.mrgilfy.luft` on Windows.
    pub fn discover() -> Option<Self> {
        Self::named("")
    }

    /// The directories of a development build: the same places under a name of their own
    /// (`luft-dev`). It may bring a newer database than the installed app can open, so it never
    /// touches that app's games, settings or logins.
    pub fn discover_dev() -> Option<Self> {
        Self::named(DEV)
    }

    #[cfg(not(windows))]
    fn named(suffix: &str) -> Option<Self> {
        let dirs = directories::ProjectDirs::from("io.github", "MrGilfy", &format!("{APP_NAME}{suffix}"))?;
        Some(Self {
            config_dir: dirs.config_dir().to_path_buf(),
            data_dir: dirs.data_local_dir().to_path_buf(),
        })
    }

    #[cfg(windows)]
    fn named(suffix: &str) -> Option<Self> {
        let dirs = directories::BaseDirs::new()?;
        let name = format!("{APP_ID}{suffix}");
        Some(Self {
            config_dir: dirs.config_dir().join(&name),
            data_dir: dirs.data_local_dir().join(&name),
        })
    }

    /// Explicit directories, for tests and portable setups.
    pub fn with_dirs(config_dir: impl Into<PathBuf>, data_dir: impl Into<PathBuf>) -> Self {
        Self {
            config_dir: config_dir.into(),
            data_dir: data_dir.into(),
        }
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config_dir.join("settings.toml")
    }

    /// When the Windows version last asked GitHub for the latest release, and what it found.
    pub fn update_check_file(&self) -> PathBuf {
        self.config_dir.join("update-check.toml")
    }

    /// SQLite database for games and analysis .
    pub fn database_file(&self) -> PathBuf {
        self.data_dir.join("luft.sqlite")
    }

    /// The Lichess puzzle catalogue, a file of its own so it can be removed and fetched
    /// again without touching your data.
    pub fn lichess_puzzles_file(&self) -> PathBuf {
        self.data_dir.join("lichess-puzzles.sqlite")
    }

    /// A catalogue being built; it replaces the old one when complete.
    pub fn lichess_puzzles_building(&self) -> PathBuf {
        self.data_dir.join("lichess-puzzles.sqlite.new")
    }

    /// The Syzygy endgame tables downloaded by the app; a file being downloaded ends in
    /// `.part` until its checksum is right.
    pub fn syzygy_dir(&self) -> PathBuf {
        self.data_dir.join("syzygy")
    }

    /// The Lichess tablebase API's answers for your own positions with 6 or 7 pieces, one
    /// JSON line each, so a position is asked only once.
    pub fn lichess_tablebase_cache(&self) -> PathBuf {
        self.data_dir.join("lichess-tablebase.ndjson")
    }

    /// The opening explorer's tree (zstd-compressed, as downloaded), a file of its own so it
    /// can be removed and fetched again without touching your data.
    pub fn explorer_file(&self) -> PathBuf {
        self.data_dir.join("opening-explorer.bin.zst")
    }

    /// The explorer file while it arrives; it replaces the old one once its checksum is right.
    pub fn explorer_download(&self) -> PathBuf {
        self.data_dir.join("opening-explorer.bin.zst.part")
    }

    /// The description (version, size, SHA-256) the installed explorer file came with.
    pub fn explorer_manifest(&self) -> PathBuf {
        self.data_dir.join("opening-explorer.json")
    }

    /// The downloaded puzzle file while it arrives (deleted after the import).
    pub fn lichess_puzzles_download(&self) -> PathBuf {
        self.data_dir.join("lichess_db_puzzle.csv.zst.part")
    }

    /// Storage of our own interface's WebView (no platform data).
    pub fn ui_webview_data_dir(&self) -> PathBuf {
        self.data_dir.join("ui")
    }

    /// Cookies, storage and cache of one embedded platform. Separate per platform, so the
    /// sessions never mix.
    pub fn webview_data_dir(&self, platform: Platform) -> PathBuf {
        self.data_dir.join("webviews").join(platform.id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webview_dirs_are_separate_per_platform() {
        let paths = AppPaths::with_dirs("/c", "/d");
        assert_eq!(
            paths.webview_data_dir(Platform::Chesscom),
            PathBuf::from("/d/webviews/chesscom")
        );
        assert_ne!(
            paths.webview_data_dir(Platform::Chesscom),
            paths.webview_data_dir(Platform::Lichess)
        );
        assert_eq!(paths.settings_file(), PathBuf::from("/c/settings.toml"));
    }

    #[test]
    fn a_development_build_shares_nothing_with_the_installed_app() {
        let (app, dev) = (AppPaths::discover().expect("home directory"), AppPaths::discover_dev().expect("home directory"));
        for (a, d) in [
            (app.config_dir(), dev.config_dir()),
            (app.data_dir(), dev.data_dir()),
            (&app.settings_file(), &dev.settings_file()),
            (&app.database_file(), &dev.database_file()),
            (&app.webview_data_dir(Platform::Lichess), &dev.webview_data_dir(Platform::Lichess)),
        ] {
            assert_ne!(a, d);
            assert!(!d.starts_with(a) && !a.starts_with(d), "{a:?} {d:?}");
        }
        assert!(dev.data_dir().to_string_lossy().ends_with("luft-dev"), "{:?}", dev.data_dir());
        assert!(dev.config_dir().to_string_lossy().ends_with("luft-dev"), "{:?}", dev.config_dir());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_dirs_use_the_lowercase_app_name() {
        let paths = AppPaths::discover().expect("home directory");
        assert!(paths.config_dir().ends_with("luft"), "{:?}", paths.config_dir());
        assert!(paths.data_dir().ends_with("luft"), "{:?}", paths.data_dir());
    }

    #[cfg(windows)]
    #[test]
    fn windows_dirs_carry_the_app_id() {
        let paths = AppPaths::discover().expect("home directory");
        assert!(paths.config_dir().ends_with("io.github.mrgilfy.luft"), "{:?}", paths.config_dir());
        assert!(paths.config_dir().to_string_lossy().contains("Roaming"), "{:?}", paths.config_dir());
        assert!(paths.data_dir().ends_with("io.github.mrgilfy.luft"), "{:?}", paths.data_dir());
        assert!(paths.data_dir().to_string_lossy().contains("Local"), "{:?}", paths.data_dir());
    }
}
