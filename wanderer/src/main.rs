//! WANDERER — a third-person 3D slice in Bevy 0.20: a generated city, a car you
//! can drive, five shards on a 150-second clock, and police that chase you when
//! you speed.
//!
//! `main` does one job: wire the plugins together.
//!
//! Layout:
//!   shared    Mode, run conditions helpers, and the GameSet ordering enum
//!   config    every tunable number
//!   session   one run: its seed, its shards, and start/pause/restart
//!   save      your best time, between sessions
//!   world     city generation, shards, scene setup
//!   player    walking, jumping, gravity
//!   car       driving, getting in and out
//!   camera    the third-person rig
//!   police    heat, wanted level, patrol cars
//!   physics   collision against buildings
//!   minimap   the corner panel
//!   feedback  screenshake and the flash overlay
//!   sky       day/night cycle and headlights
//!   crowd     pedestrians
//!   effects   skid marks
//!   ui        mission state and HUD
//!   sound     generated clips
//!
//! Controls:  WASD walk / drive,  SPACE jump,  F enter or leave the car,
//!            ESC pause,  R restart,  M mute.
//!
//! Run:  cargo run -p wanderer

mod budhwar_buildings;
mod budhwar_pois;
mod budhwar_streets;
mod camera;
mod car;
mod character;
mod config;
mod crowd;
mod effects;
mod feedback;
mod lohgad;
mod mapview;
mod minimap;
#[cfg(feature = "gltf-model")]
mod model;
mod physics;
mod perf;
mod peth;
mod player;
mod police;
mod quality;
mod rig;
mod save;
mod session;
mod shared;
mod sky;
mod textures;
mod sound;
mod ui;
mod world;

use bevy::prelude::*;
use bevy::time::Fixed;

use camera::CameraPlugin;
use car::CarPlugin;
use character::CharacterPlugin;
use crowd::CrowdPlugin;
use config::FIXED_HZ;
use effects::EffectsPlugin;
use feedback::FeedbackPlugin;
use mapview::MapPlugin;
use minimap::MinimapPlugin;
#[cfg(feature = "gltf-model")]
use model::ModelPlugin;
use physics::PhysicsPlugin;
use perf::PerfPlugin;
use player::PlayerPlugin;
use police::PolicePlugin;
use quality::QualityPlugin;
use rig::RigPlugin;
use session::SessionPlugin;
use shared::{GameSet, Mode};
use sky::SkyPlugin;
use sound::SoundPlugin;
use ui::UiPlugin;
use world::WorldPlugin;

fn main() {
    let mut app = App::new();

    app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "WANDERER".into(),
                resolution: (1280u32, 720u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.55, 0.70, 0.85)))
        .insert_resource(Mode::OnFoot)
        .insert_resource(Time::<Fixed>::from_hz(FIXED_HZ))
        // physics runs at a fixed rate; presentation runs per frame
        .configure_sets(
            FixedUpdate,
            (
                GameSet::Input,
                GameSet::Ai,
                GameSet::Rules,
                GameSet::Movement,
                GameSet::Physics,
            )
                .chain(),
        )
        .configure_sets(
            Update,
            (GameSet::Movement, GameSet::Camera, GameSet::Ui).chain(),
        )
        // Bevy implements Plugins for tuples up to 15, so this is two groups:
        // world and simulation first, then presentation.
        .add_plugins((
            SessionPlugin,
            WorldPlugin,
            PlayerPlugin,
            CarPlugin,
            PolicePlugin,
            PhysicsPlugin,
            CrowdPlugin,
            UiPlugin,
        ))
        .add_plugins((
            CameraPlugin,
            MinimapPlugin,
            MapPlugin,
            SoundPlugin,
            FeedbackPlugin,
            SkyPlugin,
            EffectsPlugin,
            RigPlugin,
            PerfPlugin,
            QualityPlugin,
            CharacterPlugin,
        ));

    // The model is optional: with the feature on and the file present, a real
    // rigged glTF character replaces the primitive figure.
    #[cfg(feature = "gltf-model")]
    app.add_plugins(ModelPlugin);

    app.run();
}
