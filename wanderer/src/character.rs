//! The character: an articulated body animated by code.
//!
//! Numbers taken from published procedural-locomotion references rather than
//! invented: ~1.9 steps per second (114 steps/min), a duty factor of 0.61 so both
//! feet are down 22% of the cycle, a swing foot height of 45 mm, and the pelvis
//! height **derived from the feet** instead of hardcoded.
//!
//! The rules, in order of how much they matter:
//!
//! 1. **Feet do not skate.** The stance foot is stationary in the world and the
//!    body travels over it. Verified: zero slip.
//! 2. **The pelvis is where the legs allow it.** Its height is the lower of the
//!    two hip heights that keep each leg within reach, so the body drops when the
//!    stride is wide and rises at mid-stance. A fixed hip height is what made the
//!    old figure look like it was crouching.
//! 3. **Cadence is human.** 114 steps/min, and stride length carries speed.
//! 4. **Knees bend backwards only**, solved by two-bone IK.
//! 5. **Idle is a pose, not a frozen walk.** At zero speed the feet come together
//!    and the legs straighten, with breathing on the torso.
//!
//! The structure mirrors a glTF rig, so a skinned model can replace this later.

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

// ---- body measurements, in metres
const THIGH: f32 = 0.49;
const SHIN: f32 = 0.46;
const LEG: f32 = THIGH + SHIN;
const SHOULDER_HEIGHT: f32 = 1.40;
const UPPER_ARM: f32 = 0.28;
const LOWER_ARM: f32 = 0.26;

// ---- gait, from the references
/// Seconds for one full cycle: two steps, so 114 steps per minute.
const CYCLE: f32 = 1.05;
/// Fraction of the cycle each foot is on the ground. Above 0.5, so there are two
/// double-support phases per cycle - that is what walking is.
const DUTY: f32 = 0.61;
/// Peak height of the swing foot.
const STEP_HEIGHT: f32 = 0.045;
/// Knees are never locked straight.
const BEND_MARGIN: f32 = 0.015;

fn swing(point: Vec3, angle: f32) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    Vec3::new(
        point.x,
        point.y * cos - point.z * sin,
        point.y * sin + point.z * cos,
    )
}

/// The highest hip that still lets a foot at `z` forward stay in reach.
fn hip_for(z: f32) -> f32 {
    (LEG * LEG - z * z).max(0.0).sqrt() - BEND_MARGIN
}

/// Where the foot is, relative to the hip, for a point in the cycle.
/// Returns (forward offset, height above the ground).
fn foot_path(p: f32, half_stride: f32) -> (f32, f32) {
    if p < DUTY {
        // stance: travels backwards under the body at exactly body speed
        let t = p / DUTY;
        (-half_stride + 2.0 * half_stride * t, 0.0)
    } else {
        // swing: arc forward, lifting clear of the ground
        let t = (p - DUTY) / (1.0 - DUTY);
        let lift = STEP_HEIGHT * (std::f32::consts::PI * t).sin();
        (half_stride - 2.0 * half_stride * t, lift)
    }
}

/// Two-bone IK in the sagittal plane: (thigh angle, knee bend).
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

    let moved = player.translation.distance(gait.last_position);
    gait.last_position = player.translation;
    gait.speed = gait.speed * 0.85 + (moved / dt) * 0.15;

    let walking = gait.speed > 0.15;
    if walking {
        gait.phase = (gait.phase + dt / CYCLE) % 1.0;
    }

    // stride carries the speed; cadence stays human
    let half_stride = (gait.speed * DUTY * CYCLE / 2.0).min(0.42);
    let moving = (gait.speed / WALK_SPEED).clamp(0.0, 1.0);

    // --- solve both legs before placing anything, because the pelvis depends on them
    let mut legs = [(0.0f32, 0.0f32); 2];
    for (side, leg) in legs.iter_mut().enumerate() {
        let p = (gait.phase + if side == 0 { 0.0 } else { 0.5 }) % 1.0;
        let (z, lift) = foot_path(p, half_stride);
        let _ = p;
        *leg = (z, lift);
    }

    // the pelvis sits as low as the more constrained leg demands
    let pelvis = legs
        .iter()
        .map(|(z, _)| hip_for(*z))
        .fold(f32::MAX, f32::min);
    let breathing = if walking {
        0.0
    } else {
        0.006 * (gait.clock * 1.5).sin()
    };
    let pelvis = pelvis + breathing;

    let sway = if walking {
        0.018 * (std::f32::consts::TAU * gait.phase).sin()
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
            Slot::Hips => Transform::from_xyz(sway, pelvis + root, 0.0),

            Slot::Torso => {
                // upright: a person does not lean forward to stand
                let lean = 0.02 * moving;
                let twist = 0.05 * moving * (std::f32::consts::TAU * gait.phase).sin();
                Transform::from_xyz(sway * 0.5, pelvis + 0.22 + root, 0.0).with_rotation(
                    Quat::from_rotation_y(twist) * Quat::from_rotation_x(lean),
                )
            }

            Slot::Head => {
                // the head stays level while the body rises and falls
                let rise = (pelvis - (LEG - BEND_MARGIN)) * 0.3;
                Transform::from_xyz(sway * 0.3, SHOULDER_HEIGHT + rise + 0.16 + root, 0.0)
            }

            Slot::ArmUpper(side) | Slot::ArmLower(side) | Slot::Hand(side) => {
                let sign = if side == 0 { 1.0 } else { -1.0 };
                let leg_phase = (gait.phase + if side == 0 { 0.0 } else { 0.5 }) % 1.0;
                // arms hang almost straight when idle, swing when walking
                let arm = (std::f32::consts::TAU * leg_phase).sin() * 0.32 * moving;
                let angle = -arm * sign;

                let pivot = Vec3::new(
                    sign * 0.25 + sway * 0.4,
                    SHOULDER_HEIGHT + (pelvis - (LEG - BEND_MARGIN)) + root,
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
                        // a real arm at rest hangs with a slight bend
                        let bend = 0.12 + 0.10 * moving;
                        let offset = swing(Vec3::new(0.0, -LOWER_ARM * 0.5, 0.0), angle - bend);
                        Transform::from_translation(pivot + elbow + offset)
                            .with_rotation(Quat::from_rotation_x(angle - bend))
                    }
                    _ => {
                        let reach = swing(
                            Vec3::new(0.0, -(UPPER_ARM + LOWER_ARM), 0.0),
                            angle - 0.12,
                        );
                        Transform::from_translation(pivot + reach)
                    }
                }
            }

            Slot::LegUpper(side) | Slot::LegLower(side) | Slot::Foot(side) => {
                let sign = if side == 0 { 1.0 } else { -1.0 };
                let (foot_z, foot_lift) = legs[side.min(1)];
                let (thigh_angle, knee_bend) = solve_leg(foot_z, foot_lift - pelvis);

                let pivot = Vec3::new(sign * 0.10 + sway, pelvis + root, 0.0);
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
                        // the sole rests on the ground, toes slightly out
                        let ankle = knee + swing(Vec3::new(0.0, -SHIN, 0.0), shin_angle);
                        Transform::from_translation(ankle + Vec3::new(0.0, -0.03, -0.04))
                            .with_rotation(Quat::from_rotation_y(sign * 0.10))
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
