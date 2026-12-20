//! The mission state and the HUD: title card, live HUD, pause, and the two end
//! cards.

use bevy::prelude::*;
use bevy::text::FontSize;

use crate::car::Car;
use crate::config::*;
use crate::perf::Perf;
use crate::police::Wanted;
use crate::shared::{GameSet, Mode};

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum RunState {
    Title,
    Playing,
    Paused,
    Won,
    Lost,
}

#[derive(Resource)]
pub struct Progress {
    pub collected: u32,
    pub total: u32,
    pub message: String,
    pub time_left: f32,
    pub state: RunState,
    pub best_time: f32,
}

impl Progress {
    pub fn new() -> Self {
        Progress {
            collected: 0,
            total: MAX_SHARDS as u32,
            message: String::from("Five shards, somewhere in the city. There is a car."),
            time_left: MISSION_TIME,
            state: RunState::Title,
            best_time: crate::save::load_best(),
        }
    }
}

#[derive(Component)]
pub struct Hud;

pub fn playing(progress: Res<Progress>) -> bool {
    progress.state == RunState::Playing
}

pub fn tick_mission(time: Res<Time>, mut progress: ResMut<Progress>) {
    if progress.state != RunState::Playing {
        return;
    }
    progress.time_left -= time.delta_secs();
    if progress.time_left <= 0.0 {
        progress.time_left = 0.0;
        progress.state = RunState::Lost;
        progress.message = String::from("Time up. Press R to try again.");
    }
}

pub fn update_hud(
    mode: Res<Mode>,
    progress: Res<Progress>,
    wanted: Res<Wanted>,
    perf: Res<Perf>,
    cars: Query<&Car>,
    mut texts: Query<&mut Text, With<Hud>>,
) {
    let speed = cars
        .single()
        .map(|car| (car.speed.abs() * 3.6) as i32)
        .unwrap_or(0);

    let record = if progress.best_time > 0.0 {
        format!("best {:.0}s", progress.best_time)
    } else {
        String::from("no clean run yet")
    };

    let body = match progress.state {
        RunState::Title => format!(
            "WANDERER v{}\n\n\
             A city, a car, five shards, and {:.0} seconds.\n\
             Speed builds heat. Heat brings patrols. Being caught costs {}s.\n\n\
             WASD      walk / drive\n\
             SPACE     jump\n\
             F         enter or leave the car\n\
             ESC       pause\n\
             M         mute\n\n\
             {record}\n\n\
             PRESS SPACE TO START",
            env!("CARGO_PKG_VERSION"),
            MISSION_TIME,
            BUST_PENALTY as i32
        ),
        RunState::Playing => {
            let line = match *mode {
                Mode::OnFoot => String::from("on foot — F to enter the car"),
                Mode::Driving => format!("driving — {speed} km/h — F to get out"),
            };
            let stars = match wanted.level() {
                0 => String::from("none"),
                level => "*".repeat(level as usize),
            };
            format!(
                "WANDERER v{}   {}/{} shards   wanted: {}   {:.0}s   {}\n{:.0} fps  {:.1} ms  {}\n{}\n{}\nWASD   SPACE jump   F car   ESC pause   M mute",
                env!("CARGO_PKG_VERSION"),
                progress.collected,
                progress.total,
                stars,
                progress.time_left.max(0.0),
                record,
                perf.fps,
                perf.frame_ms,
                perf.grade(),
                line,
                progress.message
            )
        }
        RunState::Paused => format!("PAUSED\n\n{}\n\nESC to resume", progress.message),
        RunState::Won => format!(
            "ALL FIVE SHARDS\n\nYou finished with {:.0}s to spare.\n\nPRESS R TO RUN IT AGAIN",
            progress.time_left.max(0.0)
        ),
        RunState::Lost => String::from("TIME UP\n\nThe city wins.\n\nPRESS R TO TRY AGAIN"),
    };

    for mut text in &mut texts {
        *text = Text::new(body.clone());
    }
}

pub fn hud_font(size: f32) -> TextFont {
    TextFont {
        font_size: FontSize::Px(size),
        ..default()
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Progress::new())
            .add_systems(Update, tick_mission.in_set(GameSet::Rules))
            .add_systems(Update, update_hud.in_set(GameSet::Ui));
    }
}
