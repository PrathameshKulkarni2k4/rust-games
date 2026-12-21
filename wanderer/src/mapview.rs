//! The full-screen map, and the street outline the minimap draws.
//!
//! Two things, one geometry: the minimap is a small panel with the real street
//! pattern in it, and pressing M (or clicking the minimap) opens the same map
//! across the whole screen, the way a big open-world game does.
//!
//! Roads are drawn as dots rather than lines. A rotated UI rectangle needs a UI
//! transform, and a dot needs nothing - at map scale the difference is invisible.

use bevy::prelude::*;

use crate::config::*;
use crate::player::Player;
use crate::shared::GameSet;

/// Where the map panel sits and how big it is, in pixels. The world is square, so
/// the panel is too.
const MAP_PANEL: f32 = 760.0;
/// The minimap's own size, matching the panel in minimap.rs.
const MINI_PANEL: f32 = 168.0;

#[derive(Resource, Default)]
pub struct MapView {
    pub open: bool,
}

#[derive(Component)]
pub struct MapOverlay;

#[derive(Component)]
pub struct MapPlayerDot;

/// Marks the minimap panel so a click on it can open the full map.
#[derive(Component)]
pub struct MinimapPanel;

/// World metres to panel pixels. The world is square and centred on zero.
fn to_panel(x: f32, z: f32, panel: f32) -> (f32, f32) {
    let scale = panel / (WORLD_HALF * 2.0);
    ((x + WORLD_HALF) * scale, (z + WORLD_HALF) * scale)
}

pub fn setup_map(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.94)),
            Visibility::Hidden,
            MapOverlay,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(MAP_PANEL),
                    height: Val::Px(MAP_PANEL),
                    position_type: PositionType::Relative,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.06, 0.07, 0.09)),
            ))
            .with_children(|map| {
                // streets: every third segment is enough to read the pattern
                for (index, &(x1, z1, x2, z2, kind)) in
                    crate::budhwar_streets::BUDHWAR_STREETS.iter().enumerate()
                {
                    if index % 3 != 0 {
                        continue;
                    }
                    let (px, pz) = to_panel((x1 + x2) * 0.5, (z1 + z2) * 0.5, MAP_PANEL);
                    let size = if kind >= 1 { 3.0 } else { 1.6 };
                    map.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(px),
                            top: Val::Px(pz),
                            width: Val::Px(size),
                            height: Val::Px(size),
                            ..default()
                        },
                        BackgroundColor(if kind >= 2 {
                            Color::srgb(0.72, 0.66, 0.50)
                        } else {
                            Color::srgb(0.46, 0.44, 0.38)
                        }),
                    ));
                }

                // places of worship, in gold, because they are how you navigate
                for &(x, z, kind, _name) in crate::budhwar_pois::BUDHWAR_POIS.iter() {
                    if kind != 0 {
                        continue;
                    }
                    let (px, pz) = to_panel(x, z, MAP_PANEL);
                    map.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(px - 3.0),
                            top: Val::Px(pz - 3.0),
                            width: Val::Px(6.0),
                            height: Val::Px(6.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.95, 0.72, 0.22)),
                    ));
                }

                map.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(9.0),
                        height: Val::Px(9.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.25, 0.85, 1.0)),
                    MapPlayerDot,
                ));
            });
        });
}

/// M toggles the map; a click on the minimap opens it.
///
/// `Interaction` is deprecated in Bevy 0.20 in favour of the picking API. It still
/// works, and migrating blind to an API I cannot compile-check is how the last
/// four build breaks happened, so it stays for now.
#[allow(deprecated)]
pub fn toggle_map(
    keys: Res<ButtonInput<KeyCode>>,
    mut clicks: Query<&Interaction, (Changed<Interaction>, With<MinimapPanel>)>,
    mut view: ResMut<MapView>,
) {
    if keys.just_pressed(KeyCode::KeyM) {
        view.open = !view.open;
    }
    for interaction in &mut clicks {
        if *interaction == Interaction::Pressed {
            view.open = true;
        }
    }
}

pub fn apply_map_visibility(
    view: Res<MapView>,
    mut overlays: Query<&mut Visibility, With<MapOverlay>>,
) {
    if !view.is_changed() {
        return;
    }
    for mut visibility in &mut overlays {
        *visibility = if view.open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

/// Keep the player dot where the player is.
pub fn move_map_player(
    view: Res<MapView>,
    players: Query<&Transform, With<Player>>,
    mut dots: Query<(&mut Node, &mut Visibility), With<MapPlayerDot>>,
) {
    if !view.open {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    let (px, pz) = to_panel(player.translation.x, player.translation.z, MAP_PANEL);

    for (mut node, mut visibility) in &mut dots {
        *visibility = Visibility::Visible;
        node.left = Val::Px(px - 4.5);
        node.top = Val::Px(pz - 4.5);
    }
}

pub struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MapView>()
            .add_systems(Startup, setup_map)
            .add_systems(
                Update,
                (toggle_map, apply_map_visibility, move_map_player)
                    .chain()
                    .in_set(GameSet::Camera),
            );
    }
}
