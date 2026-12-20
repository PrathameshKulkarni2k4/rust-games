//! WANDERER — third-person 3D slice in Bevy 0.20. Now a city.
//!
//! A grid of blocks with roads between them, buildings you cannot drive through,
//! a car you can get into, and five shards scattered along the streets.
//!
//! No models, no textures: every object is a cuboid with a colour. The city is
//! generated from a fixed seed at startup, so it is the same place every run —
//! change the seed and you get a different one.
//!
//! Controls:  WASD walk / drive,  SPACE jump,  F enter or leave the car,  R reset.
//!
//! Run:  cargo run -p wanderer

use bevy::prelude::*;
use bevy::text::FontSize;

// ------------------------------------------------------------------- tuning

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

const PICKUP_RADIUS: f32 = 1.8;
const ENTER_RADIUS: f32 = 3.5;

const CAR_ACCEL: f32 = 16.0;
const CAR_BRAKE: f32 = 26.0;
const CAR_DRAG: f32 = 3.2;
const CAR_MAX_FORWARD: f32 = 26.0;
const CAR_MAX_REVERSE: f32 = 9.0;
const CAR_TURN: f32 = 1.5;

// Wanted level: heat builds while you speed, cools when you behave.
const HEAT_GAIN: f32 = 14.0;
const HEAT_COOL: f32 = 4.0;
const HEAT_MAX: f32 = 160.0;
const SPEEDING: f32 = 16.0;
const COP_TOP_SPEED: f32 = 18.0;
const COP_ACCEL: f32 = 14.0;
const COP_TURN: f32 = 2.4;
const COP_CATCH: f32 = 3.2;

// The city grid: BLOCKS_PER_SIDE squares of pavement, ROAD wide streets between.
const BLOCKS_PER_SIDE: i32 = 5;
const BLOCK: f32 = 22.0;
const ROAD: f32 = 9.0;
const PITCH: f32 = BLOCK + ROAD;
const WORLD_HALF: f32 = 86.0;
const GROUND_SIZE: f32 = 190.0;

const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

const PLAYER_START: Vec3 = Vec3::new(15.5, PLAYER_HEIGHT * 0.5, 0.0);
const CAR_START: Vec3 = Vec3::new(15.5, 1.0, 7.0);

const SHARD_SPOTS: [Vec3; 5] = [
    Vec3::new(15.5, 1.0, -20.0),
    Vec3::new(-15.5, 1.0, 15.0),
    Vec3::new(46.5, 1.0, -31.0),
    Vec3::new(-46.5, 1.0, 31.0),
    Vec3::new(0.0, 1.0, -46.5),
];

// ---------------------------------------------------------------- components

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
struct Cop {
    heading: f32,
    speed: f32,
}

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
    time_left: f32,
    state: RunState,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum RunState {
    Playing,
    Won,
    Lost,
}

/// Road centre lines on both axes. Cops navigate between these, so they drive
/// around buildings instead of into them.
const ROAD_LINES: [f32; 6] = [-77.0, -46.5, -15.5, 15.5, 46.5, 77.0];
const MISSION_TIME: f32 = 150.0;

fn snap_to_road(value: f32) -> f32 {
    let mut best = ROAD_LINES[0];
    let mut best_distance = (value - best).abs();
    for line in ROAD_LINES.iter() {
        let distance = (value - *line).abs();
        if distance < best_distance {
            best_distance = distance;
            best = *line;
        }
    }
    best
}

#[derive(Resource)]
struct Wanted {
    heat: f32,
}

impl Wanted {
    fn level(&self) -> u32 {
        if self.heat < 25.0 {
            0
        } else if self.heat < 60.0 {
            1
        } else if self.heat < 110.0 {
            2
        } else {
            3
        }
    }
}

/// Handles the police need after startup: the shared cube and their paint.
#[derive(Resource)]
struct Art {
    cube: Handle<Mesh>,
    cop: Handle<StandardMaterial>,
}

/// Road points a patrol car can appear at. The spawner picks the one furthest
/// from the player, so nobody materialises in your face.
const COP_SPAWNS: [Vec3; 5] = [
    Vec3::new(15.5, 1.0, -46.5),
    Vec3::new(46.5, 1.0, 15.5),
    Vec3::new(-15.5, 1.0, 46.5),
    Vec3::new(-46.5, 1.0, -15.5),
    Vec3::new(46.5, 1.0, -46.5),
];

/// A tiny deterministic generator, so the city needs no `rand` crate.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / 16_777_216.0
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + self.next() * (high - low)
    }
}

// ---------------------------------------------------------------------- main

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
        .insert_resource(Wanted { heat: 0.0 })
        .insert_resource(Progress {
            collected: 0,
            total: SHARD_SPOTS.len() as u32,
            message: String::from("Five shards, somewhere in the city. There is a car."),
            time_left: MISSION_TIME,
            state: RunState::Playing,
        })
        .add_systems(Startup, setup)
        .add_systems(Update, enter_or_leave_car)
        .add_systems(Update, walk.run_if(on_foot))
        .add_systems(Update, drive.run_if(driving))
        .add_systems(Update, seat_player_in_car.run_if(driving))
        .add_systems(Update, (heat_system, spawn_cops, chase_cops, busted))
        .add_systems(Update, tick_mission)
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

// --------------------------------------------------------------------- setup

fn setup(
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
        Transform::from_xyz(0.0, -0.25, 0.0).with_scale(Vec3::new(
            GROUND_SIZE,
            0.5,
            GROUND_SIZE,
        )),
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
                Transform::from_xyz(centre_x, 0.0, centre_z).with_scale(Vec3::new(
                    BLOCK,
                    0.3,
                    BLOCK,
                )),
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
                    Transform::from_xyz(x, height * 0.5, z).with_scale(Vec3::new(
                        width, height, depth,
                    )),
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

// -------------------------------------------------------------------- systems

// -------------------------------------------------------------------- police

fn tick_mission(time: Res<Time>, mut progress: ResMut<Progress>) {
    if progress.state != RunState::Playing {
        return;
    }
    progress.time_left -= time.delta_secs();
    if progress.time_left <= 0.0 {
        progress.time_left = 0.0;
        progress.state = RunState::Lost;
        progress.message = String::from("Time up. Press R to try again.");
    }
}

fn heat_system(time: Res<Time>, mode: Res<Mode>, cars: Query<&Car>, mut wanted: ResMut<Wanted>) {
    let dt = time.delta_secs();
    let speed = cars.single().map(|car| car.speed.abs()).unwrap_or(0.0);

    if *mode == Mode::Driving && speed > SPEEDING {
        wanted.heat = (wanted.heat + HEAT_GAIN * dt).min(HEAT_MAX);
    } else {
        wanted.heat = (wanted.heat - HEAT_COOL * dt).max(0.0);
    }
}

fn spawn_cops(
    mut commands: Commands,
    art: Res<Art>,
    wanted: Res<Wanted>,
    players: Query<&Transform, (With<Player>, Without<Cop>)>,
    cops: Query<&Cop>,
) {
    let level = wanted.level();
    if level == 0 || cops.iter().count() as u32 >= level {
        return;
    }

    let Ok(player) = players.single() else {
        return;
    };

    let mut best = COP_SPAWNS[0];
    let mut best_distance = -1.0;
    for spot in COP_SPAWNS.iter() {
        let distance = spot.distance(player.translation);
        if distance > best_distance {
            best_distance = distance;
            best = *spot;
        }
    }

    commands.spawn((
        Mesh3d(art.cube.clone()),
        MeshMaterial3d(art.cop.clone()),
        Transform::from_translation(best).with_scale(Vec3::new(2.1, 1.2, 2.7)),
        Visibility::Visible,
        Cop {
            heading: 0.0,
            speed: 0.0,
        },
    ));
}

/// Turn toward the player, then drive. Steering is rate-limited, which is what
/// stops a patrol car from pivoting instantly like a turret.
fn chase_cops(
    time: Res<Time>,
    wanted: Res<Wanted>,
    players: Query<&Transform, (With<Player>, Without<Cop>)>,
    mut cops: Query<(&mut Transform, &mut Cop), Without<Player>>,
) {
    if wanted.level() == 0 {
        return;
    }
    let Ok(target) = players.single() else {
        return;
    };

    let dt = time.delta_secs();
    let top_speed = COP_TOP_SPEED + wanted.level() as f32 * 3.0;

    for (mut transform, mut cop) in &mut cops {
        // Navigate the street grid: line up on the x road, then run down z.
        // Only when close enough does it aim straight at you.
        let here = transform.translation;
        let aim = if here.distance(target.translation) < 14.0 {
            target.translation
        } else {
            let goal_x = snap_to_road(target.translation.x);
            let goal_z = snap_to_road(target.translation.z);
            let here_z = snap_to_road(here.z);
            if (here.x - goal_x).abs() > 2.5 {
                Vec3::new(goal_x, 1.0, here_z)
            } else {
                Vec3::new(goal_x, 1.0, goal_z)
            }
        };

        let to = aim - here;
        if to.length_squared() < 0.01 {
            continue;
        }
        let heading = (-to.x).atan2(-to.z);

        let mut delta = heading - cop.heading;
        while delta > std::f32::consts::PI {
            delta -= std::f32::consts::TAU;
        }
        while delta < -std::f32::consts::PI {
            delta += std::f32::consts::TAU;
        }
        let limit = COP_TURN * dt;
        cop.heading += delta.clamp(-limit, limit);
        cop.speed = (cop.speed + COP_ACCEL * dt).min(top_speed);

        let rotation = Quat::from_rotation_y(cop.heading);
        let forward = rotation * Vec3::NEG_Z;
        transform.rotation = rotation;
        transform.translation += forward * cop.speed * dt;
        transform.translation.y = 1.0;
    }
}

fn busted(
    mut commands: Commands,
    mut wanted: ResMut<Wanted>,
    mut progress: ResMut<Progress>,
    players: Query<&Transform, (With<Player>, Without<Cop>)>,
    cops: Query<(Entity, &Transform), (With<Cop>, Without<Player>)>,
) {
    let Ok(player) = players.single() else {
        return;
    };

    // heat gone: the patrol gives up and disappears
    if wanted.level() == 0 {
        for (entity, _) in &cops {
            commands.entity(entity).despawn();
        }
        return;
    }

    let caught = cops
        .iter()
        .any(|(_, transform)| player.translation.distance(transform.translation) < COP_CATCH);
    if !caught {
        return;
    }

    for (entity, _) in &cops {
        commands.entity(entity).despawn();
    }
    wanted.heat = 0.0;
    progress.message = String::from("Busted. The heat is off.");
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

    transform.translation.x = transform.translation.x.clamp(-WORLD_HALF, WORLD_HALF);
    transform.translation.z = transform.translation.z.clamp(-WORLD_HALF, WORLD_HALF);
}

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

    transform.translation.x = transform.translation.x.clamp(-WORLD_HALF, WORLD_HALF);
    transform.translation.z = transform.translation.z.clamp(-WORLD_HALF, WORLD_HALF);
}

/// Keep the (hidden) body with the car, so shards are collected while driving.
fn seat_player_in_car(
    cars: Query<&Transform, (With<Car>, Without<Player>)>,
    mut players: Query<&mut Transform, (With<Player>, Without<Car>)>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let Ok(mut player) = players.single_mut() else {
        return;
    };
    player.translation = car.translation;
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
    let Ok((car_transform, mut car)) = cars.single_mut() else {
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
            player.translation = car_transform.translation + right * 2.4 + Vec3::Y * 0.6;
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

/// Push any moving body out of any building it is inside, along the shallowest
/// axis, so walls read as walls instead of shoving you sideways.
fn collide(
    mut bodies: Query<&mut Transform, (Without<Obstacle>, Or<(With<Player>, With<Car>, With<Cop>)>)>,
    obstacles: Query<(&Transform, &Obstacle), (Without<Player>, Without<Car>, Without<Cop>)>,
) {
    for mut body in &mut bodies {
        for (transform, obstacle) in &obstacles {
            let centre = transform.translation;
            let half = obstacle.half;

            // if the body is above the roof, it is not colliding
            if body.translation.y - PLAYER_HEIGHT * 0.5 > centre.y + half.y {
                continue;
            }

            let dx = body.translation.x - centre.x;
            let dz = body.translation.z - centre.z;
            let overlap_x = half.x + PLAYER_HALF - dx.abs();
            let overlap_z = half.z + PLAYER_HALF - dz.abs();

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
                progress.state = RunState::Won;
                String::from("All five found. Press R to drive it again.")
            } else {
                format!("Shard {} of {}.", progress.collected, progress.total)
            };
        }
    }
}

fn follow_camera(
    mode: Res<Mode>,
    time: Res<Time>,
    players: Query<&Transform, (With<Player>, Without<ThirdPersonCamera>, Without<Car>)>,
    cars: Query<(&Transform, &Car), (Without<ThirdPersonCamera>, Without<Player>)>,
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
                car_transform.translation + behind * CAM_BACK_DRIVE + Vec3::Y * CAM_UP_DRIVE,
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
    wanted: Res<Wanted>,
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

    let stars = match wanted.level() {
        0 => String::from("none"),
        level => "*".repeat(level as usize),
    };

    let clock = format!("{:.0}s", progress.time_left.max(0.0));
    let state = match progress.state {
        RunState::Playing => String::new(),
        RunState::Won => String::from("   COMPLETE"),
        RunState::Lost => String::from("   TIME UP"),
    };

    let body = format!(
        "WANDERER   {}/{} shards   wanted: {}   {}{}\n{}\n{}\nWASD   SPACE jump   F car   R reset",
        progress.collected, progress.total, stars, clock, state, line, progress.message
    );

    for mut text in &mut texts {
        *text = Text::new(body.clone());
    }
}

fn reset(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut progress: ResMut<Progress>,
    mut mode: ResMut<Mode>,
    mut wanted: ResMut<Wanted>,
    cops: Query<Entity, With<Cop>>,
    mut players: Query<(&mut Transform, &mut Visibility), (With<Player>, Without<Car>)>,
    mut cars: Query<(&mut Transform, &mut Car), Without<Player>>,
    mut shards: Query<&mut Visibility, (With<Shard>, Without<Player>, Without<Car>)>,
) {
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }

    progress.collected = 0;
    progress.message = String::from("Five shards, somewhere in the city. There is a car.");
    progress.time_left = MISSION_TIME;
    progress.state = RunState::Playing;
    *mode = Mode::OnFoot;
    wanted.heat = 0.0;

    for entity in &cops {
        commands.entity(entity).despawn();
    }

    for mut visibility in &mut shards {
        *visibility = Visibility::Visible;
    }

    if let Ok((mut transform, mut visibility)) = players.single_mut() {
        transform.translation = PLAYER_START;
        *visibility = Visibility::Visible;
    }

    if let Ok((mut transform, mut car)) = cars.single_mut() {
        transform.translation = CAR_START;
        transform.rotation = Quat::IDENTITY;
        car.speed = 0.0;
        car.heading = 0.0;
    }
}
