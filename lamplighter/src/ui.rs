//! The HUD, the title screen, and the pause card.

use bevy::prelude::*;

use crate::config::LAMP_COST;
use crate::game::{light_radius, Phase, Run};
use crate::save::Best;
use crate::shared::GameSet;

#[derive(Component)]
pub struct Hud;

pub fn update_hud(run: Res<Run>, best: Res<Best>, mut texts: Query<&mut Text, With<Hud>>) {
    let record = if best.depth > 0 {
        format!("deepest {}   escapes {}", best.depth, best.wins)
    } else {
        String::from("no escapes yet")
    };

    let body = match run.phase {
        Phase::Title => format!(
            "LAMPLIGHTER v{}\n\n\
             You are the lamplighter of a town that loses the sun.\n\
             Take the relic. Reach the stairs. Keep enough oil to get out.\n\n\
             WASD / arrows   step\n\
             E               plant a lamp ({LAMP_COST} oil, permanent light)\n\
             Q               plant a wide lamp ({} oil, radius 5)\n\
             ESC             pause\n             M               mute / unmute\n\
             1 / 2 / 3       difficulty: {}\n\n\
             {record}\n\n\
             PRESS SPACE TO DESCEND",
            env!("CARGO_PKG_VERSION"),
            crate::config::WIDE_LAMP_COST,
            ["easy", "normal", "hard"][run.difficulty.min(2)]
        ),
        Phase::Playing => format!(
            "v{}   depth {}   oil {}   light {}   lamps {}   relic {}   cellar {}\n\
             hunting you: {}\n\
             {}\n\
             WASD step   E lamp ({})   Q wide ({})   ESC pause   M mute   {record}",
            env!("CARGO_PKG_VERSION"),
            run.depth + 1,
            run.oil,
            light_radius(&run),
            run.lamps.len(),
            if run.relic { "TAKEN" } else { "not yet" },
            run.seed % 10_000,
            shadow_roster(&run),
            if run.has_vault { format!("{} (vault here)", run.message) } else { run.message.clone() },
            crate::config::LAMP_COST,
            crate::config::WIDE_LAMP_COST
        ),
        Phase::Paused => format!(
            "PAUSED\n\n{}\n\nESC to resume",
            run.message
        ),
        Phase::Dead => format!("{}\n\nPRESS R TO DESCEND AGAIN", run.message),
        Phase::Won => format!(
            "{}\n\nOut in {} steps. PRESS R FOR A DEEPER CELLAR",
            run.message, run.steps
        ),
    };

    for mut text in &mut texts {
        *text = Text::new(body.clone());
    }
}

fn shadow_roster(run: &Run) -> String {
    if run.shadows.is_empty() {
        return String::from("nothing");
    }
    let mut names: Vec<&str> = run.shadows.iter().map(|shadow| shadow.kind.name()).collect();
    names.sort_unstable();
    names.join(", ")
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_hud.in_set(GameSet::Ui));
    }
}
