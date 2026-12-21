//! Background population.
//!
//! Pedestrians walk a strip of pavement beside a road and bolt when a car comes
//! at them fast. They exist to give the streets a sense of scale and life: a city
//! with nobody in it reads as a level, not a place.
//!
//! Strips rather than loops: buildings reach the edge of their block, so no ring
//! around a block is reliably clear, but the pavement beside a road is.
//!
//! They are pooled per run rather than spawned on demand - they carry
//! `CityEntity`, so a new run rebuilds them along with the buildings.

use bevy::prelude::*;
use bevy::time::Fixed;

use crate::car::Car;
use crate::player::Player;
use crate::shared::GameSet;

#[derive(Component)]
pub struct Pedestrian {
    /// Ends of the strip they pace between.
    pub from: Vec3,
    pub to: Vec3,
    /// 0.0 at `from`, 1.0 at `to`.
    pub t: f32,
    /// +1 walking toward `to`, -1 walking back.
    pub direction: f32,
    /// Units per second.
    pub speed: f32,
    /// Seconds left of running away.
    pub panic: f32,
}

pub fn walk_pedestrians(
    time: Res<Time<Fixed>>,
    cars: Query<(&Transform, &Car), Without<Pedestrian>>,
    mut peds: Query<(&mut Pedestrian, &mut Transform), Without<Car>>,
) {
    let dt = time.delta_secs();
    let car = cars
        .single()
        .ok()
        .map(|(transform, car)| (transform.translation, car.speed.abs()));

    for (mut ped, mut transform) in &mut peds {
        ped.panic = (ped.panic - dt).max(0.0);

        // a car coming at them fast is the only thing that matters
        if let Some((car_position, car_speed)) = car {
            let distance = car_position.distance(transform.translation);
            if car_speed > 8.0 && distance < 12.0 {
                ped.panic = 1.4;
            }
        }

        let speed = ped.speed * if ped.panic > 0.0 { 2.8 } else { 1.0 };
        let length = (ped.to - ped.from).length().max(0.1);

        ped.t += ped.direction * speed * dt / length;
        if ped.t >= 1.0 {
            ped.t = 1.0;
            ped.direction = -1.0;
        } else if ped.t <= 0.0 {
            ped.t = 0.0;
            ped.direction = 1.0;
        }

        transform.translation = ped.from.lerp(ped.to, ped.t);

        let heading = (ped.to - ped.from).normalize() * ped.direction;
        if heading.length_squared() > 0.0001 {
            let target = transform.translation + heading;
            transform.look_at(target, Vec3::Y);
        }
    }
}

/// Keeps the player out of people. A pedestrian is not a physics body - it walks
/// a strip - so the simplest honest answer is to push the player out of any
/// overlap instead of letting them pass through.
pub fn push_out_of_crowd(
    mut players: Query<&mut Transform, (With<Player>, Without<Pedestrian>)>,
    peds: Query<&Transform, With<Pedestrian>>,
) {
    const BODY_RADIUS: f32 = 0.55;

    let Ok(mut player) = players.single_mut() else {
        return;
    };

    for ped in &peds {
        let offset = Vec3::new(
            player.translation.x - ped.translation.x,
            0.0,
            player.translation.z - ped.translation.z,
        );
        let distance = offset.length();

        if distance < BODY_RADIUS && distance > 0.0001 {
            player.translation += offset / distance * (BODY_RADIUS - distance);
        }
    }
}

pub struct CrowdPlugin;

impl Plugin for CrowdPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, walk_pedestrians.in_set(GameSet::Movement))
            .add_systems(
                FixedUpdate,
                push_out_of_crowd
                    .in_set(GameSet::Physics)
                    .after(walk_pedestrians),
            );
    }
}
