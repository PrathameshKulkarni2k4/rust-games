//! The minimap: a UI panel in the corner with a dot per shard, one for you, and
//! one per patrol car.
//!
//! Built from `Node` + `BackgroundColor` rather than a second camera. A second
//! camera with a viewport would also work, but UI nodes are already positioned
//! in screen space and need no projection maths.

use bevy::prelude::*;

use crate::config::*;
use crate::player::Player;
use crate::police::Cop;
use crate::session::Session;
use crate::shared::GameSet;
use crate::ui::Progress;
use crate::world::Shard;

#[derive(Component)]
pub struct MinimapDot {
    pub kind: DotKind,
    pub slot: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DotKind {
    Shard,
    Cop,
    Player,
}

const DOT: f32 = 5.0;
const PLAYER_DOT: f32 = 7.0;

pub fn setup_minimap(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(MINIMAP_MARGIN),
                top: px(MINIMAP_MARGIN),
                width: px(MINIMAP_SIZE),
                height: px(MINIMAP_SIZE),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.65)),
        ))
        .with_children(|panel| {
            for slot in 0..MAX_SHARDS {
                spawn_dot(panel, DotKind::Shard, slot, DOT, Color::srgb(1.0, 0.78, 0.15));
            }
            for slot in 0..MAX_COPS {
                spawn_dot(panel, DotKind::Cop, slot, DOT, Color::srgb(0.85, 0.25, 0.25));
            }
            spawn_dot(panel, DotKind::Player, 0, PLAYER_DOT, Color::srgb(1.0, 0.97, 0.9));
        });
}

fn spawn_dot(
    panel: &mut ChildSpawnerCommands,
    kind: DotKind,
    slot: usize,
    size: f32,
    colour: Color,
) {
    panel.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0.0),
            top: px(0.0),
            width: px(size),
            height: px(size),
            ..default()
        },
        BackgroundColor(colour),
        Visibility::Hidden,
        MinimapDot { kind, slot },
    ));
}

/// World coordinates to minimap pixels. The city spans about -95..95, so this is
/// a straight linear squeeze with the origin in the middle.
fn to_map(position: Vec3) -> (f32, f32) {
    let span = WORLD_EXTENT * 2.0;
    let x = (position.x + WORLD_EXTENT) / span * MINIMAP_SIZE - DOT * 0.5;
    let y = (position.z + WORLD_EXTENT) / span * MINIMAP_SIZE - DOT * 0.5;
    (x.clamp(0.0, MINIMAP_SIZE - DOT), y.clamp(0.0, MINIMAP_SIZE - DOT))
}

pub fn update_minimap(
    session: Res<Session>,
    progress: Res<Progress>,
    players: Query<&Transform, (With<Player>, Without<Cop>)>,
    cops: Query<&Transform, (With<Cop>, Without<Player>)>,
    // Without<MinimapDot> is what proves this query and the dot query below
    // touch different entities: both use Visibility, one to read and one to write.
    shards: Query<(&Shard, &Visibility), (Without<Player>, Without<MinimapDot>)>,
    mut dots: Query<(&MinimapDot, &mut Node, &mut Visibility)>,
) {
    // hide the whole thing on the title card and the end cards
    let visible = matches!(
        progress.state,
        crate::ui::RunState::Playing | crate::ui::RunState::Paused
    );

    let player_position = players.single().ok().map(|transform| transform.translation);
    let cop_positions: Vec<Vec3> = cops.iter().map(|transform| transform.translation).collect();

    for (dot, mut node, mut visibility) in &mut dots {
        if !visible {
            *visibility = Visibility::Hidden;
            continue;
        }

        let position = match dot.kind {
            DotKind::Player => player_position,
            DotKind::Shard => {
                // a collected shard's entity is hidden, so its dot is too
                let mut found = None;
                for (shard, shard_visibility) in &shards {
                    if shard.slot == dot.slot && *shard_visibility == Visibility::Visible {
                        found = session.shards.get(dot.slot).copied();
                    }
                }
                found
            }
            DotKind::Cop => cop_positions.get(dot.slot).copied(),
        };

        match position {
            Some(position) => {
                let (x, y) = to_map(position);
                node.left = px(x);
                node.top = px(y);
                *visibility = Visibility::Visible;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_minimap)
            .add_systems(Update, update_minimap.in_set(GameSet::Ui));
    }
}
