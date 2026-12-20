//! The mission state and the HUD.

use bevy::prelude::*;
use bevy::text::FontSize;

use crate::car::Car;
use crate::config::*;
use crate::police::Wanted;
use crate::shared::{GameSet, Mode};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum RunState {
    Playing,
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
}

impl Progress {
    pub fn new() -> Self {
        Progress {
            collected: 0,
            total: SHARD_SPOTS.len() as u32,
            message: String::from("Five shards, somewhere in the city. There is a car."),
            time_left: MISSION_TIME,
            state: RunState::Playing,
        }
    }
}

#[derive(Component)]
pub struct Hud;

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
    cars: Query<&Car>,
    mut texts: Query<&mut Text, With<Hud>>,
) {
    let speed = cars
        .single()
        .map(|car| (car.speed.abs() * 3.6) as i32)
        .unwrap_or(0);

    let line = match *mode {
        Mode::OnFoot => String::from("on foot — F to enter the car"),
        Mode::Driving => format!("driving — {speed} km/h — F to get out"),
    };

    let stars = match wanted.level() {
        0 => String::from("none"),
        level => "*".repeat(level as usize),
    };

    let clock = format!("{:.0}s", progress.time_left.max(0.0));
    let state = match progress.state {
        RunState::Playing => String::new(),
        RunState::Won => String::from("   COMPLETE"),
        RunState::Lost => String::from("   TIME UP"),
    };

    let body = format!(
        "WANDERER   {}/{} shards   wanted: {}   {}{}\n{}\n{}\nWASD   SPACE jump   F car   R reset",
        progress.collected, progress.total, stars, clock, state, line, progress.message
    );

    for mut text in &mut texts {
        *text = Text::new(body.clone());
    }
}

/// Keep `FontSize` imported where the HUD is built.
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
