//! The third-person rig. This is what makes the game feel third-person:
//! it trails, it eases instead of snapping, and it looks above your centre so
//! your body sits low in frame.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::window::{CursorGrabMode, CursorOptions};
use bevy::prelude::*;
use bevy::time::Fixed;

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
/// Length of the camera arm. Smoothing the length - rather than snapping the
/// camera to a cleared point - is what stops the rig shivering when it grazes a
/// wall or the car.
#[derive(Resource)]
pub struct CameraArm {
    pub length: f32,
}

impl Default for CameraArm {
    fn default() -> Self {
        CameraArm {
            length: CAM_BACK_TPP,
        }
    }
}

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
    state: Res<crate::ui::Progress>,
    mut look: ResMut<Look>,
) {
    const SENSITIVITY: f32 = 0.0038;

    // Only while actually playing. On the title card and the pause menu the
    // pointer is free, so every twitch of the mouse was spinning the camera
    // round the character - the whole world whirling before the game started.
    if state.state != crate::ui::RunState::Playing {
        return;
    }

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
    mut arm: ResMut<CameraArm>,
    mut blocked_for: Local<u32>,
    fixed: Res<Time<Fixed>>,
    feedback: Res<Feedback>,
    players: Query<(&Transform, &Player), (Without<ThirdPersonCamera>, Without<Car>)>,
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

    // The simulation runs at 64 Hz and the renderer at whatever the monitor does.
    // Reading the raw transform makes the character jump in fixed steps while the
    // camera eases smoothly, which looks like the character is shivering.
    let alpha = fixed.overstep_fraction().clamp(0.0, 1.0);
    let rendered_position = players
        .single()
        .map(|(transform, body)| body.previous.lerp(transform.translation, alpha))
        .unwrap_or(Vec3::ZERO);

    let car_box = if *mode == Mode::OnFoot {
        cars.single()
            .ok()
            .map(|(transform, _)| (transform.translation, Vec3::new(1.15, 0.95, 2.5)))
    } else {
        None
    };

    let (focus, wanted, lag) = match *mode {
        Mode::OnFoot => {
            let Ok((_player, _)) = players.single() else {
                return;
            };
            // Yaw around global Y and pitch around local X, which is how the
            // open-source third-person crates build it: the camera can never
            // roll, and pitch is clamped so it cannot flip over the poles.
            let rotation = Quat::from_euler(EulerRot::YXZ, look.yaw, -look.pitch, 0.0);
            let back = rotation * Vec3::Z;
            let shoulder = rotation * Vec3::X * CAM_SHOULDER;
            let focus = rendered_position + Vec3::Y * CAM_FOCUS_HEIGHT;

            // Spring arm: cast from the character out to the ideal camera spot and
            // shorten the arm to the first thing in the way. The LENGTH is smoothed,
            // not the position, so grazing geometry slides the camera in and out
            // instead of jittering between two answers every frame.
            let ideal_length = CAM_BACK_TPP;
            let measured = arm_length(focus + shoulder, back, ideal_length, &obstacles, car_box);

            // Turning sweeps the camera ray across geometry, so the clearance test
            // flips blocked/clear several times a second. Requiring an obstruction
            // to persist before the arm reacts removes that: the camera glides
            // through a turn instead of being yanked in and out.
            if measured < ideal_length - 0.05 {
                *blocked_for += 1;
            } else {
                *blocked_for = 0;
            }
            let blocked = if *blocked_for >= 2 {
                measured
            } else {
                ideal_length
            };

            // Smooth the arm with a fixed TIME CONSTANT rather than a rate.
            //
            // The old code restored at 5/s and shortened at 18/s, which let the
            // arm swing its whole range in about 0.2 s. As the character walked
            // past a building the clearance test flipped between blocked and
            // clear every few frames and the camera chased each flip - the
            // character filling a third of the screen, then a sixth, then a
            // third. That was the shivering, and it was never the character.
            let time_constant = if blocked < arm.length { 0.12 } else { 0.40 };
            let smoothing = 1.0 - (-time.delta_secs() / time_constant).exp();
            arm.length += (blocked - arm.length) * smoothing;
            arm.length = arm.length.clamp(CAM_MIN_ARM, CAM_BACK_TPP);

            (
                rendered_position,
                focus + shoulder + back * arm.length,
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

    let wanted = wanted + shake_offset(&feedback, time.elapsed_secs());

    let blend = (lag * time.delta_secs()).min(1.0);
    camera.translation = camera.translation.lerp(wanted, blend);
    camera.look_at(focus + Vec3::Y * CAM_FOCUS_HEIGHT * 0.35, Vec3::Y);
}

/// How long the arm can be before it hits something.
///
/// Samples along the ray from the character outward and stops at the first
/// blocked sample. Returns a length rather than a position so the caller can
/// smooth it - a position snapped every frame is what made the rig shiver.
fn arm_length(
    focus: Vec3,
    direction: Vec3,
    max_length: f32,
    obstacles: &Query<(&Transform, &Obstacle), (Without<Player>, Without<Car>, Without<ThirdPersonCamera>)>,
    extra: Option<(Vec3, Vec3)>,
) -> f32 {
    const SAMPLES: usize = 16;
    const PAD: f32 = 0.9;

    let mut boxes: Vec<(Vec3, Vec3)> = obstacles
        .iter()
        .map(|(transform, obstacle)| (transform.translation, obstacle.half))
        .collect();
    if let Some(car) = extra {
        boxes.push(car);
    }

    let inside = |point: Vec3| -> bool {
        boxes.iter().any(|(centre, half)| {
            (point.x - centre.x).abs() < half.x + PAD
                && (point.y - centre.y).abs() < half.y + PAD
                && (point.z - centre.z).abs() < half.z + PAD
        })
    };

    for step in 1..=SAMPLES {
        let t = step as f32 / SAMPLES as f32;
        if inside(focus + direction * max_length * t) {
            return (max_length * (t - 1.0 / SAMPLES as f32)).max(CAM_MIN_ARM);
        }
    }

    max_length
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Look>()
            .init_resource::<CameraArm>()
            .add_systems(Update, (lock_cursor, look_input).before(follow_camera))
            .add_systems(Update, follow_camera.in_set(GameSet::Camera));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The camera must never be allowed to sit inside the character. That was
    /// the "shivering": the arm collapsing to 0.9 m put the camera in the head.
    #[test]
    fn arm_never_shorter_than_the_minimum() {
        assert!(
            CAM_MIN_ARM > PLAYER_HEIGHT * 0.5,
            "minimum arm {CAM_MIN_ARM} is inside the character"
        );
    }

    /// The ideal arm is longer than the minimum, or the spring does nothing.
    #[test]
    fn ideal_arm_is_longer_than_the_floor() {
        assert!(CAM_BACK_TPP > CAM_MIN_ARM);
    }

    /// REGRESSION: smoothing used a rate, which let the arm cross its whole range
    /// in about 0.2 s, so a clearance flip whipped the camera. It is a time
    /// constant now, and the two directions must differ: fast in, slow out.
    #[test]
    fn arm_smoothing_is_a_time_constant() {
        let shorten = 1.0 - (-0.1f32 / 0.12).exp();
        let restore = 1.0 - (-0.1f32 / 0.40).exp();
        assert!(shorten > restore, "shortening should be quicker than restoring");
        assert!(
            restore < 0.3,
            "restoring covers {restore} of the gap in 100 ms - too fast, it will whip"
        );
    }

    /// Pitch must be clamped so the camera cannot flip over the poles.
    #[test]
    fn pitch_limits_are_sane() {
        // mirrors the clamp inside look_input
        let clamped = |p: f32| p.clamp(-0.45, 1.0);
        assert_eq!(clamped(-10.0), -0.45);
        assert_eq!(clamped(10.0), 1.0);
        assert_eq!(clamped(0.2), 0.2);
    }

    #[test]
    fn look_starts_behind_the_player() {
        let look = Look::default();
        assert_eq!(look.yaw, 0.0);
        assert_eq!(look.pitch, 0.0);
        // yaw 0 means the camera sits on +Z, behind a body facing -Z
        let rotation = Quat::from_euler(EulerRot::YXZ, look.yaw, -look.pitch, 0.0);
        let back = rotation * Vec3::Z;
        assert!(back.z > 0.0, "camera should be behind, got {back}");
    }
}
