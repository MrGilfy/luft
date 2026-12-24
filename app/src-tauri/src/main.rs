//! Luft: desktop shell.
//!
//! One window, two kinds of WebViews:
//! - `ui`: our own interface (Svelte), a Tauri WebView with IPC, local content only.
//! - play WebViews for chess.com and Lichess, built directly with wry (see `play`), so no
//!   script of ours ever runs on those sites (docs/fair-play.md, rule 2).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod analysis;
mod commands;
mod endgames;
mod games;
mod import;
mod insights;
mod lichess_db;
mod explorer;
mod live;
mod openings;
mod play;
mod play_on;
mod puzzles;
mod runs;
mod better;
#[cfg(feature = "rule2-selftest")]
mod selftest;
mod shortcuts;
mod state;
mod sync;
mod update;
#[cfg(windows)]
mod winlog;

use std::sync::{Arc, Mutex};

#[cfg(not(feature = "rule2-selftest"))]
use luft_core::AppPaths;
use luft_core::Settings;
use luft_store::Store;
use tauri::{LogicalPosition, LogicalSize, Manager, WebviewUrl, webview::WebviewBuilder, window::WindowBuilder};

use state::AppState;

/// `tauri dev`, or any build with debug assertions: it keeps its data in directories of its own.
#[cfg_attr(feature = "rule2-selftest", allow(dead_code))]
const fn development() -> bool {
    cfg!(debug_assertions) || tauri::is_dev()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![
            commands::settings_get,
            commands::settings_set,
            commands::app_info,
            commands::sound_failed,
            commands::account_verify,
            commands::engine_probe,
            commands::play_show,
            commands::play_set_bounds,
            commands::play_back,
            commands::play_reload,
            commands::play_home,
            commands::play_fullscreen,
            commands::play_focus,
            games::games_list,
            games::games_summary,
            games::games_options,
            games::games_rating_lines,
            games::game_detail,
            games::game_open,
            games::sync_start,
            games::sync_cancel,
            games::sync_status,
            games::pgn_inspect,
            games::pgn_import,
            games::live_analyse,
            games::live_stop,
            games::game_review,
            games::explain_moves,
            games::move_ideas,
            games::coach_past,
            games::coach_remember,
            games::analysis_status,
            games::analysis_prefer,
            games::analysis_hold,
            games::analysis_stop,
            games::better_line,
            puzzles::puzzles_list,
            puzzles::puzzle_check,
            puzzles::puzzle_attempt,
            puzzles::puzzle_rating,
            puzzles::puzzle_next_lichess,
            puzzles::lichess_themes,
            puzzles::puzzle_weak_themes,
            insights::insights_report,
            insights::insights_analyze,
            insights::insights_update,
            puzzles::puzzle_open_source,
            update::update_check,
            update::update_open,
            runs::puzzle_run_info,
            runs::puzzle_run_puzzles,
            runs::puzzle_run_finish,
            runs::puzzle_set_info,
            runs::puzzle_set_finish,
            lichess_db::lichess_db_status,
            lichess_db::lichess_db_download,
            lichess_db::lichess_db_stop,
            lichess_db::lichess_db_remove,
            lichess_db::lichess_db_check,
            explorer::explorer_status,
            explorer::explorer_check,
            explorer::explorer_download,
            explorer::explorer_stop,
            explorer::explorer_remove,
            explorer::explorer_lookup,
            endgames::endgame_tables_status,
            endgames::endgame_tables_download,
            endgames::endgame_tables_stop,
            endgames::endgame_drills,
            endgames::endgame_start,
            endgames::endgame_move,
            endgames::endgame_hint,
            endgames::endgame_solution,
            endgames::endgame_finish,
            endgames::endgame_scan,
            endgames::endgame_scan_status,
            openings::library_cards,
            openings::library_search,
            openings::library_opening,
            openings::opening_lesson,
            openings::learned_lines,
            openings::learn_line,
            openings::unlearn_line,
            openings::learned_finish,
            openings::opening_play_on,
            play_on::review_play_on,
            play_on::review_play_on_look,
            play_on::review_play_on_stop,
        ])
        .setup(|app| {
            #[cfg(not(feature = "rule2-selftest"))]
            let paths = if development() { AppPaths::discover_dev() } else { AppPaths::discover() }.ok_or("could not determine the user's directories")?;
            #[cfg(not(feature = "rule2-selftest"))]
            if development() {
                eprintln!("[paths] development build: data in {}", paths.data_dir().display());
            }
            // The self-test build never touches the user's settings, games or logins.
            #[cfg(feature = "rule2-selftest")]
            let paths = selftest::paths();
            #[cfg(windows)]
            winlog::start(paths.data_dir());
            let settings = match Settings::load(&paths.settings_file()) {
                Ok(settings) => settings,
                Err(err) => {
                    // Keep the broken file untouched; run with defaults until the user saves.
                    eprintln!("[settings] {err}; using defaults");
                    Settings::default()
                }
            };
            let theme = settings.ui.theme;
            let sync_on_start = settings.onboarded && settings.import.sync_on_start;
            let store = Store::open(&paths.database_file()).map_err(|err| {
                eprintln!("[store] {err}");
                err.to_string()
            });
            app.manage(AppState {
                paths: paths.clone(),
                settings: Mutex::new(settings),
                http: Arc::new(luft_adapters::UreqHttp::new()),
                store: Mutex::new(store),
                sync: sync::Sync::default(),
                live: live::Live::default(),
                play_on: play_on::PlayOn::default(),
                analysis: analysis::Analysis::default(),
                lichess_db: lichess_db::LichessDb::default(),
                explorer: explorer::Explorer::default(),
                endgames: endgames::Endgames::default(),
                mistakes: insights::MistakeCache::default(),
            });
            sync::refresh_idle(app.handle());
            analysis::start(app.handle().clone());
            if sync_on_start {
                sync::start(app.handle(), true);
            }

            // Window title = product name from tauri.conf.json, so the name lives in one place.
            let title = app.config().product_name.clone().unwrap_or_default();
            #[cfg(feature = "rule2-selftest")]
            let title = format!("{title} – rule 2 self-test (open Play)");
            let window = WindowBuilder::new(app, "main")
                .title(title)
                .inner_size(1440.0, 900.0)
                .min_inner_size(1000.0, 660.0)
                .build()?;
            commands::apply_window_theme(&window, theme);

            // The UI WebView fills the window; play WebViews are placed above it, exactly over
            // the area the UI reserves for them.
            let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
            window.add_child(
                WebviewBuilder::new("ui", WebviewUrl::App("index.html".into()))
                    // Keep the UI WebView's storage with the rest of our data instead of
                    // Tauri's identifier-named default directory.
                    .data_directory(paths.ui_webview_data_dir())
                    .auto_resize(),
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(size.width, size.height),
            )?;

            play::init(app.handle().clone(), &window, paths)?;
            shortcuts::install(app.handle().clone(), &window)?;
            #[cfg(feature = "rule2-selftest")]
            selftest::start(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start the app");
}
