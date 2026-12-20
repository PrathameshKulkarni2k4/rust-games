//! WANDERER — a third-person 3D slice in Bevy 0.20: a generated city, a car you
//! can drive, five shards on a 150-second clock, and police that chase you when
//! you speed.
//!
//! `main` does one job: wire the plugins together. Every feature lives in its
//! own module and registers its own systems through a plugin, the way Bevy
//! projects are conventionally built.
//!
//! Layout:
//!   shared   Mode, run conditions, and the GameSet ordering enum
//!   config   every tunable number
//!   world    city generation, shards, scene setup
//!   player   walking, jumping, gravity
//!   car      driving, getting in and out
//!   camera   the third-person rig
//!   police   heat, wanted level, patrol cars
//!   physics  collision against buildings
//!   ui       mission state and HUD
//!
//! Controls:  WASD walk / drive,  SPACE jump,  F enter or leave the car,  R reset.
//!
//! Run:  cargo run -p wanderer

mod camera;
mod car;
mod config;
mod physics;
mod player;
mod police;
mod shared;
mod sound;
mod ui;
mod world;

use bevy::prelude::*;

use camera::CameraPlugin;
use car::{Car, CarPlugin};
use config::*;
use physics::PhysicsPlugin;
use player::{Player, PlayerPlugin};
use police::{Cop, PolicePlugin, Wanted};
use shared::{GameSet, Mode};
use sound::SoundPlugin;
use ui::{Progress, UiPlugin};
use world::{Shard, WorldPlugin};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "WANDERER".into(),
                resolution: (1280u32, 720u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.55, 0.70, 0.85)))
        .insert_resource(Mode::OnFoot)
        .configure_sets(
            Update,
            (
                GameSet::Input,
                GameSet::Ai,
                GameSet::Rules,
                GameSet::Movement,
                GameSet::Physics,
                GameSet::Camera,
                GameSet::Ui,
            )
                .chain(),
        )
        .add_plugins((
            WorldPlugin,
            PlayerPlugin,
            CarPlugin,
            CameraPlugin,
            PolicePlugin,
            PhysicsPlugin,
            UiPlugin,
            SoundPlugin,
        ))
        .add_systems(Update, reset.in_set(GameSet::Rules))
        .run();
}

fn reset(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut progress: ResMut<Progress>,
    mut mode: ResMut<Mode>,
    mut wanted: ResMut<Wanted>,
    cops: Query<Entity, With<Cop>>,
    mut players: Query<(&mut Transform, &mut Visibility), (With<Player>, Without<Car>)>,
    mut cars: Query<(&mut Transform, &mut Car), Without<Player>>,
    mut shards: Query<&mut Visibility, (With<Shard>, Without<Player>, Without<Car>)>,
) {
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }

    progress.collected = 0;
    progress.message = String::from("Five shards, somewhere in the city. There is a car.");
    progress.time_left = MISSION_TIME;
    progress.state = ui::RunState::Playing;
    *mode = Mode::OnFoot;
    wanted.heat = 0.0;

    for entity in &cops {
        commands.entity(entity).despawn();
    }

    for mut visibility in &mut shards {
        *visibility = Visibility::Visible;
    }

    if let Ok((mut transform, mut visibility)) = players.single_mut() {
        transform.translation = PLAYER_START;
        *visibility = Visibility::Visible;
    }

    if let Ok((mut transform, mut car)) = cars.single_mut() {
        transform.translation = CAR_START;
        transform.rotation = Quat::IDENTITY;
        car.speed = 0.0;
        car.heading = 0.0;
    }
}
