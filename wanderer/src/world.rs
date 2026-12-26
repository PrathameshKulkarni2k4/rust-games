//! The city: generation, materials, the shards, and the scene setup.
//!
//! The layout comes from a seed, so `R` gives you a different city as well as a
//! different hunt. Everything the generator spawns carries `CityEntity`, which is
//! what lets a restart wipe it cleanly.

use bevy::color::LinearRgba;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::Bloom;
use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster, VolumetricFog};
use bevy::pbr::{DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion};
use bevy::render::view::Msaa;
use bevy::prelude::*;

use crate::camera::ThirdPersonCamera;
use crate::feedback::{hit, Feedback};
use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::session::Session;
use crate::shared::GameSet;
use crate::sound::{play, Sfx};
use crate::ui::{playing, Hud, Progress, RunState};

#[derive(Component)]
pub struct Obstacle {
    pub half: Vec3,
}

/// Anything the city generator made. Despawned wholesale on a new run.
#[derive(Component)]
pub struct CityEntity;

/// Which slot in `Session::shards` this shard entity represents.
#[derive(Component)]
pub struct Shard {
    pub slot: usize,
}

/// Handles the police, the shards and any respawn need.
#[derive(Resource)]
pub struct Art {
    pub cube: Handle<Mesh>,
    /// Building meshes whose UVs repeat per face, keyed by (across, up, deep).
    pub tiled: std::collections::HashMap<(u32, u32, u32), Handle<Mesh>>,
    /// The ground: one big quad with the asphalt repeating across it.
    pub ground: Handle<Mesh>,
    pub cop: Handle<StandardMaterial>,
    pub shard_mesh: Handle<Mesh>,
    pub shard_material: Handle<StandardMaterial>,
    pub asphalt: Handle<StandardMaterial>,
    pub pavement: Handle<StandardMaterial>,
    pub concrete: Handle<StandardMaterial>,
    pub brick: Handle<StandardMaterial>,
    pub glass: Handle<StandardMaterial>,
    pub stone: Handle<StandardMaterial>,
    /// Tinted wall variants, picked per building so a row is not one colour.
    pub walls: Vec<Handle<StandardMaterial>>,
    /// Awnings over the shopfronts.
    pub awning: Handle<StandardMaterial>,
    /// Signboards, and the dark glass of upper-floor windows.
    pub window: Handle<StandardMaterial>,
    pub paint: Handle<StandardMaterial>,
    pub cop_light: Handle<StandardMaterial>,
    pub car_glass: Handle<StandardMaterial>,
    pub headlight: Handle<StandardMaterial>,
    pub taillight: Handle<StandardMaterial>,
    pub trim: Handle<StandardMaterial>,
    pub rim: Handle<StandardMaterial>,
    pub lamp_metal: Handle<StandardMaterial>,
    pub lamp_glass: Handle<StandardMaterial>,
    pub bark: Handle<StandardMaterial>,
    pub leaves: Handle<StandardMaterial>,
    pub skid_mesh: Handle<Mesh>,
    pub pole_mesh: Handle<Mesh>,
    pub head_mesh: Handle<Mesh>,
    pub trunk_mesh: Handle<Mesh>,
    pub canopy_mesh: Handle<Mesh>,
    pub ped_mesh: Handle<Mesh>,
    pub ped_materials: [Handle<StandardMaterial>; 3],
    pub skid_material: Handle<StandardMaterial>,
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

/// The real streets of Budhwar Peth, as road segments, for everything that places
/// things along a road: lamps, pedestrians, shards and lane paint.
fn budhwar_roads() -> Vec<crate::peth::Road> {
    use crate::budhwar_streets::{width_for, BUDHWAR_STREETS};
    BUDHWAR_STREETS
        .iter()
        .map(|&(x1, z1, x2, z2, kind)| {
            crate::peth::Road::new(
                Vec2::new(x1, z1),
                Vec2::new(x2, z2),
                width_for(kind),
            )
        })
        .collect()
}


/// Trees along the wider streets, and the wind that moves them.
///
/// Foliage is instanced by sharing one trunk mesh and one canopy mesh across
/// every tree, which is what keeps a few hundred of them affordable.
fn spawn_trees(commands: &mut Commands, art: &Art) {
    use crate::budhwar_streets::{width_for, BUDHWAR_STREETS};

    for (index, &(x1, z1, x2, z2, kind)) in BUDHWAR_STREETS.iter().enumerate() {
        if kind == 0 || index % 3 != 0 {
            continue;
        }
        let from = Vec2::new(x1, z1);
        let to = Vec2::new(x2, z2);
        let length = from.distance(to);
        if length < 10.0 {
            continue;
        }
        let direction = (to - from) / length;
        let normal = Vec2::new(-direction.y, direction.x);
        let width = width_for(kind);
        let at = (from + to) * 0.5 + normal * (width * 0.5 + 1.6);

        if at.x.abs() > WORLD_HALF - 4.0 || at.y.abs() > WORLD_HALF - 4.0 {
            continue;
        }

        commands.spawn((
            Mesh3d(art.trunk_mesh.clone()),
            MeshMaterial3d(art.bark.clone()),
            Transform::from_xyz(at.x, 1.6, at.y).with_scale(Vec3::new(0.42, 3.2, 0.42)),
            NotShadowCaster,
            CityEntity,
        ));

        // the canopy carries the sway: each one gets its own phase, so the row
        // does not move in unison like a chorus line
        let phase = (index as f32) * 1.7;
        commands.spawn((
            Mesh3d(art.canopy_mesh.clone()),
            MeshMaterial3d(art.leaves.clone()),
            Transform::from_xyz(at.x, 4.4, at.y).with_scale(Vec3::new(4.0, 3.0, 4.0)),
            Sway { phase, base: 4.4 },
            CityEntity,
        ));
    }
}

/// Marks a canopy that the wind moves.
#[derive(Component)]
pub struct Sway {
    pub phase: f32,
    pub base: f32,
}

/// Wind: a slow lean one way, then the other, with a faster flutter on top.
pub fn sway_foliage(time: Res<Time>, mut canopies: Query<(&Sway, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (sway, mut transform) in &mut canopies {
        let lean = (t * 0.9 + sway.phase).sin() * 0.06 + (t * 2.7 + sway.phase * 1.3).sin() * 0.02;
        transform.rotation = Quat::from_rotation_x(lean) * Quat::from_rotation_z(lean * 0.6);
    }
}

/// Five shard positions along the roads, picked from the run's seed so no two
/// runs are the same hunt.
///
/// The shards used to sit on grid intersections. There is no grid any more, so
/// they sit on the roads themselves - which is also where you would actually
/// find something dropped.
pub fn shard_positions(seed: u64) -> Vec<Vec3> {
    use crate::peth::SECONDARY;

    let mut rng = Rng(seed.wrapping_mul(31).wrapping_add(7));
    let roads: Vec<_> = budhwar_roads()
        .into_iter()
        .filter(|road| road.width >= SECONDARY && road.length() > 20.0)
        .collect();

    let mut chosen: Vec<Vec3> = Vec::new();
    if roads.is_empty() {
        return chosen;
    }

    let mut guard = 0;
    while chosen.len() < MAX_SHARDS && guard < 600 {
        guard += 1;
        let road = roads[(rng.next() * roads.len() as f32) as usize % roads.len()];
        let along = road.from.lerp(road.to, 0.15 + rng.next() * 0.7);
        let candidate = Vec3::new(along.x, 1.0, along.y);

        // keep them spread out, so the hunt covers the city
        if chosen.iter().any(|other| other.distance(candidate) < 45.0) {
            continue;
        }
        chosen.push(candidate);
    }

    // never hand back fewer than the run needs
    let mut step = 0;
    while chosen.len() < MAX_SHARDS && step < roads.len() * 4 {
        let road = roads[step % roads.len()];
        let along = road.from.lerp(road.to, 0.3 + 0.1 * (step % 5) as f32);
        chosen.push(Vec3::new(along.x, 1.0, along.y));
        step += 1;
    }

    chosen
}

/// Street lamps along the roads, offset onto the pavement.
fn spawn_street_furniture(
    commands: &mut Commands,
    art: &Art,
    _buildings: &[(f32, f32, f32, f32)],
    pole_mesh: &Handle<Mesh>,
    head_mesh: &Handle<Mesh>,
    _trunk_mesh: &Handle<Mesh>,
    _canopy_mesh: &Handle<Mesh>,
) {
    let mut lit = 0;
    let mut index = 0;

    for road in budhwar_roads() {
        if road.width < crate::peth::SECONDARY {
            continue;
        }

        let length = road.length();
        if length < 6.0 {
            continue;
        }
        let direction = (road.to - road.from) / length;
        let side = Vec2::new(-direction.y, direction.x);
        let spacing = 24.0;
        let count = (length / spacing) as i32;

        for step in 0..count {
            let along = road.from + direction * (step as f32 * spacing + spacing * 0.5);
            let hand = if step % 2 == 0 { 1.0 } else { -1.0 };
            let at = along + side * hand * (road.width * 0.5 + 1.3);

            if at.x.abs() > WORLD_HALF - 4.0 || at.y.abs() > WORLD_HALF - 4.0 {
                continue;
            }

            commands.spawn((
                Mesh3d(pole_mesh.clone()),
                MeshMaterial3d(art.lamp_metal.clone()),
                Transform::from_xyz(at.x, 2.0, at.y).with_scale(Vec3::new(0.16, 4.0, 0.16)),
                NotShadowCaster,
                CityEntity,
            ));
            commands.spawn((
                Mesh3d(head_mesh.clone()),
                MeshMaterial3d(art.lamp_glass.clone()),
                Transform::from_xyz(at.x, 4.15, at.y).with_scale(Vec3::new(0.34, 0.3, 0.34)),
                NotShadowCaster,
                CityEntity,
            ));

            // an overhead wire from this pole to the next one along the same road:
            // the single most recognisable thing about an Indian street
            if step + 1 < count {
                let next_along = road.from + direction * ((step + 1) as f32 * spacing + spacing * 0.5);
                let next_at = next_along + side * hand * (road.width * 0.5 + 1.3);
                let span = at.distance(next_at);
                if span > 1.0 && span < 60.0 {
                    let middle = (at + next_at) * 0.5;
                    commands.spawn((
                        Mesh3d(art.cube.clone()),
                        MeshMaterial3d(art.lamp_metal.clone()),
                        Transform::from_xyz(middle.x, 4.45, middle.y)
                            .with_rotation(Quat::from_rotation_y(
                                (next_at.x - at.x).atan2(next_at.y - at.y),
                            ))
                            .with_scale(Vec3::new(0.05, 0.05, span)),
                        NotShadowCaster,
                        CityEntity,
                    ));
                }
            }

            // a parked two-wheeler at the kerb on some of them
            if step % 3 == 1 {
                let bike = along + side * hand * (road.width * 0.5 + 0.9);
                let bike_yaw = (direction.x).atan2(direction.y);
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.lamp_metal.clone()),
                    Transform::from_xyz(bike.x, 0.55, bike.y)
                        .with_rotation(Quat::from_rotation_y(bike_yaw))
                        .with_scale(Vec3::new(0.34, 0.5, 1.5)),
                    NotShadowCaster,
                    CityEntity,
                ));
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.trim.clone()),
                    Transform::from_xyz(bike.x, 0.95, bike.y)
                        .with_rotation(Quat::from_rotation_y(bike_yaw))
                        .with_scale(Vec3::new(0.30, 0.22, 0.55)),
                    NotShadowCaster,
                    CityEntity,
                ));
            }

            index += 1;
            if index % 5 == 0 && lit < MAX_LAMP_LIGHTS {
                lit += 1;
                commands.spawn((
                    PointLight {
                        intensity: 1_100_000.0,
                        range: 24.0,
                        ..default()
                    },
                    Transform::from_xyz(at.x, 3.8, at.y),
                    CityEntity,
                ));
            }
        }
    }
}

fn spawn_character(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    at: Vec3,
) {
    let skin = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.62, 0.48),
        perceptual_roughness: 0.65,
        ..default()
    });
    let shirt = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.34, 0.52),
        perceptual_roughness: 0.75,
        ..default()
    });
    let sleeves = materials.add(StandardMaterial {
        base_color: Color::srgb(0.17, 0.25, 0.40),
        perceptual_roughness: 0.78,
        ..default()
    });
    let trousers = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.17, 0.21),
        perceptual_roughness: 0.85,
        ..default()
    });
    let shoes = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.09),
        perceptual_roughness: 0.9,
        ..default()
    });
    let hair = materials.add(StandardMaterial {
        base_color: Color::srgb(0.12, 0.09, 0.07),
        perceptual_roughness: 0.75,
        ..default()
    });
    let eyes = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.05, 0.06),
        perceptual_roughness: 0.25,
        ..default()
    });

    let hip_mesh = meshes.add(Cuboid::new(0.32, 0.18, 0.20));
    let torso_mesh = meshes.add(Cuboid::new(0.36, 0.48, 0.21));
    let head_mesh = meshes.add(Sphere::new(0.115));
    // Capsule3d::new takes the CYLINDER length, so the total is length + 2*radius.
    // These are sized so the whole capsule equals the segment the IK solves for;
    // otherwise the limbs are 12-14 cm too long and the feet sink.
    let upper_arm_mesh = meshes.add(Capsule3d::new(0.052, 0.28 - 2.0 * 0.052));
    let lower_arm_mesh = meshes.add(Capsule3d::new(0.046, 0.26 - 2.0 * 0.046));
    let neck_mesh = meshes.add(Cylinder::new(0.048, 0.09));
    let hair_mesh = meshes.add(Sphere::new(0.122));
    let eye_mesh = meshes.add(Sphere::new(0.021));
    let palm_mesh = meshes.add(Cuboid::new(0.068, 0.10, 0.034));
    let thumb_mesh = meshes.add(Cuboid::new(0.026, 0.052, 0.026));
    let elbow_mesh = meshes.add(Sphere::new(0.056));
    let knee_mesh = meshes.add(Sphere::new(0.076));
    let thigh_mesh = meshes.add(Capsule3d::new(0.075, 0.49 - 2.0 * 0.075));
    let shin_mesh = meshes.add(Capsule3d::new(0.062, 0.46 - 2.0 * 0.062));
    let foot_mesh = meshes.add(Cuboid::new(0.10, 0.06, 0.26));

    let mut spawn = |slot: crate::character::Slot,
                     mesh: Handle<Mesh>,
                     material: Handle<StandardMaterial>| {
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_translation(at),
            Visibility::Visible,
            crate::character::CharacterPart { slot },
        ));
    };

    spawn(crate::character::Slot::Hips, hip_mesh.clone(), trousers.clone());
    spawn(crate::character::Slot::Torso, torso_mesh, shirt.clone());
    spawn(crate::character::Slot::Neck, neck_mesh, skin.clone());
    spawn(crate::character::Slot::Head, head_mesh, skin.clone());
    spawn(crate::character::Slot::Hair, hair_mesh, hair);
    spawn(crate::character::Slot::Eye(0), eye_mesh.clone(), eyes.clone());
    spawn(crate::character::Slot::Eye(1), eye_mesh, eyes);

    for side in 0..2 {
        spawn(crate::character::Slot::ArmUpper(side), upper_arm_mesh.clone(), sleeves.clone());
        spawn(crate::character::Slot::ArmLower(side), lower_arm_mesh.clone(), skin.clone());
        spawn(crate::character::Slot::Palm(side), palm_mesh.clone(), skin.clone());
        spawn(crate::character::Slot::Thumb(side), thumb_mesh.clone(), skin.clone());
        spawn(crate::character::Slot::Elbow(side), elbow_mesh.clone(), sleeves.clone());
        spawn(crate::character::Slot::LegUpper(side), thigh_mesh.clone(), trousers.clone());
        spawn(crate::character::Slot::LegLower(side), shin_mesh.clone(), trousers.clone());
        spawn(crate::character::Slot::Knee(side), knee_mesh.clone(), trousers.clone());
        spawn(crate::character::Slot::Foot(side), foot_mesh.clone(), shoes.clone());
    }
}

/// Everything the city owns: ground, buildings, road paint, lamps and trees.
/// Startup and every new run both call this, which is why a restart no longer
/// leaves you in a city with no lamps.
pub fn spawn_city_props(commands: &mut Commands, art: &Art, seed: u64) {
    let buildings = spawn_city(commands, art, seed);
    spawn_road_paint(commands, art);
    spawn_pedestrians(commands, art, &buildings, seed);
    spawn_street_furniture(
        commands,
        art,
        &buildings,
        &art.pole_mesh.clone(),
        &art.head_mesh.clone(),
        &art.trunk_mesh.clone(),
        &art.canopy_mesh.clone(),
    );
}

/// People walking the edges of the roads. Strips, not loops: the pavement beside
/// a road is clear by construction, a block's ring is not.
fn spawn_pedestrians(
    commands: &mut Commands,
    art: &Art,
    _buildings: &[(f32, f32, f32, f32)],
    seed: u64,
) {
    let mut rng = Rng(seed ^ 0x51ED_2701);
    let mut placed = 0;

    for road in budhwar_roads() {
        if placed >= MAX_PEDS {
            break;
        }
        let length = road.length();
        if length < 12.0 {
            continue;
        }

        let direction = (road.to - road.from) / length;
        let side = Vec2::new(-direction.y, direction.x);
        let hand = if rng.next() < 0.5 { 1.0 } else { -1.0 };
        let offset = side * hand * (road.width * 0.5 + 1.0);
        let centre = road.centre() + offset;

        let reach = (length * 0.3).min(9.0);
        let from = Vec3::new(centre.x - direction.x * reach, 0.9, centre.y - direction.y * reach);
        let to = Vec3::new(centre.x + direction.x * reach, 0.9, centre.y + direction.y * reach);

        if from.x.abs() > WORLD_HALF || from.z.abs() > WORLD_HALF {
            continue;
        }
        if to.x.abs() > WORLD_HALF || to.z.abs() > WORLD_HALF {
            continue;
        }

        let visual = if crate::character::using_gltf_model() {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };

        let pedestrian = crate::crowd::Pedestrian {
            from,
            to,
            t: rng.next(),
            direction: if rng.next() < 0.5 { 1.0 } else { -1.0 },
            speed: 1.1 + rng.next() * 0.8,
            panic: 0.0,
        };

        if crate::character::using_gltf_model() {
            commands.spawn((
                Transform::from_xyz(centre.x, 0.9, centre.y),
                visual,
                CityEntity,
                pedestrian,
            ));
        } else {
            commands.spawn((
                Mesh3d(art.ped_mesh.clone()),
                MeshMaterial3d(art.ped_materials[(rng.next() * 3.0) as usize % 3].clone()),
                Transform::from_xyz(centre.x, 0.9, centre.y),
                visual,
                CityEntity,
                pedestrian,
            ));
        }
        placed += 1;
    }
}

fn spawn_road_paint(commands: &mut Commands, art: &Art) {
    for road in budhwar_roads() {
        if road.width < crate::peth::SECONDARY {
            continue;
        }
        let length = road.length();
        if length < 8.0 {
            continue;
        }
        let direction = (road.to - road.from) / length;
        let yaw = (road.to.x - road.from.x).atan2(road.to.y - road.from.y);
        let dashes = (length / 9.0) as i32;

        for step in 0..dashes {
            let along = road.from + direction * (step as f32 * 9.0 + 4.0);
            commands.spawn((
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(art.paint.clone()),
                Transform::from_xyz(along.x, 0.09, along.y)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::new(0.28, 0.02, 3.2)),
                CityEntity,
            ));
        }
    }
}

pub fn spawn_shards(commands: &mut Commands, art: &Art, positions: &[Vec3]) {
    for (slot, position) in positions.iter().enumerate() {
        commands.spawn((
            Mesh3d(art.shard_mesh.clone()),
            MeshMaterial3d(art.shard_material.clone()),
            Transform::from_translation(*position).with_scale(Vec3::new(0.45, 0.9, 0.45)),
            Visibility::Visible,
            Shard { slot },
        ));
    }
}

/// Builds one peth: its streets, the buildings that line them, and its landmarks.
///
/// Buildings are placed by the **frontage rule**: each one faces a road, is narrow
/// along the street and deep into the block. That is what turns a scatter of cubes
/// into street walls you can walk between - the standard approach in procedural
/// city work, and the thing that was missing when the map read as flat.
///
/// Each building is four pieces: a plinth, a body, a shopfront band on the wider
/// roads, and a parapet or rooftop tank. Heights rise toward the peth centre and
/// along the wider roads, so the skyline has a shape instead of a noise field.
#[allow(dead_code)]
fn spawn_peth(
    commands: &mut Commands,
    art: &Art,
    peth: crate::peth::Peth,
    rng: &mut Rng,
    buildings: &mut Vec<(f32, f32, f32, f32)>,
) {
    use crate::peth::{landmarks, local_roads, SECONDARY};

    let centre = peth.centre();
    let radius = peth.radius();
    let roads = local_roads(peth);
    let marks = landmarks(peth);
    let (low, high) = peth.heights();

    // ---- streets, with kerbs on the wider ones
    for road in &roads {
        let mid = road.centre();
        let length = road.length();
        if length < 0.5 {
            continue;
        }
        let yaw = (road.to.x - road.from.x).atan2(road.to.y - road.from.y);
        let direction = (road.to - road.from) / length;
        let normal = Vec2::new(-direction.y, direction.x);

        commands.spawn((
            Mesh3d(art.cube.clone()),
            MeshMaterial3d(art.asphalt.clone()),
            Transform::from_xyz(mid.x, 0.04, mid.y)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(road.width, 0.08, length)),
            CityEntity,
        ));

        if road.width >= SECONDARY {
            for hand in [-1.0f32, 1.0] {
                let at = mid + normal * hand * (road.width * 0.5 + 0.55);
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.pavement.clone()),
                    Transform::from_xyz(at.x, 0.11, at.y)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(1.1, 0.22, length)),
                    CityEntity,
                ));
            }
        }
    }

    // ---- buildings, one row per side of every street
    //
    // Budgeted: a peth has ten streets and both sides of each, and ten peths of
    // that unbounded would be several thousand entities. Sixty per peth keeps the
    // city at roughly six hundred buildings with their detail.
    let mut placed: Vec<(Vec2, f32)> = Vec::new();
    let mut budget = 60;

    for road in &roads {
        let length = road.length();
        if length < 8.0 {
            continue;
        }
        let direction = (road.to - road.from) / length;
        let normal = Vec2::new(-direction.y, direction.x);
        let yaw = (road.to.x - road.from.x).atan2(road.to.y - road.from.y);
        let wide = road.width >= SECONDARY;

        for hand in [-1.0f32, 1.0] {
            let mut along = rng.range(0.0, 3.0);

            while along < length && budget > 0 {
                let frontage = rng.range(5.0, 7.5);
                let depth = rng.range(10.0, 16.0);
                let at_along = along + frontage * 0.5;
                along += frontage + rng.range(0.2, 1.2);

                if at_along > length {
                    break;
                }

                let setback = if wide { 2.4 } else { 0.9 };
                let base = road.from + direction * at_along;
                let spot = base + normal * hand * (road.width * 0.5 + setback + depth * 0.5);

                if spot.distance(centre) > radius * 1.05 {
                    continue;
                }
                if marks
                    .iter()
                    .any(|mark| spot.distance(centre + mark.offset) < mark.footprint)
                {
                    continue;
                }
                // corner plots would otherwise stack on top of each other
                if placed
                    .iter()
                    .any(|(other, reach)| other.distance(spot) < reach + depth * 0.45)
                {
                    continue;
                }

                // taller toward the middle of the peth and along the wider roads
                let centrality = 1.0 - (spot.distance(centre) / radius).clamp(0.0, 1.0);
                let bias = (centrality * 0.6 + rng.next() * 0.4 + if wide { 0.25 } else { 0.0 })
                    .clamp(0.0, 1.0);
                let height = low + (high - low) * bias;

                let material = match (rng.next() * 4.0) as i32 {
                    0 => art.concrete.clone(),
                    1 => art.brick.clone(),
                    2 => art.stone.clone(),
                    _ => art.stone.clone(),
                };

                // plinth
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.stone.clone()),
                    Transform::from_xyz(spot.x, 0.3, spot.y)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(frontage + 0.5, 0.6, depth + 0.5)),
                    CityEntity,
                ));

                // body
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(material),
                    Transform::from_xyz(spot.x, 0.6 + height * 0.5, spot.y)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(frontage, height, depth)),
                    Obstacle {
                        half: Vec3::new(frontage * 0.5, height * 0.5, depth * 0.5),
                    },
                    CityEntity,
                ));

                // shopfront: the ground floor on a street worth shopping on
                if wide {
                    commands.spawn((
                        Mesh3d(art.cube.clone()),
                        MeshMaterial3d(art.brick.clone()),
                        Transform::from_xyz(spot.x, 0.6 + 1.6, spot.y)
                            .with_rotation(Quat::from_rotation_y(yaw))
                            .with_scale(Vec3::new(frontage + 0.25, 3.2, depth + 0.25)),
                        CityEntity,
                    ));
                }

                // parapet, or a rooftop tank on some of them
                let top = 0.6 + height;
                if rng.next() < 0.65 {
                    commands.spawn((
                        Mesh3d(art.cube.clone()),
                        MeshMaterial3d(art.stone.clone()),
                        Transform::from_xyz(spot.x, top + 0.35, spot.y)
                            .with_rotation(Quat::from_rotation_y(yaw))
                            .with_scale(Vec3::new(frontage + 0.35, 0.7, depth + 0.35)),
                        CityEntity,
                    ));
                } else {
                    commands.spawn((
                        Mesh3d(art.cube.clone()),
                        MeshMaterial3d(art.lamp_metal.clone()),
                        Transform::from_xyz(spot.x, top + 0.9, spot.y)
                            .with_rotation(Quat::from_rotation_y(yaw))
                            .with_scale(Vec3::new(frontage * 0.35, 1.8, depth * 0.35)),
                        CityEntity,
                    ));
                }

                budget -= 1;
                placed.push((spot, depth * 0.5));
                buildings.push((spot.x, spot.y, frontage * 0.5, depth * 0.5));
            }
        }
    }

    // ---- landmarks
    for mark in &marks {
        let at = centre + mark.offset;
        match mark.name {
            "Dagdusheth Ganpati" => {
                let mut put = |offset: Vec3, size: Vec3, material: Handle<StandardMaterial>| {
                    commands.spawn((
                        Mesh3d(art.cube.clone()),
                        MeshMaterial3d(material),
                        Transform::from_xyz(at.x + offset.x, size.y * 0.5 + offset.y, at.y + offset.z)
                            .with_scale(size),
                        Obstacle {
                            half: Vec3::new(size.x * 0.5, size.y * 0.5, size.z * 0.5),
                        },
                        CityEntity,
                    ));
                };

                put(Vec3::ZERO, Vec3::new(16.0, 1.4, 16.0), art.stone.clone());
                put(Vec3::new(0.0, 1.4, 0.0), Vec3::new(9.0, 6.0, 9.0), art.stone.clone());
                put(Vec3::new(0.0, 7.4, 0.0), Vec3::new(7.0, 2.6, 7.0), art.brick.clone());
                put(Vec3::new(0.0, 10.0, 0.0), Vec3::new(4.6, 2.2, 4.6), art.brick.clone());
                put(Vec3::new(0.0, 12.2, 0.0), Vec3::new(2.4, 2.0, 2.4), art.lamp_glass.clone());
                buildings.push((at.x, at.y + 12.0, 8.0, 6.0));
            }
            _ => {
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.brick.clone()),
                    Transform::from_xyz(at.x, 2.6, at.y).with_scale(Vec3::new(7.0, 5.2, 7.0)),
                    Obstacle {
                        half: Vec3::new(3.5, 2.6, 3.5),
                    },
                    CityEntity,
                ));
                buildings.push((at.x, at.y, 3.5, 3.5));
            }
        }
    }

}

/// Budhwar Peth, from its real streets.
///
/// `budhwar_streets.rs` holds 238 segments decoded from 49 walking routes through
/// the actual peth. This builds the roads along them and lines every road with
/// buildings, so the street pattern you walk is the real one.
///
/// Landmark positions are projected from real latitude and longitude with the
/// same transform the streets used, but the coordinates themselves are approximate
/// - the place lookup was rate limited - so treat them as within a street or two.
fn spawn_budhwar(
    commands: &mut Commands,
    art: &Art,
    _rng: &mut Rng,
    buildings: &mut Vec<(f32, f32, f32, f32)>,
) {
    use crate::budhwar_streets::{width_for, BUDHWAR_STREETS};

    // ---- the streets themselves
    for &(x1, z1, x2, z2, kind) in BUDHWAR_STREETS {
        let width = width_for(kind);
        let from = Vec2::new(x1, z1);
        let to = Vec2::new(x2, z2);
        let length = from.distance(to);
        if length < 0.5 {
            continue;
        }
        let mid = (from + to) * 0.5;
        let direction = (to - from) / length;
        let normal = Vec2::new(-direction.y, direction.x);
        let yaw = (to.x - from.x).atan2(to.y - from.y);

        commands.spawn((
            Mesh3d(art.cube.clone()),
            MeshMaterial3d(art.asphalt.clone()),
            Transform::from_xyz(mid.x, 0.04, mid.y)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(width, 0.08, length + 0.4)),
            NotShadowCaster,
            CityEntity,
        ));

        // kerbs only on the arterials: 202 of them, not 1628. A kerb casts no
        // shadow worth the draw call.
        if kind >= 2 {
            for hand in [-1.0f32, 1.0] {
                let at = mid + normal * hand * (width * 0.5 + 0.45);
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.pavement.clone()),
                    Transform::from_xyz(at.x, 0.1, at.y)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(0.9, 0.2, length + 0.4)),
                    NotShadowCaster,
                    CityEntity,
                ));
            }
        }
    }

    // ---- buildings, from the real OSM footprints
    //
    // These are the actual outlines of Budhwar Peth: 1772 footprints, each fitted
    // to a rectangle along its longest edge, with heights from the OSM height tag,
    // then building:levels, then a fallback by building type. The procedural
    // frontage loop below is kept only for when no footprint data is present.
    use crate::budhwar_buildings::BUDHWAR_BUILDINGS;

    // arterials, so taller buildings can cluster along them
    let arterial_midpoints: Vec<Vec2> = BUDHWAR_STREETS
        .iter()
        .filter(|&&(_, _, _, _, kind)| kind >= 2)
        .map(|&(x1, z1, x2, z2, _)| Vec2::new((x1 + x2) * 0.5, (z1 + z2) * 0.5))
        .collect();

    for (index, &(x, z, width, depth, height, rotation)) in BUDHWAR_BUILDINGS.iter().enumerate() {
        if x.abs() > WORLD_HALF - 3.0 || z.abs() > WORLD_HALF - 3.0 {
            continue;
        }

        // Colour from a hash of the position, so neighbours differ and the
        // pattern does not repeat along the street.
        // ---- height
        //
        // 99% of the OSM footprints carry no height at all, so the fallback gave
        // every building the same 9 m and the skyline was flat. Where OSM does
        // record something tall we keep it; everywhere else the height comes from
        // the footprint: a bigger building is a taller one, plus a per-building
        // hash for variety, plus a boost along the arterials.
        let hash = ((x * 12.9898 + z * 78.233).sin() * 43_758.545).fract().abs();
        let area = width * depth;
        let bulk = (area / 55.0).sqrt().clamp(0.65, 2.1);
        let storeys = 2.0 + hash * 2.6;
        let mut derived = storeys * 3.1 * bulk;

        // a few tall blocks, so the skyline has peaks rather than only texture
        if hash > 0.93 {
            derived *= 1.55;
        }
        // taller along the arterials
        if let Some(nearest) = arterial_midpoints
            .iter()
            .map(|mid| mid.distance(Vec2::new(x, z)))
            .fold(None, |best: Option<f32>, d| Some(best.map_or(d, |b| b.min(d))))
        {
            if nearest < 30.0 {
                derived *= 1.22;
            }
        }

        let height = if height > 12.0 { height } else { derived.clamp(5.0, 34.0) };

        let pick = ((x * 0.37 + z * 0.73).abs() * 100.0) as usize % art.walls.len().max(1);
        let material = if index % 7 == 3 {
            art.brick.clone()
        } else {
            art.walls[pick].clone()
        };
        let turn = Quat::from_rotation_y(-rotation);

        // body: a tiled mesh, so the texture repeats at about 3 m per tile
        // instead of stretching one copy across the whole wall
        let key = (
            ((width / 3.0).round() as u32).clamp(1, 8),
            ((height / 3.0).round() as u32).clamp(1, 12),
            ((depth / 3.0).round() as u32).clamp(1, 8),
        );
        let body_mesh = art.tiled.get(&key).cloned().unwrap_or_else(|| art.cube.clone());

        commands.spawn((
            Mesh3d(body_mesh),
            MeshMaterial3d(material),
            Transform::from_xyz(x, height * 0.5, z)
                .with_rotation(turn)
                .with_scale(Vec3::new(width, height, depth)),
            Obstacle {
                half: Vec3::new(width * 0.5, height * 0.5, depth * 0.5),
            },
            CityEntity,
        ));

        // a plinth on anything with a real footprint, so buildings sit on the
        // ground instead of growing out of it
        if width > 3.5 && depth > 3.5 {
            commands.spawn((
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(art.stone.clone()),
                Transform::from_xyz(x, 0.22, z)
                    .with_rotation(turn)
                    .with_scale(Vec3::new(width + 0.45, 0.45, depth + 0.45)),
                NotShadowCaster,
                CityEntity,
            ));
        }

        // parapet or rooftop tank, on the bigger buildings only - small sheds do
        // not need a roofline
        if width > 5.0 && depth > 5.0 {
            let top = height;
            if index % 3 == 0 {
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.lamp_metal.clone()),
                    Transform::from_xyz(x, top + 0.8, z)
                        .with_rotation(turn)
                        .with_scale(Vec3::new(width * 0.28, 1.6, depth * 0.28)),
                    NotShadowCaster,
                    CityEntity,
                ));
            } else {
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.stone.clone()),
                    Transform::from_xyz(x, top + 0.3, z)
                        .with_rotation(turn)
                        .with_scale(Vec3::new(width + 0.35, 0.6, depth + 0.35)),
                    NotShadowCaster,
                    CityEntity,
                ));
            }
        }

        buildings.push((x, z, width * 0.5, depth * 0.5));
    }

    // ---- facade detail: shopfront, awning, signboard, windows
    //
    // Each building faces whichever street is nearest. The detail is placed on
    // that face, in the building's own local frame, so it sits flush with the
    // wall whatever angle the footprint is at.
    let road_midpoints: Vec<Vec2> = BUDHWAR_STREETS
        .iter()
        .map(|&(x1, z1, x2, z2, _)| Vec2::new((x1 + x2) * 0.5, (z1 + z2) * 0.5))
        .collect();

    for &(x, z, width, depth, height, rotation) in BUDHWAR_BUILDINGS.iter() {
        if height < 6.0 || width < 3.0 || depth < 3.0 {
            continue;
        }
        let here = Vec2::new(x, z);

        // the nearest street midpoint decides which way the front faces
        let mut nearest = f32::MAX;
        let mut to_road = Vec2::ZERO;
        for midpoint in &road_midpoints {
            let distance = midpoint.distance(here);
            if distance < nearest {
                nearest = distance;
                to_road = (*midpoint - here).normalize_or_zero();
            }
        }
        if nearest > 12.0 {
            continue;
        }

        // building local axes in world XZ: X is (cos r, sin r), Z is (-sin r, cos r)
        let axis_x = Vec2::new(rotation.cos(), rotation.sin());
        let axis_z = Vec2::new(-rotation.sin(), rotation.cos());
        let lx = to_road.dot(axis_x);
        let lz = to_road.dot(axis_z);

        // which face is the front, its outward direction, and how wide it is
        let (front, half, face_width, face_is_x) = if lx.abs() >= lz.abs() {
            (axis_x * lx.signum(), width * 0.5, depth, true)
        } else {
            (axis_z * lz.signum(), depth * 0.5, width, false)
        };
        let turn = Quat::from_rotation_y(-rotation);

        let mut add = |offset: f32, y: f32, along: f32, thick: f32, tall: f32, material: Handle<StandardMaterial>| {
            let at = here + front * (half + offset);
            let size = if face_is_x {
                Vec3::new(thick, tall, along)
            } else {
                Vec3::new(along, tall, thick)
            };
            commands.spawn((
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(material),
                Transform::from_xyz(at.x, y, at.y)
                    .with_rotation(turn)
                    .with_scale(size),
                NotShadowCaster,
                CityEntity,
            ));
        };

        // shopfront: the ground floor, slightly proud of the wall
        add(0.10, 1.6, face_width * 0.94, 0.22, 2.9, art.brick.clone());
        // awning over it
        add(0.70, 3.25, face_width * 0.90, 1.30, 0.18, art.awning.clone());
        // signboard above the awning
        add(0.24, 4.15, face_width * 0.72, 0.16, 0.90, art.paint.clone());
        // dark glass on the floors above
        if height > 8.0 {
            let glass = height - 5.6;
            add(0.05, 5.6 + glass * 0.5, face_width * 0.82, 0.12, glass, art.window.clone());
        }
    }

    // ---- road detail: zebra crossings and drains
    spawn_road_detail(commands, art);

    // ---- landmarks, projected from real coordinates
    spawn_budhwar_landmarks(commands, art, buildings);
}

/// Zebra crossings on the arterials and drain covers along the kerbs.
fn spawn_road_detail(commands: &mut Commands, art: &Art) {
    use crate::budhwar_streets::{width_for, BUDHWAR_STREETS};

    for (index, &(x1, z1, x2, z2, kind)) in BUDHWAR_STREETS.iter().enumerate() {
        let from = Vec2::new(x1, z1);
        let to = Vec2::new(x2, z2);
        let length = from.distance(to);
        if length < 4.0 {
            continue;
        }
        let direction = (to - from) / length;
        let normal = Vec2::new(-direction.y, direction.x);
        let yaw = (to.x - from.x).atan2(to.y - from.y);
        let width = width_for(kind);
        let mid = (from + to) * 0.5;

        // a zebra crossing on every third arterial, six bars across the road
        if kind >= 2 && index % 3 == 0 && length > 10.0 {
            for bar in 0..6 {
                let offset = (bar as f32 - 2.5) * 0.9;
                let at = mid + direction * offset;
                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(art.paint.clone()),
                    Transform::from_xyz(at.x, 0.09, at.y)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(width * 0.8, 0.02, 0.45)),
                    NotShadowCaster,
                    CityEntity,
                ));
            }
        }

        // a drain cover at the kerb on every fourth street
        if kind >= 1 && index % 4 == 0 {
            let at = mid + normal * (width * 0.5 - 0.5);
            commands.spawn((
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(art.lamp_metal.clone()),
                Transform::from_xyz(at.x, 0.085, at.y)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::new(0.7, 0.02, 0.7)),
                NotShadowCaster,
                CityEntity,
            ));
        }
    }
}

/// The landmark positions, in game metres, from their real latitude and longitude.
const BUDHWAR_LANDMARKS: &[(&str, f32, f32, u8)] = &[
    // name, x, z, kind (0 temple, 1 heritage site, 2 chowk)
    ("Dagdusheth Ganpati", -71.0, 97.0, 0),
    ("Shaniwar Wada", -129.0, -97.0, 1),
    ("Appa Balwant Chowk", -13.0, 163.0, 2),
    ("Tambdi Jogeshwari", -156.0, 152.0, 0),
    ("Bhide Wada", -92.0, 205.0, 1),
    ("Belbaug Vishnu", -3.0, 196.0, 0),
];

fn spawn_budhwar_landmarks(
    commands: &mut Commands,
    art: &Art,
    buildings: &mut Vec<(f32, f32, f32, f32)>,
) {
    for &(name, x, z, kind) in BUDHWAR_LANDMARKS {
        let mut put = |offset: Vec3, size: Vec3, material: Handle<StandardMaterial>| {
            commands.spawn((
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(material),
                Transform::from_xyz(x + offset.x, size.y * 0.5 + offset.y, z + offset.z)
                    .with_scale(size),
                Obstacle {
                    half: Vec3::new(size.x * 0.5, size.y * 0.5, size.z * 0.5),
                },
                CityEntity,
            ));
        };

        match kind {
            // a temple: plinth, sanctum, three-stage shikhara, lit top
            0 => {
                put(Vec3::ZERO, Vec3::new(15.0, 1.4, 15.0), art.stone.clone());
                put(Vec3::new(0.0, 1.4, 0.0), Vec3::new(9.0, 6.0, 9.0), art.stone.clone());
                put(Vec3::new(0.0, 7.4, 0.0), Vec3::new(7.0, 2.6, 7.0), art.brick.clone());
                put(Vec3::new(0.0, 10.0, 0.0), Vec3::new(4.6, 2.2, 4.6), art.brick.clone());
                put(Vec3::new(0.0, 12.2, 0.0), Vec3::new(2.4, 2.0, 2.4), art.lamp_glass.clone());
                buildings.push((x, z, 7.5, 7.5));
            }
            // a heritage site: walled compound with corner towers
            1 => {
                let span = 26.0;
                let wall = 7.0;
                let thick = 1.4;
                put(Vec3::new(0.0, 0.0, -span * 0.5), Vec3::new(span, wall, thick), art.stone.clone());
                put(Vec3::new(0.0, 0.0, span * 0.5), Vec3::new(span, wall, thick), art.stone.clone());
                put(Vec3::new(-span * 0.5, 0.0, 0.0), Vec3::new(thick, wall, span), art.stone.clone());
                put(Vec3::new(span * 0.5, 0.0, 0.0), Vec3::new(thick, wall, span), art.stone.clone());
                for (sx, sz) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                    put(
                        Vec3::new(sx * span * 0.5, 0.0, sz * span * 0.5),
                        Vec3::new(3.6, 11.0, 3.6),
                        art.stone.clone(),
                    );
                }
                buildings.push((x, z, span * 0.5, span * 0.5));
            }
            // a chowk: open junction, marked by a low plinth and a lamp post
            _ => {
                put(Vec3::ZERO, Vec3::new(10.0, 0.5, 10.0), art.pavement.clone());
                put(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.5, 9.0, 0.5), art.lamp_metal.clone());
                put(Vec3::new(0.0, 9.0, 0.0), Vec3::new(1.6, 0.6, 1.6), art.lamp_glass.clone());
                buildings.push((x, z, 5.0, 5.0));
            }
        }

        let _ = name;
    }
}

/// The city: the river on the west, then every peth.
pub fn spawn_city(commands: &mut Commands, art: &Art, seed: u64) -> Vec<(f32, f32, f32, f32)> {
    let mut rng = Rng(seed);
    let mut buildings: Vec<(f32, f32, f32, f32)> = Vec::new();

    commands.spawn((
        Mesh3d(art.ground.clone()),
        MeshMaterial3d(art.asphalt.clone()),
        Transform::from_xyz(0.0, -0.25, 0.0).with_scale(Vec3::new(GROUND_SIZE, 0.5, GROUND_SIZE)),
        CityEntity,
    ));

    // The Mutha runs along the west edge. Raviwar and Shaniwar Peth meet it in
    // life, so the river is the city's boundary rather than scenery.
    commands.spawn((
        Mesh3d(art.cube.clone()),
        MeshMaterial3d(art.car_glass.clone()),
        Transform::from_xyz(-WORLD_HALF + 22.0, -0.1, 0.0)
            .with_scale(Vec3::new(44.0, 0.3, GROUND_SIZE)),
        CityEntity,
    ));

    // arterials from the fort, drawn once for the whole city
    for road in budhwar_roads() {
        if road.width < crate::peth::SECONDARY {
            continue;
        }
        let mid = road.centre();
        let length = road.length();
        if length < 0.5 {
            continue;
        }
        let yaw = (road.to.x - road.from.x).atan2(road.to.y - road.from.y);
        commands.spawn((
            Mesh3d(art.cube.clone()),
            MeshMaterial3d(art.asphalt.clone()),
            Transform::from_xyz(mid.x, 0.03, mid.y)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(road.width, 0.06, length)),
            CityEntity,
        ));
    }

    // Budhwar Peth, from its real streets. The other peths are still procedural
    // and will be added the same way, one at a time.
    spawn_budhwar(commands, art, &mut rng, &mut buildings);
    spawn_trees(commands, art);

    buildings
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    session: Res<Session>,
) {
    // One unit cube, scaled per entity. Cheaper than a mesh per building.
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));

    // Procedural textures: no asset files, generated at startup.
    let plaster_texture = images.add(crate::textures::plaster());
    let brick_texture = images.add(crate::textures::brick());
    let asphalt_texture = images.add(crate::textures::asphalt());
    let plaster_normal = images.add(crate::textures::plaster_normal());

    // wall tints: the same plaster and brick textures, tinted differently, so a
    // street of buildings is not one flat colour
    let mut walls = Vec::new();
    for tint in [
        Color::srgb(0.98, 0.95, 0.88), // cream plaster
        Color::srgb(0.90, 0.86, 0.78), // older plaster
        Color::srgb(0.96, 0.88, 0.72), // ochre
        Color::srgb(0.82, 0.80, 0.78), // grey concrete
        Color::srgb(0.94, 0.82, 0.76), // pink wash
        Color::srgb(0.86, 0.78, 0.66), // weathered
    ] {
        walls.push(materials.add(StandardMaterial {
            base_color: tint,
            base_color_texture: Some(plaster_texture.clone()),
            normal_map_texture: Some(plaster_normal.clone()),
            perceptual_roughness: 0.95,
            ..default()
        }));
    }
    let brick_normal = images.add(crate::textures::brick_normal());

    // Tiled meshes for the buildings. The repeats are quantised to whole numbers
    // so a few dozen meshes are shared across all 1772 buildings - one mesh each
    // would break batching and cost more than the texture gains.
    const TILE: f32 = 3.0;
    let ground = meshes.add(crate::textures::tiled_box(64, 1, 64));
    let mut tiled: std::collections::HashMap<(u32, u32, u32), Handle<Mesh>> =
        std::collections::HashMap::new();
    for &(_, _, width, depth, height, _) in crate::budhwar_buildings::BUDHWAR_BUILDINGS.iter() {
        let key = (
            ((width / TILE).round() as u32).clamp(1, 8),
            ((height / TILE).round() as u32).clamp(1, 12),
            ((depth / TILE).round() as u32).clamp(1, 8),
        );
        if !tiled.contains_key(&key) {
            let mesh = meshes.add(crate::textures::tiled_box(key.0, key.1, key.2));
            tiled.insert(key, mesh);
        }
    }

    let art = Art {
        cube: cube.clone(),
        tiled,
        ground,
        cop: materials.add(StandardMaterial {
            base_color: Color::srgb(0.09, 0.09, 0.12),
            metallic: 0.3,
            perceptual_roughness: 0.5,
            ..default()
        }),
        shard_mesh: cube.clone(),
        shard_material: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.78, 0.15),
            metallic: 0.7,
            perceptual_roughness: 0.2,
            ..default()
        }),
        asphalt: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(asphalt_texture.clone()),
            perceptual_roughness: 0.95,
            ..default()
        }),
        pavement: materials.add(StandardMaterial {
            base_color: Color::srgb(0.42, 0.42, 0.44),
            ..default()
        }),
        concrete: materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.60, 0.55),
            ..default()
        }),
        brick: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(brick_texture.clone()),
            normal_map_texture: Some(brick_normal.clone()),
            perceptual_roughness: 0.92,
            ..default()
        }),
        glass: materials.add(StandardMaterial {
            base_color: Color::srgb(0.30, 0.42, 0.55),
            metallic: 0.4,
            perceptual_roughness: 0.2,
            ..default()
        }),
        stone: materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.62, 0.66),
            base_color_texture: Some(plaster_texture.clone()),
            normal_map_texture: Some(plaster_normal.clone()),
            perceptual_roughness: 0.9,
            ..default()
        }),
        awning: materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.16, 0.14),
            perceptual_roughness: 0.9,
            ..default()
        }),
        window: materials.add(StandardMaterial {
            base_color: Color::srgb(0.08, 0.10, 0.14),
            metallic: 0.2,
            perceptual_roughness: 0.35,
            ..default()
        }),
        paint: materials.add(StandardMaterial {
            base_color: Color::srgb(0.92, 0.90, 0.82),
            perceptual_roughness: 0.7,
            ..default()
        }),
        lamp_metal: materials.add(StandardMaterial {
            base_color: Color::srgb(0.20, 0.21, 0.23),
            metallic: 0.8,
            perceptual_roughness: 0.4,
            ..default()
        }),
        lamp_glass: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.94, 0.78),
            perceptual_roughness: 0.15,
            // emissive is what makes it look lit rather than just pale
            emissive: LinearRgba::rgb(6.0, 5.0, 3.2),
            ..default()
        }),
        bark: materials.add(StandardMaterial {
            base_color: Color::srgb(0.24, 0.17, 0.12),
            perceptual_roughness: 0.9,
            ..default()
        }),
        leaves: materials.add(StandardMaterial {
            base_color: Color::srgb(0.20, 0.38, 0.19),
            perceptual_roughness: 0.85,
            ..default()
        }),
        cop_light: materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.10, 0.15),
            perceptual_roughness: 0.15,
            ..default()
        }),
        car_glass: materials.add(StandardMaterial {
            base_color: Color::srgb(0.06, 0.10, 0.16),
            metallic: 0.85,
            perceptual_roughness: 0.08,
            ..default()
        }),
        headlight: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.97, 0.88),
            perceptual_roughness: 0.1,
            emissive: LinearRgba::rgb(4.0, 3.8, 3.2),
            ..default()
        }),
        taillight: materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.06, 0.10),
            perceptual_roughness: 0.2,
            emissive: LinearRgba::rgb(3.0, 0.15, 0.2),
            ..default()
        }),
        trim: materials.add(StandardMaterial {
            base_color: Color::srgb(0.09, 0.09, 0.10),
            perceptual_roughness: 0.6,
            ..default()
        }),
        rim: materials.add(StandardMaterial {
            base_color: Color::srgb(0.72, 0.74, 0.78),
            metallic: 0.95,
            perceptual_roughness: 0.22,
            ..default()
        }),
        skid_mesh: cube.clone(),
        pole_mesh: cube.clone(),
        head_mesh: cube.clone(),
        trunk_mesh: cube.clone(),
        canopy_mesh: meshes.add(Sphere::new(0.5)),
        ped_mesh: meshes.add(Capsule3d::new(0.28, 1.24)),
        ped_materials: [
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.72, 0.58, 0.44),
                perceptual_roughness: 0.7,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.30, 0.42, 0.58),
                perceptual_roughness: 0.7,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.58, 0.32, 0.34),
                perceptual_roughness: 0.7,
                ..default()
            }),
        ],
        skid_material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.07, 0.07, 0.08),
            perceptual_roughness: 0.9,
            ..default()
        }),
        walls,
    };

    spawn_city_props(&mut commands, &art, session.seed);
    spawn_shards(&mut commands, &art, &session.shards);
    crate::effects::spawn_skid_pool(&mut commands, &art);

    // ---- the car
    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.16, 0.38, 0.85),
            metallic: 0.6,
            perceptual_roughness: 0.3,
            ..default()
        })),
        Transform::from_translation(CAR_START).with_scale(Vec3::new(2.2, 0.7, 2.9)),
        Visibility::Visible,
        Car {
            speed: 0.0,
            heading: 0.0,
        },
    ));

    // ---- the rest of the body. Offsets are in the car's local space; rig.rs
    // positions them every frame from the car transform.
    let part = |commands: &mut Commands,
                offset: Vec3,
                scale: Vec3,
                material: Handle<StandardMaterial>| {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(material),
            Transform::from_translation(CAR_START).with_scale(scale),
            Visibility::Visible,
            crate::rig::CarPart { offset },
        ));
    };

    // bonnet paint, made before the closure so the closure borrows nothing mutable
    let body_paint = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.38, 0.85),
        metallic: 0.6,
        perceptual_roughness: 0.28,
        ..default()
    });

    part(&mut commands, Vec3::new(0.0, 0.34, -1.35), Vec3::new(1.95, 0.14, 1.5), body_paint);
    part(&mut commands, Vec3::new(0.0, 0.66, 0.35), Vec3::new(1.72, 0.55, 1.75), art.car_glass.clone());
    part(&mut commands, Vec3::new(0.0, 0.98, 1.95), Vec3::new(1.85, 0.07, 0.32), art.trim.clone());

    // side skirts
    for side in [-1.0f32, 1.0] {
        part(&mut commands, Vec3::new(side * 1.06, -0.12, 0.0), Vec3::new(0.06, 0.16, 3.4), art.trim.clone());
    }

    // lights
    for side in [-1.0f32, 1.0] {
        part(&mut commands, Vec3::new(side * 0.68, 0.2, -2.16), Vec3::new(0.42, 0.1, 0.06), art.headlight.clone());
        part(&mut commands, Vec3::new(side * 0.72, 0.24, 2.16), Vec3::new(0.46, 0.09, 0.06), art.taillight.clone());
        part(&mut commands, Vec3::new(side * 0.42, -0.3, 2.2), Vec3::new(0.13, 0.13, 0.13), art.trim.clone());
    }

    // wheels: a tyre and a rim per corner, spinning with distance travelled
    let tyre = materials.add(StandardMaterial {
        base_color: Color::srgb(0.06, 0.06, 0.07),
        perceptual_roughness: 0.95,
        ..default()
    });
    let wheel_mesh = meshes.add(Cylinder::new(0.38, 0.3));
    let rim_mesh = meshes.add(Cylinder::new(0.21, 0.32));

    for (x, z) in [(-0.98, -1.42), (0.98, -1.42), (-0.98, 1.42), (0.98, 1.42)] {
        let offset = Vec3::new(x, -0.3, z);

        commands.spawn((
            Mesh3d(wheel_mesh.clone()),
            MeshMaterial3d(tyre.clone()),
            Transform::from_translation(CAR_START),
            Visibility::Visible,
            crate::rig::WheelPart { offset },
        ));
        commands.spawn((
            Mesh3d(rim_mesh.clone()),
            MeshMaterial3d(art.rim.clone()),
            Transform::from_translation(CAR_START),
            Visibility::Visible,
            crate::rig::WheelPart { offset },
        ));
    }

    // ---- the player: an articulated body, not a capsule
    commands.spawn((
        Mesh3d(meshes.add(Capsule3d::new(PLAYER_HALF, PLAYER_HEIGHT - PLAYER_HALF * 2.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.20, 0.22),
            perceptual_roughness: 0.55,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        Transform::from_translation(PLAYER_START),
        Visibility::Hidden,
        Player::default(),
    ));

    if !crate::character::using_gltf_model() {
        spawn_character(&mut commands, &mut meshes, &mut materials, PLAYER_START);
    }

    // ---- the sun. sky.rs moves and dims it through the day.
    commands.spawn((
        DirectionalLight {
            illuminance: 14_000.0,
            // Without this nothing casts a shadow, and a character with no shadow
            // under it reads as hovering even when its feet are exactly on the
            // ground. That was the "floating" in the footage.
            shadow_maps_enabled: true,
            ..default()
        },
        // Tight cascades: crisp where it matters, cheap everywhere else.
        CascadeShadowConfigBuilder {
            // two cascades instead of four: the shadow pass draws the scene once
            // per cascade, and this scene is six thousand entities
            num_cascades: 2,
            first_cascade_far_bound: 45.0,
            maximum_distance: 110.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(30.0, 60.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // ---- fill light from the opposite side. Without it, every face turned away
    // from the sun reads as black and the city looks like flat cardboard.
    commands.spawn((
        DirectionalLight {
            illuminance: 9_000.0,
            color: Color::srgb(0.62, 0.70, 0.92),
            ..default()
        },
        Transform::from_xyz(-40.0, 25.0, -30.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // ---- headlights, positioned on the car every frame by sky.rs
    for index in 0..2 {
        commands.spawn((
            PointLight {
                intensity: 400_000.0,
                range: 25.0,
                ..default()
            },
            Transform::from_xyz(0.0, 1.0, 0.0),
            crate::sky::Headlight(index),
        ));
    }

    // ---- camera
    // Bloom is what turns an emissive surface into a light source. TonyMcMapface
    // is the tonemapper Bevy's own bloom example recommends, because it keeps
    // bright emissives from clipping to flat white.
    commands.spawn((
        Camera3d::default(),
        // atmospheric depth: the far end of the peth fades instead of ending in a
        // hard line, which is most of what makes a view read as a real place
        DistanceFog {
            color: Color::srgba(0.62, 0.66, 0.72, 0.55),
            falloff: FogFalloff::Linear {
                start: 45.0,
                end: 240.0,
            },
            ..default()
        },
        // contact shading where walls meet the ground
        // SSAO requires MSAA off - with the default Sample4 it logs an error every
        // frame and never runs
        Msaa::Off,
        ScreenSpaceAmbientOcclusion::default(),
        // volumetric light: the air itself scatters, so the sun and the street
        // lamps get haloes and the distance fills with haze
        VolumetricFog {
            ambient_color: Color::srgb(0.55, 0.60, 0.70),
            ..default()
        },
        // 60 degrees vertical is about 90 horizontal on a 16:9 window: the wider,
        // slightly distorted look a close third-person camera needs. The default
        // 45 is a film lens, and it made an over-the-shoulder rig feel cramped.
        Projection::Perspective(PerspectiveProjection {
            fov: 60f32.to_radians(),
            ..default()
        }),
        Bloom::NATURAL,
        Tonemapping::TonyMcMapface,
        Transform::from_translation(
            PLAYER_START
                + Vec3::new(CAM_SHOULDER, CAM_UP_TPP, CAM_BACK_TPP),
        )
        .looking_at(PLAYER_START + Vec3::Y * CAM_FOCUS_HEIGHT, Vec3::Y),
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

    commands.insert_resource(art);
}

pub fn spin_shards(time: Res<Time>, mut shards: Query<&mut Transform, With<Shard>>) {
    for mut transform in &mut shards {
        transform.rotate_y(1.6 * time.delta_secs());
    }
}

pub fn collect_shards(
    mut commands: Commands,
    sfx: Res<Sfx>,
    mut feedback: ResMut<Feedback>,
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
            hit(&mut feedback, 0.22, 0.12);
            progress.collected += 1;
            progress.message = if progress.collected >= progress.total {
                progress.state = RunState::Won;
                hit(&mut feedback, 0.5, 0.35);
                String::from("All five found.")
            } else {
                format!("Shard {} of {}.", progress.collected, progress.total)
            };
        }
    }
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(
            Update,
            (spin_shards, collect_shards)
                .run_if(playing)
                .in_set(GameSet::Movement),
        )
        // the wind does not stop when you pause
        .add_systems(Update, sway_foliage.in_set(GameSet::Camera));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shards_are_distinct_and_spread() {
        let mut seed = SEED;
        for _ in 0..10 {
            let positions = shard_positions(seed);
            assert_eq!(positions.len(), MAX_SHARDS, "wrong shard count");

            for i in 0..positions.len() {
                for j in (i + 1)..positions.len() {
                    assert!(
                        positions[i].distance(positions[j]) >= 30.0,
                        "two shards spawned on top of each other"
                    );
                }
            }
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        }
    }

    /// Shards must sit on a road, since there is no grid any more. A shard inside
    /// a building or out in the river would be unreachable.
    #[test]
    fn shards_sit_on_a_road() {
        use crate::peth::SECONDARY;
        let roads: Vec<_> = budhwar_roads()
            .into_iter()
            .filter(|road| road.width >= SECONDARY)
            .collect();

        for seed in [SEED, 12345, 999] {
            for position in shard_positions(seed) {
                let point = Vec2::new(position.x, position.z);
                let nearest = roads
                    .iter()
                    .map(|road| road.distance_to(point))
                    .fold(f32::MAX, f32::min);
                assert!(
                    nearest < 1.0,
                    "shard at {point:?} is {nearest} m from the nearest road"
                );
            }
        }
    }

    #[test]
    fn different_seeds_give_different_hunts() {
        let a = shard_positions(SEED);
        let b = shard_positions(SEED.wrapping_add(0x9E37_79B9_7F4A_7C15));
        assert_ne!(a, b, "a new run should not repeat the old hunt");
    }
}
