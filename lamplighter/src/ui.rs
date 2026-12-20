//! The HUD: oil, light, lamps, relic, seed, and the message of the moment.

use bevy::prelude::*;

use crate::config::LAMP_COST;
use crate::game::{light_radius, Phase, Run};
use crate::shared::GameSet;

#[derive(Component)]
pub struct Hud;

pub fn update_hud(run: Res<Run>, mut texts: Query<&mut Text, With<Hud>>) {
    let body = match run.phase {
        Phase::Playing => format!(
            "depth {}   oil {}   light {}   lamps {}   relic {}   cellar {}\nhunting you: {}\n{}\nWASD step   E lamp ({} oil)   R descend",
            run.depth + 1,
            run.oil,
            light_radius(&run),
            run.lamps.len(),
            if run.relic { "TAKEN" } else { "not yet" },
            run.seed % 10_000,
            run.shadow_kind.name(),
            run.message,
            LAMP_COST
        ),
        Phase::Dead => format!("{}\n\nPRESS R TO DESCEND AGAIN", run.message),
        Phase::Won => format!(
            "{}\n\nOut in {} steps. PRESS R FOR A NEW CELLAR",
            run.message, run.steps
        ),
    };

    for mut text in &mut texts {
        *text = Text::new(body.clone());
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_hud.in_set(GameSet::Ui));
    }
}
