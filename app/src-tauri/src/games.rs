//! Commands for the game list and the import. Database work runs off the main thread.

use std::path::PathBuf;

use luft_core::{
    Platform,
    explain::{MoveFacts, explain_game, idea::{GameIdeas, review_ideas}},
    game::Source,
};
use luft_store::{CoachPast, Cursor, GameDetail, GameFilter, GamePage, InsightOptions, RatingLine, SaidLines, Store, StoredReview, Summary};
use tauri::{AppHandle, Manager, State};

use crate::{
    analysis::AnalysisStatus,
    import::{self, ImportReport, Inspection},
    live::LiveCommand,
    play,
    state::AppState,
    sync::{self, SyncStatus},
};

type CmdResult<T> = Result<T, String>;

/// Runs `f` with the UI's database connection on a blocking thread.
async fn with_store<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&Store) -> luft_store::Result<T> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let guard = state.store.lock().map_err(|e| e.to_string())?;
        let store = guard.as_ref().map_err(Clone::clone)?;
        f(store).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn games_list(app: AppHandle, filter: GameFilter, after: Option<Cursor>, limit: u32) -> CmdResult<GamePage> {
    with_store(app, move |store| store.list_games(&filter, after, limit)).await
}

#[tauri::command]
pub async fn games_summary(app: AppHandle, filter: GameFilter) -> CmdResult<Summary> {
    with_store(app, move |store| store.summary(&filter)).await
}

/// The rating line above the game list: every rating pool within the filter's platforms and
/// time controls, played most lately first.
#[tauri::command]
pub async fn games_rating_lines(app: AppHandle, filter: GameFilter) -> CmdResult<Vec<RatingLine>> {
    with_store(app, move |store| store.rating_lines(&filter)).await
}

/// What the game list's filters offer: the sources and time classes there are games for.
#[tauri::command]
pub async fn games_options(app: AppHandle) -> CmdResult<InsightOptions> {
    with_store(app, move |store| store.filter_options(false)).await
}

#[tauri::command]
pub async fn game_detail(app: AppHandle, id: i64) -> CmdResult<Option<GameDetail>> {
    with_store(app, move |store| store.game_detail(id)).await
}

/// Loads the game's page in the play view of its platform; returns the platform so the UI
/// can switch to it.
#[tauri::command]
pub async fn game_open(app: AppHandle, id: i64) -> CmdResult<Platform> {
    let detail = with_store(app.clone(), move |store| store.game_detail(id)).await?.ok_or("no such game")?;
    let platform = match Source::from_id(&detail.game.source) {
        Some(Source::Chesscom) => Platform::Chesscom,
        Some(Source::Lichess) => Platform::Lichess,
        _ => return Err("the game has no page on a platform".into()),
    };
    let url = detail.game.url.ok_or("the game has no page on a platform")?;
    play::on_main(&app, move || play::load(platform, url));
    Ok(platform)
}

#[tauri::command]
pub fn sync_start(app: AppHandle, only_stale: bool) -> bool {
    sync::start(&app, only_stale)
}

#[tauri::command]
pub fn sync_cancel(state: State<'_, AppState>) {
    state.sync.cancel();
}

#[tauri::command]
pub fn sync_status(state: State<'_, AppState>) -> SyncStatus {
    state.sync.status()
}

#[tauri::command]
pub async fn pgn_inspect(app: AppHandle, paths: Vec<PathBuf>) -> CmdResult<Inspection> {
    tauri::async_runtime::spawn_blocking(move || import::inspect(&app, paths)).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pgn_import(
    app: AppHandle,
    paths: Vec<PathBuf>,
    my_name: Option<String>,
    remember: bool,
) -> CmdResult<ImportReport> {
    tauri::async_runtime::spawn_blocking(move || import::import(&app, paths, my_name, remember))
        .await
        .map_err(|e| e.to_string())?
}

/// Starts the live engine on a position of the analysis board (stops any running search).
/// `fen`: start position (`None` = standard), `moves`: UCI moves played from it.
#[tauri::command]
pub fn live_analyse(
    app: AppHandle,
    state: State<'_, AppState>,
    id: u64,
    fen: Option<String>,
    moves: Vec<String>,
    multipv: u32,
    chess960: bool,
) -> CmdResult<()> {
    let valid = |m: &String| (4..=5).contains(&m.len()) && m.bytes().all(|b| b.is_ascii_alphanumeric());
    if !moves.iter().all(valid) || fen.as_deref().is_some_and(|f| !luft_core::pgn::is_valid_fen(f)) {
        return Err("invalid position".into());
    }
    state.live.send(&app, LiveCommand::Analyse { id, fen, moves, multipv, chess960 });
    Ok(())
}

#[tauri::command]
pub fn live_stop(app: AppHandle, state: State<'_, AppState>) {
    state.live.stop(&app);
}

/// The review of a game: the current analysis, or `outdated` (`None` if it was never analyzed).
#[tauri::command]
pub async fn game_review(app: AppHandle, id: i64) -> CmdResult<Option<StoredReview>> {
    with_store(app, move |store| store.load_review(id)).await
}

/// The explanations of a game's inaccuracies, mistakes, misses and blunders (both players),
/// computed from the stored analysis on each call (nothing is stored). Empty without a
/// current analysis.
#[tauri::command]
pub async fn explain_moves(app: AppHandle, id: i64) -> CmdResult<Vec<MoveFacts>> {
    with_store(app, move |store| {
        let (Some(detail), Some(stored)) = (store.game_detail(id)?, store.load_review(id)?) else { return Ok(Vec::new()) };
        let Some(review) = stored.review.as_ref() else { return Ok(Vec::new()) };
        let moves: Vec<String> = detail.moves.iter().map(|m| m.uci.clone()).collect();
        Ok(explain_game(detail.initial_fen.as_deref(), detail.game.variant == "chess960", &moves, review, &stored.lines))
    })
    .await
}

/// What each move of an analysed game does, and after a mistake what the best move instead and
/// the other side's best reply would do: the review's coach says it in words.
#[tauri::command]
pub async fn move_ideas(app: AppHandle, id: i64) -> CmdResult<Vec<GameIdeas>> {
    with_store(app, move |store| {
        let (Some(detail), Some(stored)) = (store.game_detail(id)?, store.load_review(id)?) else { return Ok(Vec::new()) };
        let Some(review) = stored.review.as_ref() else { return Ok(Vec::new()) };
        if detail.game.variant == "chess960" {
            return Ok(Vec::new());
        }
        let moves: Vec<String> = detail.moves.iter().map(|m| m.uci.clone()).collect();
        Ok(review_ideas(detail.initial_fen.as_deref(), &moves, review, &stored.lines))
    })
    .await
}

/// What a coach said before: in this game, and when last in the others.
#[tauri::command]
pub async fn coach_past(app: AppHandle, id: i64, coach: String) -> CmdResult<CoachPast> {
    with_store(app, move |store| store.coach_past(id, &coach)).await
}

/// Keeps which of its lines a coach says at which move of a game.
#[tauri::command]
pub async fn coach_remember(app: AppHandle, id: i64, coach: String, said: SaidLines) -> CmdResult<()> {
    with_store(app, move |store| store.remember_coach_lines(id, &coach, &said)).await
}

#[tauri::command]
pub fn analysis_status(state: State<'_, AppState>) -> AnalysisStatus {
    state.analysis.status()
}

/// The game open in the review is analysed next (`None` when the review closes).
#[tauri::command]
pub fn analysis_prefer(state: State<'_, AppState>, id: Option<i64>) {
    state.analysis.prefer(id);
}

/// Pauses (`true`) or resumes the background analysis; an opened game is still analyzed.
#[tauri::command]
pub fn analysis_hold(state: State<'_, AppState>, held: bool) {
    state.analysis.hold(held);
}

/// Stops the background analysis: the queue of new games is dropped.
#[tauri::command]
pub fn analysis_stop(state: State<'_, AppState>) {
    state.analysis.stop();
}

/// The engine's better line instead of the move at `ply`, at least about eight half-moves long.
#[tauri::command]
pub async fn better_line(app: AppHandle, game_id: i64, ply: u32) -> CmdResult<Vec<String>> {
    tauri::async_runtime::spawn_blocking(move || crate::better::better_line(&app, game_id, ply))
        .await
        .map_err(|e| e.to_string())?
}
