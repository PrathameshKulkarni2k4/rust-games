//! The third-person rig. This is what makes the game feel third-person:
//! it trails, it eases instead of snapping, and it looks above your centre so
//! your body sits low in frame.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::feedback::{shake_offset, Feedback};
use crate::world::Obstacle;
use crate::shared::{GameSet, Mode};

#[derive(Component)]
pub struct ThirdPersonCamera;

pub fn follow_camera(
    mode: Res<Mode>,
    time: Res<Time>,
    feedback: Res<Feedback>,
    players: Query<&Transform, (With<Player>, Without<ThirdPersonCamera>, Without<Car>)>,
    cars: Query<(&Transform, &Car), (Without<ThirdPersonCamera>, Without<Player>)>,
    obstacles: Query<
        (&Transform, &Obstacle),
        (Without<Player>, Without<Car>, Without<ThirdPersonCamera>),
    >,
    mut cameras: Query<&mut Transform, (With<ThirdPersonCamera>, Without<Player>, Without<Car>)>,
) {
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };

    let (focus, wanted, lag) = match *mode {
        Mode::OnFoot => {
            let Ok(player) = players.single() else {
                return;
            };
            (
                player.translation,
                player.translation + CAM_OFFSET_WALK,
                CAM_LAG_WALK,
            )
        }
        Mode::Driving => {
            let Ok((car_transform, car)) = cars.single() else {
                return;
            };
            let rotation = Quat::from_rotation_y(car.heading);
            let behind = rotation * Vec3::Z;
            (
                car_transform.translation,
                car_transform.translation + behind * CAM_BACK_DRIVE + Vec3::Y * CAM_UP_DRIVE,
                CAM_LAG_DRIVE,
            )
        }
    };

    // Pull the *target* out of any building before easing toward it. Clamping the
    // result instead makes the follow and the clearance fight each frame, which
    // reads as the camera shivering against a wall.
    let wanted = pull_clear(focus, wanted, &obstacles) + shake_offset(&feedback, time.elapsed_secs());

    let blend = (lag * time.delta_secs()).min(1.0);
    camera.translation = camera.translation.lerp(wanted, blend);
    camera.look_at(focus + Vec3::Y * 1.2, Vec3::Y);
}

/// Slide a point toward the body until it is outside every building.
fn pull_clear(
    focus: Vec3,
    wanted: Vec3,
    obstacles: &Query<(&Transform, &Obstacle), (Without<Player>, Without<Car>, Without<ThirdPersonCamera>)>,
) -> Vec3 {
    let boxes: Vec<(Vec3, Vec3)> = obstacles
        .iter()
        .map(|(transform, obstacle)| (transform.translation, obstacle.half))
        .collect();

    let inside = |point: Vec3| -> bool {
        boxes.iter().any(|(centre, half)| {
            (point.x - centre.x).abs() < half.x + 1.0
                && (point.y - centre.y).abs() < half.y + 1.0
                && (point.z - centre.z).abs() < half.z + 1.0
        })
    };

    if !inside(wanted) {
        return wanted;
    }

    let mut step: f32 = 1.0;
    let mut point = wanted;
    let mut guard = 0;
    while inside(point) && guard < 16 {
        step = (step - 0.07).max(0.3);
        point = focus.lerp(wanted, step);
        guard += 1;
    }
    point
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, follow_camera.in_set(GameSet::Camera));
    }
}
