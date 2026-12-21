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

use std::path::{Path, PathBuf};

use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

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

/// Name fragments looked for in each pack, in order. Portuguese names included
/// because several of the free CC0 packs use them.
const IDLE_NAMES: &[&str] = &["idle", "parado", "stand"];
const WALK_NAMES: &[&str] = &["walk", "andar", "caminh"];
const RUN_NAMES: &[&str] = &["run", "correr", "corrida", "jog"];
const JUMP_NAMES: &[&str] = &["jump", "pular", "salto"];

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
    bodies: Query<&Player>,
    // With<CharacterModel> matters: once the crowd exists there are 31 entities
    // with PlayOnLoad, so single() would fail and the player would never leave
    // its opening clip - a character sliding around in idle.
    pending: Query<&PlayOnLoad, With<CharacterModel>>,
    mut animators: Query<&mut AnimationPlayer, With<CharacterAnimator>>,
    mut current: Local<Option<u8>>,
) {
    let Ok(play) = pending.single() else {
        return;
    };

    let speed = gait.speed;
    let grounded = bodies.single().map(|body| body.grounded).unwrap_or(true);
    let clips = play.clips;

    // 0 idle, 1 walk, 2 run, 3 run-jump, 4 standing jump
    let wanted: u8 = if !grounded {
        if speed > RUN_ABOVE {
            3
        } else {
            4
        }
    } else if speed > RUN_ABOVE {
        2
    } else if speed > WALK_ABOVE {
        1
    } else {
        0
    };

    // a real jump clip if the pack has one, otherwise the run cycle slowed down
    let (index, rate) = match wanted {
        3 => (
            clips.jump.unwrap_or(clips.run),
            if clips.jump.is_some() { 1.0 } else { RUN_JUMP_RATE },
        ),
        4 => (
            clips.jump.unwrap_or(clips.run),
            if clips.jump.is_some() { 1.0 } else { JUMP_RATE },
        ),
        2 => (
            clips.run,
            (speed / RUN_REFERENCE_SPEED).clamp(0.55, 1.9),
        ),
        1 => (
            clips.walk,
            (speed / WALK_REFERENCE_SPEED).clamp(0.55, 1.9),
        ),
        _ => (clips.idle, 1.0),
    };

    let changed = *current != Some(wanted);

    for mut player in &mut animators {
        if changed {
            // play() does NOT stop what is already running: without this, idle,
            // walk and run all keep playing and blend together, which reads as a
            // character stuck between walking and running.
            player.stop_all();
            player.play(index).repeat();
        }
        if let Some(active) = player.animation_mut(index) {
            active.set_speed(rate);
        }
    }

    if changed {
        *current = Some(wanted);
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

/// The model rides on the player entity every frame. glTF characters face +Z and
/// our player faces -Z, hence the half turn. Hidden while driving.
pub fn follow_player(
    mode: Res<Mode>,
    players: Query<(&Transform, &Player), Without<CharacterModel>>,
    mut models: Query<(&mut Transform, &mut Visibility), (With<CharacterModel>, Without<Player>)>,
) {
    let Ok((player, body)) = players.single() else {
        return;
    };

    // in the air the body tips forward, which is most of what sells a jump
    let lean = if body.grounded { 0.0 } else { -0.22 };

    for (mut transform, mut visibility) in &mut models {
        transform.translation = player.translation - Vec3::Y * (PLAYER_HEIGHT * 0.5);
        transform.rotation = player.rotation
            * Quat::from_rotation_y(std::f32::consts::PI)
            * Quat::from_rotation_x(lean);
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
        app.add_systems(Startup, start_load).add_systems(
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
