//! The city: generation, materials, the shards, and the scene setup.
//!
//! The layout comes from a seed, so `R` gives you a different city as well as a
//! different hunt. Everything the generator spawns carries `CityEntity`, which is
//! what lets a restart wipe it cleanly.

use bevy::color::LinearRgba;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::Bloom;
use bevy::light::CascadeShadowConfigBuilder;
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
    pub cop: Handle<StandardMaterial>,
    pub shard_mesh: Handle<Mesh>,
    pub shard_material: Handle<StandardMaterial>,
    pub asphalt: Handle<StandardMaterial>,
    pub pavement: Handle<StandardMaterial>,
    pub concrete: Handle<StandardMaterial>,
    pub brick: Handle<StandardMaterial>,
    pub glass: Handle<StandardMaterial>,
    pub stone: Handle<StandardMaterial>,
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

/// Five shard positions on road intersections, picked from the run's seed so no
/// two runs are the same hunt.
pub fn shard_positions(seed: u64) -> Vec<Vec3> {
    let mut rng = Rng(seed.wrapping_mul(31).wrapping_add(7));
    let mut chosen: Vec<Vec3> = Vec::new();
    let lines = ROAD_LINES.len() as f32;

    let mut guard = 0;
    while chosen.len() < MAX_SHARDS && guard < 400 {
        guard += 1;
        let x = ROAD_LINES[(rng.next() * lines) as usize % ROAD_LINES.len()];
        let z = ROAD_LINES[(rng.next() * lines) as usize % ROAD_LINES.len()];
        let candidate = Vec3::new(x, 1.0, z);

        // keep them spread out, so the hunt covers the map
        if chosen.iter().any(|other| other.distance(candidate) < 34.0) {
            continue;
        }
        chosen.push(candidate);
    }

    let mut step = 0;
    while chosen.len() < MAX_SHARDS {
        let x = ROAD_LINES[step % ROAD_LINES.len()];
        let z = ROAD_LINES[(step * 2 + 1) % ROAD_LINES.len()];
        chosen.push(Vec3::new(x, 1.0, z));
        step += 1;
    }

    chosen
}

/// Street lamps and trees. Small props, but they give the streets scale: without
/// them the buildings have no reference height and the city reads as flat.
fn spawn_street_furniture(
    commands: &mut Commands,
    art: &Art,
    buildings: &[(f32, f32, f32, f32)],
    pole_mesh: &Handle<Mesh>,
    head_mesh: &Handle<Mesh>,
    trunk_mesh: &Handle<Mesh>,
    canopy_mesh: &Handle<Mesh>,
) {
    // A lamp belongs on the pavement beside a road, never on the road itself.
    // The old spacing put them on the perpendicular road centre lines, which is
    // why one stood in the middle of the street.
    // never inside a building footprint
    let clear_of_buildings = |x: f32, z: f32| -> bool {
        buildings.iter().all(|(bx, bz, hw, hd)| {
            (x - bx).abs() > hw + 1.4 || (z - bz).abs() > hd + 1.4
        })
    };

    let edge = (BLOCKS_PER_SIDE as f32 - 1.0) / 2.0 * PITCH;
    let on_pavement = |x: f32, z: f32| -> bool {
        let block_x = (x / PITCH).round() * PITCH;
        let block_z = (z / PITCH).round() * PITCH;
        // there must actually be a block there: past the last one is bare ground
        block_x.abs() <= edge + 0.1
            && block_z.abs() <= edge + 0.1
            && (x - block_x).abs() <= BLOCK * 0.5
            && (z - block_z).abs() <= BLOCK * 0.5
    };

    let mut index = 0;
    let mut lit = 0;

    for line in ROAD_LINES.iter() {
        // step along the block centres, so lamps sit between intersections
        // every other block only: the grid is three times bigger than it was, and
        // a lamp on every block would be four thousand entities
        for step in (0..BLOCKS_PER_SIDE).step_by(2) {
            let along = (step as f32 - (BLOCKS_PER_SIDE as f32 - 1.0) / 2.0) * PITCH;

            for side in [-6.4f32, 6.4] {
                for (x, z) in [(*line + side, along), (along, *line + side)] {
                    if !on_pavement(x, z) || !clear_of_buildings(x, z) {
                        continue;
                    }

                    commands.spawn((
                        Mesh3d(pole_mesh.clone()),
                        MeshMaterial3d(art.lamp_metal.clone()),
                        Transform::from_xyz(x, 2.0, z).with_scale(Vec3::new(0.16, 4.0, 0.16)),
                        CityEntity,
                    ));
                    commands.spawn((
                        Mesh3d(head_mesh.clone()),
                        MeshMaterial3d(art.lamp_glass.clone()),
                        Transform::from_xyz(x, 4.15, z).with_scale(Vec3::new(0.34, 0.3, 0.34)),
                        CityEntity,
                    ));

                    // only some lamps cast light: a hundred point lights would
                    // cost more than they add
                    index += 1;
                    if index % 6 == 0 && lit < MAX_LAMP_LIGHTS {
                        lit += 1;
                        commands.spawn((
                            PointLight {
                                intensity: 900_000.0,
                                range: 30.0,
                                ..default()
                            },
                            Transform::from_xyz(x, 3.8, z),
                            CityEntity,
                        ));
                    }
                }
            }
        }
    }

    let half = (BLOCKS_PER_SIDE - 1) as f32 / 2.0;
    let inset = BLOCK * 0.5 - 2.6;

    for gx in 0..BLOCKS_PER_SIDE {
        for gz in 0..BLOCKS_PER_SIDE {
            let centre_x = (gx as f32 - half) * PITCH;
            let centre_z = (gz as f32 - half) * PITCH;

            let mut planted = 0;
            for (dx, dz) in [(-inset, -inset), (inset, -inset), (-inset, inset), (inset, inset)] {
                if planted >= 2 {
                    break;
                }
                let x = centre_x + dx;
                let z = centre_z + dz;
                if !clear_of_buildings(x, z) {
                    continue;
                }

                commands.spawn((
                    Mesh3d(trunk_mesh.clone()),
                    MeshMaterial3d(art.bark.clone()),
                    Transform::from_xyz(x, 1.1, z).with_scale(Vec3::new(0.3, 2.2, 0.3)),
                    CityEntity,
                ));
                commands.spawn((
                    Mesh3d(canopy_mesh.clone()),
                    MeshMaterial3d(art.leaves.clone()),
                    Transform::from_xyz(x, 2.9, z).with_scale(Vec3::new(2.4, 2.0, 2.4)),
                    CityEntity,
                ));
                planted += 1;
            }
        }
    }
}

/// Builds the body. Fourteen primitives on real joints, positioned every frame by
/// `character.rs`. Replace this with a glTF spawn when there is a rigged model.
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

/// People pacing the pavement beside a road. Strips, not loops: a block's ring is
/// usually blocked by its own buildings, but the pavement next to a road is clear.
fn spawn_pedestrians(
    commands: &mut Commands,
    art: &Art,
    buildings: &[(f32, f32, f32, f32)],
    seed: u64,
) {
    let mut rng = Rng(seed ^ 0x51ED_2701);
    let half = (BLOCKS_PER_SIDE - 1) as f32 / 2.0;
    let offset = 6.4;
    let reach = 8.0;
    let mut placed = 0;

    let clear = |x: f32, z: f32| -> bool {
        buildings
            .iter()
            .all(|(bx, bz, hw, hd)| (x - bx).abs() > hw + 0.7 || (z - bz).abs() > hd + 0.7)
    };

    for gx in 0..BLOCKS_PER_SIDE {
        for gz in 0..BLOCKS_PER_SIDE {
            if placed >= MAX_PEDS {
                break;
            }
            let centre_x = (gx as f32 - half) * PITCH;
            let centre_z = (gz as f32 - half) * PITCH;

            // four pavement points around the block, one per side
            let sides = [
                (centre_x + offset, centre_z, Vec3::Z),
                (centre_x - offset, centre_z, Vec3::Z),
                (centre_x, centre_z + offset, Vec3::X),
                (centre_x, centre_z - offset, Vec3::X),
            ];

            for (x, z, axis) in sides {
                if placed >= MAX_PEDS {
                    break;
                }
                if !clear(x, z) {
                    continue;
                }

                let from = Vec3::new(x, 0.9, z) - axis * reach;
                let to = Vec3::new(x, 0.9, z) + axis * reach;

                // Sample the WHOLE strip, not just its ends. Checking only the two
                // endpoints let a building in the middle of the path through, and
                // pedestrians walked straight into it.
                let mut blocked = false;
                for step in 0..=6 {
                    let t = step as f32 / 6.0;
                    let point = from.lerp(to, t);
                    if !clear(point.x, point.z) {
                        blocked = true;
                        break;
                    }
                }
                if blocked {
                    continue;
                }

                // With a real character model the pedestrian is just a position:
                // model.rs attaches a scene to it and drives the walk cycle.
                let visual = if crate::character::using_gltf_model() {
                    Visibility::Hidden
                } else {
                    Visibility::Visible
                };

                if crate::character::using_gltf_model() {
                    commands.spawn((
                        Transform::from_xyz(x, 0.9, z),
                        visual,
                        CityEntity,
                        crate::crowd::Pedestrian {
                            from,
                            to,
                            t: rng.next(),
                            direction: if rng.next() < 0.5 { 1.0 } else { -1.0 },
                            speed: 1.3 + rng.next() * 0.9,
                            panic: 0.0,
                        },
                    ));
                    placed += 1;
                    continue;
                }

                commands.spawn((
                    Mesh3d(art.ped_mesh.clone()),
                    MeshMaterial3d(art.ped_materials[(rng.next() * 3.0) as usize % 3].clone()),
                    Transform::from_xyz(x, 0.9, z),
                    Visibility::Visible,
                    CityEntity,
                    crate::crowd::Pedestrian {
                        from,
                        to,
                        t: rng.next(),
                        direction: if rng.next() < 0.5 { 1.0 } else { -1.0 },
                        speed: 1.3 + rng.next() * 0.9,
                        panic: 0.0,
                    },
                ));
                placed += 1;
            }
        }
    }
}

/// Dashed centre lines down every road. Cheap, and they do more for "this is a
/// city" than any other single thing in the scene.
fn spawn_road_paint(commands: &mut Commands, art: &Art) {
    let step = 9.0;
    let dashes = 12;

    for line in ROAD_LINES.iter() {
        for index in 0..dashes {
            let offset = (index as f32 - (dashes as f32 - 1.0) / 2.0) * step;

            // running north-south
            commands.spawn((
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(art.paint.clone()),
                Transform::from_xyz(*line, 0.015, offset).with_scale(Vec3::new(0.34, 0.01, 3.6)),
                CityEntity,
            ));

            // running east-west
            commands.spawn((
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(art.paint.clone()),
                Transform::from_xyz(offset, 0.015, *line).with_scale(Vec3::new(3.6, 0.01, 0.34)),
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

/// Ground, pavements and buildings for one seed. Called at startup and again on
/// every new run.
/// One recognisable thing per district, so you can tell where you are from the
/// street and navigate by silhouette instead of by minimap.
fn spawn_landmark(
    commands: &mut Commands,
    art: &Art,
    district: crate::district::District,
    x: f32,
    z: f32,
    buildings: &mut Vec<(f32, f32, f32, f32)>,
) {
    use crate::district::District;

    let mut block = |commands: &mut Commands,
                     material: &Handle<StandardMaterial>,
                     offset: Vec3,
                     size: Vec3,
                     buildings: &mut Vec<(f32, f32, f32, f32)>| {
        commands.spawn((
            Mesh3d(art.cube.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(x + offset.x, size.y * 0.5, z + offset.z)
                .with_scale(Vec3::new(size.x, size.y, size.z)),
            Obstacle {
                half: Vec3::new(size.x * 0.5, size.y * 0.5, size.z * 0.5),
            },
            CityEntity,
        ));
        buildings.push((x + offset.x, z + offset.z, size.x * 0.5, size.z * 0.5));
    };

    match district {
        // Shaniwar Wada: a walled compound with corner towers and a low palace.
        District::OldCity => {
            let wall = 8.0;
            let span = 20.0;
            let thickness = 1.6;
            block(commands, &art.stone, Vec3::new(0.0, 0.0, -span * 0.5), Vec3::new(span, wall, thickness), buildings);
            block(commands, &art.stone, Vec3::new(0.0, 0.0, span * 0.5), Vec3::new(span, wall, thickness), buildings);
            block(commands, &art.stone, Vec3::new(-span * 0.5, 0.0, 0.0), Vec3::new(thickness, wall, span), buildings);
            block(commands, &art.stone, Vec3::new(span * 0.5, 0.0, 0.0), Vec3::new(thickness, wall, span), buildings);

            for (sx, sz) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                block(
                    commands,
                    &art.stone,
                    Vec3::new(sx * span * 0.5, 0.0, sz * span * 0.5),
                    Vec3::new(4.0, 13.0, 4.0),
                    buildings,
                );
            }

            block(commands, &art.brick, Vec3::ZERO, Vec3::new(11.0, 7.0, 9.0), buildings);
        }

        // FC Road: the tallest thing in the city, with a lit crown.
        District::FcRoad => {
            block(commands, &art.glass, Vec3::ZERO, Vec3::new(9.0, 46.0, 9.0), buildings);
            block(commands, &art.lamp_glass, Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 2.0, 10.0), buildings);
            // the crown sits on top of the tower, so it is placed by height
            commands.spawn((
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(art.lamp_glass.clone()),
                Transform::from_xyz(x, 48.0, z).with_scale(Vec3::new(11.0, 3.0, 11.0)),
                CityEntity,
            ));
            for (sx, sz, w) in [(-1.0, 0.0, 5.0), (1.0, 0.0, 4.0), (0.0, 1.0, 4.5)] {
                block(
                    commands,
                    &art.concrete,
                    Vec3::new(sx * 13.0, 0.0, sz * 13.0),
                    Vec3::new(w, 12.0, w),
                    buildings,
                );
            }
        }

        // Koregaon Park: a low pavilion in a stand of trees.
        District::KoregaonPark => {
            block(commands, &art.stone, Vec3::ZERO, Vec3::new(8.0, 4.5, 8.0), buildings);
            for step in 0..10 {
                let angle = step as f32 / 10.0 * std::f32::consts::TAU;
                let tx = x + angle.cos() * 14.0;
                let tz = z + angle.sin() * 14.0;
                commands.spawn((
                    Mesh3d(art.trunk_mesh.clone()),
                    MeshMaterial3d(art.bark.clone()),
                    Transform::from_xyz(tx, 1.5, tz).with_scale(Vec3::new(0.4, 3.0, 0.4)),
                    CityEntity,
                ));
                commands.spawn((
                    Mesh3d(art.canopy_mesh.clone()),
                    MeshMaterial3d(art.leaves.clone()),
                    Transform::from_xyz(tx, 4.2, tz).with_scale(Vec3::new(4.2, 3.2, 4.2)),
                    CityEntity,
                ));
            }
        }
    }
}

pub fn spawn_city(commands: &mut Commands, art: &Art, seed: u64) -> Vec<(f32, f32, f32, f32)> {
    let mut rng = Rng(seed);
    let mut buildings: Vec<(f32, f32, f32, f32)> = Vec::new();

    commands.spawn((
        Mesh3d(art.cube.clone()),
        MeshMaterial3d(art.asphalt.clone()),
        Transform::from_xyz(0.0, -0.25, 0.0).with_scale(Vec3::new(GROUND_SIZE, 0.5, GROUND_SIZE)),
        CityEntity,
    ));

    let half = (BLOCKS_PER_SIDE - 1) as f32 / 2.0;

    for gx in 0..BLOCKS_PER_SIDE {
        for gz in 0..BLOCKS_PER_SIDE {
            let centre_x = (gx as f32 - half) * PITCH;
            let centre_z = (gz as f32 - half) * PITCH;

            commands.spawn((
                Mesh3d(art.cube.clone()),
                MeshMaterial3d(art.pavement.clone()),
                Transform::from_xyz(centre_x, 0.0, centre_z)
                    .with_scale(Vec3::new(BLOCK, 0.3, BLOCK)),
                CityEntity,
            ));

            let district = crate::district::District::at(gx, gz);

            // the middle block of each district holds its landmark
            let is_landmark = gx % BLOCKS_PER_DISTRICT == 2 && gz % BLOCKS_PER_DISTRICT == 2;
            if is_landmark {
                spawn_landmark(commands, art, district, centre_x, centre_z, &mut buildings);
                continue;
            }

            // parks and setbacks: some blocks are deliberately left open
            if rng.next() < district.emptiness() {
                continue;
            }

            let count = if rng.next() < district.density() { 3 } else { 2 };
            let (low, high) = district.heights();
            let palette = district.palette();

            for _ in 0..count {
                let width = rng.range(5.0, 9.0);
                let depth = rng.range(5.0, 9.0);
                let height = rng.range(low, high);
                let offset = BLOCK * 0.5 - 4.5;

                let x = centre_x + rng.range(-offset, offset);
                let z = centre_z + rng.range(-offset, offset);

                let slot = palette[(rng.next() * 4.0) as usize % 4];
                let material = match slot {
                    0 => art.concrete.clone(),
                    1 => art.brick.clone(),
                    2 => art.glass.clone(),
                    _ => art.stone.clone(),
                };

                commands.spawn((
                    Mesh3d(art.cube.clone()),
                    MeshMaterial3d(material),
                    Transform::from_xyz(x, height * 0.5, z)
                        .with_scale(Vec3::new(width, height, depth)),
                    Obstacle {
                        half: Vec3::new(width * 0.5, height * 0.5, depth * 0.5),
                    },
                    CityEntity,
                ));
                buildings.push((x, z, width * 0.5, depth * 0.5));
            }
        }
    }

    buildings
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    session: Res<Session>,
) {
    // One unit cube, scaled per entity. Cheaper than a mesh per building.
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));

    let art = Art {
        cube: cube.clone(),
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
            base_color: Color::srgb(0.16, 0.16, 0.18),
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
            base_color: Color::srgb(0.48, 0.32, 0.26),
            ..default()
        }),
        glass: materials.add(StandardMaterial {
            base_color: Color::srgb(0.30, 0.42, 0.55),
            metallic: 0.4,
            perceptual_roughness: 0.2,
            ..default()
        }),
        stone: materials.add(StandardMaterial {
            base_color: Color::srgb(0.38, 0.40, 0.44),
            perceptual_roughness: 0.85,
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
            first_cascade_far_bound: 40.0,
            maximum_distance: 160.0,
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
        );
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

    #[test]
    fn shards_sit_on_road_lines() {
        for seed in [SEED, 12345, 999] {
            for position in shard_positions(seed) {
                assert!(
                    ROAD_LINES.iter().any(|line| (position.x - *line).abs() < 0.01),
                    "shard off the north-south roads"
                );
                assert!(
                    ROAD_LINES.iter().any(|line| (position.z - *line).abs() < 0.01),
                    "shard off the east-west roads"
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
