//! Everything the player sees: one entity per tile, recoloured rather than
//! respawned, plus the sprites that move.

use bevy::prelude::*;

use crate::config::*;
use crate::game::{Run, ShadowKind};
use crate::map::{recompute_light, world_of, Map, Tile};
use crate::shared::GameSet;
use crate::ui::Hud;

#[derive(Component)]
pub struct PlayerSprite;

#[derive(Component)]
pub struct ShadowSprite;

#[derive(Component)]
pub struct RelicSprite;

#[derive(Component)]
pub struct JarSprite(pub usize);

#[derive(Resource)]
pub struct TileEntities(pub Vec<Entity>);

#[derive(Resource)]
pub struct Art {
    pub unseen: Handle<ColorMaterial>,
    pub wall: Handle<ColorMaterial>,
    pub dark: Handle<ColorMaterial>,
    pub lit: Handle<ColorMaterial>,
    pub stairs: Handle<ColorMaterial>,
    pub stairs_open: Handle<ColorMaterial>,
    pub player: Handle<ColorMaterial>,
    pub shadow: Handle<ColorMaterial>,
    pub shadow_brute: Handle<ColorMaterial>,
    pub shadow_swarm: Handle<ColorMaterial>,
    pub lamp: Handle<ColorMaterial>,
    pub relic: Handle<ColorMaterial>,
    pub jar: Handle<ColorMaterial>,
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    map: Res<Map>,
    run: Res<Run>,
) {
    commands.spawn(Camera2d);

    let tile_mesh = meshes.add(Rectangle::new(TILE, TILE));

    let art = Art {
        unseen: materials.add(Color::srgb(0.015, 0.015, 0.02)),
        wall: materials.add(Color::srgb(0.13, 0.14, 0.19)),
        dark: materials.add(Color::srgb(0.05, 0.05, 0.07)),
        lit: materials.add(Color::srgb(0.46, 0.33, 0.15)),
        stairs: materials.add(Color::srgb(0.25, 0.45, 0.42)),
        stairs_open: materials.add(Color::srgb(0.95, 0.82, 0.35)),
        player: materials.add(Color::srgb(1.00, 0.92, 0.70)),
        shadow: materials.add(Color::srgb(0.62, 0.10, 0.18)),
        shadow_brute: materials.add(Color::srgb(0.35, 0.06, 0.45)),
        shadow_swarm: materials.add(Color::srgb(0.85, 0.35, 0.10)),
        lamp: materials.add(Color::srgb(1.00, 0.72, 0.30)),
        relic: materials.add(Color::srgb(1.00, 0.80, 0.15)),
        jar: materials.add(Color::srgb(0.35, 0.65, 0.95)),
    };

    let mut entities = Vec::with_capacity(map.tiles.len());
    for y in 0..map.h {
        for x in 0..map.w {
            let at = world_of(IVec2::new(x, y), map.w, map.h);
            let entity = commands
                .spawn((
                    Mesh2d(tile_mesh.clone()),
                    MeshMaterial2d(art.unseen.clone()),
                    Transform::from_xyz(at.x, at.y, -1.0),
                ))
                .id();
            entities.push(entity);
        }
    }

    let player_at = world_of(run.player, map.w, map.h);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(TILE * 0.6, TILE * 0.6))),
        MeshMaterial2d(art.player.clone()),
        Transform::from_xyz(player_at.x, player_at.y, 2.0),
        PlayerSprite,
    ));

    let shadow_at = world_of(run.shadow, map.w, map.h);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(TILE * 0.55, TILE * 0.55))),
        MeshMaterial2d(art.shadow.clone()),
        Transform::from_xyz(shadow_at.x, shadow_at.y, 1.0),
        ShadowSprite,
    ));

    let relic_at = world_of(run.relic_at, map.w, map.h);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(TILE * 0.5, TILE * 0.5))),
        MeshMaterial2d(art.relic.clone()),
        Transform::from_xyz(relic_at.x, relic_at.y, 1.5),
        Visibility::Visible,
        RelicSprite,
    ));

    for index in 0..MAX_JARS {
        commands.spawn((
            Mesh2d(meshes.add(Rectangle::new(TILE * 0.4, TILE * 0.4))),
            MeshMaterial2d(art.jar.clone()),
            Transform::from_xyz(0.0, 0.0, 1.5),
            Visibility::Hidden,
            JarSprite(index),
        ));
    }

    commands.spawn((
        Text::new("LAMPLIGHTER"),
        TextFont {
            font_size: bevy::text::FontSize::Px(18.0),
            ..default()
        },
        TextColor(Color::srgb(0.92, 0.86, 0.70)),
        Node {
            position_type: PositionType::Absolute,
            top: px(8.0),
            left: px(10.0),
            ..default()
        },
        Hud,
    ));

    commands.insert_resource(art);
    commands.insert_resource(TileEntities(entities));
}

/// The shadow wears a different colour depending on what it is.
pub fn sync_shadow_kind(
    run: Res<Run>,
    art: Res<Art>,
    mut shadows: Query<(&mut MeshMaterial2d<ColorMaterial>, &ShadowSprite)>,
) {
    let wanted = match run.shadow_kind {
        ShadowKind::Stalker => art.shadow.clone(),
        ShadowKind::Brute => art.shadow_brute.clone(),
        ShadowKind::Swarm => art.shadow_swarm.clone(),
    };

    for (mut material, _) in &mut shadows {
        if material.0 != wanted {
            material.0 = wanted.clone();
        }
    }
}

pub fn initial_light(mut map: ResMut<Map>, run: Res<Run>) {
    recompute_light(&mut map, &run);
}

pub fn sync_sprites(
    run: Res<Run>,
    map: Res<Map>,
    mut players: Query<&mut Transform, With<PlayerSprite>>,
    mut shadows: Query<&mut Transform, (With<ShadowSprite>, Without<PlayerSprite>)>,
) {
    if let Ok(mut transform) = players.single_mut() {
        let at = world_of(run.player, map.w, map.h);
        transform.translation.x = at.x;
        transform.translation.y = at.y;
    }
    if let Ok(mut transform) = shadows.single_mut() {
        let at = world_of(run.shadow, map.w, map.h);
        transform.translation.x = at.x;
        transform.translation.y = at.y;
    }
}

pub fn sync_pickups(
    run: Res<Run>,
    map: Res<Map>,
    mut relics: Query<(&mut Transform, &mut Visibility), (With<RelicSprite>, Without<JarSprite>)>,
    mut jars: Query<(&JarSprite, &mut Transform, &mut Visibility), Without<RelicSprite>>,
) {
    if let Ok((mut transform, mut visibility)) = relics.single_mut() {
        let at = world_of(run.relic_at, map.w, map.h);
        transform.translation.x = at.x;
        transform.translation.y = at.y;
        *visibility = if run.relic {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }

    for (marker, mut transform, mut visibility) in &mut jars {
        let index = marker.0;
        if index < run.jars.len() && !run.jars_taken[index] {
            let at = world_of(run.jars[index], map.w, map.h);
            transform.translation.x = at.x;
            transform.translation.y = at.y;
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}

pub fn refresh_tiles(
    map: Res<Map>,
    run: Res<Run>,
    art: Res<Art>,
    tiles: Res<TileEntities>,
    mut materials: Query<&mut MeshMaterial2d<ColorMaterial>>,
) {
    for (i, entity) in tiles.0.iter().enumerate() {
        let wanted = if !map.seen[i] {
            art.unseen.clone()
        } else {
            match map.tiles[i] {
                Tile::Wall => art.wall.clone(),
                Tile::Stairs => {
                    if run.relic {
                        art.stairs_open.clone()
                    } else {
                        art.stairs.clone()
                    }
                }
                Tile::Floor => {
                    let here = IVec2::new(i as i32 % map.w, i as i32 / map.w);
                    if run.lamps.iter().any(|lamp| *lamp == here) {
                        art.lamp.clone()
                    } else if map.lit[i] {
                        art.lit.clone()
                    } else {
                        art.dark.clone()
                    }
                }
            }
        };

        if let Ok(mut material) = materials.get_mut(*entity) {
            if material.0 != wanted {
                material.0 = wanted;
            }
        }
    }
}

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (setup, initial_light).chain())
            .add_systems(
                Update,
                (sync_sprites, sync_pickups, sync_shadow_kind, refresh_tiles)
                    .chain()
                    .run_if(crate::game::is_playing)
                    .in_set(GameSet::Render),
            );
    }
}
