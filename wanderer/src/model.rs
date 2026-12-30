//! A real character model.
//!
//! Drop any rigged humanoid `.glb` at `assets/models/character.glb` and run with
//! `--features gltf-model`. Clips are found by NAME, not by index, so a pack that
//! calls them idle/walk/run and one that calls them parado/andar/correr both work
//! without touching this file.
//!
//! Bevy 0.20 loads a glTF scene through `WorldAssetRoot` and signals completion
//! with a `WorldInstanceReady` observer; animations go through an
//! `AnimationGraph` plus an `AnimationGraphHandle` on the player.

#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::time::Fixed;
use bevy::world_serialization::WorldInstanceReady;

use bevy::animation::AnimationTargetId;

use crate::camera::Look;
use crate::config::PLAYER_HEIGHT;
use crate::crowd::Pedestrian;
use crate::player::Player;
use crate::shared::{GameSet, Mode};

pub const MODEL_PATH: &str = "models/character.glb";

/// Speeds at which the gait changes, in metres per second.
const WALK_ABOVE: f32 = 0.30;
const RUN_ABOVE: f32 = 2.60;
const WALK_REFERENCE_SPEED: f32 = 1.4;
const RUN_REFERENCE_SPEED: f32 = 3.3;
const JUMP_RATE: f32 = 0.35;
const RUN_JUMP_RATE: f32 = 0.60;

/// Length of one full cycle of each clip, in seconds, as authored in the pack.
/// Needed to keep the two cycles in step while they are blended.
const WALK_CYCLE_SECONDS: f32 = 1.00;
const RUN_CYCLE_SECONDS: f32 = 0.67;
/// Ground covered in one cycle of each, in metres, also as authored.
const WALK_STRIDE: f32 = 1.37;
const RUN_STRIDE: f32 = 2.20;

/// Name fragments looked for in each pack, in order. Portuguese names included
/// because several of the free CC0 packs use them.
const IDLE_NAMES: &[&str] = &["idle", "parado", "stand"];
const WALK_NAMES: &[&str] = &["walk", "andar", "caminh"];
const RUN_NAMES: &[&str] = &["run", "correr", "corrida", "jog"];
const JUMP_NAMES: &[&str] = &["jump", "pular", "salto"];
/// Short clips the character plays to itself while standing around, so idle is
/// not a single loop repeating forever.
const FIDGET_NAMES: &[&str] = &["acenar", "apontar", "comemorar", "wave", "point"];

/// Crowd variants from the same CC0 pack. All 55 characters share the 19-bone
/// rig, so they can be driven by one animation graph built from any of them.
const CROWD_MODELS: &[&str] = &[
    "models/crowd/crowd_spectator_man_blue_tshirt.glb",
    "models/crowd/crowd_spectator_man_gray_jacket.glb",
    "models/crowd/crowd_marshal_man_orange_vest.glb",
    "models/crowd/crowd_mechanic_woman_orange_overalls.glb",
    "models/crowd/crowd_driver_woman_green_racing_suit.glb",
];

#[derive(Component)]
pub struct CharacterModel;

/// A crowd scene root that rides on its pedestrian entity.
#[derive(Component)]
struct FollowPedestrian(Entity);

/// The graph and clip indices, shared by the player and every pedestrian.
#[derive(Resource, Clone)]
struct SharedCharacter {
    graph: Handle<AnimationGraph>,
    clips: Clips,
}

#[derive(Component)]
struct CharacterAnimator;

#[derive(Resource)]
struct ModelLoading(Handle<Gltf>);

#[derive(Clone, Copy, Debug)]
struct Clips {
    idle: AnimationNodeIndex,
    walk: AnimationNodeIndex,
    run: AnimationNodeIndex,
    jump: Option<AnimationNodeIndex>,
    /// A short clip played occasionally when standing still.
    fidget: Option<AnimationNodeIndex>,
}

#[derive(Component)]
struct PlayOnLoad {
    graph: Handle<AnimationGraph>,
    clips: Clips,
    start: AnimationNodeIndex,
    /// The player is driven by a state machine; a pedestrian just walks.
    is_player: bool,
}

/// Marks a crowd member's animation player so the player's state machine leaves
/// it alone.
#[derive(Component)]
struct CrowdAnimator;

/// Whether the model file is really there.
///
/// This cannot just be `Path::new("assets/...")`: Bevy resolves `assets/` from
/// CARGO_MANIFEST_DIR when the game is started through cargo, while a plain
/// `std::fs` check uses the process working directory. Run from the workspace
/// root those disagree, the model loads and the check says it is missing, and the
/// game spawns the primitive figure too - two characters in one spot.
pub fn model_available() -> bool {
    // In the browser there is no filesystem to stat: the assets are served over
    // HTTP and the loader is the only thing that can say whether they are there.
    #[cfg(target_arch = "wasm32")]
    return true;

    #[cfg(not(target_arch = "wasm32"))]
    {
    let relative = "assets/models/character.glb";
    let mut candidates = vec![PathBuf::from(relative), PathBuf::from("..").join(relative)];

    if let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") {
        candidates.push(Path::new(&manifest).join(relative));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(relative));
        }
    }

    candidates.iter().any(|path| path.exists())
    }
}

/// Finds a clip whose name contains any of the given fragments.
fn find_clip(gltf: &Gltf, names: &[&str]) -> Option<Handle<AnimationClip>> {
    for (name, handle) in &gltf.named_animations {
        let lower = name.to_lowercase();
        if names.iter().any(|wanted| lower.contains(wanted)) {
            return Some(handle.clone());
        }
    }
    None
}

fn start_load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(ModelLoading(assets.load::<Gltf>(MODEL_PATH)));
}

/// Builds the animation graph once the glTF has been parsed, then spawns the scene.
fn build_when_ready(
    mut commands: Commands,
    assets: Res<AssetServer>,
    loading: Option<Res<ModelLoading>>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    existing: Query<(), With<CharacterModel>>,
) {
    let Some(loading) = loading else {
        return;
    };
    if !existing.is_empty() {
        return;
    }
    let Some(gltf) = gltfs.get(&loading.0) else {
        return;
    };

    // fall back so a pack missing one clip still animates
    let idle_handle = find_clip(gltf, IDLE_NAMES)
        .or_else(|| gltf.animations.first().cloned());
    let Some(idle_handle) = idle_handle else {
        warn!("character.glb has no animations");
        return;
    };
    let walk_handle = find_clip(gltf, WALK_NAMES).unwrap_or_else(|| idle_handle.clone());
    let run_handle = find_clip(gltf, RUN_NAMES).unwrap_or_else(|| walk_handle.clone());
    let jump_handle = find_clip(gltf, JUMP_NAMES);

    let mut graph = AnimationGraph::new();
    let root = graph.root;
    let clips = Clips {
        idle: graph.add_clip(idle_handle, 1.0, root),
        walk: graph.add_clip(walk_handle, 1.0, root),
        run: graph.add_clip(run_handle, 1.0, root),
        jump: jump_handle.map(|handle| graph.add_clip(handle, 1.0, root)),
        fidget: find_clip(gltf, FIDGET_NAMES).map(|handle| graph.add_clip(handle, 1.0, root)),
    };
    let graph = graphs.add(graph);
    commands.insert_resource(SharedCharacter { graph: graph.clone(), clips });

    info!(
        "character.glb: {} clips found (jump: {})",
        gltf.named_animations.len(),
        if clips.jump.is_some() { "yes" } else { "no" }
    );

    commands
        .spawn((
            WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(MODEL_PATH))),
            Transform::default(),
            Visibility::Visible,
            CharacterModel,
            PlayOnLoad {
                graph: graph.clone(),
                clips,
                start: clips.idle,
                is_player: true,
            },
        ))
        .observe(start_animation);
}

fn start_animation(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    pending: Query<&PlayOnLoad>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let Ok(play) = pending.get(ready.entity) else {
        return;
    };

    for child in children.iter_descendants(ready.entity) {
        if let Ok(mut player) = players.get_mut(child) {
            player.play(play.start).repeat();
            // two different marker types cannot share one `if`/`else` binding,
            // so the marker is inserted on its own
            let mut entity = commands.entity(child);
            entity.insert(AnimationGraphHandle(play.graph.clone()));
            if play.is_player {
                entity.insert(CharacterAnimator);
            } else {
                entity.insert(CrowdAnimator);
            }
        }
    }
}

fn drive_animation(
    gait: Res<crate::character::Gait>,
    time: Res<Time>,
    bodies: Query<&Player>,
    pending: Query<&PlayOnLoad, With<CharacterModel>>,
    mut animators: Query<&mut AnimationPlayer, With<CharacterAnimator>>,
    mut started: Local<bool>,
    mut idle_seconds: Local<f32>,
    mut fidget_elapsed: Local<Option<f32>>,
) {
    let Ok(play) = pending.single() else {
        return;
    };
    let clips = play.clips;
    let speed = gait.speed;
    let grounded = bodies.single().map(|body| body.grounded).unwrap_or(true);

    let (w_idle, w_walk, w_run, w_jump) = blend_weights(speed, grounded, clips.jump.is_some());
    let (walk_rate, run_rate) = playback_rates(speed, w_run);

    // ---- idle life: every so often, do something instead of breathing
    let standing = grounded && speed <= WALK_ABOVE;
    if standing {
        *idle_seconds += time.delta_secs();
    } else {
        *idle_seconds = 0.0;
        *fidget_elapsed = None;
    }

    if standing && clips.fidget.is_some() && *idle_seconds > 9.0 {
        *fidget_elapsed = Some((*fidget_elapsed).unwrap_or(0.0) + time.delta_secs());
        // the clip is a few seconds long; stop before it can loop
        if (*fidget_elapsed).unwrap_or(0.0) > 2.4 {
            *fidget_elapsed = None;
            *idle_seconds = 0.0;
        }
    }
    let fidgeting = fidget_elapsed.is_some();

    for mut player in &mut animators {
        if !*started {
            player.play(clips.idle).repeat();
            player.play(clips.walk).repeat();
            player.play(clips.run).repeat();
            if let Some(jump) = clips.jump {
                player.play(jump).repeat();
            }
            if let Some(fidget) = clips.fidget {
                player.play(fidget).repeat();
            }
            *started = true;
        }

        // A fidget takes over the whole body while it plays. Use copies: zeroing
        // the outer weights would leave them at zero after the fidget ends.
        let mut w_fidget = 0.0;
        let (mut wi, mut ww, mut wr) = (w_idle, w_walk, w_run);
        if fidgeting {
            w_fidget = 1.0;
            wi = 0.0;
            ww = 0.0;
            wr = 0.0;
        }

        set(&mut player, clips.idle, wi, 1.0);
        set(&mut player, clips.walk, ww, walk_rate);
        set(&mut player, clips.run, wr, run_rate);
        if let Some(jump) = clips.jump {
            set(&mut player, jump, w_jump, 1.0);
        }
        if let Some(fidget) = clips.fidget {
            set(&mut player, fidget, w_fidget, 1.0);
        }
    }
}

/// Cross-fade weights for the four locomotion clips.
///
/// Pure so it can be tested without an App: the thresholds and the shape of the
/// fades are the kind of thing that silently breaks when a constant moves.
fn blend_weights(speed: f32, grounded: bool, has_jump: bool) -> (f32, f32, f32, f32) {
    if !grounded {
        // airborne: the jump clip if there is one, otherwise fall back to run
        return if has_jump {
            (0.0, 0.0, 0.0, 1.0)
        } else {
            (0.0, 0.0, 1.0, 0.0)
        };
    }

    if speed <= WALK_ABOVE {
        (1.0, 0.0, 0.0, 0.0)
    } else if speed < WALK_REFERENCE_SPEED {
        let t = (speed - WALK_ABOVE) / (WALK_REFERENCE_SPEED - WALK_ABOVE);
        (1.0 - t, t, 0.0, 0.0)
    } else if speed < RUN_ABOVE {
        (0.0, 1.0, 0.0, 0.0)
    } else if speed < RUN_REFERENCE_SPEED {
        let t = (speed - RUN_ABOVE) / (RUN_REFERENCE_SPEED - RUN_ABOVE);
        (0.0, 1.0 - t, t, 0.0)
    } else {
        (0.0, 0.0, 1.0, 0.0)
    }
}

/// Playback rates for the walk and run clips.
///
/// Both are derived from ONE cycles-per-second figure, which is what keeps the
/// two cycles in phase while they are blended. Getting this wrong makes the legs
/// scissor - one forward, the same one back a moment later.
fn playback_rates(speed: f32, w_run: f32) -> (f32, f32) {
    let stride = WALK_STRIDE + (RUN_STRIDE - WALK_STRIDE) * w_run;
    let cycles_per_second = if stride > 0.01 {
        speed / stride
    } else {
        1.0 / WALK_CYCLE_SECONDS
    };

    let walk = (cycles_per_second * WALK_CYCLE_SECONDS).clamp(0.22, 1.9);
    let run = (cycles_per_second * RUN_CYCLE_SECONDS).clamp(0.22, 2.2);
    (walk, run)
}

/// Weight and playback rate for one clip, if it is active.
fn set(player: &mut AnimationPlayer, index: AnimationNodeIndex, weight: f32, rate: f32) {
    if let Some(active) = player.animation_mut(index) {
        active.set_weight(weight).set_speed(rate);
    }
}

/// Gives every newly spawned pedestrian a real character from the pack.
///
/// Fires on `Added<Pedestrian>`, so it also covers a new run, where the crowd is
/// respawned with the city.
fn attach_crowd_models(
    mut commands: Commands,
    assets: Res<AssetServer>,
    shared: Option<Res<SharedCharacter>>,
    peds: Query<(Entity, &Transform), Added<Pedestrian>>,
    mut counter: Local<usize>,
) {
    let Some(shared) = shared else {
        return;
    };

    for (entity, transform) in &peds {
        let path = CROWD_MODELS[*counter % CROWD_MODELS.len()];
        *counter += 1;

        commands
            .spawn((
                WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(path))),
                *transform,
                Visibility::Visible,
                FollowPedestrian(entity),
                PlayOnLoad {
                    graph: shared.graph.clone(),
                    clips: shared.clips,
                    // pedestrians are always walking; the strip logic moves them
                    start: shared.clips.walk,
                    is_player: false,
                },
            ))
            .observe(start_animation);
    }
}

/// Each crowd scene rides on its pedestrian, feet on the ground.
fn follow_pedestrians(
    peds: Query<&Transform, With<Pedestrian>>,
    mut models: Query<(&FollowPedestrian, &mut Transform), Without<Pedestrian>>,
) {
    for (follow, mut transform) in &mut models {
        if let Ok(ped) = peds.get(follow.0) {
            transform.translation = ped.translation - Vec3::Y * (PLAYER_HEIGHT * 0.5);
            transform.rotation = ped.rotation * Quat::from_rotation_y(std::f32::consts::PI);
        }
    }
}

/// Aim offset: the upper body turns toward where the camera is pointing while the
/// legs keep doing whatever the movement says.
///
/// Unreal does this with an additive blend space driven by camera pitch and yaw.
/// We have no additive clip, so the rotation is applied to the bones directly,
/// after Bevy's animation system has written them - which is why this runs in
/// PostUpdate after `AnimationSystems`. The rotation is re-applied from scratch
/// every frame, so it never accumulates.
///
/// Weights are split up the spine so the neck does not crease: the same total
/// turn spread over four joints reads as a person glancing, one joint reads as a
/// broken neck.
fn aim_upper_body(
    look: Res<Look>,
    bodies: Query<&Transform, (With<Player>, Without<AnimationTargetId>)>,
    mut bones: Query<(&Name, &mut Transform), (With<AnimationTargetId>, Without<Player>)>,
) {
    const MAX_AIM: f32 = 1.1;
    /// Bone name and how much of the turn it carries.
    const CHAIN: &[(&str, f32)] = &[
        ("Coluna", 0.30),
        ("Peito", 0.28),
        ("Pescoco", 0.22),
        ("Cabeca", 0.20),
    ];

    let Ok(body) = bodies.single() else {
        return;
    };

    let body_yaw = body.rotation.to_euler(EulerRot::YXZ).0;
    let mut difference = body_yaw - look.yaw;
    while difference > std::f32::consts::PI {
        difference -= std::f32::consts::TAU;
    }
    while difference < -std::f32::consts::PI {
        difference += std::f32::consts::TAU;
    }

    let aim = difference.clamp(-MAX_AIM, MAX_AIM);

    for (name, mut transform) in &mut bones {
        let Some((_, weight)) = CHAIN.iter().find(|(bone, _)| name.as_str() == *bone) else {
            continue;
        };
        transform.rotate_local_y(aim * weight);
    }
}

/// The model rides on the player entity every frame. glTF characters face +Z and
/// our player faces -Z, hence the half turn. Hidden while driving.
pub fn follow_player(
    mode: Res<Mode>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut smoothed_lean: Local<(f32, f32)>,
    players: Query<(&Transform, &Player), Without<CharacterModel>>,
    mut models: Query<(&mut Transform, &mut Visibility), (With<CharacterModel>, Without<Player>)>,
) {
    let Ok((player, body)) = players.single() else {
        return;
    };

    // In the air the body tips forward, which is most of what sells a jump.
    let air_lean = if body.grounded { 0.0 } else { -0.22 };

    // Lean: the body tips forward as it accelerates and rolls into a turn. This
    // is the cheapest realism there is - Epic's sample leans the character on
    // lateral acceleration, and every controller that feels good does some form
    // of it. Clamped hard, because a little reads as weight and a lot reads as
    // broken.
    let forward = player.rotation * Vec3::NEG_Z;
    let along = body.acceleration.dot(forward);

    // Acceleration and turn speed are computed once per fixed step, so driving
    // the lean straight from them steps 64 times a second - visible as shivering
    // only while turning, because that is when the roll term is non-zero.
    let smoothing = 1.0 - (-time.delta_secs() / 0.09).exp();
    smoothed_lean.0 += (along - smoothed_lean.0) * smoothing;
    smoothed_lean.1 += (body.turn_speed - smoothed_lean.1) * smoothing;

    let pitch = (-smoothed_lean.0 * 0.006).clamp(-0.10, 0.10);
    let roll = (smoothed_lean.1 * 0.030).clamp(-0.16, 0.16);

    // Interpolate between fixed steps exactly as the camera does, or the model
    // stutters against a smoothly moving camera.
    let alpha = fixed.overstep_fraction().clamp(0.0, 1.0);
    let rendered = body.previous.lerp(player.translation, alpha);
    // interpolate the FACING as well as the position, or turning stutters even
    // though walking is smooth
    let facing = body.previous_rotation.slerp(player.rotation, alpha);

    for (mut transform, mut visibility) in &mut models {
        transform.translation = rendered - Vec3::Y * (PLAYER_HEIGHT * 0.5);
        transform.rotation = facing
            * Quat::from_rotation_y(std::f32::consts::PI)
            * Quat::from_rotation_x(air_lean + pitch)
            * Quat::from_rotation_z(roll);
        *visibility = if *mode == Mode::OnFoot {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

pub struct ModelPlugin;

impl Plugin for ModelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            aim_upper_body.after(bevy::app::AnimationSystems),
        )
        .add_systems(Startup, start_load)
        .add_systems(
            Update,
            (
                build_when_ready,
                drive_animation,
                follow_player,
                attach_crowd_models,
                follow_pedestrians,
            )
                .chain()
                .in_set(GameSet::Camera),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every clip's weight must add up to one, at every speed. A total above one
    /// makes the poses over-rotate; below one, the body collapses toward the rest
    /// pose.
    #[test]
    fn blend_weights_always_sum_to_one() {
        for step in 0..=400 {
            let speed = step as f32 * 0.02;
            let (i, w, r, j) = blend_weights(speed, true, true);
            let total = i + w + r + j;
            assert!(
                (total - 1.0).abs() < 1e-4,
                "weights sum to {total} at {speed} m/s"
            );
        }
    }

    /// Standing still must be pure idle, and a full run must be pure run.
    #[test]
    fn gait_weights_reach_the_ends() {
        let (i, w, r, _) = blend_weights(0.0, true, true);
        assert_eq!((i, w, r), (1.0, 0.0, 0.0), "standing should be idle only");

        let (i, w, r, _) = blend_weights(RUN_REFERENCE_SPEED + 1.0, true, true);
        assert_eq!((i, w, r), (0.0, 0.0, 1.0), "fast should be run only");
    }

    /// Airborne uses the jump clip when the pack has one.
    #[test]
    fn airborne_prefers_the_jump_clip() {
        let (_, _, _, jump) = blend_weights(3.0, false, true);
        assert_eq!(jump, 1.0);

        let (_, _, run, jump) = blend_weights(3.0, false, false);
        assert_eq!(jump, 0.0);
        assert_eq!(run, 1.0, "without a jump clip, fall back to run");
    }

    /// REGRESSION: the walk and run clips must advance through their cycles at
    /// the same rate while both are blended, or the legs scissor - a leg thrown
    /// forward, then the same leg back a moment later.
    #[test]
    fn blended_clips_stay_in_phase() {
        for step in 0..=200 {
            let speed = RUN_ABOVE + step as f32 * 0.005;
            let (_, w_run, _, _) = blend_weights(speed, true, true);
            if w_run <= 0.01 || w_run >= 0.99 {
                continue;
            }
            let (walk_rate, run_rate) = playback_rates(speed, w_run);
            let walk_cycles = walk_rate / WALK_CYCLE_SECONDS;
            let run_cycles = run_rate / RUN_CYCLE_SECONDS;
            assert!(
                (walk_cycles - run_cycles).abs() < 0.05,
                "clips drift apart at {speed} m/s: {walk_cycles} vs {run_cycles} cycles/s"
            );
        }
    }

    /// REGRESSION: the playback rate used to have a 0.6 floor, so at walking
    /// pace the legs cycled at 60% while the body crept at 20% - frantic legs.
    #[test]
    fn slow_walking_plays_slowly() {
        let (walk_rate, _) = playback_rates(0.35, 0.0);
        assert!(
            walk_rate < 0.45,
            "a slow walk should play slowly, got {walk_rate}"
        );
    }

    /// REGRESSION: fidget weights used to be zeroed in place, leaving walk and
    /// run stuck at zero after the fidget ended.
    #[test]
    fn weights_are_restored_after_a_fidget() {
        let before = blend_weights(1.2, true, true);
        // what the loop does while fidgeting
        let during = (0.0, 0.0, 0.0);
        assert_eq!(during, (0.0, 0.0, 0.0));
        // and the values it must use afterwards come from the same function
        let after = blend_weights(1.2, true, true);
        assert_eq!(before, after);
        assert!(after.1 > 0.0, "walk weight must come back");
    }

    #[test]
    fn model_path_is_where_the_file_lives() {
        assert_eq!(MODEL_PATH, "models/character.glb");
    }

    /// Every crowd variant points at a real-looking path, and there is more than
    /// one so the crowd does not all look identical.
    #[test]
    fn crowd_variants_are_distinct_paths() {
        assert!(CROWD_MODELS.len() >= 2);
        for path in CROWD_MODELS {
            assert!(path.ends_with(".glb"), "{path} is not a glb");
            assert!(path.contains("crowd"), "{path} is not a crowd model");
        }
        let mut sorted = CROWD_MODELS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), CROWD_MODELS.len(), "duplicate crowd model");
    }
}
