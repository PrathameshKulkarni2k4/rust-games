//! Procedural textures, generated at startup.
//!
//! Flat colour is what makes a low-poly city look like a model, however many
//! boxes you add. These are three 256x256 images made in code - no asset files -
//! for plaster, brick and asphalt.
//!
//! The tiling problem is the real one: a box mesh has UVs from 0 to 1, so a 30 m
//! wall would get one stretched copy of the texture. `tiled_box` rewrites the UVs
//! per face to repeat at roughly one tile per `tile` metres, and callers quantise
//! the repeat counts so that a handful of shared meshes still batch.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Size of one texture, in pixels. Power of two, and small enough to generate in
/// a few milliseconds.
pub const SIZE: u32 = 256;

/// A cheap deterministic hash: no dependencies, no random state to thread.
fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut n = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n = n ^ (n >> 16);
    (n & 0xFFFF) as f32 / 65535.0
}

/// Smooth value noise: bilinear blend of the hash at four corners.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let fx = x - xi;
    let fy = y - yi;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);

    let (xi, yi) = (xi as u32, yi as u32);
    let a = hash(xi, yi, seed);
    let b = hash(xi + 1, yi, seed);
    let c = hash(xi, yi + 1, seed);
    let d = hash(xi + 1, yi + 1, seed);

    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sy
}

fn image_from(pixels: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

/// Weathered plaster: pale, mottled, with vertical rain streaks and a dirt band
/// at the bottom. This is the commonest wall in the peth.
pub fn plaster() -> Image {
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (fx, fy) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);

            // mottling at two scales
            let coarse = noise(fx * 6.0, fy * 6.0, 1);
            let fine = noise(fx * 24.0, fy * 24.0, 2);
            let mut tone = 0.80 + coarse * 0.10 + fine * 0.06;

            // vertical streaks: stretched noise, darker where it runs
            let streak = noise(fx * 30.0, fy * 3.0, 3);
            if streak > 0.62 {
                tone -= (streak - 0.62) * 0.55;
            }

            // dirt rising from the ground
            if fy > 0.82 {
                tone -= (fy - 0.82) * 1.6;
            }

            let tone = tone.clamp(0.0, 1.0);
            // slightly warm, so it reads as plaster rather than concrete
            pixels.extend_from_slice(&[
                (tone * 1.00 * 255.0) as u8,
                (tone * 0.97 * 255.0) as u8,
                (tone * 0.90 * 255.0) as u8,
                255,
            ]);
        }
    }
    image_from(pixels)
}

/// Brick: courses with mortar joints and per-brick colour variation.
pub fn brick() -> Image {
    const ROWS: u32 = 16;
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let row = y * ROWS / SIZE;
            // every other course is offset by half a brick
            let offset = if row % 2 == 0 { 0 } else { SIZE / 16 };
            let brick_width = SIZE / 8;
            let column = (x + offset) % SIZE / brick_width;

            let in_row = y % (SIZE / ROWS);
            let in_column = (x + offset) % brick_width;
            let mortar = in_row < 2 || in_column < 2;

            let tone = if mortar {
                0.62
            } else {
                // each brick its own colour
                0.42 + hash(column, row, 7) * 0.16 + noise(x as f32 / 40.0, y as f32 / 40.0, 5) * 0.08
            };

            pixels.extend_from_slice(&[
                (tone * 1.00 * 255.0) as u8,
                (tone * 0.55 * 255.0) as u8,
                (tone * 0.42 * 255.0) as u8,
                255,
            ]);
        }
    }
    image_from(pixels)
}

/// Asphalt: dark, speckled, with patches that are slightly lighter where it has
/// worn through.
pub fn asphalt() -> Image {
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (fx, fy) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            let grain = noise(fx * 90.0, fy * 90.0, 11);
            let patch = noise(fx * 5.0, fy * 5.0, 12);
            let mut tone = 0.16 + grain * 0.06;
            if patch > 0.6 {
                tone += (patch - 0.6) * 0.22;
            }
            let tone = tone.clamp(0.0, 1.0);
            pixels.extend_from_slice(&[
                (tone * 255.0) as u8,
                (tone * 255.0) as u8,
                (tone * 1.05 * 255.0) as u8,
                255,
            ]);
        }
    }
    image_from(pixels)
}

/// A unit cube whose UVs repeat a whole number of times per face.
///
/// `ru`, `rv`, `rd` are the repeats along each axis. Callers quantise them so a
/// few dozen meshes are shared across 1772 buildings - one mesh per building
/// would break batching and cost more than the texture gains.
pub fn tiled_box(ru: u32, rv: u32, rd: u32) -> Mesh {
    use bevy::mesh::VertexAttributeValues;

    let mut mesh = Mesh::from(Cuboid::new(1.0, 1.0, 1.0));

    let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(values)) => values.clone(),
        _ => return mesh,
    };

    if let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        for (uv, normal) in uvs.iter_mut().zip(normals.iter()) {
            let (su, sv) = if normal[1].abs() > 0.5 {
                (ru, rd)
            } else if normal[0].abs() > 0.5 {
                (rd, rv)
            } else {
                (ru, rv)
            };
            uv[0] *= su as f32;
            uv[1] *= sv as f32;
        }
    }

    mesh
}


/// A normal map derived from a height function.
///
/// Surface imperfections are what stop a wall reading as plastic: the same noise
/// that mottles the plaster also bumps it. Heights are central-differenced into a
/// tangent-space normal, packed into RGB.
fn normal_map(height: impl Fn(f32, f32) -> f32) -> Image {
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let step = 1.0 / SIZE as f32;

    for y in 0..SIZE {
        for x in 0..SIZE {
            let (fx, fy) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            let left = height(fx - step, fy);
            let right = height(fx + step, fy);
            let down = height(fx, fy - step);
            let up = height(fx, fy + step);

            // the slope, scaled: a stronger scale means a bumpier wall
            let scale = 6.0;
            let dx = (right - left) * scale;
            let dy = (up - down) * scale;
            let length = (dx * dx + dy * dy + 1.0).sqrt();
            let nx = -dx / length;
            let ny = -dy / length;
            let nz = 1.0 / length;

            pixels.extend_from_slice(&[
                ((nx * 0.5 + 0.5) * 255.0) as u8,
                ((ny * 0.5 + 0.5) * 255.0) as u8,
                ((nz * 0.5 + 0.5) * 255.0) as u8,
                255,
            ]);
        }
    }

    Image::new(
        Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        TextureDimension::D2,
        pixels,
        // linear, not sRGB: a normal map is data, not colour
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

/// Plaster bumps: the same mottling and streaks as the colour map, as height.
pub fn plaster_normal() -> Image {
    normal_map(|fx, fy| {
        let coarse = noise(fx * 6.0, fy * 6.0, 1);
        let fine = noise(fx * 24.0, fy * 24.0, 2);
        let streak = noise(fx * 30.0, fy * 3.0, 3);
        coarse * 0.5 + fine * 0.35 + streak * 0.15
    })
}

/// Brick bumps: each brick stands proud, the mortar is recessed.
pub fn brick_normal() -> Image {
    normal_map(|fx, fy| {
        let row = (fy * 16.0).floor();
        let offset = if (row as u32) % 2 == 0 { 0.0 } else { 0.5 };
        let column = ((fx * 8.0) + offset).fract();
        let in_row = (fy * 16.0).fract();
        // mortar lines sit low
        if in_row < 0.12 || column < 0.06 {
            0.0
        } else {
            1.0
        }
    })
}


/// Rock: the basalt of the Sahyadri, dark and layered, with cracks.
pub fn rock() -> Image {
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (fx, fy) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            let coarse = noise(fx * 5.0, fy * 5.0, 21);
            let fine = noise(fx * 40.0, fy * 40.0, 22);
            // horizontal layering, the way basalt breaks
            let layer = (fy * 14.0 + noise(fx * 3.0, fy * 3.0, 23) * 2.0).sin() * 0.5 + 0.5;
            let crack = noise(fx * 9.0, fy * 9.0, 24);
            let mut tone = 0.22 + coarse * 0.12 + fine * 0.05 + layer * 0.06;
            if crack > 0.72 {
                tone -= (crack - 0.72) * 0.9;
            }
            let tone = tone.clamp(0.0, 1.0);
            pixels.extend_from_slice(&[
                (tone * 1.02 * 255.0) as u8,
                (tone * 0.98 * 255.0) as u8,
                (tone * 0.88 * 255.0) as u8,
                255,
            ]);
        }
    }
    image_from(pixels)
}

/// Grass on the table top: dry green with patches, not a flat green.
pub fn grass() -> Image {
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (fx, fy) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            let patch = noise(fx * 4.0, fy * 4.0, 31);
            let blade = noise(fx * 60.0, fy * 60.0, 32);
            let dry = noise(fx * 11.0, fy * 11.0, 33);
            let tone = 0.34 + patch * 0.16 + blade * 0.10;
            // dry straw-coloured patches
            let straw = (dry - 0.55).max(0.0) * 0.8;
            pixels.extend_from_slice(&[
                ((tone + straw) * 1.05 * 255.0) as u8,
                ((tone + straw * 0.9) * 255.0) as u8,
                ((tone * 0.72) * 255.0) as u8,
                255,
            ]);
        }
    }
    image_from(pixels)
}


/// Masonry: irregular stone blocks with dark mortar joints, the way a fort wall
/// is actually built. Courses are offset and the blocks vary in size.
pub fn stone_blocks() -> Image {
    const ROWS: u32 = 10;
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let row = y * ROWS / SIZE;
            let offset = if row % 2 == 0 { 0 } else { SIZE / 14 };
            let block_width = SIZE / 5;
            let column = ((x + offset) % SIZE) / block_width;

            let in_row = y % (SIZE / ROWS);
            let in_column = (x + offset) % block_width;
            let mortar = in_row < 3 || in_column < 3;

            let tone = if mortar {
                0.16
            } else {
                let block = hash(column, row, 41);
                0.34 + block * 0.22 + noise(x as f32 / 30.0, y as f32 / 30.0, 42) * 0.10
            };
            let tone = tone.clamp(0.0, 1.0);
            pixels.extend_from_slice(&[
                (tone * 1.02 * 255.0) as u8,
                (tone * 0.99 * 255.0) as u8,
                (tone * 0.92 * 255.0) as u8,
                255,
            ]);
        }
    }
    image_from(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_stays_in_range() {
        for i in 0..500 {
            let value = noise(i as f32 * 0.37, i as f32 * 0.11, 3);
            assert!((0.0..=1.0).contains(&value), "noise returned {value}");
        }
    }

    #[test]
    fn normal_maps_are_valid_normals() {
        for (name, image) in [("plaster", plaster_normal()), ("brick", brick_normal())] {
            let data = image.data.as_ref().unwrap();
            for pixel in data.chunks(4).step_by(997) {
                let x = pixel[0] as f32 / 255.0 * 2.0 - 1.0;
                let y = pixel[1] as f32 / 255.0 * 2.0 - 1.0;
                let z = pixel[2] as f32 / 255.0 * 2.0 - 1.0;
                let length = (x * x + y * y + z * z).sqrt();
                assert!((0.9..1.1).contains(&length), "{name} normal has length {length}");
                assert!(z > 0.0, "{name} normal points into the wall");
            }
        }
    }

    #[test]
    fn textures_are_the_right_size() {
        for image in [plaster(), brick(), asphalt()] {
            assert_eq!(image.data.as_ref().unwrap().len(), (SIZE * SIZE * 4) as usize);
        }
    }

    /// The textures must not be flat: a single-colour image is no better than
    /// the flat colour it replaced.
    #[test]
    fn textures_have_variation() {
        for (name, image) in [("plaster", plaster()), ("brick", brick()), ("asphalt", asphalt())] {
            let data = image.data.as_ref().unwrap();
            let reds: Vec<u8> = data.chunks(4).map(|p| p[0]).collect();
            let min = *reds.iter().min().unwrap();
            let max = *reds.iter().max().unwrap();
            assert!(
                max - min > 30,
                "{name} varies by only {} - it is effectively flat",
                max - min
            );
        }
    }
}
