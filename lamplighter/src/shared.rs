//! The one place system ordering is defined. Every plugin drops its systems into
//! one of these sets, and `main.rs` chains the sets exactly once.

use bevy::prelude::*;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameSet {
    /// Reading the keyboard.
    Input,
    /// The shadow's turn.
    Ai,
    /// Oil, lamps, win and lose.
    Rules,
    /// Tiles, sprites, fog.
    Render,
    /// Text on screen, always last.
    Ui,
}
