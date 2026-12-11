//! Endgame practice: drills from fixed positions, played on against perfect play from the
//! Syzygy tablebases. The user reaches a goal (mate, a won conversion, or a draw held); a move
//! that changes the result is a mistake and is taken back, as in Puzzles.
//!
//! - [`tables`]: the Syzygy files (names, sizes, checksums) and the pack the drills need.
//! - [`play`]: probing, judging a move, the opponent's reply, the tablebase line and the limit.
//! - [`drills`]: the built-in drills.
//! - [`scan`]: your own positions, the moves in your games that changed the result.
//! - [`lichess`]: the Lichess tablebase API for your own positions with 6 or 7 pieces.

pub mod drills;
pub mod lichess;
pub mod play;
pub mod scan;
pub mod tables;
#[cfg(test)]
mod tests;

pub use play::{Goal, Judged, Probe, Reached, Res, Tablebase, TbError};
