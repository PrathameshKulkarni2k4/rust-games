//! The minimap: a UI panel in the corner with a dot per shard, one for you, and
//! one per patrol car.
//!
//! Built from `Node` + `BackgroundColor` rather than a second camera. A second
//! camera with a viewport would also work, but UI nodes are already positioned
//! in screen space and need no projection maths.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::shared::Mode;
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

/// Offset from the player, in world units, to a point in the panel.
///
/// The map is centred on you and rotates with your heading, so "up" on the panel
/// is always the way you are facing. A fixed north-up map is unreadable at speed.
fn to_map(offset: Vec2) -> (f32, f32) {
    let half_span = MINIMAP_VIEW / 2.0;
    let x = (offset.x / (half_span * 2.0) + 0.5) * MINIMAP_SIZE - DOT * 0.5;
    let y = (offset.y / (half_span * 2.0) + 0.5) * MINIMAP_SIZE - DOT * 0.5;
    (x.clamp(0.0, MINIMAP_SIZE - DOT), y.clamp(0.0, MINIMAP_SIZE - DOT))
}

/// Rotate a world offset by the heading, so forward becomes up.
fn rotate(offset: Vec2, heading: f32) -> Vec2 {
    let (sin, cos) = heading.sin_cos();
    Vec2::new(
        offset.x * cos - offset.y * sin,
        offset.x * sin + offset.y * cos,
    )
}

pub fn update_minimap(
    session: Res<Session>,
    progress: Res<Progress>,
    mode: Res<Mode>,
    cars: Query<&Car>,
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

    // on foot the map is north-up; driving, it turns with the car
    let heading = match *mode {
        Mode::Driving => cars.single().map(|car| car.heading).unwrap_or(0.0),
        Mode::OnFoot => 0.0,
    };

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

        match (position, player_position) {
            (Some(position), Some(origin)) => {
                let offset = Vec2::new(position.x - origin.x, position.z - origin.z);
                let (x, y) = to_map(rotate(offset, heading));
                node.left = px(x);
                node.top = px(y);
                *visibility = Visibility::Visible;
            }
            _ => *visibility = Visibility::Hidden,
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
