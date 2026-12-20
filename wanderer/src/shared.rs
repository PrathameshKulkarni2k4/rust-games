//! Shared vocabulary: the mode you're in, the run conditions that read it, and
//! the one place system ordering is defined.
//!
//! Every plugin drops its systems into one of these sets, and `main.rs` chains
//! the sets exactly once. That keeps ordering in a single source of truth
//! instead of scattered `configure_sets` calls.

use bevy::prelude::*;

#[derive(Resource, PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    OnFoot,
    Driving,
}

pub fn on_foot(mode: Res<Mode>) -> bool {
    *mode == Mode::OnFoot
}

pub fn driving(mode: Res<Mode>) -> bool {
    *mode == Mode::Driving
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameSet {
    /// Reading the keyboard.
    Input,
    /// Decisions: heat, patrol spawning, pursuit.
    Ai,
    /// Win, lose, timers.
    Rules,
    /// Things that move.
    Movement,
    /// Pushing bodies out of buildings.
    Physics,
    /// The rig follows whatever moved.
    Camera,
    /// Text on screen, always last.
    Ui,
}
