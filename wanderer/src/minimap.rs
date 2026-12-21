//! The minimap: a UI panel in the corner with a dot per shard, one for you, and
//! one per patrol car.
//!
//! Built from `Node` + `BackgroundColor` rather than a second camera. A second
//! camera with a viewport would also work, but UI nodes are already positioned
//! in screen space and need no projection maths.

use bevy::prelude::*;
use bevy::ui::ui_transform::UiTransform;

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

#[allow(deprecated)]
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
            BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.82)),
            Interaction::default(),
            crate::mapview::MinimapPanel,
        ))
        .with_children(|panel| {
            // The real street pattern, drawn as rectangles at their true angle,
            // so the panel is a map and not a radar.
            for &(x1, z1, x2, z2, kind) in crate::budhwar_streets::BUDHWAR_STREETS.iter() {
                let (ax, az) = to_map_point(x1, z1);
                let (bx, bz) = to_map_point(x2, z2);
                let dx = bx - ax;
                let dz = bz - az;
                let length = (dx * dx + dz * dz).sqrt();
                if length < 0.4 {
                    continue;
                }
                let thickness = match kind {
                    2 => 1.8,
                    1 => 1.1,
                    _ => 0.6,
                };
                panel.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px((ax + bx) * 0.5 - length * 0.5),
                        top: px((az + bz) * 0.5 - thickness * 0.5),
                        width: px(length),
                        height: px(thickness),
                        ..default()
                    },
                    UiTransform {
                        rotation: Rot2::radians(dz.atan2(dx)),
                        ..UiTransform::IDENTITY
                    },
                    BackgroundColor(Color::srgba(0.70, 0.66, 0.54, 0.9)),
                ));
            }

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

/// Offset from the player, in world units, to a point in the panel.
///
/// The map is centred on you and rotates with your heading, so "up" on the panel
/// is always the way you are facing. A fixed north-up map is unreadable at speed.
/// Unclamped projection, for drawing shapes that may run off the panel.
fn to_map_point(x: f32, z: f32) -> (f32, f32) {
    let scale = MINIMAP_SIZE / (WORLD_HALF * 2.0);
    ((x + WORLD_HALF) * scale, (z + WORLD_HALF) * scale)
}

fn to_map(x: f32, z: f32) -> (f32, f32) {
    // the whole city, north-up, so the panel is a map rather than a peephole
    let scale = MINIMAP_SIZE / (WORLD_HALF * 2.0);
    let px = (x + WORLD_HALF) * scale - DOT * 0.5;
    let py = (z + WORLD_HALF) * scale - DOT * 0.5;
    (px.clamp(0.0, MINIMAP_SIZE - DOT), py.clamp(0.0, MINIMAP_SIZE - DOT))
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
                let (x, y) = to_map(position.x, position.z);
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
