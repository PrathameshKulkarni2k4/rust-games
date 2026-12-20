//! Collision: push any moving body out of any building it is inside, along the
//! shallowest axis, so walls read as walls instead of shoving you sideways.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::police::Cop;
use crate::shared::GameSet;
use crate::ui::playing;
use crate::world::Obstacle;

pub fn collide(
    mut bodies: Query<&mut Transform, (Without<Obstacle>, Or<(With<Player>, With<Car>, With<Cop>)>)>,
    obstacles: Query<(&Transform, &Obstacle), (Without<Player>, Without<Car>, Without<Cop>)>,
) {
    for mut body in &mut bodies {
        for (transform, obstacle) in &obstacles {
            let centre = transform.translation;
            let half = obstacle.half;

            // if the body is above the roof, it is not colliding
            if body.translation.y - PLAYER_HEIGHT * 0.5 > centre.y + half.y {
                continue;
            }

            let dx = body.translation.x - centre.x;
            let dz = body.translation.z - centre.z;
            let overlap_x = half.x + PLAYER_HALF - dx.abs();
            let overlap_z = half.z + PLAYER_HALF - dz.abs();

            if overlap_x > 0.0 && overlap_z > 0.0 {
                if overlap_x < overlap_z {
                    body.translation.x += if dx >= 0.0 { overlap_x } else { -overlap_x };
                } else {
                    body.translation.z += if dz >= 0.0 { overlap_z } else { -overlap_z };
                }
            }
        }
    }
}

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, collide.run_if(playing).in_set(GameSet::Physics));
    }
}
