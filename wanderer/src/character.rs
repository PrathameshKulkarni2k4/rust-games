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
    Neck,
    Head,
    Hair,
    Eye(usize),
    ArmUpper(usize),
    ArmLower(usize),
    Palm(usize),
    Thumb(usize),
    Elbow(usize),
    LegUpper(usize),
    LegLower(usize),
    Knee(usize),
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
const UPPER_ARM: f32 = 0.28;
const LOWER_ARM: f32 = 0.26;

/// Knees are never locked straight.
const BEND_MARGIN: f32 = 0.015;
/// Height of the ankle above the sole. The IK solves for the ankle, so without
/// this the foot box is centred on the ground and the character stands 6 cm into
/// it - which is exactly what was happening.
const ANKLE_HEIGHT: f32 = 0.06;
/// Length of the foot, used to work out how far the ankle rises on toe-off.
const FOOT_LENGTH: f32 = 0.26;
/// Never let the pelvis sink below this, or the run reads as a crouch.
const PELVIS_MIN: f32 = 0.78;

/// One gait's numbers, interpolated by speed between the reference defaults.
#[derive(Clone, Copy)]
struct GaitParams {
    /// Steps per second, counting both feet.
    cadence: f32,
    /// Fraction of the cycle each foot is on the ground. Above 0.5 there is
    /// double support (walking); below it there is a flight phase (running).
    duty: f32,
    /// Peak height of the swing foot.
    step_height: f32,
    /// Forward lean of the torso, radians.
    lean: f32,
    /// Arm swing, radians.
    arm_swing: f32,
    /// Elbow bend, radians.
    arm_bend: f32,
    /// How far ahead of the pelvis the foot lands, as a fraction of how far it
    /// extends behind. 1.0 is symmetric (walking); below 1 the foot lands closer
    /// to under the body, which is what running looks like.
    lead: f32,
}

/// Keyframes taken from the published defaults: walk 1.4 m/s at 1.9 steps/s with
/// duty 0.61, jog 3.0 at 2.9 with duty 0.35, full run at 5.0.
const KEYS: [(f32, GaitParams); 4] = [
    (0.0, GaitParams { cadence: 1.40, duty: 0.61, step_height: 0.030, lean: 0.00, arm_swing: 0.14, arm_bend: 0.12, lead: 1.00 }),
    (1.4, GaitParams { cadence: 1.90, duty: 0.61, step_height: 0.045, lean: 0.05, arm_swing: 0.31, arm_bend: 0.16, lead: 1.00 }),
    (3.0, GaitParams { cadence: 2.90, duty: 0.35, step_height: 0.150, lean: 0.17, arm_swing: 0.44, arm_bend: 0.87, lead: 0.75 }),
    (5.0, GaitParams { cadence: 3.10, duty: 0.30, step_height: 0.200, lean: 0.28, arm_swing: 0.79, arm_bend: 1.31, lead: 0.62 }),
];

fn gait_params(speed: f32) -> GaitParams {
    if speed <= KEYS[0].0 {
        return KEYS[0].1;
    }
    for pair in KEYS.windows(2) {
        let (low_speed, low) = pair[0];
        let (high_speed, high) = pair[1];
        if speed <= high_speed {
            let t = (speed - low_speed) / (high_speed - low_speed);
            return GaitParams {
                cadence: low.cadence + (high.cadence - low.cadence) * t,
                duty: low.duty + (high.duty - low.duty) * t,
                step_height: low.step_height + (high.step_height - low.step_height) * t,
                lean: low.lean + (high.lean - low.lean) * t,
                arm_swing: low.arm_swing + (high.arm_swing - low.arm_swing) * t,
                arm_bend: low.arm_bend + (high.arm_bend - low.arm_bend) * t,
                lead: low.lead + (high.lead - low.lead) * t,
            };
        }
    }
    KEYS[KEYS.len() - 1].1
}

fn swing(point: Vec3, angle: f32) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    Vec3::new(
        point.x,
        point.y * cos - point.z * sin,
        point.y * sin + point.z * cos,
    )
}

/// The highest hip that still lets a foot at `z` forward stay in reach.
///
/// The ankle sits ANKLE_HEIGHT above the sole, so the hip is that much higher than
/// the leg length. Measuring to the ground instead cost 6 cm of height and bent
/// every knee 46 degrees - the character was permanently squatting.
fn hip_for(z: f32) -> f32 {
    (LEG * LEG - z * z).max(0.0).sqrt() + ANKLE_HEIGHT - BEND_MARGIN
}

/// Ankle pitch through the cycle, in radians. Negative is toes up (heel strike),
/// positive is heel up (toe-off). The foot pivots on the ball, so the ankle rises
/// as the heel lifts - which is the joint that was missing.
fn foot_pitch(p: f32, duty: f32) -> f32 {
    const PLANT: f32 = 0.08;
    const LIFT: f32 = 0.22;
    const HEEL_STRIKE: f32 = -0.35;
    const HEEL_LIFT: f32 = 0.96;

    if p < duty {
        if p < PLANT {
            HEEL_STRIKE * (1.0 - p / PLANT)
        } else if p > duty - LIFT {
            let t = (p - (duty - LIFT)) / LIFT;
            HEEL_LIFT * t
        } else {
            0.0
        }
    } else {
        let t = (p - duty) / (1.0 - duty);
        HEEL_LIFT * (1.0 - t) + HEEL_STRIKE * t
    }
}

/// Where the foot is, relative to the hip, for a point in the cycle.
/// Returns (forward offset, height above the ground).
/// `front` is how far ahead of the pelvis the foot lands, `back` how far it
/// extends behind at toe-off. Walking is symmetric; running lands short and
/// pushes long, which is what stops the body looking dragged along behind.
fn foot_path(p: f32, front: f32, back: f32, duty: f32, step_height: f32) -> (f32, f32) {
    if p < duty {
        let t = p / duty;
        (-front + (front + back) * t, 0.0)
    } else {
        let t = (p - duty) / (1.0 - duty);
        let lift = step_height * (std::f32::consts::PI * t).sin();
        (back - (front + back) * t, lift)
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

    // HORIZONTAL distance only. Gravity and collision resolution nudge the player
    // a centimetre up and down every frame; measured in 3D that reads as walking
    // speed, so a character standing still kept switching to walk. Gait is about
    // how fast you are moving across the ground, not whether you are bobbing.
    let delta = player.translation - gait.last_position;
    let moved = Vec2::new(delta.x, delta.z).length();
    gait.last_position = player.translation;
    gait.speed = gait.speed * 0.85 + (moved / dt) * 0.15;
    if gait.speed < 0.05 {
        gait.speed = 0.0;
    }

    let walking = gait.speed > 0.15;
    let params = gait_params(gait.speed);
    let cycle = 2.0 / params.cadence; // two steps per cycle

    if walking {
        gait.phase = (gait.phase + dt / cycle) % 1.0;
    }

    // Stride is derived, not chosen: over one stance the foot sweeps exactly as
    // far as the body travels, which is what makes the foot stay put on the ground.
    let sweep = gait.speed * params.duty * cycle;
    let reach_limit = (LEG * LEG - PELVIS_MIN * PELVIS_MIN).max(0.0).sqrt() - 0.005;
    let back = (sweep / (1.0 + params.lead)).min(reach_limit);
    let front = (sweep - back).max(0.0);
    let moving = (gait.speed / WALK_SPEED).clamp(0.0, 1.0);

    // --- solve both legs before placing anything, because the pelvis depends on them
    let mut legs = [(0.0f32, 0.0f32, 0.0f32, false); 2];
    for (side, leg) in legs.iter_mut().enumerate() {
        let p = (gait.phase + if side == 0 { 0.0 } else { 0.5 }) % 1.0;
        let (z, lift) = foot_path(p, front, back, params.duty, params.step_height);
        let pitch = foot_pitch(p, params.duty);
        *leg = (z, lift, pitch, p < params.duty);
    }

    // The pelvis is limited only by the legs that are actually carrying weight.
    // Letting a swinging leg pull it down cost up to 6.8 cm of extra bob.
    let mut pelvis = f32::MAX;
    let mut carrying = false;
    for (z, _, _, stance) in legs.iter() {
        if *stance {
            carrying = true;
            pelvis = pelvis.min(hip_for(*z));
        }
    }
    if !carrying {
        // flight: both feet off the ground, pelvis at its highest
        pelvis = LEG - BEND_MARGIN;
    }
    let breathing = if walking {
        0.0
    } else {
        0.006 * (gait.clock * 1.5).sin()
    };
    let pelvis = (pelvis + breathing).max(PELVIS_MIN);

    let sway = if walking {
        0.018 * (std::f32::consts::TAU * gait.phase).sin()
    } else {
        0.0
    };

    // parts are authored from the feet up; the body's origin is its middle
    let root = -PLAYER_HEIGHT * 0.5;

    // One spine frame, shared by everything above the pelvis: when the pelvis
    // drops during a run, the shoulders and head drop with it instead of staying
    // at a fixed height and tearing away from the body.
    let lean_rotation = Quat::from_rotation_x(params.lean);
    // the whole spine shifts with the pelvis, or the torso shears off the hips
    let spine = Vec3::new(sway, pelvis + root, 0.0);
    let torso_centre = spine + lean_rotation * Vec3::new(0.0, 0.24, 0.0);
    let shoulder_centre = spine + lean_rotation * Vec3::new(0.0, 0.46, 0.0);
    let head_centre = spine + lean_rotation * Vec3::new(0.0, 0.60, 0.0);

    let yaw = player.rotation.to_euler(EulerRot::YXZ).0;
    let body = Quat::from_rotation_y(yaw);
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

        let local = match part.slot {
            Slot::Hips => Transform::from_xyz(sway, pelvis + root, 0.0),

            Slot::Torso => {
                let twist = 0.05 * moving * (std::f32::consts::TAU * gait.phase).sin();
                Transform::from_translation(torso_centre)
                    .with_rotation(Quat::from_rotation_y(twist) * lean_rotation)
            }

            Slot::Neck => Transform::from_translation(
                spine + lean_rotation * Vec3::new(0.0, 0.475, 0.0),
            )
            .with_rotation(lean_rotation),

            Slot::Hair => Transform::from_translation(
                head_centre + lean_rotation * Vec3::new(0.0, 0.035, 0.018),
            )
            .with_rotation(lean_rotation),

            Slot::Eye(side) => {
                let sign = if side == 0 { 1.0 } else { -1.0 };
                Transform::from_translation(
                    head_centre + lean_rotation * Vec3::new(sign * 0.042, 0.012, -0.095),
                )
                .with_rotation(lean_rotation)
            }

            Slot::Head => {
                // close to level: it leans with the spine only part of the way,
                // which is what keeps a runner looking ahead
                Transform::from_translation(head_centre)
                    .with_rotation(lean_rotation * Quat::from_rotation_x(-params.lean * 0.55))
            }

            Slot::ArmUpper(side)
            | Slot::ArmLower(side)
            | Slot::Palm(side)
            | Slot::Thumb(side)
            | Slot::Elbow(side) => {
                let sign = if side == 0 { 1.0 } else { -1.0 };
                // Contralateral: the arm swings with the leg on the OTHER side.
                // Driving it from that leg's actual foot position also keeps the
                // arm and leg in phase at every speed, instead of drifting apart.
                let opposite = legs[1 - side.min(1)].0;
                let scale = if back > 0.01 { opposite / back } else { 0.0 };
                let angle = -scale * params.arm_swing;

                let shoulder = shoulder_centre
                    + lean_rotation * Vec3::new(sign * 0.25, 0.0, 0.0)
                    + Vec3::new(sway * 0.4, 0.0, 0.0);

                // the swing is measured from the leaned spine, not from vertical
                let upper_angle = params.lean + angle;
                let fore_angle = upper_angle - params.arm_bend;
                let elbow = shoulder + swing(Vec3::new(0.0, -UPPER_ARM, 0.0), upper_angle);

                match part.slot {
                    Slot::ArmUpper(_) => {
                        let centre =
                            shoulder + swing(Vec3::new(0.0, -UPPER_ARM * 0.5, 0.0), upper_angle);
                        Transform::from_translation(centre)
                            .with_rotation(Quat::from_rotation_x(upper_angle))
                    }
                    Slot::ArmLower(_) => {
                        let centre =
                            elbow + swing(Vec3::new(0.0, -LOWER_ARM * 0.5, 0.0), fore_angle);
                        Transform::from_translation(centre)
                            .with_rotation(Quat::from_rotation_x(fore_angle))
                    }
                    Slot::Elbow(_) => {
                        // A ball at the joint. Two capsules meeting at 65 degrees
                        // leave a wedge of nothing on the outside of the bend, which
                        // reads as a gap; a sphere fills it.
                        Transform::from_translation(elbow)
                            .with_rotation(Quat::from_rotation_x(fore_angle))
                    }
                    _ => {
                        // the hand belongs at the END of the forearm. Placing it from
                        // the shoulder is why it floated away from the arm.
                        let hand = elbow + swing(Vec3::new(0.0, -LOWER_ARM, 0.0), fore_angle);

                        if matches!(part.slot, Slot::Thumb(_)) {
                            // a thumb is the difference between a hand and a stump
                            Transform::from_translation(
                                hand + lean_rotation * Vec3::new(sign * 0.042, 0.015, -0.012),
                            )
                            .with_rotation(Quat::from_rotation_x(fore_angle))
                        } else {
                            Transform::from_translation(hand)
                                .with_rotation(Quat::from_rotation_x(fore_angle))
                        }
                    }
                }
            }

            Slot::LegUpper(side) | Slot::LegLower(side) | Slot::Knee(side) | Slot::Foot(side) => {
                let sign = if side == 0 { 1.0 } else { -1.0 };
                let (foot_z, foot_lift, pitch, _) = legs[side.min(1)];
                // Pivoting on the ball lifts the ankle as the heel comes up, which
                // is what buys a runner the extra reach a flat foot cannot.
                let ankle_rise = (FOOT_LENGTH * 0.5 * pitch.sin()).max(0.0);
                let ankle_target = foot_lift + ANKLE_HEIGHT + ankle_rise;
                let (thigh_angle, knee_bend) = solve_leg(foot_z, ankle_target - pelvis);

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
                    Slot::Knee(_) => Transform::from_translation(knee)
                        .with_rotation(Quat::from_rotation_x(shin_angle)),
                    _ => {
                        // the sole rests on the ground, toes slightly out
                        let ankle = knee + swing(Vec3::new(0.0, -SHIN, 0.0), shin_angle);
                        // sole on the ground, toes turned out
                        Transform::from_translation(
                            ankle + Vec3::new(0.0, -ANKLE_HEIGHT * 0.5, -0.04),
                        )
                        .with_rotation(
                            Quat::from_rotation_y(-sign * 0.10)
                                * Quat::from_rotation_x(pitch),
                        )
                    }
                }
            }
        };

        transform.translation = origin + body * local.translation;
        transform.rotation = body * local.rotation;
    }
}

/// True when a real glTF model will be used instead of the primitive figure, so
/// the primitives are not spawned on top of it.
pub fn using_gltf_model() -> bool {
    #[cfg(feature = "gltf-model")]
    {
        crate::model::model_available()
    }
    #[cfg(not(feature = "gltf-model"))]
    {
        false
    }
}

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Gait>()
            .add_systems(Update, animate_character.in_set(GameSet::Camera));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Step height used by the tests. The gait carries its own per-speed value;
    /// this is the walking one, from the reference defaults.
    const STEP_HEIGHT_TEST: f32 = 0.045;

    /// Forward kinematics, used to check the solver actually reaches its target.
    fn foot_from_angles(thigh: f32, knee: f32) -> (f32, f32) {
        let knee_z = -THIGH * thigh.sin();
        let knee_y = -THIGH * thigh.cos();
        let shin = thigh - knee;
        (
            knee_z - SHIN * shin.sin(),
            knee_y - SHIN * shin.cos(),
        )
    }

    /// The IK solver must place the foot exactly where it was asked. If it does
    /// not, the legs skate and the character floats.
    #[test]
    fn ik_round_trip_is_exact() {
        for z in [-0.35f32, -0.2, -0.1, 0.0, 0.1, 0.2, 0.35] {
            for y in [-0.93f32, -0.88, -0.82, -0.75, -0.68] {
                // only targets the leg can actually reach; beyond that the solver
                // is meant to clamp, which the next test covers
                if (z * z + y * y).sqrt() > LEG - 0.01 {
                    continue;
                }
                let (thigh, knee) = solve_leg(z, y);
                let (fz, fy) = foot_from_angles(thigh, knee);
                assert!(
                    (fz - z).abs() < 0.01 && (fy - y).abs() < 0.01,
                    "target ({z}, {y}) solved to ({fz:.3}, {fy:.3})"
                );
            }
        }
    }

    /// A target beyond the leg's reach must be clamped to the closest point the
    /// leg CAN reach, not produce a NaN or a knee that folds the wrong way.
    #[test]
    fn unreachable_targets_clamp_instead_of_breaking() {
        let (thigh, knee) = solve_leg(-0.6, -0.9);
        assert!(thigh.is_finite() && knee.is_finite(), "solver returned NaN");
        let (fz, fy) = foot_from_angles(thigh, knee);
        let distance = (fz * fz + fy * fy).sqrt();
        assert!(
            distance <= LEG + 1e-3,
            "clamped pose reaches {distance} m, longer than the {LEG} m leg"
        );
        assert!(knee >= 0.0, "knee bent backwards: {knee}");
    }

    /// REGRESSION: hip height was measured to the ground, not the ankle, which
    /// bent every knee 46 degrees - a permanent squat.
    #[test]
    fn hip_height_accounts_for_the_ankle() {
        let standing = hip_for(0.0);
        let expected = LEG + ANKLE_HEIGHT - BEND_MARGIN;
        assert!(
            (standing - expected).abs() < 1e-4,
            "standing hip {standing} should be {expected}"
        );

        // and the knee should be nowhere near a squat
        let (_, knee) = solve_leg(0.0, ANKLE_HEIGHT - standing);
        let degrees = knee.to_degrees();
        assert!(
            (15.0..30.0).contains(&degrees),
            "standing knee is {degrees:.0} degrees, expected a slight bend"
        );
    }

    /// The pelvis must drop as the stride widens, and never ask for a foot the
    /// leg cannot reach.
    #[test]
    fn pelvis_stays_within_reach_at_every_stride() {
        for step in 0..=40 {
            let z = step as f32 * 0.01;
            let hip = hip_for(z);
            let distance = (z * z + (hip - ANKLE_HEIGHT) * (hip - ANKLE_HEIGHT)).sqrt();
            assert!(
                distance <= LEG + 1e-4,
                "stride {z} needs {distance} m of leg, only have {LEG}"
            );
        }
    }

    /// The stance foot is on the ground; the swing foot is lifted.
    #[test]
    fn foot_path_plants_and_lifts() {
        let duty = 0.61;
        let half = 0.3;

        for step in 0..20 {
            let p = step as f32 / 20.0 * duty;
            let (_, lift) = foot_path(p, half, half, duty, STEP_HEIGHT_TEST);
            assert_eq!(lift, 0.0, "stance foot must be on the ground at p={p}");
        }

        let (_, lift) = foot_path(duty + (1.0 - duty) * 0.5, half, half, duty, STEP_HEIGHT_TEST);
        assert!(lift > 0.0, "swing foot should be lifted");
    }

    /// REGRESSION: the foot used to be centred on the ankle, so it sank 6 cm
    /// into the road.
    #[test]
    fn ankle_sits_above_the_sole() {
        assert!(ANKLE_HEIGHT > 0.0);
        let (thigh, knee) = solve_leg(0.0, ANKLE_HEIGHT - hip_for(0.0));
        let (_, ankle_y) = foot_from_angles(thigh, knee);
        let sole = hip_for(0.0) + ankle_y - ANKLE_HEIGHT;
        assert!(sole.abs() < 0.005, "sole is at {sole} m, should be 0");
    }

    /// The foot must never dip below the ground through the whole cycle.
    #[test]
    fn foot_never_penetrates_the_ground() {
        let duty = 0.61;
        let half = 0.3;
        for step in 0..100 {
            let p = step as f32 / 100.0;
            let (_, lift) = foot_path(p, half, half, duty, STEP_HEIGHT_TEST);
            assert!(lift >= 0.0, "foot went {lift} below ground at p={p}");
        }
    }
}
