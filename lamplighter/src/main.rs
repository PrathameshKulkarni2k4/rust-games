//! LAMPLIGHTER — a top-down roguelike in Bevy 0.20 where light is a currency
//! you spend to buy ground.
//!
//! `main` does one job: wire the plugins together. Every feature lives in its
//! own module and registers its own systems through a plugin.
//!
//! Layout:
//!   shared   the GameSet ordering enum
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
mod shared;
mod sound;
mod ui;

use bevy::prelude::*;

use config::*;
use game::GamePlugin;
use map::build;
use render::RenderPlugin;
use shared::GameSet;
use sound::SoundPlugin;
use ui::UiPlugin;

fn main() {
    let (map, run) = build(SEED, 0);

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
        .configure_sets(
            Update,
            (
                GameSet::Input,
                GameSet::Ai,
                GameSet::Rules,
                GameSet::Render,
                GameSet::Ui,
            )
                .chain(),
        )
        .add_plugins((GamePlugin, RenderPlugin, UiPlugin, SoundPlugin))
        .run();
}
