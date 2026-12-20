//! Frame-time tracking.
//!
//! The standards doc asks for a 60 fps target on PC, which is a 16.67 ms frame
//! budget. You cannot hold a budget you are not measuring, so this keeps a
//! smoothed frame time and the HUD prints it.

use bevy::prelude::*;

use crate::shared::GameSet;

#[derive(Resource)]
pub struct Perf {
    pub fps: f32,
    pub frame_ms: f32,
}

impl Default for Perf {
    fn default() -> Self {
        Perf {
            fps: 0.0,
            frame_ms: 0.0,
        }
    }
}

impl Perf {
    /// Green under budget, amber to 2x, red beyond.
    pub fn grade(&self) -> &'static str {
        if self.frame_ms <= 16.7 {
            "ok"
        } else if self.frame_ms <= 33.3 {
            "heavy"
        } else {
            "over budget"
        }
    }
}

pub fn track(time: Res<Time>, mut perf: ResMut<Perf>) {
    let dt = time.delta_secs().max(0.000_1);
    perf.frame_ms = dt * 1000.0;
    // smoothed, or the number is unreadable
    perf.fps = perf.fps * 0.92 + (1.0 / dt) * 0.08;
}

pub struct PerfPlugin;

impl Plugin for PerfPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Perf>()
            .add_systems(Update, track.in_set(GameSet::Ui));
    }
}
