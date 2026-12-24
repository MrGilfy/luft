//! User settings, stored as TOML in the config directory.
//!
//! Unknown or missing fields fall back to defaults, so older and newer settings files keep
//! loading. A broken file is reported, not silently overwritten.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Platform, adapter::validate_username};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// The screen the app opens on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartScreen {
    #[default]
    PlayChesscom,
    PlayLichess,
    /// The screen (and play platform) open when the app was last closed.
    Last,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    pub theme: Theme,
    pub start: StartScreen,
    /// Root font size in px. The whole UI scales with it.
    pub font_size: u8,
    /// Show keyboard shortcut hints on buttons.
    pub keyboard_hints: bool,
}

impl UiSettings {
    pub const MIN_FONT_SIZE: u8 = 13;
    pub const MAX_FONT_SIZE: u8 = 20;
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            start: StartScreen::PlayChesscom,
            font_size: 15,
            keyboard_hints: true,
        }
    }
}

/// Sounds while stepping through moves in the review and analysis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundSettings {
    pub enabled: bool,
    /// 0 to 100.
    pub volume: u8,
}

impl SoundSettings {
    pub const MAX_VOLUME: u8 = 100;
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self { enabled: true, volume: 70 }
    }
}

/// Linked accounts. Both optional; only public data is used, no passwords are stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    /// chess.com username, as the platform spells it.
    pub chesscom: Option<String>,
    /// Lichess username, as the platform spells it.
    pub lichess: Option<String>,
}

impl Accounts {
    pub fn get(&self, platform: Platform) -> Option<&str> {
        match platform {
            Platform::Chesscom => self.chesscom.as_deref(),
            Platform::Lichess => self.lichess.as_deref(),
        }
    }

    pub fn set(&mut self, platform: Platform, username: Option<String>) {
        match platform {
            Platform::Chesscom => self.chesscom = username,
            Platform::Lichess => self.lichess = username,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineSettings {
    /// Engine chosen by the user. `None`: search automatically (Linux: system package).
    pub path: Option<PathBuf>,
    /// CPU threads the engine may use in total.
    pub threads: u32,
    /// Hash table size in MB.
    pub hash_mb: u32,
}

/// Logical CPUs of this computer, at least 1: the most engine threads and analysis processes
/// the settings allow. (The interface asks the backend: WebKit reports at most 8.)
pub fn cores() -> u32 {
    std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
}

impl EngineSettings {
    pub const MAX_THREADS: u32 = 1024;
    pub const MIN_HASH_MB: u32 = 16;
    pub const MAX_HASH_MB: u32 = 65536;

    /// All cores but one, so the interface stays responsive during analysis.
    pub fn default_threads() -> u32 {
        cores().saturating_sub(1).max(1)
    }
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self { path: None, threads: Self::default_threads(), hash_mb: 256 }
    }
}

/// How deep the background analysis searches: nodes per position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Depth {
    /// 0.5 M nodes.
    Fast,
    /// 1 M nodes.
    #[default]
    Standard,
    /// 2 M nodes.
    Deep,
}

impl Depth {
    pub fn nodes(self) -> u64 {
        match self {
            Depth::Fast => 500_000,
            Depth::Standard => 1_000_000,
            Depth::Deep => 2_000_000,
        }
    }
}

/// Limits of the move classes in expected points lost (Excellent, Good, Inaccuracy, Mistake).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClassLimits {
    pub excellent: f64,
    pub good: f64,
    pub inaccuracy: f64,
    pub mistake: f64,
}

impl Default for ClassLimits {
    fn default() -> Self {
        Self { excellent: 0.02, good: 0.05, inaccuracy: 0.10, mistake: 0.20 }
    }
}

/// Which games the background analysis takes on its own. A game opened in the review is
/// always analyzed, first, whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoAnalyze {
    /// Only games the user opens.
    Off,
    /// The games added by the latest sync, at most the newest [`AutoAnalyze::NEW_GAMES`].
    #[default]
    New,
    /// Every game without a current analysis, at low priority (for insights and puzzles from
    /// the user's own games).
    All,
}

impl AutoAnalyze {
    pub const NEW_GAMES: u32 = 20;
}

/// Background analysis of games.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnalysisSettings {
    pub auto: AutoAnalyze,
    /// Engine processes for the background analysis, each with one thread and low priority.
    pub processes: u32,
    pub depth: Depth,
    pub limits: ClassLimits,
    /// Nodes per solver move of the puzzle check.
    pub puzzle_nodes: u64,
}

impl AnalysisSettings {
    pub const MAX_PROCESSES: u32 = 256;
    pub const DEFAULT_PUZZLE_NODES: u64 = 8_000_000;
    pub const MIN_PUZZLE_NODES: u64 = 1_000_000;
    pub const MAX_PUZZLE_NODES: u64 = 64_000_000;

    /// About half the cores, so the computer stays usable while games are analysed.
    pub fn default_processes() -> u32 {
        (cores() / 2).max(1)
    }
}

impl Default for AnalysisSettings {
    fn default() -> Self {
        Self {
            auto: AutoAnalyze::New,
            processes: Self::default_processes(),
            depth: Depth::Standard,
            limits: ClassLimits::default(),
            puzzle_nodes: Self::DEFAULT_PUZZLE_NODES,
        }
    }
}

/// Game import.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportSettings {
    /// Sync the linked accounts when the app starts (if the last sync is older than an hour).
    pub sync_on_start: bool,
    /// The user's names in PGN files (besides the linked usernames), to tell which side they
    /// played.
    pub my_names: Vec<String>,
}

impl ImportSettings {
    pub const MAX_NAMES: usize = 20;
    pub const MAX_NAME_LEN: usize = 100;
}

impl Default for ImportSettings {
    fn default() -> Self {
        Self { sync_on_start: true, my_names: Vec::new() }
    }
}

/// Endgame practice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EndgameSettings {
    /// A folder with Syzygy tables you already have (another chess program's, or a 6-piece set),
    /// read along with the tables the app downloads.
    pub folder: Option<PathBuf>,
    /// Ask the Lichess tablebase API about your own positions with 6 or 7 pieces that no local
    /// table has (only these, only when turned on). Off by default.
    pub lichess_api: bool,
}

/// The Puzzles screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PuzzleSettings {
    /// Puzzles from your games come back at 1, 3, 7, 21 and 60 days. Off: each is shown once
    /// (the schedule is still kept, so turning it on again picks it up). Lichess puzzles are
    /// always shown once.
    pub repeat_own: bool,
}

impl Default for PuzzleSettings {
    fn default() -> Self {
        Self { repeat_own: true }
    }
}

/// The Openings screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpeningSettings {
    /// After a learned line, play on for 5 moves against Stockfish (the switch
    /// lives in Settings). On by default.
    pub play_on: bool,
    /// The explorer's rating band: asked once the first time the explorer has data to show,
    /// changed in the explorer and in Settings → Openings. `None` until then.
    pub explorer_band: Option<crate::explorer::Band>,
    /// The explorer's time control (rapid until changed).
    pub explorer_speed: crate::explorer::Speed,
}

impl Default for OpeningSettings {
    fn default() -> Self {
        Self { play_on: true, explorer_band: None, explorer_speed: crate::explorer::Speed::Rapid }
    }
}

/// Who speaks in the review's explanations: the plain standard tone ("No coach") or a coach.
/// The facts are the same; only the words change.
///
/// The `Default` is what a settings file without the key means: the standard tone, as before
/// there were coaches, so an existing installation never changes its voice silently.
/// A new installation starts with Burl ([`Settings::load`] without a file).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Voice {
    #[default]
    Standard,
    /// Burl, the grumpy old park player.
    Burl,
    /// Mila, the patient coach for beginners.
    Mila,
}

/// When the review shows the engine's best move instead of a move of the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BestMove {
    /// Hidden until asked for ("Show best move", B), so you can think first.
    #[default]
    Click,
    /// Shown at once, as before.
    Now,
}

/// The Game Review.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewSettings {
    /// Chosen on the welcome screen and in Settings → Review.
    pub voice: Voice,
    /// Settings → Review, "Best move".
    pub best_move: BestMove,
}

/// The update hint (Windows only; the Flatpak and the Linux packages leave updates to their
/// package manager).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSettings {
    /// Ask GitHub once a day whether a newer version is out. `None` until the user has answered
    /// the question on the welcome screen (or set the switch in Settings): nothing is asked
    /// before that.
    pub check: Option<bool>,
    /// The version whose hint was closed: it stays hidden until a newer one is out.
    pub dismissed: Option<String>,
}

impl UpdateSettings {
    /// Whether the user agreed to the daily check.
    pub fn on(&self) -> bool {
        self.check == Some(true)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The first-start setup was finished or skipped.
    pub onboarded: bool,
    pub ui: UiSettings,
    pub accounts: Accounts,
    pub engine: EngineSettings,
    pub import: ImportSettings,
    pub analysis: AnalysisSettings,
    pub sound: SoundSettings,
    pub puzzles: PuzzleSettings,
    pub endgames: EndgameSettings,
    pub openings: OpeningSettings,
    pub review: ReviewSettings,
    pub updates: UpdateSettings,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("could not read or write the settings file: {0}")]
    Io(#[from] io::Error),
    #[error("the settings file is not valid: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("could not serialize the settings: {0}")]
    Serialize(#[from] toml::ser::Error),
}

impl Settings {
    /// Loads the settings; a missing file yields the defaults.
    pub fn load(path: &Path) -> Result<Self, SettingsError> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(toml::from_str::<Settings>(&text)?.sanitized()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::fresh()),
            Err(err) => Err(err.into()),
        }
    }

    /// The settings of a new installation: the defaults, with Burl as the coach. (A file that
    /// lacks the coach keeps the standard tone, see [`Voice`].)
    pub fn fresh() -> Self {
        Self { review: ReviewSettings { voice: Voice::Burl, ..ReviewSettings::default() }, ..Self::default() }
    }

    /// Writes the settings atomically (temp file + rename), creating the directory if needed.
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(&self.clone().sanitized())?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Clamps values into their valid ranges.
    pub fn sanitized(mut self) -> Self {
        self.ui.font_size = self
            .ui
            .font_size
            .clamp(UiSettings::MIN_FONT_SIZE, UiSettings::MAX_FONT_SIZE);
        // Never more than this computer has, also for a value saved on another one.
        self.engine.threads = self.engine.threads.clamp(1, cores().min(EngineSettings::MAX_THREADS));
        self.engine.hash_mb = self
            .engine
            .hash_mb
            .clamp(EngineSettings::MIN_HASH_MB, EngineSettings::MAX_HASH_MB);
        if self.engine.path.as_ref().is_some_and(|p| p.as_os_str().is_empty()) {
            self.engine.path = None;
        }
        if self.endgames.folder.as_ref().is_some_and(|p| p.as_os_str().is_empty()) {
            self.endgames.folder = None;
        }
        self.analysis.processes = self.analysis.processes.clamp(1, cores().min(AnalysisSettings::MAX_PROCESSES));
        self.sound.volume = self.sound.volume.min(SoundSettings::MAX_VOLUME);
        self.analysis.puzzle_nodes = self.analysis.puzzle_nodes.clamp(AnalysisSettings::MIN_PUZZLE_NODES, AnalysisSettings::MAX_PUZZLE_NODES);
        // Limits stay in order and within 0..1, so every loss has exactly one class.
        let l = &mut self.analysis.limits;
        l.excellent = l.excellent.clamp(0.0, 0.5);
        l.good = l.good.clamp(l.excellent, 0.6);
        l.inaccuracy = l.inaccuracy.clamp(l.good, 0.8);
        l.mistake = l.mistake.clamp(l.inaccuracy, 0.95);
        let mut names: Vec<String> = Vec::new();
        for name in self.import.my_names.iter().map(|n| n.trim()) {
            let fits = !name.is_empty() && name.chars().count() <= ImportSettings::MAX_NAME_LEN;
            if fits && !names.iter().any(|n| n.eq_ignore_ascii_case(name)) && names.len() < ImportSettings::MAX_NAMES {
                names.push(name.to_owned());
            }
        }
        self.import.my_names = names;
        self.updates.dismissed = self.updates.dismissed.as_deref().and_then(crate::update::Version::parse).map(|v| v.to_string());
        // A hand-edited file must not smuggle anything but a plain username into API URLs.
        for platform in Platform::ALL {
            let name = self.accounts.get(platform).and_then(|n| validate_username(n).ok()).map(str::to_owned);
            self.accounts.set(platform, name);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_volume_is_clamped_and_missing_sound_settings_default() {
        let s: Settings = toml::from_str("[sound]\nvolume = 250\n").unwrap();
        assert_eq!(s.sanitized().sound, SoundSettings { enabled: true, volume: 100 });
        let s: Settings = toml::from_str("[ui]\ntheme = \"dark\"\n").unwrap();
        assert_eq!(s.sound, SoundSettings::default());
    }

    #[test]
    fn a_file_without_a_coach_keeps_the_standard_tone_and_a_new_installation_gets_burl() {
        // An existing file that never chose: no silent switch.
        let s: Settings = toml::from_str("[ui]\ntheme = \"dark\"\n").unwrap();
        assert_eq!(s.review.voice, Voice::Standard);
        for (id, voice) in [("burl", Voice::Burl), ("mila", Voice::Mila), ("standard", Voice::Standard)] {
            let s: Settings = toml::from_str(&format!("[review]\nvoice = \"{id}\"\n")).unwrap();
            assert_eq!(s.review.voice, voice);
            assert!(toml::to_string(&s).unwrap().contains(&format!("voice = \"{id}\"")));
        }
    }

    #[test]
    fn the_best_move_waits_for_a_click_unless_set_otherwise() {
        let s: Settings = toml::from_str("[review]\nvoice = \"mila\"\n").unwrap();
        assert_eq!(s.review.best_move, BestMove::Click);
        let s: Settings = toml::from_str("[review]\nbest_move = \"now\"\n").unwrap();
        assert_eq!(s.review.best_move, BestMove::Now);
        assert!(toml::to_string(&s).unwrap().contains("best_move = \"now\""));
    }

    #[test]
    fn own_puzzles_repeat_unless_turned_off() {
        let s: Settings = toml::from_str("[ui]\ntheme = \"dark\"\n").unwrap();
        assert!(s.puzzles.repeat_own);
        let s: Settings = toml::from_str("[puzzles]\nrepeat_own = false\n").unwrap();
        assert!(!s.puzzles.repeat_own);
    }

    #[test]
    fn updates_are_only_checked_after_consent_and_a_closed_hint_names_a_version() {
        let s: Settings = toml::from_str("[ui]\ntheme = \"dark\"\n").unwrap();
        assert_eq!(s.updates, UpdateSettings { check: None, dismissed: None });
        assert!(!s.updates.on());
        assert!(!toml::to_string(&s.updates).unwrap().contains("check"));
        let s: Settings = toml::from_str("[updates]\ncheck = true\n").unwrap();
        assert!(s.updates.on());
        let s: Settings = toml::from_str("[updates]\ncheck = false\ndismissed = \"v0.2.0\"\n").unwrap();
        let s = s.sanitized();
        assert_eq!(s.updates.check, Some(false));
        assert!(!s.updates.on());
        assert_eq!(s.updates.dismissed.as_deref(), Some("0.2.0"));
        let s: Settings = toml::from_str("[updates]\ndismissed = \"soon\"\n").unwrap();
        assert_eq!(s.sanitized().updates.dismissed, None);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load(&dir.path().join("settings.toml")).unwrap();
        assert_eq!(s, Settings::fresh());
        // A new installation starts with Burl as the coach.
        assert_eq!(s.review.voice, Voice::Burl);
    }

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/settings.toml");
        let mut s = Settings::default();
        s.ui.theme = Theme::Light;
        s.ui.font_size = 17;
        s.ui.keyboard_hints = false;
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
    }

    #[test]
    fn partial_and_unknown_fields_are_tolerated() {
        let s: Settings = toml::from_str("[ui]\ntheme = \"dark\"\nfuture_option = 1\n").unwrap();
        assert_eq!(s.ui.theme, Theme::Dark);
        assert_eq!(s.ui.font_size, 15);
    }

    #[test]
    fn font_size_is_clamped() {
        let s: Settings = toml::from_str("[ui]\nfont_size = 99\n").unwrap();
        assert_eq!(s.sanitized().ui.font_size, UiSettings::MAX_FONT_SIZE);
    }

    #[test]
    fn accounts_and_engine_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let mut s = Settings { onboarded: true, ..Settings::default() };
        s.accounts.set(Platform::Lichess, Some("DrNykterstein".into()));
        s.engine.path = Some(PathBuf::from("/usr/bin/stockfish"));
        s.engine.threads = cores().min(3);
        s.engine.hash_mb = 512;
        s.save(&path).unwrap();
        let loaded = Settings::load(&path).unwrap();
        assert_eq!(loaded, s);
        assert_eq!(loaded.accounts.get(Platform::Chesscom), None);
    }

    #[test]
    fn settings_from_before_accounts_still_load() {
        // Checkpoint 1 files only had [ui]; everything else falls back to defaults.
        let s: Settings = toml::from_str("[ui]\ntheme = \"light\"\nfont_size = 16\nkeyboard_hints = true\n").unwrap();
        assert!(!s.onboarded);
        assert_eq!(s.accounts, Accounts::default());
        assert_eq!(s.engine.path, None);
        assert!(s.engine.threads >= 1);
    }

    #[test]
    fn engine_values_and_usernames_are_sanitized() {
        let s: Settings = toml::from_str(
            "[engine]\npath = \"\"\nthreads = 0\nhash_mb = 1\n[accounts]\nchesscom = \"../../x\"\nlichess = \" Name \"\n",
        )
        .unwrap();
        let s = s.sanitized();
        assert_eq!(s.engine.path, None);
        assert_eq!(s.engine.threads, 1);
        assert_eq!(s.engine.hash_mb, EngineSettings::MIN_HASH_MB);
        assert_eq!(s.accounts.chesscom, None);
        assert_eq!(s.accounts.lichess.as_deref(), Some("Name"));
    }

    #[test]
    fn auto_analyze_defaults_to_new_games() {
        assert_eq!(Settings::default().analysis.auto, AutoAnalyze::New);
        let s: Settings = toml::from_str("[analysis]\nauto = \"all\"\n").unwrap();
        assert_eq!(s.analysis.auto, AutoAnalyze::All);
    }

    #[test]
    fn analysis_processes_default_to_half_the_cores() {
        assert_eq!(Settings::default().analysis.processes, (cores() / 2).max(1));
        let s: Settings = toml::from_str("[analysis]\nprocesses = 0\n").unwrap();
        assert_eq!(s.sanitized().analysis.processes, 1);
    }

    #[test]
    fn threads_and_processes_stay_within_the_cores() {
        // A value saved on a bigger computer, or typed into the file.
        let s: Settings = toml::from_str("[engine]\nthreads = 4096\n[analysis]\nprocesses = 4096\n").unwrap();
        let s = s.sanitized();
        assert_eq!(s.engine.threads, cores().min(EngineSettings::MAX_THREADS));
        assert_eq!(s.analysis.processes, cores().min(AnalysisSettings::MAX_PROCESSES));
    }

    #[test]
    fn class_limits_stay_in_order() {
        let s: Settings = toml::from_str("[analysis.limits]\nexcellent = 0.3\ngood = 0.1\ninaccuracy = 2.0\nmistake = 0.0\n").unwrap();
        let l = s.sanitized().analysis.limits;
        assert!(l.excellent <= l.good && l.good <= l.inaccuracy && l.inaccuracy <= l.mistake, "{l:?}");
        assert_eq!(Settings::default().analysis.depth.nodes(), 1_000_000);
    }

    #[test]
    fn import_settings() {
        let s = Settings::default();
        assert!(s.import.sync_on_start, "on by default");
        let s: Settings = toml::from_str("[import]\nmy_names = [\" Me \", \"me\", \"\", \"Other\"]\n").unwrap();
        let s = s.sanitized();
        assert_eq!(s.import.my_names, ["Me", "Other"]);
        assert!(s.import.sync_on_start);
    }

    #[test]
    fn broken_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "[ui\n").unwrap();
        assert!(matches!(Settings::load(&path), Err(SettingsError::Parse(_))));
    }
}
