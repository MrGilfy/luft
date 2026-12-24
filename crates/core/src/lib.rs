//! Platform-neutral core of the app.
//!
//! This crate knows nothing about Tauri, WebViews or any GUI. It holds the internal models
//! (platforms, settings, games) and the logic that works on them, so it can be tested
//! on its own.

pub mod adapter;
pub mod endgame;
pub mod deviations;
pub mod engine;
pub mod explain;
pub mod explorer;
pub mod game;
pub mod insights;
pub mod library;
pub mod navigation;
pub mod opening;
pub mod paths;
pub mod pgn;
pub mod review;
pub mod platform;
pub mod play_on;
pub mod puzzle;
pub mod settings;
pub mod uci;
pub mod update;

pub use paths::AppPaths;
pub use platform::Platform;
pub use settings::{Accounts, AnalysisSettings, BestMove, ClassLimits, Depth, EngineSettings, ImportSettings, ReviewSettings, Settings, SoundSettings, Theme, UiSettings, Voice};
