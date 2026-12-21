//! The third-person rig. This is what makes the game feel third-person:
//! it trails, it eases instead of snapping, and it looks above your centre so
//! your body sits low in frame.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::window::{CursorGrabMode, CursorOptions};
use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::feedback::{shake_offset, Feedback};
use crate::world::Obstacle;
use crate::shared::{GameSet, Mode};

#[derive(Component)]
pub struct ThirdPersonCamera;

/// Where the on-foot camera is looking from. The car camera already turns with
/// the car; on foot the rig was bolted to one fixed offset, so you only ever saw
/// the player's back. This is what makes the world lookable-at.
#[derive(Resource)]
pub struct Look {
    /// Radians around the player. 0 is behind, looking -Z.
    pub yaw: f32,
    /// -1 looking up from below, +1 looking down from above.
    pub pitch: f32,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            yaw: 0.0,
            pitch: 0.0,
        }
    }
}

/// Locks the pointer while playing, the way every third-person game does.
///
/// Without this the pointer drifts to the edge of the window and mouse motion
/// stops arriving - which is why the view could not be turned while walking.
/// `CursorOptions` is a component on the window entity in Bevy 0.20, not a field
/// of `Window`.
pub fn lock_cursor(state: Res<crate::ui::Progress>, mut cursors: Query<&mut CursorOptions>) {
    let locked = state.state == crate::ui::RunState::Playing;

    let wanted_grab = if locked {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };

    for mut options in &mut cursors {
        // Only write when it actually changes. Assigning grab_mode and visible
        // every single frame makes winit re-apply the grab each frame, and on
        // Windows that interferes with the mouse deltas arriving - the view
        // stutters or stops responding while other input is being handled.
        if options.grab_mode != wanted_grab {
            options.grab_mode = wanted_grab;
        }
        if options.visible == locked {
            options.visible = !locked;
        }
    }
}

/// Right-drag to orbit, Q and E to swing the camera for keyboard-only players.
pub fn look_input(
    time: Res<Time>,
    motion: Res<AccumulatedMouseMotion>,
    keys: Res<ButtonInput<KeyCode>>,
    mut look: ResMut<Look>,
) {
    const SENSITIVITY: f32 = 0.0038;

    // Always, with no button held: the character faces wherever the mouse is
    // pointing, the way a browser third-person game works. The body follows
    // look.yaw, so moving the mouse turns the character with the camera.
    look.yaw -= motion.delta.x * SENSITIVITY;
    look.pitch = (look.pitch + motion.delta.y * SENSITIVITY).clamp(-0.45, 1.0);

    let turn = 1.9 * time.delta_secs();
    if keys.pressed(KeyCode::KeyQ) {
        look.yaw += turn;
    }
    if keys.pressed(KeyCode::KeyE) {
        look.yaw -= turn;
    }

    // keep it in range so a long session cannot wind it to 900 radians
    look.yaw = look.yaw.rem_euclid(std::f32::consts::TAU);
}

pub fn follow_camera(
    mode: Res<Mode>,
    time: Res<Time>,
    look: Res<Look>,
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
            // Yaw around global Y and pitch around local X, which is how the
            // open-source third-person crates build it: the camera can never
            // roll, and pitch is clamped so it cannot flip over the poles.
            let rotation =
                Quat::from_euler(EulerRot::YXZ, look.yaw, -look.pitch, 0.0);
            let back = rotation * Vec3::Z * CAM_BACK_TPP;
            let shoulder = rotation * Vec3::X * CAM_SHOULDER;
            let focus = player.translation + Vec3::Y * CAM_FOCUS_HEIGHT;

            (
                player.translation,
                focus + back + shoulder,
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

    // The car is not an Obstacle, so the camera used to pass straight through it
    // and end up inside the body with the screen filled with blue. On foot it is
    // added to the clearance test; while driving the camera is meant to be there.
    let car_box = if *mode == Mode::OnFoot {
        cars.single()
            .ok()
            .map(|(transform, _)| (transform.translation, Vec3::new(1.15, 0.95, 2.5)))
    } else {
        None
    };

    // Pull the *target* out of any building before easing toward it. Clamping the
    // result instead makes the follow and the clearance fight each frame, which
    // reads as the camera shivering against a wall.
    let wanted = pull_clear(focus, wanted, &obstacles, car_box)
        + shake_offset(&feedback, time.elapsed_secs());

    let blend = (lag * time.delta_secs()).min(1.0);
    camera.translation = camera.translation.lerp(wanted, blend);
    camera.look_at(focus + Vec3::Y * CAM_FOCUS_HEIGHT * 0.35, Vec3::Y);
}

/// Slide a point toward the body until it is outside every building.
fn pull_clear(
    focus: Vec3,
    wanted: Vec3,
    obstacles: &Query<(&Transform, &Obstacle), (Without<Player>, Without<Car>, Without<ThirdPersonCamera>)>,
    extra: Option<(Vec3, Vec3)>,
) -> Vec3 {
    let mut boxes: Vec<(Vec3, Vec3)> = obstacles
        .iter()
        .map(|(transform, obstacle)| (transform.translation, obstacle.half))
        .collect();

    if let Some(car) = extra {
        boxes.push(car);
    }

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
        app.init_resource::<Look>()
            .add_systems(Update, (lock_cursor, look_input).before(follow_camera))
            .add_systems(Update, follow_camera.in_set(GameSet::Camera));
    }
}
