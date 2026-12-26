//! The car: throttle, engine braking, speed-scaled steering, and getting in
//! and out of it.

use bevy::prelude::*;
use bevy::time::Fixed;

use crate::config::*;
use crate::player::Player;
use crate::ui::{playing, Progress};
use crate::shared::{driving, GameSet, Mode};
use crate::sound::{play, Sfx};

#[derive(Component)]
pub struct Car {
    pub speed: f32,
    pub heading: f32,
}

pub fn drive(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Fixed>>,
    mut cars: Query<(&mut Transform, &mut Car)>,
) {
    let Ok((mut transform, mut car)) = cars.single_mut() else {
        return;
    };
    let dt = time.delta_secs();

    let mut throttle = 0.0;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        throttle += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        throttle -= 1.0;
    }

    if throttle > 0.0 {
        car.speed += CAR_ACCEL * dt;
    } else if throttle < 0.0 {
        car.speed -= CAR_BRAKE * dt;
    } else {
        // engine braking, never quite reaching zero in one frame
        let drag = CAR_DRAG * dt;
        if car.speed > drag {
            car.speed -= drag;
        } else if car.speed < -drag {
            car.speed += drag;
        } else {
            car.speed = 0.0;
        }
    }
    car.speed = car.speed.clamp(-CAR_MAX_REVERSE, CAR_MAX_FORWARD);

    // steering scales with speed: parked cars do not spin on the spot
    let mut steer = 0.0;
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        steer += 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        steer -= 1.0;
    }
    // A real car turns tightest when it is slow and widens as speed climbs.
    // Parked cars still do not spin on the spot, because signum() is zero.
    let ratio = (car.speed.abs() / CAR_MAX_FORWARD).min(1.0);
    let grip = 1.0 - ratio * CAR_TURN_FALLOFF;
    car.heading += steer * CAR_TURN * grip * dt * car.speed.signum();

    let rotation = Quat::from_rotation_y(car.heading);
    let forward = rotation * Vec3::NEG_Z;
    transform.rotation = rotation;
    transform.translation += forward * car.speed * dt;

    transform.translation.x = transform.translation.x.clamp(-WORLD_HALF, WORLD_HALF);
    transform.translation.z = transform.translation.z.clamp(-WORLD_HALF, WORLD_HALF);

    // the car rides on the terrain too, not through it
    transform.translation.y = crate::lohgad::height_at(transform.translation.x, transform.translation.z) + 0.9;
}

/// Keep the hidden body with the car, so shards are collected while driving.
pub fn seat_player_in_car(
    cars: Query<&Transform, (With<Car>, Without<Player>)>,
    mut players: Query<&mut Transform, (With<Player>, Without<Car>)>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let Ok(mut player) = players.single_mut() else {
        return;
    };
    player.translation = car.translation;
}

pub fn enter_or_leave_car(
    mut commands: Commands,
    sfx: Res<Sfx>,
    keys: Res<ButtonInput<KeyCode>>,
    mut mode: ResMut<Mode>,
    mut progress: ResMut<Progress>,
    mut players: Query<(&mut Transform, &mut Visibility, &mut Player), (With<Player>, Without<Car>)>,
    mut cars: Query<(&mut Transform, &mut Car), Without<Player>>,
) {
    if !keys.just_pressed(KeyCode::KeyF) {
        return;
    }

    let Ok((mut player, mut player_visible, mut body)) = players.single_mut() else {
        return;
    };
    let Ok((car_transform, mut car)) = cars.single_mut() else {
        return;
    };

    match *mode {
        Mode::OnFoot => {
            if player.translation.distance(car_transform.translation) <= ENTER_RADIUS {
                *mode = Mode::Driving;
                *player_visible = Visibility::Hidden;
                play(&mut commands, &sfx, &sfx.enter);
                player.translation = car_transform.translation;
                progress.message = String::from("Engine on. W to go, A and D to steer.");
            }
        }
        Mode::Driving => {
            *mode = Mode::OnFoot;
            *player_visible = Visibility::Hidden;
            car.speed = 0.0;
            let rotation = Quat::from_rotation_y(car.heading);
            let right = rotation * Vec3::X;
            player.translation = car_transform.translation + right * 2.4 + Vec3::Y * 0.6;
            // the body keeps its own momentum now, so clear it on the way out
            // rather than inheriting the car's speed
            body.velocity = Vec3::ZERO;
            body.velocity_y = 0.0;
            progress.message = String::from("Out of the car.");
        }
    }
}

pub struct CarPlugin;

impl Plugin for CarPlugin {
    fn build(&self, app: &mut App) {
        // drive and the seat sync are physics: fixed rate, fixed delta
        app.add_systems(
            FixedUpdate,
            (drive, seat_player_in_car)
                .run_if(driving)
                .run_if(playing)
                .in_set(GameSet::Movement),
        )
        .add_systems(Update, enter_or_leave_car.run_if(playing).in_set(GameSet::Input));
    }
}
