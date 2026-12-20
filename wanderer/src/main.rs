//! WANDERER — third-person 3D slice in Bevy 0.20, now with a car.
//!
//! Walk around, jump, collect shards — then press F next to the blue car, and the
//! game changes shape: throttle, steering, a chase camera that pulls back, and a
//! speed readout. Press F again to get out.
//!
//! No models, no textures: every object is a cuboid with a colour. What's real is
//! the camera rig, the driving feel, and the collision.
//!
//! Controls:  WASD walk / drive,  SPACE jump,  F enter or leave the car,  R reset.
//!
//! Run:  cargo run -p wanderer

use bevy::prelude::*;
use bevy::text::FontSize;

const WALK_SPEED: f32 = 7.0;
const JUMP_SPEED: f32 = 8.5;
const GRAVITY: f32 = -24.0;
const PLAYER_HALF: f32 = 0.45;
const PLAYER_HEIGHT: f32 = 1.8;

const CAM_OFFSET_WALK: Vec3 = Vec3::new(0.0, 4.2, 8.5);
const CAM_LAG_WALK: f32 = 6.0;
const CAM_BACK_DRIVE: f32 = 12.5;
const CAM_UP_DRIVE: f32 = 6.0;
const CAM_LAG_DRIVE: f32 = 3.5;

const PICKUP_RADIUS: f32 = 1.4;
const ENTER_RADIUS: f32 = 3.5;

const CAR_ACCEL: f32 = 16.0;
const CAR_BRAKE: f32 = 26.0;
const CAR_DRAG: f32 = 3.2;
const CAR_MAX_FORWARD: f32 = 26.0;
const CAR_MAX_REVERSE: f32 = 9.0;
const CAR_TURN: f32 = 1.5;
const CAR_HALF: f32 = 1.1;

#[derive(Component)]
struct Player {
    velocity_y: f32,
    grounded: bool,
}

#[derive(Component)]
struct Car {
    speed: f32,
    heading: f32,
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

#[derive(Resource, PartialEq, Eq, Clone, Copy)]
enum Mode {
    OnFoot,
    Driving,
}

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

const SHARDS: [Vec3; 5] = [
    Vec3::new(8.0, 1.0, -9.0),
    Vec3::new(-12.0, 1.0, -8.0),
    Vec3::new(13.0, 1.0, 9.0),
    Vec3::new(-9.0, 1.0, 11.0),
    Vec3::new(0.0, 1.0, 14.0),
];

const CAR_START: Vec3 = Vec3::new(4.0, 1.0, 3.0);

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
        .insert_resource(Mode::OnFoot)
        .insert_resource(Progress {
            collected: 0,
            total: SHARDS.len() as u32,
            message: String::from("Collect the five gold shards. There is a car."),
        })
        .add_systems(Startup, setup)
        .add_systems(Update, enter_or_leave_car)
        .add_systems(Update, walk.run_if(on_foot))
        .add_systems(Update, drive.run_if(driving))
        .add_systems(
            Update,
            (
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

fn on_foot(mode: Res<Mode>) -> bool {
    *mode == Mode::OnFoot
}

fn driving(mode: Res<Mode>) -> bool {
    *mode == Mode::Driving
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

    // ---- the car
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(CAR_HALF * 2.0, 1.0, CAR_HALF * 2.6))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.16, 0.38, 0.85),
            metallic: 0.5,
            perceptual_roughness: 0.35,
            ..default()
        })),
        Transform::from_translation(CAR_START),
        Visibility::Visible,
        Car {
            speed: 0.0,
            heading: 0.0,
        },
    ));

    // ---- player
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(PLAYER_HALF * 2.0, PLAYER_HEIGHT, PLAYER_HALF * 2.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.20, 0.22),
            ..default()
        })),
        Transform::from_xyz(0.0, PLAYER_HEIGHT * 0.5, 0.0),
        Visibility::Visible,
        Player {
            velocity_y: 0.0,
            grounded: true,
        },
    ));

    // ---- lights
    commands.spawn((
        DirectionalLight {
            illuminance: 14_000.0,
            ..default()
        },
        Transform::from_xyz(12.0, 20.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((PointLight::default(), Transform::from_xyz(-8.0, 9.0, -8.0)));

    // ---- camera
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(CAM_OFFSET_WALK).looking_at(Vec3::Y, Vec3::Y),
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

    if dir != Vec3::ZERO {
        let facing = transform.translation + dir;
        transform.look_at(facing, Vec3::Y);
    }

    if keys.just_pressed(KeyCode::Space) && player.grounded {
        player.velocity_y = JUMP_SPEED;
        player.grounded = false;
    }

    transform.translation.x = transform.translation.x.clamp(-33.0, 33.0);
    transform.translation.z = transform.translation.z.clamp(-33.0, 33.0);
}

/// Driving: throttle, brake, steering that only bites when you are moving, and
/// a lateral-free model — the car always travels the way it is pointing.
fn drive(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut cars: Query<(&mut Transform, &mut Car)>,
) {
    let Ok((mut transform, mut car)) = cars.single_mut() else {
        return;
    };
    let dt = time.delta_secs();

    let mut throttle = 0.0;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        throttle += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        throttle -= 1.0;
    }

    if throttle > 0.0 {
        car.speed += CAR_ACCEL * dt;
    } else if throttle < 0.0 {
        car.speed -= CAR_BRAKE * dt;
    } else {
        // engine braking, never quite reaching zero in one frame
        let drag = CAR_DRAG * dt;
        if car.speed > drag {
            car.speed -= drag;
        } else if car.speed < -drag {
            car.speed += drag;
        } else {
            car.speed = 0.0;
        }
    }
    car.speed = car.speed.clamp(-CAR_MAX_REVERSE, CAR_MAX_FORWARD);

    // steering scales with speed: parked cars do not spin on the spot
    let mut steer = 0.0;
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        steer += 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        steer -= 1.0;
    }
    let grip = (car.speed.abs() / CAR_MAX_FORWARD).min(1.0);
    car.heading += steer * CAR_TURN * grip * dt * car.speed.signum();

    let rotation = Quat::from_rotation_y(car.heading);
    let forward = rotation * Vec3::NEG_Z;
    transform.rotation = rotation;
    transform.translation += forward * car.speed * dt;

    transform.translation.x = transform.translation.x.clamp(-33.0, 33.0);
    transform.translation.z = transform.translation.z.clamp(-33.0, 33.0);
}

fn enter_or_leave_car(
    keys: Res<ButtonInput<KeyCode>>,
    mut mode: ResMut<Mode>,
    mut progress: ResMut<Progress>,
    mut players: Query<(&mut Transform, &mut Visibility), (With<Player>, Without<Car>)>,
    mut cars: Query<(&mut Transform, &mut Car), Without<Player>>,
) {
    if !keys.just_pressed(KeyCode::KeyF) {
        return;
    }

    let Ok((mut player, mut player_visible)) = players.single_mut() else {
        return;
    };
    let Ok((mut car_transform, mut car)) = cars.single_mut() else {
        return;
    };

    match *mode {
        Mode::OnFoot => {
            if player.translation.distance(car_transform.translation) <= ENTER_RADIUS {
                *mode = Mode::Driving;
                *player_visible = Visibility::Hidden;
                player.translation = car_transform.translation;
                progress.message = String::from("Engine on. W to go, A and D to steer.");
            }
        }
        Mode::Driving => {
            *mode = Mode::OnFoot;
            *player_visible = Visibility::Visible;
            car.speed = 0.0;
            let rotation = Quat::from_rotation_y(car.heading);
            let right = rotation * Vec3::X;
            player.translation = car_transform.translation + right * 2.2 + Vec3::Y * 0.6;
            progress.message = String::from("Out of the car.");
        }
    }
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

/// Push whoever is moving out of any box they have walked or driven into,
/// resolving along the shallowest axis so it reads as a wall, not a shove.
fn collide(
    mut bodies: Query<&mut Transform, (Without<Obstacle>, Or<(With<Player>, With<Car>)>)>,
    obstacles: Query<(&Transform, &Obstacle), (Without<Player>, Without<Car>)>,
) {
    for mut body in &mut bodies {
        let radius = PLAYER_HALF;
        for (transform, obstacle) in &obstacles {
            let centre = transform.translation;
            let half = obstacle.half;

            if body.translation.y - PLAYER_HEIGHT * 0.5 > centre.y + half.y - 0.1 {
                continue;
            }

            let dx = body.translation.x - centre.x;
            let dz = body.translation.z - centre.z;
            let overlap_x = half.x + radius - dx.abs();
            let overlap_z = half.z + radius - dz.abs();

            if overlap_x > 0.0 && overlap_z > 0.0 {
                if overlap_x < overlap_z {
                    body.translation.x += if dx >= 0.0 { overlap_x } else { -overlap_x };
                } else {
                    body.translation.z += if dz >= 0.0 { overlap_z } else { -overlap_z };
                }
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

/// The rig: close behind on foot, pulled back and higher when driving, and it
/// eases rather than snaps so speed reads as weight.
fn follow_camera(
    mode: Res<Mode>,
    time: Res<Time>,
    players: Query<&Transform, (With<Player>, Without<ThirdPersonCamera>, Without<Car>)>,
    cars: Query<(&Transform, &Car), Without<ThirdPersonCamera>>,
    mut cameras: Query<&mut Transform, (With<ThirdPersonCamera>, Without<Player>, Without<Car>)>,
) {
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };

    let (focus, wanted, lag) = match *mode {
        Mode::OnFoot => {
            let Ok(player) = players.single() else {
                return;
            };
            (
                player.translation,
                player.translation + CAM_OFFSET_WALK,
                CAM_LAG_WALK,
            )
        }
        Mode::Driving => {
            let Ok((car_transform, car)) = cars.single() else {
                return;
            };
            let rotation = Quat::from_rotation_y(car.heading);
            let behind = rotation * Vec3::Z;
            (
                car_transform.translation,
                car_transform.translation
                    + behind * CAM_BACK_DRIVE
                    + Vec3::Y * CAM_UP_DRIVE,
                CAM_LAG_DRIVE,
            )
        }
    };

    let blend = (lag * time.delta_secs()).min(1.0);
    camera.translation = camera.translation.lerp(wanted, blend);
    camera.look_at(focus + Vec3::Y * 1.2, Vec3::Y);
}

fn update_hud(
    mode: Res<Mode>,
    progress: Res<Progress>,
    cars: Query<&Car>,
    mut texts: Query<&mut Text, With<Hud>>,
) {
    let speed = cars
        .single()
        .map(|car| (car.speed.abs() * 3.6) as i32)
        .unwrap_or(0);

    let line = match *mode {
        Mode::OnFoot => String::from("on foot — F to enter the car"),
        Mode::Driving => format!("driving — {speed} km/h — F to get out"),
    };

    let body = format!(
        "WANDERER   {}/{} shards\n{}\n{}\nWASD   SPACE jump   F car   R reset",
        progress.collected, progress.total, line, progress.message
    );

    for mut text in &mut texts {
        *text = Text::new(body.clone());
    }
}

fn reset(
    keys: Res<ButtonInput<KeyCode>>,
    mut progress: ResMut<Progress>,
    mut mode: ResMut<Mode>,
    mut players: Query<(&mut Transform, &mut Visibility), (With<Player>, Without<Car>)>,
    mut cars: Query<(&mut Transform, &mut Car), Without<Player>>,
    mut shards: Query<&mut Visibility, (With<Shard>, Without<Player>, Without<Car>)>,
) {
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }

    progress.collected = 0;
    progress.message = String::from("Collect the five gold shards. There is a car.");
    *mode = Mode::OnFoot;

    for mut visibility in &mut shards {
        *visibility = Visibility::Visible;
    }

    if let Ok((mut transform, mut visibility)) = players.single_mut() {
        transform.translation = Vec3::new(0.0, PLAYER_HEIGHT * 0.5, 0.0);
        *visibility = Visibility::Visible;
    }

    if let Ok((mut transform, mut car)) = cars.single_mut() {
        transform.translation = CAR_START;
        transform.rotation = Quat::IDENTITY;
        car.speed = 0.0;
        car.heading = 0.0;
    }
}
