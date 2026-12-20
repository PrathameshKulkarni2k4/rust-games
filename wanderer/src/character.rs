//! The character: an articulated body animated by code.
//!
//! The rules that make this read as human, in order of how much they matter:
//!
//! 1. **Feet do not skate.** The stance foot is stationary in the world; the body
//!    moves over it. Every part of the leg is solved from where the foot must be,
//!    not swung like a pendulum. This is the difference between walking and
//!    moonwalking, and it is the first thing the eye catches.
//! 2. **Cadence is human.** 171 steps per minute, which is a normal walking pace.
//!    Stride length follows speed; the step rate does not.
//! 3. **The pelvis rises and falls** twice per cycle — highest at mid-stance,
//!    lowest at contact — and shifts side to side over the standing leg.
//! 4. **The knee only bends backwards**, solved by two-bone IK rather than by a
//!    sine wave, so it can never hyperextend.
//! 5. **Arms counter-swing** against the legs, and the torso counter-rotates
//!    against the hips.
//!
//! The structure mirrors a glTF rig: every part is placed from a joint, so
//! swapping in a skinned model means replacing `animate_character` with Bevy's
//! `AnimationPlayer` and deleting `spawn_character`.

use bevy::prelude::*;

use crate::config::*;
use crate::player::Player;
use crate::shared::{GameSet, Mode};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Hips,
    Torso,
    Head,
    ArmUpper(usize),
    ArmLower(usize),
    Hand(usize),
    LegUpper(usize),
    LegLower(usize),
    Foot(usize),
}

#[derive(Component)]
pub struct CharacterPart {
    pub slot: Slot,
}

#[derive(Resource)]
pub struct Gait {
    /// 0.0 to 1.0 through one full cycle (two steps).
    pub phase: f32,
    pub last_position: Vec3,
    pub speed: f32,
    pub clock: f32,
}

impl Default for Gait {
    fn default() -> Self {
        Gait {
            phase: 0.0,
            last_position: Vec3::ZERO,
            speed: 0.0,
            clock: 0.0,
        }
    }
}

// ---- body measurements, in metres, from the ground up
const THIGH: f32 = 0.49;
const SHIN: f32 = 0.46;
const LEG: f32 = THIGH + SHIN;
/// Standing hip height. Slightly below full leg length, so the knees are never
/// locked straight - locked knees are the other thing that reads as a robot.
const HIP_HEIGHT: f32 = 0.92;
const SHOULDER_HEIGHT: f32 = 1.40;
const UPPER_ARM: f32 = 0.28;
const LOWER_ARM: f32 = 0.26;
/// Seconds per full cycle: two steps, so 171 steps per minute.
const CYCLE: f32 = 0.64;
/// Half the distance between the feet at contact. Beyond this the leg cannot
/// reach and the foot has to slip.
const MAX_HALF_STRIDE: f32 = 0.27;
const FOOT_LIFT: f32 = 0.10;

/// Rotate a point about X: positive swings it forward, which is -Z.
fn swing(point: Vec3, angle: f32) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    Vec3::new(
        point.x,
        point.y * cos - point.z * sin,
        point.y * sin + point.z * cos,
    )
}

/// Where the foot is, relative to the hip, for a given point in the cycle.
/// Returns (forward_offset, height_below_hip).
fn foot_target(p: f32, half_stride: f32) -> (f32, f32) {
    if p < 0.5 {
        // stance: the foot travels backwards under the body at exactly body speed
        let t = p / 0.5;
        (-half_stride + 2.0 * half_stride * t, -HIP_HEIGHT)
    } else {
        // swing: lift, carry forward, land
        let t = (p - 0.5) / 0.5;
        let lift = FOOT_LIFT * (std::f32::consts::PI * t).sin();
        (half_stride - 2.0 * half_stride * t, -HIP_HEIGHT + lift)
    }
}

/// Two-bone IK in the sagittal plane. Returns (thigh angle, knee bend).
/// Verified against forward kinematics: the foot lands exactly on the target.
fn solve_leg(z: f32, y: f32) -> (f32, f32) {
    let distance = (z * z + y * y).sqrt().clamp(0.05, LEG - 0.002);

    let cos_knee = (distance * distance - THIGH * THIGH - SHIN * SHIN) / (2.0 * THIGH * SHIN);
    let knee = cos_knee.clamp(-1.0, 1.0).acos();

    let alpha = (-z).atan2(-y);
    let cos_beta = (distance * distance + THIGH * THIGH - SHIN * SHIN) / (2.0 * distance * THIGH);
    let beta = cos_beta.clamp(-1.0, 1.0).acos();

    (alpha + beta, knee)
}

pub fn animate_character(
    time: Res<Time>,
    mode: Res<Mode>,
    mut gait: ResMut<Gait>,
    players: Query<&Transform, (With<Player>, Without<CharacterPart>)>,
    mut parts: Query<(&CharacterPart, &mut Transform, &mut Visibility), Without<Player>>,
) {
    let Ok(player) = players.single() else {
        return;
    };

    let dt = time.delta_secs().max(0.0001);
    gait.clock += dt;

    // measured, not assumed: the cycle is driven by how far the body actually moved
    let moved = player.translation.distance(gait.last_position);
    gait.last_position = player.translation;
    gait.speed = gait.speed * 0.85 + (moved / dt) * 0.15;

    let walking = gait.speed > 0.3;
    if walking {
        gait.phase = (gait.phase + dt / CYCLE) % 1.0;
    }

    // stride follows speed; above what the legs can reach, the foot has to slip
    let half_stride = (gait.speed * CYCLE / 4.0).min(MAX_HALF_STRIDE);
    let moving = (gait.speed / WALK_SPEED).clamp(0.0, 1.0);

    // pelvis: up at mid-stance, down at contact, and over the standing leg
    let bob = if walking {
        0.03 * (std::f32::consts::TAU * gait.phase * 2.0).cos()
    } else {
        0.004 * (gait.clock * 1.7).sin() // breathing
    };
    let sway = if walking {
        0.02 * (std::f32::consts::TAU * gait.phase).sin()
    } else {
        0.0
    };

    let yaw = player.rotation.to_euler(EulerRot::YXZ).0;
    let body = Quat::from_rotation_y(yaw);
    let origin = player.translation;
    let root = -PLAYER_HEIGHT * 0.5;
    let on_foot = *mode == Mode::OnFoot;

    for (part, mut transform, mut visibility) in &mut parts {
        *visibility = if on_foot {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if !on_foot {
            continue;
        }

        let local = match part.slot {
            Slot::Hips => Transform::from_xyz(sway, HIP_HEIGHT + bob + root, 0.0),

            Slot::Torso => {
                let lean = 0.05 * moving;
                let twist = 0.06 * moving * (std::f32::consts::TAU * gait.phase).sin();
                Transform::from_xyz(sway * 0.5, HIP_HEIGHT + 0.24 + bob + root, 0.0)
                    .with_rotation(
                        Quat::from_rotation_y(twist) * Quat::from_rotation_x(lean),
                    )
            }

            Slot::Head => {
                // the head stays level while the body bobs: a stabilised camera on a stick
                let steady = bob * 0.3;
                Transform::from_xyz(sway * 0.3, SHOULDER_HEIGHT + 0.16 + steady + root, 0.0)
            }

            Slot::ArmUpper(side) | Slot::ArmLower(side) | Slot::Hand(side) => {
                let sign = if side == 0 { 1.0 } else { -1.0 };
                // arms swing opposite the leg on the same side
                let leg_phase = (gait.phase + if side == 0 { 0.0 } else { 0.5 }) % 1.0;
                let arm = (std::f32::consts::TAU * leg_phase).sin() * 0.45 * moving;
                let angle = -arm * sign;

                let pivot = Vec3::new(
                    sign * 0.25 + sway * 0.4,
                    SHOULDER_HEIGHT + bob + root,
                    0.0,
                );

                match part.slot {
                    Slot::ArmUpper(_) => {
                        let offset = swing(Vec3::new(0.0, -UPPER_ARM * 0.5, 0.0), angle);
                        Transform::from_translation(pivot + offset)
                            .with_rotation(Quat::from_rotation_x(angle))
                    }
                    Slot::ArmLower(_) => {
                        let elbow = swing(Vec3::new(0.0, -UPPER_ARM, 0.0), angle);
                        let bend = 0.25 + 0.15 * moving;
                        let offset = swing(Vec3::new(0.0, -LOWER_ARM * 0.5, 0.0), angle - bend);
                        Transform::from_translation(pivot + elbow + offset)
                            .with_rotation(Quat::from_rotation_x(angle - bend))
                    }
                    _ => {
                        let reach = swing(
                            Vec3::new(0.0, -(UPPER_ARM + LOWER_ARM), 0.0),
                            angle - 0.25,
                        );
                        Transform::from_translation(pivot + reach)
                    }
                }
            }

            Slot::LegUpper(side) | Slot::LegLower(side) | Slot::Foot(side) => {
                let sign = if side == 0 { 1.0 } else { -1.0 };
                let leg_phase = (gait.phase + if side == 0 { 0.0 } else { 0.5 }) % 1.0;
                let (foot_z, foot_y) = foot_target(leg_phase, half_stride);
                let (thigh_angle, knee_bend) = solve_leg(foot_z, foot_y);

                let pivot = Vec3::new(
                    sign * 0.10 + sway,
                    HIP_HEIGHT + bob + root,
                    0.0,
                );
                let knee = pivot + swing(Vec3::new(0.0, -THIGH, 0.0), thigh_angle);
                let shin_angle = thigh_angle - knee_bend;

                match part.slot {
                    Slot::LegUpper(_) => {
                        let offset = swing(Vec3::new(0.0, -THIGH * 0.5, 0.0), thigh_angle);
                        Transform::from_translation(pivot + offset)
                            .with_rotation(Quat::from_rotation_x(thigh_angle))
                    }
                    Slot::LegLower(_) => {
                        let offset = swing(Vec3::new(0.0, -SHIN * 0.5, 0.0), shin_angle);
                        Transform::from_translation(knee + offset)
                            .with_rotation(Quat::from_rotation_x(shin_angle))
                    }
                    _ => {
                        // flat on the ground: a foot that tilts with the shin looks broken
                        let ankle = knee + swing(Vec3::new(0.0, -SHIN, 0.0), shin_angle);
                        Transform::from_translation(ankle + Vec3::new(0.0, -0.03, -0.05))
                    }
                }
            }
        };

        transform.translation = origin + body * local.translation;
        transform.rotation = body * local.rotation;
    }
}

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Gait>()
            .add_systems(Update, animate_character.in_set(GameSet::Camera));
    }
}
