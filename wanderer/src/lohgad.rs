//! Lohagad — the Iron Fort above the Pawna valley.
//!
//! Built from the fort's actual shape: a triangular basalt table top rising
//! about 90 m, with the Vinchukata — the scorpion's tail — running out from its
//! north-west corner, and the approach climbing through four gates in sequence:
//! Ganesh, Narayan, Hanuman, then the Maha Darwaja onto the plateau.
//!
//! The height field is a function, not a mesh, so the player's feet, the walls
//! and the trees all agree about where the ground is.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::config::*;
use crate::world::Art;

/// Height of the table top above the valley floor.
pub const PLATEAU_HEIGHT: f32 = 88.0;
/// The spur sits lower than the plateau, as it does on the real fort.
pub const SPUR_HEIGHT: f32 = 70.0;
/// How far the cliff takes to fall away.
const CLIFF: f32 = 14.0;

/// The plateau is a triangle: north-west corner, east corner, south corner.
const NORTH_WEST: Vec2 = Vec2::new(-70.0, -30.0);
const EAST: Vec2 = Vec2::new(120.0, 40.0);
const SOUTH: Vec2 = Vec2::new(10.0, 110.0);

/// Tip of the Vinchukata, running out to the north-west.
const SPUR_TIP: Vec2 = Vec2::new(-215.0, -95.0);

/// The approach: from Lohagadwadi at the foot, up the spur, to the south corner.
const PATH: [Vec2; 4] = [
    Vec2::new(40.0, 210.0),
    Vec2::new(28.0, 170.0),
    Vec2::new(18.0, 140.0),
    Vec2::new(10.0, 110.0),
];

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distance from a point to a segment, and how far along the segment that is.
fn segment_distance(point: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let along = b - a;
    let t = ((point - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (point.distance(a + along * t), t)
}

fn inside_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let d1 = (p - b).perp_dot(a - b);
    let d2 = (p - c).perp_dot(b - c);
    let d3 = (p - a).perp_dot(c - a);
    let negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(negative && positive)
}

/// Distance to the plateau triangle: negative inside it.
fn plateau_distance(p: Vec2) -> f32 {
    if inside_triangle(p, NORTH_WEST, EAST, SOUTH) {
        return -1.0;
    }
    let d1 = segment_distance(p, NORTH_WEST, EAST).0;
    let d2 = segment_distance(p, EAST, SOUTH).0;
    let d3 = segment_distance(p, SOUTH, NORTH_WEST).0;
    d1.min(d2).min(d3)
}

/// The valley floor: gentle rolling ground, not a flat plane.
fn valley(x: f32, z: f32) -> f32 {
    2.0 + (x * 0.045).sin() * 1.4 + (z * 0.06).cos() * 1.1 + (x * 0.013 + z * 0.017).sin() * 2.2
}

/// The ground height at any point of the world. Everything that needs to know
/// where the ground is asks this.
pub fn height_at(x: f32, z: f32) -> f32 {
    let p = Vec2::new(x, z);
    let mut height = valley(x, z);

    // the plateau, with a cliff around it
    let distance = plateau_distance(p);
    if distance < 0.0 {
        height = PLATEAU_HEIGHT;
    } else if distance < CLIFF {
        let fall = 1.0 - smoothstep(0.0, CLIFF, distance);
        height = height.max(PLATEAU_HEIGHT * fall);
    }

    // the Vinchukata: narrow at the tip, wider where it meets the plateau
    let (spur_distance, along) = segment_distance(p, NORTH_WEST, SPUR_TIP);
    let half_width = 9.0 - 7.0 * along;
    if spur_distance < half_width {
        height = height.max(SPUR_HEIGHT);
    } else if spur_distance < half_width + 8.0 {
        let fall = 1.0 - smoothstep(half_width, half_width + 8.0, spur_distance);
        height = height.max(SPUR_HEIGHT * fall);
    }

    // the approach: a stepped ramp from the valley up to the south corner
    let mut nearest = f32::MAX;
    let mut nearest_t = 0.0;
    for pair in 0..PATH.len() - 1 {
        let (distance, t) = segment_distance(p, PATH[pair], PATH[pair + 1]);
        if distance < nearest {
            nearest = distance;
            nearest_t = (pair as f32 + t) / (PATH.len() - 1) as f32;
        }
    }
    let ramp = PLATEAU_HEIGHT * nearest_t;
    if nearest < 5.0 {
        height = height.max(ramp);
    } else if nearest < 9.0 {
        let fall = 1.0 - smoothstep(5.0, 9.0, nearest);
        height = height.max(ramp * fall);
    }

    height
}

/// The plateau top as a mesh: the triangle itself, at plateau height.
fn plateau_cap() -> Mesh {
    let lift = PLATEAU_HEIGHT + 0.06;
    let positions = vec![
        [NORTH_WEST.x, lift, NORTH_WEST.y],
        [EAST.x, lift, EAST.y],
        [SOUTH.x, lift, SOUTH.y],
    ];
    let normals = vec![[0.0, 1.0, 0.0]; 3];
    let uvs = vec![
        [NORTH_WEST.x / 10.0, NORTH_WEST.y / 10.0],
        [EAST.x / 10.0, EAST.y / 10.0],
        [SOUTH.x / 10.0, SOUTH.y / 10.0],
    ];

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(vec![0, 1, 2]));
    mesh
}

/// The terrain mesh: a grid whose vertices take their height from `height_at`.
pub fn terrain_mesh(segments: u32, size: f32) -> Mesh {
    let count = segments + 1;
    let step = size / segments as f32;

    let mut positions = Vec::with_capacity((count * count) as usize);
    let mut normals = Vec::with_capacity((count * count) as usize);
    let mut uvs = Vec::with_capacity((count * count) as usize);

    for j in 0..count {
        for i in 0..count {
            let x = -size * 0.5 + i as f32 * step;
            let z = -size * 0.5 + j as f32 * step;
            positions.push([x, height_at(x, z), z]);

            // the normal from central differences, so the cliffs shade correctly
            let e = 1.0;
            let dx = height_at(x + e, z) - height_at(x - e, z);
            let dz = height_at(x, z + e) - height_at(x, z - e);
            let normal = Vec3::new(-dx, 2.0 * e, -dz).normalize_or_zero();
            normals.push([normal.x, normal.y, normal.z]);

            uvs.push([x / 10.0, z / 10.0]);
        }
    }

    let mut indices = Vec::with_capacity((segments * segments * 6) as usize);
    for j in 0..segments {
        for i in 0..segments {
            let a = j * count + i;
            let b = a + 1;
            let c = a + count;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The fort's outline for the map screens: the plateau rim, the spur, the
/// approach and the gates. Same shape the minimap and the full map draw.
pub fn outline() -> Vec<(f32, f32, f32, f32, u8)> {
    let mut lines = Vec::new();
    let rim = [NORTH_WEST, EAST, SOUTH];
    for pair in 0..3 {
        let a = rim[pair];
        let b = rim[(pair + 1) % 3];
        lines.push((a.x, a.y, b.x, b.y, 2));
    }
    lines.push((NORTH_WEST.x, NORTH_WEST.y, SPUR_TIP.x, SPUR_TIP.y, 1));
    for pair in 0..PATH.len() - 1 {
        lines.push((PATH[pair].x, PATH[pair].y, PATH[pair + 1].x, PATH[pair + 1].y, 0));
    }
    lines
}

/// Points along the approach where the four gates stand, with their heights.
fn gate_positions() -> [(Vec2, f32, &'static str); 4] {
    [
        (Vec2::new(33.0, 178.0), PLATEAU_HEIGHT * 0.20, "Ganesh Darwaja"),
        (Vec2::new(26.0, 158.0), PLATEAU_HEIGHT * 0.42, "Narayan Darwaja"),
        (Vec2::new(20.0, 138.0), PLATEAU_HEIGHT * 0.62, "Hanuman Darwaja"),
        (Vec2::new(12.0, 116.0), PLATEAU_HEIGHT * 0.88, "Maha Darwaja"),
    ]
}

/// Builds the whole fort: terrain, walls, gates, bastions, tanks and trees.
pub fn spawn_lohgad(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    art: &Art,
) {
    let rock_texture = images.add(crate::textures::rock());
    let grass_texture = images.add(crate::textures::grass());

    let rock = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(rock_texture),
        perceptual_roughness: 0.95,
        ..default()
    });
    let grass = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(grass_texture),
        perceptual_roughness: 0.95,
        ..default()
    });
    let stone = materials.add(StandardMaterial {
        base_color: Color::srgb(0.44, 0.42, 0.38),
        perceptual_roughness: 0.9,
        ..default()
    });

    // ---- terrain
    let terrain = meshes.add(terrain_mesh(160, WORLD_HALF * 2.0));
    commands.spawn((
        Mesh3d(terrain),
        MeshMaterial3d(rock),
        Transform::IDENTITY,
    ));

    // ---- the plateau top, grassed.
    //
    // This used to be a 180x130 box, which hung out over the cliff as a floating
    // green slab. It is now the plateau triangle itself, nothing more.
    commands.spawn((
        Mesh3d(meshes.add(plateau_cap())),
        MeshMaterial3d(grass),
        Transform::IDENTITY,
    ));
    let cap = meshes.add(Cuboid::new(1.0, 1.0, 1.0));

    // ---- walls along the plateau rim
    let rim = [NORTH_WEST, EAST, SOUTH];
    for pair in 0..3 {
        let a = rim[pair];
        let b = rim[(pair + 1) % 3];
        wall_run(commands, &cap, &stone, a, b, PLATEAU_HEIGHT, 4.0, 1.2);
    }

    // ---- the Vinchukata: walls along both edges of the spur
    for hand in [-1.0f32, 1.0] {
        let along = SPUR_TIP - NORTH_WEST;
        let normal = Vec2::new(-along.y, along.x).normalize();
        let a = NORTH_WEST + normal * 8.0 * hand;
        let b = SPUR_TIP + normal * 1.5 * hand;
        wall_run(commands, &cap, &stone, a, b, SPUR_HEIGHT, 3.0, 0.9);
    }
    // the round bastion at the tip
    commands.spawn((
        Mesh3d(cap.clone()),
        MeshMaterial3d(stone.clone()),
        Transform::from_xyz(SPUR_TIP.x, SPUR_HEIGHT + 3.0, SPUR_TIP.y)
            .with_scale(Vec3::new(9.0, 6.0, 9.0)),
    ));

    // ---- the four gates, each with a pair of bastions
    for (spot, height, _name) in gate_positions() {
        commands.spawn((
            Mesh3d(cap.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(spot.x, height + 3.0, spot.y)
                .with_scale(Vec3::new(6.0, 6.0, 3.0)),
        ));
        for side in [-1.0f32, 1.0] {
            commands.spawn((
                Mesh3d(cap.clone()),
                MeshMaterial3d(stone.clone()),
                Transform::from_xyz(spot.x + side * 4.5, height + 4.0, spot.y)
                    .with_scale(Vec3::new(3.0, 8.0, 3.0)),
            ));
        }
    }

    // ---- water tanks on the plateau
    for (x, z) in [(60.0, 40.0), (90.0, 60.0), (-20.0, 20.0)] {
        commands.spawn((
            Mesh3d(cap.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(x, PLATEAU_HEIGHT + 0.8, z)
                .with_scale(Vec3::new(5.0, 1.6, 5.0)),
        ));
    }

    // ---- trees on the slopes and the valley
    for i in 0..140 {
        let angle = i as f32 * 2.399_963;
        let radius = 40.0 + (i as f32 * 3.7) % 170.0;
        let x = radius * angle.cos();
        let z = radius * angle.sin();
        if x.abs() > WORLD_HALF - 6.0 || z.abs() > WORLD_HALF - 6.0 {
            continue;
        }
        let ground = height_at(x, z);
        if ground > PLATEAU_HEIGHT * 0.6 {
            continue;
        }
        commands.spawn((
            Mesh3d(art.trunk_mesh.clone()),
            MeshMaterial3d(art.bark.clone()),
            Transform::from_xyz(x, ground + 1.5, z).with_scale(Vec3::new(0.4, 3.0, 0.4)),
        ));
        commands.spawn((
            Mesh3d(art.canopy_mesh.clone()),
            MeshMaterial3d(art.leaves.clone()),
            Transform::from_xyz(x, ground + 4.2, z).with_scale(Vec3::new(3.6, 2.8, 3.6)),
        ));
    }
}

/// A run of wall between two points at a given height.
fn wall_run(
    commands: &mut Commands,
    mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    a: Vec2,
    b: Vec2,
    height: f32,
    wall_height: f32,
    thickness: f32,
) {
    let length = a.distance(b);
    if length < 1.0 {
        return;
    }
    let middle = (a + b) * 0.5;
    let yaw = (b.x - a.x).atan2(b.y - a.y);
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(middle.x, height + wall_height * 0.5, middle.y)
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::new(thickness, wall_height, length)),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plateau_is_flat_and_high() {
        for (x, z) in [(20.0, 40.0), (60.0, 50.0), (0.0, 60.0)] {
            assert!(
                (height_at(x, z) - PLATEAU_HEIGHT).abs() < 0.5,
                "the plateau is not flat at ({x}, {z})"
            );
        }
    }

    #[test]
    fn valley_is_low() {
        for (x, z) in [(-200.0, 200.0), (200.0, -200.0), (-180.0, 60.0)] {
            let h = height_at(x, z);
            assert!(h < 10.0, "the valley floor is {h} m high at ({x}, {z})");
        }
    }

    #[test]
    fn the_cliff_falls_away() {
        // walk east from the plateau's east corner: the ground must drop
        let inside = height_at(100.0, 45.0);
        let outside = height_at(160.0, 45.0);
        assert!(
            inside - outside > 50.0,
            "no cliff: inside {inside} m, outside {outside} m"
        );
    }

    #[test]
    fn the_spur_is_a_narrow_ridge() {
        // on the spur centre line it is high; 40 m off it, it is valley
        let (mx, mz) = ((NORTH_WEST.x + SPUR_TIP.x) * 0.5, (NORTH_WEST.y + SPUR_TIP.y) * 0.5);
        assert!(height_at(mx, mz) > SPUR_HEIGHT - 1.0, "the spur centre is low");
        assert!(
            height_at(mx + 40.0, mz) < 10.0,
            "the spur is not narrow: 40 m off it the ground is still high"
        );
    }

    #[test]
    fn the_approach_ramp_climbs_to_the_plateau() {
        let low = height_at(PATH[0].x, PATH[0].y);
        let high = height_at(PATH[3].x, PATH[3].y);
        assert!(low < 10.0, "the approach starts at {low} m");
        assert!(high > PLATEAU_HEIGHT - 1.0, "the approach ends at {high} m");
    }

    #[test]
    fn the_terrain_mesh_is_well_formed() {
        let mesh = terrain_mesh(16, 400.0);
        let count = mesh.count_vertices();
        assert_eq!(count, 17 * 17, "wrong vertex count");
        let indices = mesh.indices().unwrap();
        assert_eq!(indices.len(), 16 * 16 * 6, "wrong index count");
        for index in indices.iter() {
            assert!(index < count, "index {index} is out of range");
        }
    }
}
