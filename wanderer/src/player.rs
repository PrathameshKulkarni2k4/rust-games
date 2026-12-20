//! The body on foot: walking, turning to face travel, jumping, gravity.

use bevy::prelude::*;
use bevy::time::Fixed;

use crate::config::*;
use crate::shared::{on_foot, GameSet};
use crate::ui::playing;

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
    mut players: Query<(&mut Transform, &mut Player)>,
) {
    let Ok((mut transform, mut player)) = players.single_mut() else {
        return;
    };

    let mut dir = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        dir.z -= 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        dir.z += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        dir.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        dir.x += 1.0;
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

    if dir != Vec3::ZERO {
        let facing = transform.translation + dir;
        transform.look_at(facing, Vec3::Y);
    }

    if keys.just_pressed(KeyCode::Space) && player.grounded {
        player.velocity_y = JUMP_SPEED;
        player.grounded = false;
    }

    transform.translation.x = transform.translation.x.clamp(-WORLD_HALF, WORLD_HALF);
    transform.translation.z = transform.translation.z.clamp(-WORLD_HALF, WORLD_HALF);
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
        );
    }
}
