//! A real character model, when you have one.
//!
//! Everything here is behind the `gltf-model` feature, so the default build is
//! untouched. Enable it when `assets/models/character.glb` exists:
//!
//!     cargo run -p wanderer --features gltf-model
//!
//! The model replaces the primitive figure; movement, collision and the camera
//! are unchanged, because they only ever knew about the invisible player entity.

use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use crate::config::PLAYER_HEIGHT;
use crate::player::Player;
use crate::shared::GameSet;

pub const MODEL_PATH: &str = "models/character.glb";

#[derive(Component)]
pub struct CharacterModel;

/// The animation to start once the scene has actually spawned.
#[derive(Component)]
struct PlayOnLoad {
    graph: Handle<AnimationGraph>,
    index: AnimationNodeIndex,
}

pub fn model_available() -> bool {
    std::path::Path::new("assets/models/character.glb").exists()
}

/// Loads the glTF scene and the animation graph, then spawns the root that the
/// scene will be parented under.
pub fn spawn_model(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    // Animation 0 is the first clip in the file. Export idle first, then walk,
    // then run, and this plays idle.
    let (graph, index) =
        AnimationGraph::from_clip(assets.load(GltfAssetLabel::Animation(0).from_asset(MODEL_PATH)));
    let graph = graphs.add(graph);

    commands
        .spawn((
            WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(MODEL_PATH))),
            Transform::default(),
            Visibility::Visible,
            CharacterModel,
            PlayOnLoad { graph, index },
        ))
        .observe(start_animation);
}

/// Runs when the scene finishes spawning: finds the animation player inside the
/// loaded hierarchy and starts it.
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
            player.play(play.index).repeat();
            commands
                .entity(child)
                .insert(AnimationGraphHandle(play.graph.clone()));
        }
    }
}

/// The model sits on the player entity every frame. glTF characters usually face
/// +Z while our player faces -Z, hence the half turn.
pub fn follow_player(
    players: Query<&Transform, (With<Player>, Without<CharacterModel>)>,
    mut models: Query<&mut Transform, (With<CharacterModel>, Without<Player>)>,
) {
    let Ok(player) = players.single() else {
        return;
    };

    for mut model in &mut models {
        model.translation = player.translation - Vec3::Y * (PLAYER_HEIGHT * 0.5);
        model.rotation = player.rotation * Quat::from_rotation_y(std::f32::consts::PI);
    }
}

pub struct ModelPlugin;

impl Plugin for ModelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_model)
            .add_systems(Update, follow_player.in_set(GameSet::Camera));
    }
}
