//! The city: generation, materials, the shards, and the scene setup.

use bevy::prelude::*;

use crate::camera::ThirdPersonCamera;
use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::shared::GameSet;
use crate::sound::{play, Sfx};
use crate::ui::{Hud, Progress};

#[derive(Component)]
pub struct Obstacle {
    pub half: Vec3,
}

#[derive(Component)]
pub struct Shard;

/// Handles the police and the shards need after startup.
#[derive(Resource)]
pub struct Art {
    pub cube: Handle<Mesh>,
    pub cop: Handle<StandardMaterial>,
}

/// A tiny deterministic generator, so the city needs no `rand` crate.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / 16_777_216.0
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + self.next() * (high - low)
    }
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // One unit cube, scaled per entity. Cheaper than a mesh per building.
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));

    let asphalt = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.16, 0.18),
        ..default()
    });
    let pavement = materials.add(StandardMaterial {
        base_color: Color::srgb(0.42, 0.42, 0.44),
        ..default()
    });
    let concrete = materials.add(StandardMaterial {
        base_color: Color::srgb(0.62, 0.60, 0.55),
        ..default()
    });
    let brick = materials.add(StandardMaterial {
        base_color: Color::srgb(0.48, 0.32, 0.26),
        ..default()
    });
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.30, 0.42, 0.55),
        metallic: 0.4,
        perceptual_roughness: 0.2,
        ..default()
    });

    // ---- road surface: the whole world is asphalt, blocks sit on top of it
    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(asphalt),
        Transform::from_xyz(0.0, -0.25, 0.0).with_scale(Vec3::new(GROUND_SIZE, 0.5, GROUND_SIZE)),
    ));

    // ---- the grid
    let mut rng = Rng(SEED);
    let half = (BLOCKS_PER_SIDE - 1) as f32 / 2.0;

    for gx in 0..BLOCKS_PER_SIDE {
        for gz in 0..BLOCKS_PER_SIDE {
            let centre_x = (gx as f32 - half) * PITCH;
            let centre_z = (gz as f32 - half) * PITCH;

            // pavement slab
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(pavement.clone()),
                Transform::from_xyz(centre_x, 0.0, centre_z)
                    .with_scale(Vec3::new(BLOCK, 0.3, BLOCK)),
            ));

            // two or three buildings per block
            let count = if rng.next() < 0.45 { 3 } else { 2 };
            for _ in 0..count {
                let width = rng.range(5.0, 9.0);
                let depth = rng.range(5.0, 9.0);
                let height = rng.range(7.0, 30.0);
                let offset = BLOCK * 0.5 - 4.5;

                let x = centre_x + rng.range(-offset, offset);
                let z = centre_z + rng.range(-offset, offset);

                let material = match (rng.next() * 3.0) as i32 {
                    0 => concrete.clone(),
                    1 => brick.clone(),
                    _ => glass.clone(),
                };

                commands.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(material),
                    Transform::from_xyz(x, height * 0.5, z)
                        .with_scale(Vec3::new(width, height, depth)),
                    Obstacle {
                        half: Vec3::new(width * 0.5, height * 0.5, depth * 0.5),
                    },
                ));
            }
        }
    }

    // ---- shards
    for position in SHARD_SPOTS.iter() {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.78, 0.15),
                metallic: 0.7,
                perceptual_roughness: 0.2,
                ..default()
            })),
            Transform::from_translation(*position).with_scale(Vec3::new(0.45, 0.9, 0.45)),
            Visibility::Visible,
            Shard,
        ));
    }

    // ---- the car
    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.16, 0.38, 0.85),
            metallic: 0.6,
            perceptual_roughness: 0.3,
            ..default()
        })),
        Transform::from_translation(CAR_START).with_scale(Vec3::new(2.2, 1.0, 2.9)),
        Visibility::Visible,
        Car {
            speed: 0.0,
            heading: 0.0,
        },
    ));

    // ---- player
    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.20, 0.22),
            ..default()
        })),
        Transform::from_translation(PLAYER_START).with_scale(Vec3::new(
            PLAYER_HALF * 2.0,
            PLAYER_HEIGHT,
            PLAYER_HALF * 2.0,
        )),
        Visibility::Visible,
        Player::default(),
    ));

    // ---- lights
    commands.spawn((
        DirectionalLight {
            illuminance: 14_000.0,
            ..default()
        },
        Transform::from_xyz(30.0, 60.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((PointLight::default(), Transform::from_xyz(0.0, 25.0, 0.0)));

    // ---- camera
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(PLAYER_START + CAM_OFFSET_WALK)
            .looking_at(PLAYER_START, Vec3::Y),
        ThirdPersonCamera,
    ));

    // ---- HUD
    commands.spawn((
        Text::new("WANDERER"),
        crate::ui::hud_font(22.0),
        TextColor(Color::srgb(1.0, 0.97, 0.90)),
        Node {
            position_type: PositionType::Absolute,
            top: px(12.0),
            left: px(14.0),
            ..default()
        },
        Hud,
    ));

    commands.insert_resource(Art {
        cube: cube.clone(),
        cop: materials.add(StandardMaterial {
            base_color: Color::srgb(0.09, 0.09, 0.12),
            metallic: 0.3,
            perceptual_roughness: 0.5,
            ..default()
        }),
    });
}

pub fn spin_shards(time: Res<Time>, mut shards: Query<&mut Transform, With<Shard>>) {
    for mut transform in &mut shards {
        transform.rotate_y(1.6 * time.delta_secs());
    }
}

pub fn collect_shards(
    mut commands: Commands,
    sfx: Res<Sfx>,
    mut progress: ResMut<Progress>,
    players: Query<&Transform, With<Player>>,
    mut shards: Query<(&Transform, &mut Visibility), (With<Shard>, Without<Player>)>,
) {
    let Ok(player) = players.single() else {
        return;
    };

    for (transform, mut visibility) in &mut shards {
        if *visibility != Visibility::Visible {
            continue;
        }
        if player.translation.distance(transform.translation) < PICKUP_RADIUS {
            *visibility = Visibility::Hidden;
            play(&mut commands, &sfx, &sfx.pickup);
            progress.collected += 1;
            progress.message = if progress.collected >= progress.total {
                progress.state = crate::ui::RunState::Won;
                String::from("All five found. Press R to drive it again.")
            } else {
                format!("Shard {} of {}.", progress.collected, progress.total)
            };
        }
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, (spin_shards, collect_shards).in_set(GameSet::Movement));
    }
}
