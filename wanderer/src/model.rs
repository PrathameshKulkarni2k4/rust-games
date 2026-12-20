//! A real character model.
//!
//! `assets/models/character.glb` holds a rigged Mixamo character with three
//! animations — Idle, Walk, Run — merged from the FBX files the project was given.
//! Everything here is behind the `gltf-model` feature so the default build never
//! depends on Bevy's newer scene and animation-graph API:
//!
//!     cargo run -p wanderer --features gltf-model
//!
//! Movement, collision, the camera and the police are untouched: they only ever
//! knew about the invisible player entity.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use crate::config::PLAYER_HEIGHT;
use crate::player::Player;
use crate::shared::{GameSet, Mode};

pub const MODEL_PATH: &str = "models/character.glb";

/// Speeds at which the animation changes, in metres per second.
const WALK_ABOVE: f32 = 0.25;
const RUN_ABOVE: f32 = 2.6;
/// The speeds the walk and run clips were recorded at. Playback is scaled by the
/// ratio of real speed to these, so the feet keep up.
const WALK_REFERENCE_SPEED: f32 = 1.4;
const RUN_REFERENCE_SPEED: f32 = 4.0;

#[derive(Component)]
pub struct CharacterModel;

/// Marks the entity inside the loaded scene that owns the `AnimationPlayer`.
#[derive(Component)]
struct CharacterAnimator;

#[derive(Clone, Copy)]
struct Clips {
    idle: AnimationNodeIndex,
    walk: AnimationNodeIndex,
    run: AnimationNodeIndex,
}

#[derive(Component)]
struct PlayOnLoad {
    graph: Handle<AnimationGraph>,
    clips: Clips,
}

/// Whether the model file is really there.
///
/// This cannot just be `Path::new("assets/...")`: Bevy resolves `assets/` from
/// CARGO_MANIFEST_DIR when the game is started through cargo, while a plain
/// `std::fs` check uses the process working directory. Run from the workspace
/// root, those two disagree - the model loaded, this returned false, and the
/// game spawned the primitive figure as well, so two characters stood in the
/// same spot. Every place Bevy might look is checked instead.
pub fn model_available() -> bool {
    let relative = "assets/models/character.glb";
    let mut candidates = vec![
        PathBuf::from(relative),
        PathBuf::from("..").join(relative),
    ];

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

/// Builds one graph holding all three clips and spawns the scene root.
pub fn spawn_model(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    // GltfAssetLabel::Animation takes a usize, not a u32
    let clip = |index: usize| {
        assets.load(GltfAssetLabel::Animation(index).from_asset(MODEL_PATH))
    };

    let mut graph = AnimationGraph::new();
    let root = graph.root;
    let clips = Clips {
        idle: graph.add_clip(clip(0), 1.0, root),
        walk: graph.add_clip(clip(1), 1.0, root),
        run: graph.add_clip(clip(2), 1.0, root),
    };
    let graph = graphs.add(graph);

    commands
        .spawn((
            WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(MODEL_PATH))),
            Transform::default(),
            Visibility::Visible,
            CharacterModel,
            PlayOnLoad { graph, clips },
        ))
        .observe(start_animation);
}

/// Runs when the scene has finished spawning: finds the player inside the loaded
/// hierarchy, connects it to the graph and starts the idle clip.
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
            player.play(play.clips.idle).repeat();
            commands
                .entity(child)
                .insert((AnimationGraphHandle(play.graph.clone()), CharacterAnimator));
        }
    }
}

/// Swaps between idle, walk and run by measured speed.
///
/// Deliberately uses only `play` and `repeat`, which are confirmed in Bevy's own
/// example, rather than the transition API - a hard cut at these speeds is barely
/// visible, and one unverified call is enough risk for code that cannot be
/// compiled where it was written.
fn drive_animation(
    gait: Res<crate::character::Gait>,
    pending: Query<&PlayOnLoad>,
    mut players: Query<&mut AnimationPlayer, With<CharacterAnimator>>,
    mut current: Local<Option<u8>>,
) {
    let Ok(play) = pending.single() else {
        return;
    };

    let speed = gait.speed;
    let wanted: u8 = if speed > RUN_ABOVE {
        2
    } else if speed > WALK_ABOVE {
        1
    } else {
        0
    };

    // The clip plays at whatever rate it was recorded at. Played at that rate while
    // the body moves at a different speed, the feet slide and the whole thing reads
    // as lagging. Scale playback by how fast the character is actually going.
    let reference = match wanted {
        2 => RUN_REFERENCE_SPEED,
        1 => WALK_REFERENCE_SPEED,
        _ => 1.0,
    };
    let rate = if wanted == 0 {
        1.0
    } else {
        (speed / reference).clamp(0.55, 1.9)
    };

    let changed = *current != Some(wanted);
    let index = match wanted {
        2 => play.clips.run,
        1 => play.clips.walk,
        _ => play.clips.idle,
    };

    for mut player in &mut players {
        if changed {
            player.play(index).repeat();
        }
        // set_speed lives on the ACTIVE ANIMATION, not on the player.
        // AnimationPlayer::adjust_speeds multiplies, so calling it every frame
        // would compound and run away.
        if let Some(active) = player.animation_mut(index) {
            active.set_speed(rate);
        }
    }

    if changed {
        *current = Some(wanted);
    }
}

/// The model rides on the player entity every frame. glTF characters face +Z and
/// our player faces -Z, hence the half turn. Hidden while driving.
pub fn follow_player(
    mode: Res<Mode>,
    players: Query<&Transform, (With<Player>, Without<CharacterModel>)>,
    mut models: Query<(&mut Transform, &mut Visibility), (With<CharacterModel>, Without<Player>)>,
) {
    let Ok(player) = players.single() else {
        return;
    };

    for (mut transform, mut visibility) in &mut models {
        transform.translation = player.translation - Vec3::Y * (PLAYER_HEIGHT * 0.5);
        transform.rotation = player.rotation * Quat::from_rotation_y(std::f32::consts::PI);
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
        app.add_systems(Startup, spawn_model).add_systems(
            Update,
            (drive_animation, follow_player).in_set(GameSet::Camera),
        );
    }
}
