//! WANDERER — a third-person 3D slice in Bevy 0.20: a generated city, a car you
//! can drive, five shards on a 150-second clock, and police that chase you when
//! you speed.
//!
//! Layout:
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
mod ui;
mod world;

use bevy::prelude::*;

use car::{drive, enter_or_leave_car, seat_player_in_car, Car};
use config::*;
use physics::collide;
use player::{apply_gravity, walk, Player};
use police::{busted, chase_cops, heat_system, spawn_cops, Cop, Wanted};
use ui::{tick_mission, update_hud, Progress};
use world::{collect_shards, setup, spin_shards, Shard};

#[derive(Resource, PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    OnFoot,
    Driving,
}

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
        .insert_resource(Wanted { heat: 0.0 })
        .insert_resource(Progress::new())
        .add_systems(Startup, setup)
        .add_systems(Update, enter_or_leave_car)
        .add_systems(Update, walk.run_if(on_foot))
        .add_systems(Update, drive.run_if(driving))
        .add_systems(Update, seat_player_in_car.run_if(driving))
        .add_systems(Update, (heat_system, spawn_cops, chase_cops, busted))
        .add_systems(Update, tick_mission)
        .add_systems(
            Update,
            (
                apply_gravity,
                collide,
                spin_shards,
                collect_shards,
                camera::follow_camera,
                update_hud,
                reset,
            ),
        )
        .run();
}

fn on_foot(mode: Res<Mode>) -> bool {
    *mode == Mode::OnFoot
}

fn driving(mode: Res<Mode>) -> bool {
    *mode == Mode::Driving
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
