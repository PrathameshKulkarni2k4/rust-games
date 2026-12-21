//! The body on foot: walking, turning to face travel, jumping, gravity.

use bevy::prelude::*;
use bevy::time::Fixed;

use crate::camera::Look;
use crate::config::*;
use crate::shared::{on_foot, GameSet, Mode};
use crate::ui::playing;

/// The lamp the player carries, and the light it throws.
#[derive(Component)]
pub struct PlayerLamp;

#[derive(Component)]
pub struct Player {
    pub velocity_y: f32,
    pub grounded: bool,
}

impl Default for Player {
    fn default() -> Self {
        Player {
            velocity_y: 0.0,
            grounded: true,
        }
    }
}

pub fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Fixed>>,
    look: Res<Look>,
    mut players: Query<(&mut Transform, &mut Player)>,
) {
    let Ok((mut transform, mut player)) = players.single_mut() else {
        return;
    };

    // Movement is relative to where the camera is looking, so W always means
    // "away from the camera" no matter which way you have orbited around.
    let forward = Vec3::new(-look.yaw.sin(), 0.0, -look.yaw.cos());
    let right = Vec3::new(look.yaw.cos(), 0.0, -look.yaw.sin());

    let mut dir = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        dir += forward;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        dir -= forward;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        dir -= right;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        dir += right;
    }
    if dir != Vec3::ZERO {
        dir = dir.normalize();
    }

    let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
        RUN_SPEED
    } else {
        WALK_SPEED
    };
    let step = dir * speed * time.delta_secs();
    transform.translation.x += step.x;
    transform.translation.z += step.z;

    // Face where the camera looks, always - not the direction of travel.
    // Turning toward the movement meant walking backwards turned the character
    // round to stare into the camera, and standing still kept them that way.
    // Strafing now moves sideways while the body stays facing forward.
    transform.rotation = Quat::from_rotation_y(look.yaw);

    if keys.just_pressed(KeyCode::Space) && player.grounded {
        player.velocity_y = JUMP_SPEED;
        player.grounded = false;
    }

    transform.translation.x = transform.translation.x.clamp(-WORLD_HALF, WORLD_HALF);
    transform.translation.z = transform.translation.z.clamp(-WORLD_HALF, WORLD_HALF);
}

/// Keeps the carried lamp on the player's right hip, a little ahead of the body.
pub fn carry_lamp(
    mode: Res<Mode>,
    look: Res<Look>,
    players: Query<&Transform, (With<Player>, Without<PlayerLamp>)>,
    mut lamps: Query<(&mut Transform, &mut Visibility), (With<PlayerLamp>, Without<Player>)>,
) {
    let Ok(player) = players.single() else {
        return;
    };

    let yaw = look.yaw;
    let forward = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let spot = player.translation + forward * 0.45 + right * 0.28 + Vec3::Y * 0.15;

    // while driving the car's own headlights do the work
    let visible = if *mode == Mode::OnFoot {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };

    for (mut transform, mut visibility) in &mut lamps {
        transform.translation = spot;
        transform.rotation = Quat::from_rotation_y(yaw);
        *visibility = visible;
    }
}

pub fn apply_gravity(time: Res<Time<Fixed>>, mut players: Query<(&mut Transform, &mut Player)>) {
    let Ok((mut transform, mut player)) = players.single_mut() else {
        return;
    };

    player.velocity_y += GRAVITY * time.delta_secs();
    transform.translation.y += player.velocity_y * time.delta_secs();

    let floor = PLAYER_HEIGHT * 0.5;
    if transform.translation.y <= floor {
        transform.translation.y = floor;
        player.velocity_y = 0.0;
        player.grounded = true;
    }
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedUpdate,
            walk.run_if(on_foot).run_if(playing).in_set(GameSet::Movement),
        )
        .add_systems(
            FixedUpdate,
            apply_gravity.run_if(playing).in_set(GameSet::Movement),
        )
        // the lamp is presentation, so it belongs in Update with the camera
        .add_systems(Update, carry_lamp.in_set(GameSet::Camera));
    }
}
