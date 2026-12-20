//! The character: an articulated body built from primitives, animated by code.
//!
//! Not a realistic human - that is a sculpted mesh with a texture set and a
//! skeleton, which is art, not code. What this is: a figure with hips, a torso,
//! a head, and two-bone arms and legs that swing from real pivots, so it reads as
//! a person walking rather than a capsule sliding.
//!
//! The structure is deliberately the shape a glTF rig would have: every part is
//! positioned from a joint, so swapping in a skinned model later means replacing
//! `animate_character` with Bevy's `AnimationPlayer` and keeping everything else.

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

/// Where the character's feet are in the walk cycle.
#[derive(Resource, Default)]
pub struct Gait {
    pub phase: f32,
    pub last_position: Vec3,
    pub speed: f32,
}

/// Local-space pivots and lengths, in metres, measured up from the feet.
const HIP_HEIGHT: f32 = 0.95;
const SHOULDER_HEIGHT: f32 = 1.45;
const THIGH: f32 = 0.45;
const SHIN: f32 = 0.42;
const UPPER_ARM: f32 = 0.28;
const LOWER_ARM: f32 = 0.26;

/// Rotate a point about the X axis: positive swings it forward (-Z).
fn swing(point: Vec3, angle: f32) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    Vec3::new(
        point.x,
        point.y * cos - point.z * sin,
        point.y * sin + point.z * cos,
    )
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
    let moved = player.translation.distance(gait.last_position);
    gait.last_position = player.translation;
    // smoothed so a single frame of jitter does not kick the legs
    gait.speed = gait.speed * 0.85 + (moved / dt) * 0.15;

    let walking = gait.speed > 0.4;
    if walking {
        // stride length, not time: faster walk, faster cycle
        gait.phase += gait.speed * 2.4 * dt;
    } else {
        gait.phase *= 0.9;
    }

    let amplitude = (gait.speed / WALK_SPEED).clamp(0.0, 1.0);
    let body = Quat::from_rotation_y(player.rotation.to_euler(EulerRot::YXZ).0);
    let origin = player.translation;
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

        let local = local_transform(part.slot, gait.phase, amplitude);
        transform.translation = origin + body * local.translation;
        transform.rotation = body * local.rotation;
    }
}

/// Position and rotation of one part in the character's local space.
fn local_transform(slot: Slot, phase: f32, amplitude: f32) -> Transform {
    let stride = 0.55 * amplitude;
    let arm_swing = 0.40 * amplitude;

    // legs and arms are half a cycle apart, which is what walking looks like
    let leg = (phase).sin() * stride;
    let arm = (phase).sin() * arm_swing;

    let root_offset = -PLAYER_HEIGHT * 0.5; // parts are authored from the feet up

    match slot {
        Slot::Hips => Transform::from_xyz(0.0, HIP_HEIGHT + root_offset, 0.0),
        Slot::Torso => {
            let lean = amplitude * 0.06;
            Transform::from_xyz(0.0, (HIP_HEIGHT + 0.28) + root_offset, 0.0)
                .with_rotation(Quat::from_rotation_x(lean))
        }
        Slot::Head => Transform::from_xyz(0.0, (SHOULDER_HEIGHT + 0.24) + root_offset, 0.0),
        Slot::ArmUpper(side) => {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let angle = arm * sign;
            let pivot = Vec3::new(sign * 0.20, SHOULDER_HEIGHT + root_offset, 0.0);
            let offset = swing(Vec3::new(0.0, -UPPER_ARM * 0.5, 0.0), angle);
            Transform::from_translation(pivot + offset)
                .with_rotation(Quat::from_rotation_x(angle))
        }
        Slot::ArmLower(side) => {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let angle = arm * sign;
            let pivot = Vec3::new(sign * 0.20, SHOULDER_HEIGHT + root_offset, 0.0);
            let elbow = swing(Vec3::new(0.0, -UPPER_ARM, 0.0), angle);
            let bend = (angle * 0.4).max(-0.5);
            let offset = swing(Vec3::new(0.0, -LOWER_ARM * 0.5, 0.0), angle + bend);
            Transform::from_translation(pivot + elbow + offset)
                .with_rotation(Quat::from_rotation_x(angle + bend))
        }
        Slot::Hand(side) => {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let angle = arm * sign;
            let pivot = Vec3::new(sign * 0.20, SHOULDER_HEIGHT + root_offset, 0.0);
            let reach = swing(Vec3::new(0.0, -(UPPER_ARM + LOWER_ARM), 0.0), angle);
            Transform::from_translation(pivot + reach)
        }
        Slot::LegUpper(side) => {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let angle = leg * sign;
            let pivot = Vec3::new(sign * 0.10, HIP_HEIGHT + root_offset, 0.0);
            let offset = swing(Vec3::new(0.0, -THIGH * 0.5, 0.0), angle);
            Transform::from_translation(pivot + offset)
                .with_rotation(Quat::from_rotation_x(angle))
        }
        Slot::LegLower(side) => {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let angle = leg * sign;
            let pivot = Vec3::new(sign * 0.10, HIP_HEIGHT + root_offset, 0.0);
            let knee = swing(Vec3::new(0.0, -THIGH, 0.0), angle);
            // the knee only bends one way, so clamp the bend to be positive
            let bend = (angle.abs() * 0.9).min(1.2);
            let offset = swing(Vec3::new(0.0, -SHIN * 0.5, 0.0), angle - bend);
            Transform::from_translation(pivot + knee + offset)
                .with_rotation(Quat::from_rotation_x(angle - bend))
        }
        Slot::Foot(side) => {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let angle = leg * sign;
            let pivot = Vec3::new(sign * 0.10, HIP_HEIGHT + root_offset, 0.0);
            let reach = swing(Vec3::new(0.0, -(THIGH + SHIN), 0.0), angle);
            Transform::from_translation(pivot + reach + Vec3::new(0.0, 0.03, -0.04))
        }
    }
}

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Gait>()
            .add_systems(Update, animate_character.in_set(GameSet::Camera));
    }
}
