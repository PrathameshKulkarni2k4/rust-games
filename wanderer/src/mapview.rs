//! The full-screen map, and the street outline the minimap draws.
//!
//! The map is drawn from the same data the world is built from: every OSM road
//! segment becomes a thin rectangle at its real angle, and every OSM building
//! footprint becomes a filled rectangle at its real angle. That is what makes it
//! read as a map rather than a scatter of dots.
//!
//! Open with M, close with M or Escape, or click the minimap.

use bevy::prelude::*;
use bevy::ui::ui_transform::UiTransform;

use crate::config::*;
use crate::player::Player;
use crate::shared::GameSet;

/// Size of the full-screen map panel, in pixels. The world is square, so this is.
const MAP_PANEL: f32 = 780.0;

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

fn scale_for(panel: f32) -> f32 {
    panel / (WORLD_HALF * 2.0)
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
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.94)),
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
                BackgroundColor(Color::srgb(0.10, 0.11, 0.13)),
            ))
            .with_children(|map| {
                let scale = scale_for(MAP_PANEL);

                // ---- buildings, filled, at their real angle
                for &(x, z, width, depth, _height, rotation) in
                    crate::budhwar_buildings::BUDHWAR_BUILDINGS.iter()
                {
                    let (px, pz) = to_panel(x, z, MAP_PANEL);
                    let w = (width * scale).max(1.2);
                    let d = (depth * scale).max(1.2);
                    map.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(px - w * 0.5),
                            top: Val::Px(pz - d * 0.5),
                            width: Val::Px(w),
                            height: Val::Px(d),
                            ..default()
                        },
                        UiTransform {
                            rotation: Rot2::radians(rotation),
                            ..UiTransform::IDENTITY
                        },
                        BackgroundColor(Color::srgb(0.26, 0.27, 0.30)),
                    ));
                }

                // ---- roads, drawn over the buildings so the streets read
                for &(x1, z1, x2, z2, kind) in crate::budhwar_streets::BUDHWAR_STREETS.iter() {
                    let (ax, az) = to_panel(x1, z1, MAP_PANEL);
                    let (bx, bz) = to_panel(x2, z2, MAP_PANEL);
                    let dx = bx - ax;
                    let dz = bz - az;
                    let length = (dx * dx + dz * dz).sqrt();
                    if length < 0.8 {
                        continue;
                    }
                    let thickness = match kind {
                        2 => 4.0,
                        1 => 2.4,
                        _ => 1.2,
                    };
                    map.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px((ax + bx) * 0.5 - length * 0.5),
                            top: Val::Px((az + bz) * 0.5 - thickness * 0.5),
                            width: Val::Px(length),
                            height: Val::Px(thickness),
                            ..default()
                        },
                        UiTransform {
                            rotation: Rot2::radians(dz.atan2(dx)),
                            ..UiTransform::IDENTITY
                        },
                        BackgroundColor(match kind {
                            2 => Color::srgb(0.80, 0.74, 0.56),
                            1 => Color::srgb(0.62, 0.58, 0.48),
                            _ => Color::srgb(0.42, 0.40, 0.36),
                        }),
                    ));
                }

                // ---- places of worship, in gold: they are how you navigate
                for &(x, z, kind, _name) in crate::budhwar_pois::BUDHWAR_POIS.iter() {
                    if kind != 0 {
                        continue;
                    }
                    let (px, pz) = to_panel(x, z, MAP_PANEL);
                    map.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(px - 4.0),
                            top: Val::Px(pz - 4.0),
                            width: Val::Px(8.0),
                            height: Val::Px(8.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.98, 0.76, 0.24)),
                    ));
                }

                // ---- you
                map.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(10.0),
                        height: Val::Px(10.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.25, 0.85, 1.0)),
                    MapPlayerDot,
                ));
            });
        });
}

/// M toggles the map, Escape closes it, and a click on the minimap opens it.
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
    // Escape closes the map rather than pausing, when the map is what is open
    if keys.just_pressed(KeyCode::Escape) && view.open {
        view.open = false;
    }
    for interaction in &mut clicks {
        if *interaction == Interaction::Pressed {
            view.open = true;
        }
    }
}

pub fn apply_map_visibility(
    view: Res<MapView>,
    mut overlays: Query<&mut Node, With<MapOverlay>>,
) {
    if !view.is_changed() {
        return;
    }
    // Display::None rather than a hidden visibility, so a closed map costs no
    // layout at all. It is three thousand nodes.
    for mut node in &mut overlays {
        node.display = if view.open {
            Display::Flex
        } else {
            Display::None
        };
    }
}

/// Keep the player marker where the player is.
pub fn move_map_player(
    view: Res<MapView>,
    players: Query<&Transform, With<Player>>,
    mut dots: Query<&mut Node, With<MapPlayerDot>>,
) {
    if !view.open {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    let (px, pz) = to_panel(player.translation.x, player.translation.z, MAP_PANEL);

    for mut node in &mut dots {
        node.left = Val::Px(px - 5.0);
        node.top = Val::Px(pz - 5.0);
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
