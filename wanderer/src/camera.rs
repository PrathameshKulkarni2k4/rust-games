//! The third-person rig. This is what makes the game feel third-person:
//! it trails, it eases instead of snapping, and it looks above your centre so
//! your body sits low in frame.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::world::Obstacle;
use crate::shared::{GameSet, Mode};

#[derive(Component)]
pub struct ThirdPersonCamera;

pub fn follow_camera(
    mode: Res<Mode>,
    time: Res<Time>,
    players: Query<&Transform, (With<Player>, Without<ThirdPersonCamera>, Without<Car>)>,
    cars: Query<(&Transform, &Car), (Without<ThirdPersonCamera>, Without<Player>)>,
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

    let blend = (lag * time.delta_secs()).min(1.0);
    camera.translation = camera.translation.lerp(wanted, blend);
    camera.look_at(focus + Vec3::Y * 1.2, Vec3::Y);
}

/// If the rig has ended up inside a building, slide it toward the body until it
/// is clear. Cheap, and it stops the camera staring at the inside of a wall.
pub fn keep_camera_clear(
    mode: Res<Mode>,
    players: Query<&Transform, (With<Player>, Without<ThirdPersonCamera>, Without<Obstacle>)>,
    cars: Query<&Transform, (With<Car>, Without<ThirdPersonCamera>, Without<Obstacle>)>,
    obstacles: Query<(&Transform, &Obstacle), (Without<Player>, Without<Car>, Without<ThirdPersonCamera>)>,
    mut cameras: Query<&mut Transform, (With<ThirdPersonCamera>, Without<Player>, Without<Car>, Without<Obstacle>)>,
) {
    let focus = match *mode {
        Mode::OnFoot => players.single().ok().map(|transform| transform.translation),
        Mode::Driving => cars.single().ok().map(|transform| transform.translation),
    };
    let Some(focus) = focus else {
        return;
    };
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };

    let boxes: Vec<(Vec3, Vec3)> = obstacles
        .iter()
        .map(|(transform, obstacle)| (transform.translation, obstacle.half))
        .collect();

    let inside = |point: Vec3| -> bool {
        boxes.iter().any(|(centre, half)| {
            (point.x - centre.x).abs() < half.x + 0.8
                && (point.y - centre.y).abs() < half.y + 0.8
                && (point.z - centre.z).abs() < half.z + 0.8
        })
    };

    let mut position = camera.translation;
    let mut guard = 0;
    while inside(position) && guard < 14 {
        position = position.lerp(focus, 0.18);
        guard += 1;
    }
    camera.translation = position;
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (follow_camera, keep_camera_clear)
                .chain()
                .in_set(GameSet::Camera),
        );
    }
}
