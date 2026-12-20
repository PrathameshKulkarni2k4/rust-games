//! Visual rigs: the parts that make a box read as a car, and a capsule read as a
//! person.
//!
//! Each part is its own entity positioned from the car's transform every frame.
//! That avoids a hierarchy and keeps the physics simple — the car is still one
//! body as far as collision is concerned.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::shared::GameSet;

#[derive(Component)]
pub struct CarCabin;

#[derive(Component)]
pub struct Wheel(pub usize);

#[derive(Component)]
pub struct PlayerHead;

/// Where each wheel sits relative to the car's centre.
const WHEEL_OFFSETS: [(f32, f32); 4] = [
    (-0.95, 1.05),
    (0.95, 1.05),
    (-0.95, -1.05),
    (0.95, -1.05),
];

pub fn sync_car_parts(
    cars: Query<(&Transform, &Car), (With<Car>, Without<CarCabin>, Without<Wheel>)>,
    mut cabins: Query<&mut Transform, (With<CarCabin>, Without<Car>, Without<Wheel>)>,
    mut wheels: Query<(&Wheel, &mut Transform), (With<Wheel>, Without<Car>, Without<CarCabin>)>,
) {
    let Ok((car_transform, car)) = cars.single() else {
        return;
    };
    let rotation = Quat::from_rotation_y(car.heading);

    for mut cabin in &mut cabins {
        cabin.translation = car_transform.translation + rotation * Vec3::new(0.0, 0.55, -0.15);
        cabin.rotation = rotation;
    }

    for (wheel, mut transform) in &mut wheels {
        let (x, z) = WHEEL_OFFSETS[wheel.0.min(WHEEL_OFFSETS.len() - 1)];
        transform.translation = car_transform.translation + rotation * Vec3::new(x, -0.38, z);
        transform.rotation = rotation;
    }
}

/// The head rides on top of the capsule so the silhouette reads as a figure.
pub fn sync_player_head(
    players: Query<&Transform, (With<Player>, Without<PlayerHead>)>,
    mut heads: Query<&mut Transform, (With<PlayerHead>, Without<Player>)>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    for mut head in &mut heads {
        head.translation = player.translation + Vec3::Y * (PLAYER_HEIGHT * 0.5 - 0.18);
    }
}

pub struct RigPlugin;

impl Plugin for RigPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (sync_car_parts, sync_player_head).in_set(GameSet::Camera),
        );
    }
}
