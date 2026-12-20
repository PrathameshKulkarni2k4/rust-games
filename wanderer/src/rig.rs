//! Visual rigs.
//!
//! Every part is its own entity positioned from its owner's transform each frame.
//! No hierarchy: collision still treats the car as one body, and a part can never
//! end up out of sync with the physics.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::police::Cop;
use crate::shared::GameSet;

/// A piece of the player's car. `offset` is in the car's local space.
#[derive(Component)]
pub struct CarPart {
    pub offset: Vec3,
}

/// A wheel: positioned like a part, and it spins with distance travelled.
#[derive(Component)]
pub struct WheelPart {
    pub offset: Vec3,
}

/// The red-and-blue bar on a patrol car, tied to the cop entity that owns it.
#[derive(Component)]
pub struct CopLightBar {
    pub owner: Entity,
}

#[derive(Component)]
pub struct PlayerHead;

#[derive(Resource, Default)]
pub struct WheelSpin(pub f32);

pub fn sync_car_parts(
    cars: Query<(&Transform, &Car), (With<Car>, Without<CarPart>, Without<WheelPart>)>,
    mut parts: Query<(&CarPart, &mut Transform), (Without<Car>, Without<WheelPart>)>,
) {
    let Ok((car_transform, car)) = cars.single() else {
        return;
    };
    let rotation = Quat::from_rotation_y(car.heading);

    for (part, mut transform) in &mut parts {
        transform.translation = car_transform.translation + rotation * part.offset;
        transform.rotation = rotation;
    }
}

pub fn sync_wheels(
    time: Res<Time>,
    cars: Query<(&Transform, &Car), (With<Car>, Without<WheelPart>)>,
    mut spin: ResMut<WheelSpin>,
    mut wheels: Query<(&WheelPart, &mut Transform), (Without<Car>, Without<CarPart>)>,
) {
    let Ok((car_transform, car)) = cars.single() else {
        return;
    };

    // angle = distance / radius, so the wheels turn at the right rate
    spin.0 += (car.speed * time.delta_secs()) / 0.38;

    let heading = Quat::from_rotation_y(car.heading);
    let roll = Quat::from_rotation_x(spin.0);
    // the cylinder's axis is Y, so tip it onto its side to face outwards
    let mount = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);

    for (wheel, mut transform) in &mut wheels {
        transform.translation = car_transform.translation + heading * wheel.offset;
        transform.rotation = heading * roll * mount;
    }
}

pub fn sync_light_bars(
    mut commands: Commands,
    cops: Query<&Transform, (With<Cop>, Without<CopLightBar>)>,
    mut bars: Query<(Entity, &CopLightBar, &mut Transform), (Without<Cop>,)>,
) {
    for (entity, bar, mut transform) in &mut bars {
        match cops.get(bar.owner) {
            Ok(cop_transform) => {
                transform.translation = cop_transform.translation + Vec3::Y * 0.72;
                transform.rotation = cop_transform.rotation;
            }
            // the patrol was despawned, so its bar goes with it
            Err(_) => {
                commands.entity(entity).despawn();
            }
        }
    }
}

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
        app.init_resource::<WheelSpin>().add_systems(
            Update,
            (
                sync_car_parts,
                sync_wheels,
                sync_light_bars,
                sync_player_head,
            )
                .in_set(GameSet::Camera),
        );
    }
}
