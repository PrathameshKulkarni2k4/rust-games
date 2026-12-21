//! The body on foot: walking, turning to face travel, jumping, gravity.

use bevy::prelude::*;
use bevy::time::Fixed;

use crate::camera::Look;
use crate::feedback::{hit, Feedback};
use crate::config::*;
use crate::shared::{on_foot, GameSet};
use crate::ui::playing;

#[derive(Component)]
pub struct Player {
    pub velocity_y: f32,
    /// Horizontal velocity. Movement accelerates toward a target instead of
    /// stepping the position, which is what makes weight and momentum possible.
    pub velocity: Vec3,
    pub grounded: bool,
    /// Time left in which a jump still counts after leaving the ground.
    pub coyote: f32,
    /// Time left on a jump pressed slightly too early.
    pub jump_buffer: f32,
    /// The rise has already been cut short this jump.
    pub jump_cut_used: bool,
    /// Downward speed at the moment of touchdown, consumed by the landing beat.
    pub landing_impact: f32,
}

impl Default for Player {
    fn default() -> Self {
        Player {
            velocity_y: 0.0,
            velocity: Vec3::ZERO,
            coyote: 0.0,
            jump_buffer: 0.0,
            jump_cut_used: false,
            landing_impact: 0.0,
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

    let running = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let top_speed = if running { RUN_SPEED } else { WALK_SPEED };
    let dt = time.delta_secs();

    // Accelerate toward the wished velocity instead of teleporting the position.
    // Every open-source controller does this; without it a character has no
    // weight, cannot build momentum and stops dead the instant a key is released.
    let target = dir * top_speed;
    let rate = if player.grounded {
        if dir == Vec3::ZERO {
            GROUND_FRICTION
        } else {
            GROUND_ACCEL
        }
    } else if dir == Vec3::ZERO {
        AIR_ACCEL * 0.4
    } else {
        AIR_ACCEL
    };

    let difference = target - player.velocity;
    let step = rate * dt;
    player.velocity += if difference.length() > step {
        difference.normalize() * step
    } else {
        difference
    };
    player.velocity.y = 0.0;

    transform.translation += player.velocity * dt;

    if dir != Vec3::ZERO {
        // Turn toward the movement direction at a limited rate rather than
        // snapping. An instant turn makes strafing look like the model is being
        // dragged round a corner; a real body pivots.
        let facing = transform.translation + dir;
        let target_rotation = Transform::from_translation(transform.translation)
            .looking_at(facing, Vec3::Y)
            .rotation;
        transform.rotation = transform
            .rotation
            .rotate_towards(target_rotation, TURN_RATE * dt);
    }

    // Coyote time: a jump still works for a moment after walking off a ledge.
    player.coyote = if player.grounded {
        COYOTE_TIME
    } else {
        (player.coyote - dt).max(0.0)
    };

    // Jump buffering: a jump pressed just before landing fires on touchdown.
    if keys.just_pressed(KeyCode::Space) {
        player.jump_buffer = JUMP_BUFFER;
    } else {
        player.jump_buffer = (player.jump_buffer - dt).max(0.0);
    }

    if player.jump_buffer > 0.0 && (player.grounded || player.coyote > 0.0) {
        player.velocity_y = JUMP_SPEED;
        player.grounded = false;
        player.coyote = 0.0;
        player.jump_buffer = 0.0;
        player.jump_cut_used = false;
    }

    // Variable height: let go early and the rise is cut short.
    if !keys.pressed(KeyCode::Space)
        && !player.grounded
        && player.velocity_y > 0.0
        && !player.jump_cut_used
    {
        player.velocity_y *= JUMP_CUT;
        player.jump_cut_used = true;
    }

    transform.translation.x = transform.translation.x.clamp(-WORLD_HALF, WORLD_HALF);
    transform.translation.z = transform.translation.z.clamp(-WORLD_HALF, WORLD_HALF);
}

/// A short camera dip when the feet hit the ground, scaled by the drop.
/// There is no landing clip in the pack, so the camera carries the beat.
pub fn landing_beat(
    mut players: Query<&mut Player>,
    mut feedback: ResMut<Feedback>,
) {
    let Ok(mut player) = players.single_mut() else {
        return;
    };

    let impact = player.landing_impact;
    player.landing_impact = 0.0;

    // a step down a kerb should not shake the screen
    if impact > 3.0 {
        let strength = ((impact - 3.0) * 0.012).min(0.10);
        hit(&mut feedback, strength, 0.0);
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
        if !player.grounded {
            // record the impact before it is wiped, so the camera can react to a
            // landing in proportion to how hard it was
            player.landing_impact = (-player.velocity_y).max(0.0);
        }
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
        .add_systems(Update, landing_beat.run_if(playing));
    }
}
