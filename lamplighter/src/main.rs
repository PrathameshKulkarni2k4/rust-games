//! LAMPLIGHTER — a top-down roguelike in Bevy 0.20 where light is a currency
//! you spend to buy ground.
//!
//! Layout:
//!   config   every tunable number
//!   map      cellar generation, line of sight, light, shadow pathfinding
//!   game     the run: oil, lamps, relic, and every way it can end
//!   render   tiles, sprites, fog of war
//!   ui       the HUD
//!
//! Controls:  WASD / arrows step,  E plant a lamp,  R descend somewhere new.
//!
//! Run:  cargo run -p lamplighter

mod config;
mod game;
mod map;
mod render;
mod ui;

use bevy::prelude::*;

use config::*;
use game::{check_end, handle_input, restart, shadow_step, Phase, Run, ShadowClock};
use map::{build, Map};
use render::{initial_light, refresh_tiles, setup, sync_pickups, sync_sprites};
use ui::update_hud;

fn main() {
    let (map, run) = build(SEED);

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "LAMPLIGHTER".into(),
                resolution: ((MAP_W as f32 * TILE) as u32, (MAP_H as f32 * TILE) as u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(map)
        .insert_resource(run)
        .insert_resource(ShadowClock(Timer::from_seconds(
            SHADOW_INTERVAL,
            TimerMode::Repeating,
        )))
        .add_systems(Startup, (setup, initial_light).chain())
        .add_systems(
            Update,
            (
                handle_input,
                shadow_step,
                check_end,
                sync_sprites,
                sync_pickups,
                refresh_tiles,
            )
                .chain()
                .run_if(is_playing),
        )
        .add_systems(Update, update_hud)
        .add_systems(Update, restart.run_if(is_over))
        .run();
}

fn is_playing(run: Res<Run>) -> bool {
    run.phase == Phase::Playing
}

fn is_over(run: Res<Run>) -> bool {
    run.phase != Phase::Playing
}
