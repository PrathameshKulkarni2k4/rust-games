//! WANDERER — a third-person 3D slice in Bevy 0.20.
//!
//! A real third-person camera: the view trails behind you, follows smoothly,
//! and looks at your shoulders. You walk, you jump, you bump into boxes, and you
//! collect five gold shards scattered around a courtyard.
//!
//! No models and no textures — every object is a box with a colour. This is the
//! skeleton a 3D game hangs on: camera rig, ground plane, lighting, collision,
//! pickups. Replace the boxes with glTF models later and the skeleton still holds.
//!
//! Controls:  WASD to walk,  SPACE to jump,  R to reset.
//!
//! Run:  cargo run

use bevy::prelude::*;
use bevy::text::FontSize;

const WALK_SPEED: f32 = 7.0;
const JUMP_SPEED: f32 = 8.5;
const GRAVITY: f32 = -24.0;
const PLAYER_HALF: f32 = 0.45;
const PLAYER_HEIGHT: f32 = 1.8;
const CAM_OFFSET: Vec3 = Vec3::new(0.0, 4.2, 8.5);
const CAM_LAG: f32 = 6.0;
const PICKUP_RADIUS: f32 = 1.4;

#[derive(Component)]
struct Player {
    velocity_y: f32,
    grounded: bool,
}

#[derive(Component)]
struct ThirdPersonCamera;

#[derive(Component)]
struct Obstacle {
    half: Vec3,
}

#[derive(Component)]
struct Shard;

#[derive(Component)]
struct Hud;

#[derive(Resource)]
struct Progress {
    collected: u32,
    total: u32,
    message: String,
}

/// Where every box in the courtyard sits: (centre, half-extent).
const BLOCKS: [(Vec3, Vec3); 9] = [
    (Vec3::new(6.0, 1.0, -4.0), Vec3::new(1.0, 1.0, 1.0)),
    (Vec3::new(-7.0, 1.5, -6.0), Vec3::new(1.5, 1.5, 1.5)),
    (Vec3::new(3.0, 0.6, 7.0), Vec3::new(2.0, 0.6, 2.0)),
    (Vec3::new(-4.0, 2.0, 2.0), Vec3::new(1.0, 2.0, 1.0)),
    (Vec3::new(9.0, 1.2, 5.0), Vec3::new(1.2, 1.2, 1.2)),
    (Vec3::new(-10.0, 0.8, 4.0), Vec3::new(2.5, 0.8, 1.0)),
    (Vec3::new(0.0, 3.0, -10.0), Vec3::new(3.0, 3.0, 0.6)),
    (Vec3::new(12.0, 2.0, -1.0), Vec3::new(0.8, 2.0, 3.0)),
    (Vec3::new(-2.0, 0.5, -3.0), Vec3::new(0.7, 0.5, 0.7)),
];

/// The five shards to collect.
const SHARDS: [Vec3; 5] = [
    Vec3::new(8.0, 1.0, -9.0),
    Vec3::new(-12.0, 1.0, -8.0),
    Vec3::new(13.0, 1.0, 9.0),
    Vec3::new(-9.0, 1.0, 11.0),
    Vec3::new(0.0, 1.0, 14.0),
];

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "WANDERER".into(),
                resolution: (1280u32, 720u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.55, 0.70, 0.85)))
        .insert_resource(Progress {
            collected: 0,
            total: SHARDS.len() as u32,
            message: String::from("Collect the five gold shards."),
        })
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                walk,
                apply_gravity,
                collide,
                spin_shards,
                collect_shards,
                follow_camera,
                update_hud,
                reset,
            ),
        )
        .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // ---- ground
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(70.0, 0.4, 70.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.32, 0.45, 0.30),
            ..default()
        })),
        Transform::from_xyz(0.0, -0.2, 0.0),
    ));

    // ---- courtyard boxes
    for (index, (centre, half)) in BLOCKS.iter().enumerate() {
        let shade = 0.35 + (index as f32 % 4.0) * 0.07;
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(half.x * 2.0, half.y * 2.0, half.z * 2.0))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(shade, shade * 0.85, shade * 0.6),
                ..default()
            })),
            Transform::from_translation(*centre),
            Obstacle { half: *half },
        ));
    }

    // ---- shards
    for position in SHARDS.iter() {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.45, 0.9, 0.45))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.78, 0.15),
                metallic: 0.6,
                perceptual_roughness: 0.25,
                ..default()
            })),
            Transform::from_translation(*position),
            Visibility::Visible,
            Shard,
        ));
    }

    // ---- player
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(PLAYER_HALF * 2.0, PLAYER_HEIGHT, PLAYER_HALF * 2.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.20, 0.22),
            ..default()
        })),
        Transform::from_xyz(0.0, PLAYER_HEIGHT * 0.5, 0.0),
        Player {
            velocity_y: 0.0,
            grounded: true,
        },
    ));

    // ---- lights: one sun with shadows, one fill so nothing is pure black
    commands.spawn((
        DirectionalLight {
            illuminance: 14_000.0,
            ..default()
        },
        Transform::from_xyz(12.0, 20.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        PointLight::default(),
        Transform::from_xyz(-8.0, 9.0, -8.0),
    ));

    // ---- camera, already behind the player
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(CAM_OFFSET).looking_at(Vec3::Y, Vec3::Y),
        ThirdPersonCamera,
    ));

    // ---- HUD
    commands.spawn((
        Text::new("WANDERER"),
        TextFont {
            font_size: FontSize::Px(22.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.97, 0.90)),
        Node {
            position_type: PositionType::Absolute,
            top: px(12.0),
            left: px(14.0),
            ..default()
        },
        Hud,
    ));
}

fn walk(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut players: Query<(&mut Transform, &mut Player)>,
) {
    let Ok((mut transform, mut player)) = players.single_mut() else {
        return;
    };

    let mut dir = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        dir.z -= 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        dir.z += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        dir.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        dir.x += 1.0;
    }
    if dir != Vec3::ZERO {
        dir = dir.normalize();
    }

    let step = dir * WALK_SPEED * time.delta_secs();
    transform.translation.x += step.x;
    transform.translation.z += step.z;

    // face the direction of travel, so the box turns as you walk
    if dir != Vec3::ZERO {
        let facing = transform.translation + dir;
        transform.look_at(facing, Vec3::Y);
    }

    if (keys.just_pressed(KeyCode::Space)) && player.grounded {
        player.velocity_y = JUMP_SPEED;
        player.grounded = false;
    }

    // stay inside the courtyard
    transform.translation.x = transform.translation.x.clamp(-33.0, 33.0);
    transform.translation.z = transform.translation.z.clamp(-33.0, 33.0);
}

fn apply_gravity(time: Res<Time>, mut players: Query<(&mut Transform, &mut Player)>) {
    let Ok((mut transform, mut player)) = players.single_mut() else {
        return;
    };

    player.velocity_y += GRAVITY * time.delta_secs();
    transform.translation.y += player.velocity_y * time.delta_secs();

    let floor = PLAYER_HEIGHT * 0.5;
    if transform.translation.y <= floor {
        transform.translation.y = floor;
        player.velocity_y = 0.0;
        player.grounded = true;
    }
}

/// Push the player out of any box they have walked into. Cheap, but it reads
/// like real collision because it resolves along the shallowest axis.
fn collide(
    mut players: Query<&mut Transform, With<Player>>,
    obstacles: Query<(&Transform, &Obstacle), Without<Player>>,
) {
    let Ok(mut player) = players.single_mut() else {
        return;
    };

    for (transform, obstacle) in &obstacles {
        let centre = transform.translation;
        let half = obstacle.half;

        // ignore anything the player is standing on top of
        if player.translation.y - PLAYER_HEIGHT * 0.5 > centre.y + half.y - 0.1 {
            continue;
        }

        let dx = player.translation.x - centre.x;
        let dz = player.translation.z - centre.z;
        let overlap_x = half.x + PLAYER_HALF - dx.abs();
        let overlap_z = half.z + PLAYER_HALF - dz.abs();

        if overlap_x > 0.0 && overlap_z > 0.0 {
            if overlap_x < overlap_z {
                player.translation.x += if dx >= 0.0 { overlap_x } else { -overlap_x };
            } else {
                player.translation.z += if dz >= 0.0 { overlap_z } else { -overlap_z };
            }
        }
    }
}

fn spin_shards(time: Res<Time>, mut shards: Query<&mut Transform, With<Shard>>) {
    for mut transform in &mut shards {
        transform.rotate_y(1.6 * time.delta_secs());
    }
}

fn collect_shards(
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
            progress.collected += 1;
            progress.message = if progress.collected >= progress.total {
                String::from("All five found. Press R to run it again.")
            } else {
                format!("Shard {} of {}.", progress.collected, progress.total)
            };
        }
    }
}

/// The third-person rig: trail the player, ease in, look slightly above them.
fn follow_camera(
    time: Res<Time>,
    players: Query<&Transform, (With<Player>, Without<ThirdPersonCamera>)>,
    mut cameras: Query<&mut Transform, (With<ThirdPersonCamera>, Without<Player>)>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };

    let wanted = player.translation + CAM_OFFSET;
    let blend = (CAM_LAG * time.delta_secs()).min(1.0);
    camera.translation = camera.translation.lerp(wanted, blend);
    camera.look_at(player.translation + Vec3::Y * 1.2, Vec3::Y);
}

fn update_hud(progress: Res<Progress>, mut texts: Query<&mut Text, With<Hud>>) {
    let body = format!(
        "WANDERER   {}/{} shards\n{}\nWASD to walk   SPACE to jump   R to reset",
        progress.collected, progress.total, progress.message
    );
    for mut text in &mut texts {
        *text = Text::new(body.clone());
    }
}

fn reset(
    keys: Res<ButtonInput<KeyCode>>,
    mut progress: ResMut<Progress>,
    mut players: Query<&mut Transform, With<Player>>,
    mut shards: Query<&mut Visibility, (With<Shard>, Without<Player>)>,
) {
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }

    progress.collected = 0;
    progress.message = String::from("Collect the five gold shards.");

    for mut visibility in &mut shards {
        *visibility = Visibility::Visible;
    }

    if let Ok(mut transform) = players.single_mut() {
        transform.translation = Vec3::new(0.0, PLAYER_HEIGHT * 0.5, 0.0);
    }
}
