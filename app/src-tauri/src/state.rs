use std::sync::{Arc, Mutex};

use luft_core::{AppPaths, Settings, adapter::Http};
use luft_store::Store;

use crate::{analysis::Analysis, endgames::Endgames, explorer::Explorer, insights::MistakeCache, lichess_db::LichessDb, live::Live, play_on::PlayOn, sync::Sync};

/// Shared app state, managed by Tauri.
pub struct AppState {
    pub paths: AppPaths,
    pub settings: Mutex<Settings>,
    /// One HTTP client for all platform requests; it never sends two at once.
    pub http: Arc<dyn Http>,
    /// The UI's connection to the game database (the sync worker and imports open their own).
    /// An error is kept and shown instead of the game list (e.g. a database from a newer app).
    pub store: Mutex<Result<Store, String>>,
    pub sync: Sync,
    /// Live engine of the analysis board.
    pub live: Live,
    /// Playing on from a mistake in the review.
    pub play_on: PlayOn,
    /// Background analysis of games.
    pub analysis: Analysis,
    /// Download and import of the Lichess puzzle database.
    pub lichess_db: LichessDb,
    /// The opening explorer's data and its download.
    pub explorer: Explorer,
    /// The endgame tables and their download.
    pub endgames: Endgames,
    /// Insights: the user's mistakes with their motifs, per analysis.
    pub mistakes: MistakeCache,
}
