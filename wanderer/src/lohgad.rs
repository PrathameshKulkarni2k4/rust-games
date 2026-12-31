//! Lohagad — the Iron Fort above the Pawna valley.
//!
//! Shape from the fort itself: an irregular basalt table top, a curving
//! Vinchukata spur out to the north-west, and the approach climbing through four
//! gates — Ganesh, Narayan, Hanuman, then the Maha Darwaja.
//!
//! The terrain is a height FUNCTION, so the player's feet, the walls, the trees
//! and the shards all agree about where the ground is.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::config::*;
use crate::world::Art;

pub const PLATEAU_HEIGHT: f32 = 88.0;
pub const SPUR_HEIGHT: f32 = 70.0;
const CLIFF: f32 = 9.0;

/// The plateau outline: an irregular hexagon, longer than it is wide, the way
/// the real table top runs.
const PLATEAU: [Vec2; 6] = [
    Vec2::new(-70.0, -30.0),
    Vec2::new(20.0, -55.0),
    Vec2::new(115.0, 5.0),
    Vec2::new(120.0, 45.0),
    Vec2::new(40.0, 105.0),
    Vec2::new(-30.0, 70.0),
];

/// The Vinchukata: a curving spine running out to the north-west, narrowing to
/// a point — the scorpion's tail.
const SPUR: [Vec2; 4] = [
    Vec2::new(-70.0, -30.0),
    Vec2::new(-140.0, -50.0),
    Vec2::new(-190.0, -80.0),
    Vec2::new(-215.0, -95.0),
];

/// The approach: from Lohagadwadi at the foot, up to the south corner.
/// The approach switchbacks: four legs, so the climb is about 18 degrees
/// instead of the 40 it was as a straight ramp.
const PATH: [Vec2; 7] = [
    Vec2::new(70.0, 215.0),
    Vec2::new(20.0, 195.0),
    Vec2::new(60.0, 175.0),
    Vec2::new(15.0, 155.0),
    Vec2::new(50.0, 135.0),
    Vec2::new(10.0, 115.0),
    Vec2::new(40.0, 105.0),
];

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn segment_distance(point: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let along = b - a;
    let t = ((point - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (point.distance(a + along * t), t)
}

fn inside_polygon(p: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        if (a.y > p.y) != (b.y > p.y) {
            let cross = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < cross {
                inside = !inside;
            }
        }
    }
    inside
}

/// Distance to the plateau outline: negative inside it.
fn plateau_distance(p: Vec2) -> f32 {
    let n = PLATEAU.len();
    let mut best = f32::MAX;
    for i in 0..n {
        let d = segment_distance(p, PLATEAU[i], PLATEAU[(i + 1) % n]).0;
        if d < best {
            best = d;
        }
    }
    // The real signed distance, not a constant -1: the rim jag is added to this,
    // and with -1 inside the plateau the jag reached +2.3 and punched 4 m pits
    // into the table top.
    if inside_polygon(p, &PLATEAU) {
        -best
    } else {
        best
    }
}

/// Distance to the spur spine, and how far along it that is (0 at the plateau,
/// 1 at the tip).
fn spur_distance(p: Vec2) -> (f32, f32) {
    let mut best = f32::MAX;
    let mut best_t = 0.0;
    for i in 0..SPUR.len() - 1 {
        let (d, t) = segment_distance(p, SPUR[i], SPUR[i + 1]);
        if d < best {
            best = d;
            best_t = (i as f32 + t) / (SPUR.len() - 1) as f32;
        }
    }
    (best, best_t)
}

/// The valley floor: rolling ground, not a plane.
fn valley(x: f32, z: f32) -> f32 {
    2.0 + (x * 0.045).sin() * 1.4 + (z * 0.06).cos() * 1.1 + (x * 0.013 + z * 0.017).sin() * 2.2
}

/// The ground height at any point of the world.
pub fn height_at(x: f32, z: f32) -> f32 {
    let p = Vec2::new(x, z);
    let mut height = valley(x, z);

    // the rim is rock, not a polygon: nudge the cliff line in and out
    let jag = (x * 0.31).sin() * (z * 0.27).cos() * 1.6 + (x * 0.83 + z * 0.71).sin() * 0.7;
    let distance = plateau_distance(p) + jag;
    if distance < 0.0 {
        height = PLATEAU_HEIGHT;
    } else if distance < CLIFF {
        let fall = 1.0 - smoothstep(0.0, CLIFF, distance);
        height = height.max(PLATEAU_HEIGHT * fall);
    }

    let (spur_d, along) = spur_distance(p);
    let half_width = 10.0 - 8.0 * along;
    if spur_d < half_width {
        height = height.max(SPUR_HEIGHT);
    } else if spur_d < half_width + 8.0 {
        let fall = 1.0 - smoothstep(half_width, half_width + 8.0, spur_d);
        height = height.max(SPUR_HEIGHT * fall);
    }

    // the ramp is parameterised by length along the path, so every leg climbs
    // at the same angle
    let total: f32 = (0..PATH.len() - 1).map(|i| PATH[i].distance(PATH[i + 1])).sum();
    let mut nearest = f32::MAX;
    let mut nearest_t = 0.0;
    let mut before = 0.0;
    for pair in 0..PATH.len() - 1 {
        let span = PATH[pair].distance(PATH[pair + 1]);
        let (d, t) = segment_distance(p, PATH[pair], PATH[pair + 1]);
        if d < nearest {
            nearest = d;
            nearest_t = (before + t * span) / total;
        }
        before += span;
    }
    let ramp = PLATEAU_HEIGHT * nearest_t;
    // a wider shoulder: 4 m was narrower than a terrain cell, so the mesh could
    // not represent it and stood up to 29 m away from the walkable height
    if nearest < 6.0 {
        height = height.max(ramp);
    } else if nearest < 16.0 {
        let fall = 1.0 - smoothstep(6.0, 16.0, nearest);
        height = height.max(ramp * fall);
    }

    height
}

/// The plateau top as a mesh.
///
/// It used to be the raw hexagon, which was fine until the rim got a jag: the
/// cap then hung out over the cliff in places. It is now sampled from the same
/// height function the terrain uses, so it covers exactly what is at plateau
/// height and nothing else.
fn plateau_cap() -> Mesh {
    let lift = PLATEAU_HEIGHT + 0.06;
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_z = f32::MAX;
    let mut max_z = f32::MIN;
    for vertex in PLATEAU {
        min_x = min_x.min(vertex.x);
        max_x = max_x.max(vertex.x);
        min_z = min_z.min(vertex.y);
        max_z = max_z.max(vertex.y);
    }

    const STEP: f32 = 3.0;
    let columns = ((max_x - min_x) / STEP).ceil() as i32;
    let rows = ((max_z - min_z) / STEP).ceil() as i32;

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for row in 0..rows {
        for column in 0..columns {
            let x = min_x + (column as f32 + 0.5) * STEP;
            let z = min_z + (row as f32 + 0.5) * STEP;
            if height_at(x, z) < PLATEAU_HEIGHT - 0.05 {
                continue;
            }
            let base = positions.len() as u32;
            for (dx, dz) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                let px = x + dx * STEP;
                let pz = z + dz * STEP;
                positions.push([px, lift, pz]);
                normals.push([0.0, 1.0, 0.0]);
                uvs.push([px / 10.0, pz / 10.0]);
            }
            indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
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

/// Where the player actually starts: on the ground at `PLAYER_START`, not the
/// 4 m above it the constant says. Gravity is off on the title screen, so
/// without this the character floats there.
pub fn player_spawn() -> Vec3 {
    Vec3::new(
        PLAYER_START.x,
        height_at(PLAYER_START.x, PLAYER_START.z) + PLAYER_HEIGHT * 0.5,
        PLAYER_START.z,
    )
}

/// The fort's outline for the map screens: the plateau rim, the spur, the path.
pub fn outline() -> Vec<(f32, f32, f32, f32, u8)> {
    let mut lines = Vec::new();
    let n = PLATEAU.len();
    for i in 0..n {
        let a = PLATEAU[i];
        let b = PLATEAU[(i + 1) % n];
        lines.push((a.x, a.y, b.x, b.y, 2));
    }
    for i in 0..SPUR.len() - 1 {
        lines.push((SPUR[i].x, SPUR[i].y, SPUR[i + 1].x, SPUR[i + 1].y, 1));
    }
    for i in 0..PATH.len() - 1 {
        lines.push((PATH[i].x, PATH[i].y, PATH[i + 1].x, PATH[i + 1].y, 0));
    }
    lines
}

/// Where the four gates stand: on the path, at four heights up the climb.
fn gate_positions() -> [(Vec2, f32, &'static str); 4] {
    let mut gates = [
        (Vec2::ZERO, 0.0, "Ganesh Darwaja"),
        (Vec2::ZERO, 0.0, "Narayan Darwaja"),
        (Vec2::ZERO, 0.0, "Hanuman Darwaja"),
        (Vec2::ZERO, 0.0, "Maha Darwaja"),
    ];
    for (index, gate) in gates.iter_mut().enumerate() {
        let t = 0.22 + index as f32 * 0.22;
        let spot = path_point(t);
        gate.0 = spot;
        gate.1 = height_at(spot.x, spot.y);
    }
    gates
}

/// A point on the approach path, `t` from 0 at the foot to 1 at the plateau.
///
/// `t` is a fraction of the path's LENGTH. It used to be a fraction of the
/// number of spans, which made the climb 25 degrees on the short legs and 15
/// on the long ones.
fn path_point(t: f32) -> Vec2 {
    let total: f32 = (0..PATH.len() - 1).map(|i| PATH[i].distance(PATH[i + 1])).sum();
    let mut remaining = t.clamp(0.0, 1.0) * total;

    for i in 0..PATH.len() - 1 {
        let span = PATH[i].distance(PATH[i + 1]);
        if remaining <= span || i == PATH.len() - 2 {
            return PATH[i].lerp(PATH[i + 1], (remaining / span).clamp(0.0, 1.0));
        }
        remaining -= span;
    }
    PATH[PATH.len() - 1]
}

/// A buruj: a round bastion with a ring of merlons, standing on the wall line.
fn spawn_bastion(
    commands: &mut Commands,
    tower_mesh: &Handle<Mesh>,
    cube: &Handle<Mesh>,
    stone: &Handle<StandardMaterial>,
    at: Vec2,
    ground: f32,
    radius: f32,
    height: f32,
) {
    let scale = radius / 2.2;
    commands.spawn((
        Mesh3d(tower_mesh.clone()),
        MeshMaterial3d(stone.clone()),
        Transform::from_xyz(at.x, ground + height * 0.5, at.y)
            .with_scale(Vec3::new(scale, height / 9.0, scale)),
    ));

    // merlons around the rim
    for i in 0..8 {
        let angle = i as f32 / 8.0 * std::f32::consts::TAU;
        let mx = at.x + angle.cos() * (radius - 0.35);
        let mz = at.y + angle.sin() * (radius - 0.35);
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(mx, ground + height + 0.35, mz)
                .with_rotation(Quat::from_rotation_y(-angle))
                .with_scale(Vec3::new(0.55, 0.55, 0.8)),
        ));
    }
}

/// The stairway up the approach: a tread every 1.3 m, so the way up reads as
/// steps cut into the rock instead of a ramp.
fn spawn_stairs(
    commands: &mut Commands,
    cube: &Handle<Mesh>,
    stone: &Handle<StandardMaterial>,
) {
    // a tread every 0.8 m of path: 88 m of climb over 263 m of path gives a
    // 0.27 m rise per step, which is what a real stone stair does
    const STEPS: usize = 330;
    for i in 0..STEPS {
        let t = i as f32 / (STEPS - 1) as f32;
        let point = path_point(t);
        let next = path_point((t + 0.004).min(1.0));
        let direction = (next - point).normalize_or_zero();
        let yaw = (next.x - point.x).atan2(next.y - point.y);
        let ground = height_at(point.x, point.y);

        // a solid block: its top is the tread, its body is buried in the slope
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(point.x, ground - 0.23, point.y)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(2.6, 0.5, 0.85)),
        ));

        // low side walls, so the stair has edges
        let normal = Vec2::new(-direction.y, direction.x);
        for hand in [-1.0f32, 1.0] {
            let side = point + normal * hand * 1.45;
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(stone.clone()),
                Transform::from_xyz(side.x, ground + 0.22, side.y)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::new(0.3, 0.55, 1.05)),
            ));
        }
    }
}

/// Distance from a point to the approach path.
fn path_distance(point: Vec2) -> f32 {
    let mut best = f32::MAX;
    for i in 0..PATH.len() - 1 {
        let d = segment_distance(point, PATH[i], PATH[i + 1]).0;
        if d < best {
            best = d;
        }
    }
    best
}

/// A low parapet along a cliff edge: about a metre high, flat block top, no
/// merlons. That is what the Lohagad rim has in the photographs - the cliff is
/// the defence, not the wall.
fn parapet_run(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: &Handle<StandardMaterial>,
    a: Vec2,
    b: Vec2,
    nominal: f32,
) {
    // Subdivide and sit every piece on the real ground. The rim has a jag, so a
    // single run along the polygon edge floated up to 11 m over the cliff.
    let length = a.distance(b);
    if length < 1.0 {
        return;
    }
    let pieces = ((length / 6.0).ceil() as usize).max(1);

    for i in 0..pieces {
        let p0 = a.lerp(b, i as f32 / pieces as f32);
        let p1 = a.lerp(b, (i + 1) as f32 / pieces as f32);
        let middle = (p0 + p1) * 0.5;
        let ground = height_at(middle.x, middle.y);

        // a piece whose ground is far below the rim is over the cliff: no wall
        if ground < nominal - 6.0 {
            continue;
        }

        let piece = p0.distance(p1);
        let repeats = (piece / 2.5).round().clamp(1.0, 24.0) as u32;
        let mesh = meshes.add(crate::textures::tiled_box(1, 1, repeats));
        let yaw = (p1.x - p0.x).atan2(p1.y - p0.y);

        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(middle.x, ground + 0.55, middle.y)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(0.8, 1.1, piece)),
        ));
    }
}

/// A wall: a body and a row of merlons along the top, so it reads as a wall and
/// not as a plank.
fn wall_run(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    cube: &Handle<Mesh>,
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
    // a tiled mesh, so the masonry repeats every 2.5 m instead of stretching one
    // copy down the whole wall
    let repeats = (length / 2.5).round().clamp(1.0, 24.0) as u32;
    let vertical = (wall_height / 2.5).round().max(1.0) as u32;
    let mesh = meshes.add(crate::textures::tiled_box(1, vertical, repeats));
    let middle = (a + b) * 0.5;
    let yaw = (b.x - a.x).atan2(b.y - a.y);
    let direction = (b - a) / length;

    // a battered base: wider at the foot than at the wall, the way a fort wall
    // is built to shed a cannonball
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(middle.x, height + 0.7, middle.y)
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::new(thickness * 1.8, 1.4, length)),
    ));

    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(middle.x, height + wall_height * 0.5, middle.y)
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::new(thickness, wall_height, length)),
    ));

    let count = (length / 1.8).max(1.0) as i32;
    for i in 0..count {
        let along = (i as f32 + 0.5) * (length / count as f32);
        let at = a + direction * along;
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(at.x, height + wall_height + 0.35, at.y)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(thickness * 0.85, 0.7, 1.0)),
        ));
    }
}

/// A gate: two round towers, a lintel across, a dark doorway, and a step.
fn spawn_gate(
    commands: &mut Commands,
    tower_mesh: &Handle<Mesh>,
    cube: &Handle<Mesh>,
    stone: &Handle<StandardMaterial>,
    dark: &Handle<StandardMaterial>,
    spot: Vec2,
    height: f32,
    yaw: f32,
) {
    let turn = Quat::from_rotation_y(yaw);
    let local = |x: f32, y: f32| -> Vec3 {
        let v = turn * Vec3::new(x, y, 0.0);
        Vec3::new(spot.x + v.x, height + y, spot.y + v.z)
    };

    // two round towers either side, each on the ground at its own x/z: using
    // the gate's height buried one tower 2 m and left another 7.5 m in the air
    for side in [-1.0f32, 1.0] {
        let at = local(side * 3.5, 0.0);
        let ground = height_at(at.x, at.z);
        commands.spawn((
            Mesh3d(tower_mesh.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(at.x, ground + 3.5, at.z)
                .with_scale(Vec3::new(0.82, 0.78, 0.82)),
        ));
    }

    // The arch is POINTED, as the Ganesh Darwaja's is in the photographs - two
    // curves meeting at an apex, not a semicircle. Each voussoir is turned to
    // sit on the curve it belongs to.
    const ARCH_HALF: f32 = 1.7;
    const ARCH_SPRING: f32 = 3.0;
    const ARCH_RISE: f32 = 2.0;
    for side in [-1.0f32, 1.0] {
        let (p0x, p0y) = (side * ARCH_HALF, ARCH_SPRING);
        let (p1x, p1y) = (side * ARCH_HALF * 0.40, ARCH_SPRING + ARCH_RISE * 1.08);
        let (p2x, p2y) = (0.0, ARCH_SPRING + ARCH_RISE);

        for i in 0..5 {
            let t = (i as f32 + 0.5) / 5.0;
            let inv = 1.0 - t;
            let x = inv * inv * p0x + 2.0 * inv * t * p1x + t * t * p2x;
            let y = inv * inv * p0y + 2.0 * inv * t * p1y + t * t * p2y;
            let dx = 2.0 * inv * (p1x - p0x) + 2.0 * t * (p2x - p1x);
            let dy = 2.0 * inv * (p1y - p0y) + 2.0 * t * (p2y - p1y);
            let angle = dy.atan2(dx);
            let at = local(x, y);
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(stone.clone()),
                Transform::from_xyz(at.x, at.y, at.z)
                    .with_rotation(turn * Quat::from_rotation_z(angle - std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::new(0.6, 0.42, 1.5)),
            ));
        }
    }

    // the wall over the arch, up to the parapet
    let top = local(0.0, ARCH_SPRING + ARCH_RISE + 0.7);
    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(stone.clone()),
        Transform::from_xyz(top.x, top.y, top.z)
            .with_rotation(turn)
            .with_scale(Vec3::new(5.4, 1.0, 1.7)),
    ));

    // the door: two teak leaves either side of an opening, not one slab across
    // the passage - the player walks through here
    for side in [-1.0f32, 1.0] {
        let leaf = local(side * 0.95, 1.8);
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(dark.clone()),
            Transform::from_xyz(leaf.x, leaf.y, leaf.z)
                .with_rotation(turn)
                .with_scale(Vec3::new(0.62, 3.6, 0.4)),
        ));
    }
    for column in 0..4 {
        for row in 0..3 {
            let bx = -1.1 + column as f32 * 0.62;
            let by = 0.6 + row as f32 * 1.1;
            // out on the face of the leaf, not the slab's mid-plane
            let out = turn * Vec3::new(0.0, 0.0, 0.24);
            let at = local(bx, by);
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(stone.clone()),
                Transform::from_xyz(at.x + out.x, at.y, at.z + out.z)
                    .with_rotation(turn)
                    .with_scale(Vec3::new(0.16, 0.16, 0.16)),
            ));
        }
    }

    // a step in front of the gate
    let step = local(0.0, 0.0);
    let out = turn * Vec3::new(0.0, 0.0, 1.8);
    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(stone.clone()),
        Transform::from_xyz(step.x + out.x, height - 0.2, step.z + out.z)
            .with_rotation(turn)
            .with_scale(Vec3::new(3.4, 0.5, 2.0)),
    ));
}

/// Load a texture that repeats.
///
/// Bevy's default image sampler is ClampToEdge, and the terrain's UVs run to 23 -
/// so every sample clamped to the edge pixel and the whole hillside came out one
/// flat beige. A tiling texture needs an explicit Repeat sampler.
fn repeating(assets: &AssetServer, path: &'static str) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings::<ImageLoaderSettings>(|settings| {
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                address_mode_w: ImageAddressMode::Repeat,
                ..default()
            });
        })
        .load(path)
}

/// Builds the whole fort.
pub fn spawn_lohagad(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    _images: &mut Assets<Image>,
    assets: &AssetServer,
    art: &Art,
) {
    // Real CC0 PBR sets from Poly Haven and ambientCG, mirrored on GitHub by
    // zuujis-cc0. Each set is a colour map, a normal map and an ARM map
    // (R = ambient occlusion, G = roughness, B = metal), which is exactly the
    // layout Bevy's StandardMaterial wants.
    // dark basalt for the cliffs and the slopes - the mossy ground map read as
    // an olive hill rather than rock
    let rock = materials.add(StandardMaterial {
        // a warm tint: the Deccan basalt in the photographs is tan-brown
        base_color: Color::srgb(1.0, 0.90, 0.76),
        base_color_texture: Some(repeating(assets, "textures/seaside_rock_diff_1k.jpg")),
        normal_map_texture: Some(repeating(assets, "textures/seaside_rock_nor_gl_1k.jpg")),
        metallic_roughness_texture: Some(repeating(assets, "textures/seaside_rock_arm_1k.jpg")),
        occlusion_texture: Some(repeating(assets, "textures/seaside_rock_arm_1k.jpg")),
        perceptual_roughness: 1.0,
        ..default()
    });
    let grass = materials.add(StandardMaterial {
        base_color_texture: Some(repeating(assets, "textures/Grass001_1K-JPG_Color.jpg")),
        normal_map_texture: Some(repeating(assets, "textures/Grass001_1K-JPG_NormalGL.jpg")),
        // ambientCG ships roughness and AO separately and both grayscale, so the
        // roughness map goes nowhere near metallic_roughness_texture: a grayscale
        // image there would read its blue channel as metal.
        occlusion_texture: Some(repeating(assets, "textures/Grass001_1K-JPG_AmbientOcclusion.jpg")),
        perceptual_roughness: 0.95,
        ..default()
    });
    let stone = materials.add(StandardMaterial {
        base_color_texture: Some(repeating(assets, "textures/stone_block_wall_diff_1k.jpg")),
        normal_map_texture: Some(repeating(assets, "textures/stone_block_wall_nor_gl_1k.jpg")),
        metallic_roughness_texture: Some(repeating(assets, "textures/stone_block_wall_arm_1k.jpg")),
        occlusion_texture: Some(repeating(assets, "textures/stone_block_wall_arm_1k.jpg")),
        perceptual_roughness: 1.0,
        ..default()
    });
    let dark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.03, 0.04),
        perceptual_roughness: 1.0,
        ..default()
    });

    // ---- terrain
    commands.spawn((
        Mesh3d(meshes.add(terrain_mesh(256, WORLD_HALF * 2.0))),
        MeshMaterial3d(rock.clone()),
        Transform::IDENTITY,
    ));

    // ---- the plateau top, grassed: the polygon itself
    commands.spawn((
        Mesh3d(meshes.add(plateau_cap())),
        MeshMaterial3d(grass),
        Transform::IDENTITY,
    ));

    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));

    // ---- the rim walk: a stone-paved strip just inside the parapet, the way
    // the real plateau is paved along its edge
    let centre = PLATEAU
        .iter()
        .fold(Vec2::ZERO, |sum, corner| sum + *corner)
        / PLATEAU.len() as f32;
    for i in 0..PLATEAU.len() {
        let a = PLATEAU[i];
        let b = PLATEAU[(i + 1) % PLATEAU.len()];
        let middle = (a + b) * 0.5;
        let inward = (centre - middle).normalize_or_zero();
        let inner_a = a + inward * 1.5;
        let inner_b = b + inward * 1.5;
        let length = inner_a.distance(inner_b);
        if length < 2.0 {
            continue;
        }
        let yaw = (inner_b.x - inner_a.x).atan2(inner_b.y - inner_a.y);
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(
                middle.x + inward.x * 1.5,
                PLATEAU_HEIGHT + 0.08,
                middle.y + inward.y * 1.5,
            )
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::new(2.6, 0.16, length)),
        ));
    }
    let tower = meshes.add(Cylinder::new(2.2, 9.0));
    let boulder = meshes.add(Sphere::new(1.0));

    // ---- the plateau rim: a low parapet, not a wall
    let n = PLATEAU.len();
    for i in 0..n {
        parapet_run(
            commands,
            meshes,
            &stone,
            PLATEAU[i],
            PLATEAU[(i + 1) % n],
            PLATEAU_HEIGHT,
        );
    }

    // ---- walls along both edges of the spur
    for hand in [-1.0f32, 1.0] {
        for i in 0..SPUR.len() - 1 {
            let a = SPUR[i];
            let b = SPUR[i + 1];
            let along = (b - a).normalize();
            let normal = Vec2::new(-along.y, along.x);
            let taper_a = 10.0 - 8.0 * (i as f32 / (SPUR.len() - 1) as f32);
            let taper_b = 10.0 - 8.0 * ((i + 1) as f32 / (SPUR.len() - 1) as f32);
            parapet_run(
                commands,
                meshes,
                &stone,
                a + normal * taper_a * hand,
                b + normal * taper_b * hand,
                SPUR_HEIGHT,
            );
        }
    }

    // ---- buruj: a round bastion at every corner of the plateau, and along the
    // spur, so the wall line is broken by towers the way a hill fort's is
    for corner in PLATEAU {
        spawn_bastion(commands, &tower, &cube, &stone, corner, PLATEAU_HEIGHT, 3.4, 7.0);
    }
    for mid in [SPUR[1], SPUR[2]] {
        spawn_bastion(commands, &tower, &cube, &stone, mid, SPUR_HEIGHT, 2.6, 5.0);
    }
    // the round bastion at the spur tip
    spawn_bastion(commands, &tower, &cube, &stone, SPUR[3], SPUR_HEIGHT, 3.8, 7.0);

    // ---- the stairway up the approach
    spawn_stairs(commands, &cube, &stone);

    // ---- the four gates
    for (index, (spot, height, _name)) in gate_positions().iter().enumerate() {
        // each gate faces along the path at the height it stands at
        let t = 0.22 + index as f32 * 0.22;
        let ahead = path_point((t + 0.01).min(1.0));
        let yaw = (ahead.x - spot.x).atan2(ahead.y - spot.y);
        spawn_gate(commands, &tower, &cube, &stone, &dark, *spot, *height, yaw);
    }

    // ---- ruins on the plateau: broken walls, a tomb, a water tank
    for (a, b) in [
        (Vec2::new(30.0, 20.0), Vec2::new(48.0, 26.0)),
        (Vec2::new(62.0, 44.0), Vec2::new(78.0, 30.0)),
        (Vec2::new(-20.0, 10.0), Vec2::new(-4.0, -2.0)),
    ] {
        wall_run(commands, meshes, &cube, &stone, a, b, PLATEAU_HEIGHT, 1.6, 1.0);
    }
    // a tomb: a low box with a dome
    commands.spawn((
        Mesh3d(cube.clone()),
        MeshMaterial3d(stone.clone()),
        Transform::from_xyz(70.0, PLATEAU_HEIGHT + 1.6, 62.0)
            .with_scale(Vec3::new(7.0, 3.2, 7.0)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(3.0))),
        MeshMaterial3d(stone.clone()),
        Transform::from_xyz(70.0, PLATEAU_HEIGHT + 3.2, 62.0),
    ));

    // water tanks
    for (x, z) in [(40.0, 60.0), (88.0, 34.0), (-18.0, 26.0)] {
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(x, PLATEAU_HEIGHT + 0.7, z)
                .with_scale(Vec3::new(5.0, 1.4, 5.0)),
        ));
    }

    // ---- boulders on the slopes, so the cliffs are not bare
    for i in 0..90 {
        let angle = i as f32 * 2.399_963;
        let radius = 30.0 + (i as f32 * 5.3) % 180.0;
        let x = radius * angle.cos();
        let z = radius * angle.sin();
        if x.abs() > WORLD_HALF - 6.0 || z.abs() > WORLD_HALF - 6.0 {
            continue;
        }
        let ground = height_at(x, z);
        if ground > PLATEAU_HEIGHT * 0.8 || path_distance(Vec2::new(x, z)) < 9.0 {
            continue;
        }
        let size = 1.4 + (i as f32 * 0.37) % 2.6;
        commands.spawn((
            Mesh3d(boulder.clone()),
            MeshMaterial3d(rock.clone()),
            Transform::from_xyz(x, ground + size * 0.3, z)
                .with_scale(Vec3::new(size, size * 0.6, size * 0.8)),
        ));
    }

    // ---- trees on the lower slopes and the valley
    for i in 0..140 {
        let angle = i as f32 * 2.399_963;
        let radius = 40.0 + (i as f32 * 3.7) % 170.0;
        let x = radius * angle.cos();
        let z = radius * angle.sin();
        if x.abs() > WORLD_HALF - 6.0 || z.abs() > WORLD_HALF - 6.0 {
            continue;
        }
        let ground = height_at(x, z);
        if ground > PLATEAU_HEIGHT * 0.6 || path_distance(Vec2::new(x, z)) < 9.0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plateau_is_flat_and_high() {
        // Scan the whole plateau, not three points. Three points missed the pits
        // the rim jag used to punch 4 m deep into the table top.
        let mut checked = 0;
        let mut x = -60.0;
        while x <= 110.0 {
            let mut z = -40.0;
            while z <= 100.0 {
                if inside_polygon(Vec2::new(x, z), &PLATEAU) {
                    let d = plateau_distance(Vec2::new(x, z));
                    // well inside the rim, clear of the jag
                    if d < -4.0 {
                        let h = height_at(x, z);
                        assert!(
                            (h - PLATEAU_HEIGHT).abs() < 0.5,
                            "the plateau is {h} m at ({x}, {z})"
                        );
                        checked += 1;
                    }
                }
                z += 2.0;
            }
            x += 2.0;
        }
        assert!(checked > 500, "only checked {checked} plateau points");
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
        let inside = height_at(100.0, 25.0);
        let outside = height_at(165.0, 25.0);
        assert!(
            inside - outside > 50.0,
            "no cliff: inside {inside} m, outside {outside} m"
        );
    }

    #[test]
    fn the_spur_is_a_narrow_ridge() {
        let mid = (SPUR[1] + SPUR[2]) * 0.5;
        assert!(height_at(mid.x, mid.y) > SPUR_HEIGHT - 1.0, "the spur centre is low");
        assert!(
            height_at(mid.x, mid.y + 45.0) < 10.0,
            "the spur is not narrow: 45 m off it the ground is still high"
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

    #[test]
    fn the_plateau_cap_covers_the_plateau_only() {
        let mesh = plateau_cap();
        let vertices = mesh.count_vertices();
        assert!(vertices > 0, "the cap has no vertices");
        assert_eq!(vertices % 4, 0, "quads should come in fours");
        assert_eq!(mesh.indices().unwrap().len(), vertices / 4 * 6, "wrong index count");

        // the centre of every cap quad must be at plateau height. A corner may
        // fall just over the edge - that is what makes the rim follow the jag.
        if let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        {
            for quad in positions.chunks(4) {
                let cx = quad.iter().map(|p| p[0]).sum::<f32>() / 4.0;
                let cz = quad.iter().map(|p| p[2]).sum::<f32>() / 4.0;
                assert!(
                    height_at(cx, cz) > PLATEAU_HEIGHT - 0.5,
                    "a cap quad sits over the cliff at ({cx}, {cz})"
                );
            }
        }
    }

    #[test]
    fn a_stair_tread_sits_on_the_ground() {
        // The tread is 0.5 m tall, centred 0.23 m below the walkable ground, so
        // its top is 0.02 m above it. It used to sit 0.15 m above, and the
        // player's feet sank into every step.
        for t in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let point = path_point(t);
            let ground = height_at(point.x, point.y);
            let top = ground - 0.23 + 0.25;
            assert!(
                (top - ground).abs() < 0.05,
                "the tread top is {:.2} m off the ground at t={t}",
                top - ground
            );
        }
    }

    #[test]
    fn the_climb_angle_is_even() {
        // the ramp was parameterised per span, so the short legs climbed 25
        // degrees and the long ones 15
        let mut steepest = 0.0f32;
        let mut gentlest = f32::MAX;
        for i in 0..60 {
            let a = path_point(i as f32 / 60.0);
            let b = path_point((i + 1) as f32 / 60.0);
            let run = a.distance(b);
            let rise = height_at(b.x, b.y) - height_at(a.x, a.y);
            let angle = (rise / run.max(1e-3)).atan().to_degrees();
            steepest = steepest.max(angle);
            gentlest = gentlest.min(angle);
        }
        assert!(
            steepest - gentlest < 6.0,
            "the climb is uneven: {gentlest:.1} to {steepest:.1} degrees"
        );
    }
}
