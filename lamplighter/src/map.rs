//! The cellar itself: generation, line of sight, light, and the shadow's
//! pathfinding.

use std::collections::VecDeque;

use bevy::prelude::*;

use crate::config::*;
use crate::game::{Run, Shadow, ShadowKind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Wall,
    Floor,
    Stairs,
}

#[derive(Resource)]
pub struct Map {
    pub w: i32,
    pub h: i32,
    pub tiles: Vec<Tile>,
    pub lit: Vec<bool>,
    pub seen: Vec<bool>,
}

impl Map {
    pub fn idx(&self, p: IVec2) -> usize {
        (p.y * self.w + p.x) as usize
    }

    pub fn in_bounds(&self, p: IVec2) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.w && p.y < self.h
    }

    pub fn at(&self, p: IVec2) -> Tile {
        if self.in_bounds(p) {
            self.tiles[self.idx(p)]
        } else {
            Tile::Wall
        }
    }
}

/// Deterministic generator: same seed, same cellar, no `rand` crate.
pub struct Rng(u64);

impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / 16_777_216.0
    }

    pub fn range(&mut self, low: i32, high: i32) -> i32 {
        if high <= low {
            return low;
        }
        low + (self.next() * (high - low) as f32) as i32
    }
}

pub fn world_of(p: IVec2, w: i32, h: i32) -> Vec2 {
    Vec2::new(
        (p.x as f32 - (w as f32 - 1.0) / 2.0) * TILE,
        ((h as f32 - 1.0) / 2.0 - p.y as f32) * TILE,
    )
}

/// Generate a cellar and fill in where everything starts.
pub fn build(seed: u64, depth: u32) -> (Map, Run) {
    let mut rng = Rng(seed);
    let count = (MAP_W * MAP_H) as usize;
    let mut tiles = vec![Tile::Wall; count];
    let mut rooms: Vec<(i32, i32, i32, i32)> = Vec::new();

    let carve = |tiles: &mut Vec<Tile>, x: i32, y: i32| {
        if x > 0 && y > 0 && x < MAP_W - 1 && y < MAP_H - 1 {
            tiles[(y * MAP_W + x) as usize] = Tile::Floor;
        }
    };

    for _ in 0..ROOM_COUNT {
        let w = rng.range(5, 11);
        let h = rng.range(4, 8);
        let x = rng.range(1, MAP_W - w - 1);
        let y = rng.range(1, MAP_H - h - 1);

        for yy in y..(y + h) {
            for xx in x..(x + w) {
                carve(&mut tiles, xx, yy);
            }
        }
        rooms.push((x, y, w, h));
    }

    // L-shaped corridors between consecutive room centres, so the cellar is
    // always connected no matter where the rooms landed.
    for i in 1..rooms.len() {
        let (ax, ay) = (
            rooms[i - 1].0 + rooms[i - 1].2 / 2,
            rooms[i - 1].1 + rooms[i - 1].3 / 2,
        );
        let (bx, by) = (rooms[i].0 + rooms[i].2 / 2, rooms[i].1 + rooms[i].3 / 2);

        for x in ax.min(bx)..=ax.max(bx) {
            carve(&mut tiles, x, ay);
        }
        for y in ay.min(by)..=ay.max(by) {
            carve(&mut tiles, bx, y);
        }
    }

    let centre =
        |room: &(i32, i32, i32, i32)| IVec2::new(room.0 + room.2 / 2, room.1 + room.3 / 2);

    let player = centre(&rooms[0]);
    let stairs = centre(&rooms[rooms.len() - 1]);
    let relic_at = centre(&rooms[rooms.len() / 2]);
    tiles[(stairs.y * MAP_W + stairs.x) as usize] = Tile::Stairs;

    // rooms ordered by how far they are from you, so shadows start far away
    let mut order: Vec<usize> = (0..rooms.len()).collect();
    order.sort_by_key(|i| -((centre(&rooms[*i]) - player).abs().element_sum()));

    let mut jars = Vec::new();
    for index in [1usize, 2, 3] {
        if index < rooms.len() && jars.len() < MAX_JARS {
            jars.push(centre(&rooms[index]));
        }
    }

    let map = Map {
        w: MAP_W,
        h: MAP_H,
        tiles,
        lit: vec![false; count],
        seen: vec![false; count],
    };

    let mut run = Run::fresh(seed, depth);
    run.player = player;
    run.relic_at = relic_at;
    run.jars_taken = vec![false; jars.len()];
    run.jars = jars;
    run.jar_value = vec![OIL_PER_JAR; run.jars.len()];

    // every third cellar hides a vault: one cache, worth far more than a jar
    if depth % VAULT_EVERY == VAULT_EVERY - 1 {
        let room = order[order.len() - 1];
        run.jars.push(centre(&rooms[room]));
        run.jars_taken.push(false);
        run.jar_value.push(VAULT_OIL);
        run.has_vault = true;

        // the vault is guarded
        run.shadows.push(Shadow {
            pos: centre(&rooms[room]),
            kind: ShadowKind::Hunter,
            hp: ShadowKind::Hunter.hp(),
        });
    }

    // one shadow at depth 0, more as you go deeper, and the mix cycles
    let count = (1 + depth as usize).min(MAX_SHADOWS);
    for slot in 0..count {
        let room = order[slot.min(order.len() - 1)];
        let kind = match (depth as usize + slot) % 4 {
            0 => ShadowKind::Stalker,
            1 => ShadowKind::Brute,
            2 => ShadowKind::Swarm,
            _ => ShadowKind::Hunter,
        };
        run.shadows.push(Shadow {
            pos: centre(&rooms[room]),
            kind,
            hp: kind.hp(),
        });
    }

    (map, run)
}

pub fn radius_for(oil: i32) -> i32 {
    if oil > 40 {
        3
    } else if oil > 20 {
        2
    } else {
        1
    }
}

pub fn line_of_sight(map: &Map, a: IVec2, b: IVec2) -> bool {
    let mut x = a.x;
    let mut y = a.y;
    let dx = (b.x - a.x).abs();
    let dy = -(b.y - a.y).abs();
    let sx = if a.x < b.x { 1 } else { -1 };
    let sy = if a.y < b.y { 1 } else { -1 };
    let mut err = dx + dy;

    loop {
        if x == b.x && y == b.y {
            return true;
        }
        let here = IVec2::new(x, y);
        if here != a && map.at(here) == Tile::Wall {
            return false;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Rebuild light from the hand lamp and every planted lamp, and remember
/// everything that has ever been seen — that is the fog of war.
pub fn recompute_light(map: &mut Map, run: &Run) {
    let count = map.tiles.len();
    let mut lit = vec![false; count];
    let mut seen = map.seen.clone();

    let mut sources: Vec<(IVec2, i32)> = vec![(run.player, radius_for(run.oil))];
    for lamp in run.lamps.iter() {
        sources.push((lamp.pos, lamp.radius));
    }

    for (centre, radius) in sources {
        for y in (centre.y - radius)..=(centre.y + radius) {
            for x in (centre.x - radius)..=(centre.x + radius) {
                let p = IVec2::new(x, y);
                if !map.in_bounds(p) {
                    continue;
                }
                if (p.x - centre.x).abs().max((p.y - centre.y).abs()) > radius {
                    continue;
                }
                if !line_of_sight(map, centre, p) {
                    continue;
                }
                let index = map.idx(p);
                seen[index] = true;
                if map.tiles[index] != Tile::Wall {
                    lit[index] = true;
                }
            }
        }
    }

    map.lit = lit;
    map.seen = seen;
}

/// Breadth-first search over tiles the shadow is willing to stand on.
/// Lit tiles are avoided, because standing in light burns.
pub fn shadow_next(map: &Map, from: IVec2, to: IVec2) -> Option<IVec2> {
    if from == to {
        return None;
    }

    let n = map.tiles.len();
    let mut seen = vec![false; n];
    let mut first = vec![IVec2::ZERO; n];
    let mut queue = VecDeque::new();

    seen[map.idx(from)] = true;
    queue.push_back(from);

    while let Some(cur) = queue.pop_front() {
        for step in [
            IVec2::new(1, 0),
            IVec2::new(-1, 0),
            IVec2::new(0, 1),
            IVec2::new(0, -1),
        ] {
            let next = cur + step;
            if !map.in_bounds(next) {
                continue;
            }
            let ni = map.idx(next);
            if seen[ni] || map.tiles[ni] == Tile::Wall {
                continue;
            }
            if map.lit[ni] && next != to {
                continue;
            }
            seen[ni] = true;
            first[ni] = if cur == from { next } else { first[map.idx(cur)] };
            if next == to {
                return Some(first[ni]);
            }
            queue.push_back(next);
        }
    }

    None
}

/// When every route is lit, the shadow pushes through the nearest one anyway.
pub fn greedy_step(map: &Map, from: IVec2, to: IVec2) -> Option<IVec2> {
    let mut best: Option<IVec2> = None;
    let mut best_distance = i32::MAX;

    for step in [
        IVec2::new(1, 0),
        IVec2::new(-1, 0),
        IVec2::new(0, 1),
        IVec2::new(0, -1),
    ] {
        let next = from + step;
        if !map.in_bounds(next) || map.tiles[map.idx(next)] == Tile::Wall {
            continue;
        }
        let distance = (next - to).abs().element_sum();
        if distance < best_distance {
            best_distance = distance;
            best = Some(next);
        }
    }

    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Walk the cellar and see whether `to` can be reached from `from`.
    fn reachable(map: &Map, from: IVec2, to: IVec2) -> bool {
        let mut seen = vec![false; map.tiles.len()];
        let mut queue = VecDeque::new();
        seen[map.idx(from)] = true;
        queue.push_back(from);

        while let Some(current) = queue.pop_front() {
            if current == to {
                return true;
            }
            for step in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                let next = current + step;
                if !map.in_bounds(next) {
                    continue;
                }
                let index = map.idx(next);
                if seen[index] || map.tiles[index] == Tile::Wall {
                    continue;
                }
                seen[index] = true;
                queue.push_back(next);
            }
        }
        false
    }

    fn stairs_of(map: &Map) -> IVec2 {
        for y in 0..map.h {
            for x in 0..map.w {
                let p = IVec2::new(x, y);
                if map.tiles[map.idx(p)] == Tile::Stairs {
                    return p;
                }
            }
        }
        panic!("no stairs in this cellar");
    }

    #[test]
    fn every_cellar_is_solvable() {
        let mut seed = SEED;
        for run in 0..12 {
            let (map, state) = build(seed, 0);
            assert!(
                reachable(&map, state.player, state.relic_at),
                "run {run}: the relic is walled off"
            );
            assert!(
                reachable(&map, state.player, stairs_of(&map)),
                "run {run}: the stairs are walled off"
            );
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        }
    }

    #[test]
    fn every_shadow_starts_on_floor() {
        let mut seed = SEED;
        for _ in 0..12 {
            let (map, state) = build(seed, 1);
            for shadow in state.shadows.iter() {
                assert!(
                    map.at(shadow.pos) != Tile::Wall,
                    "a shadow spawned inside a wall"
                );
                assert_ne!(shadow.pos, state.player, "a shadow spawned on the player");
            }
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        }
    }

    #[test]
    fn a_wall_blocks_sight() {
        let map = Map {
            w: 3,
            h: 3,
            tiles: vec![
                Tile::Floor,
                Tile::Wall,
                Tile::Floor,
                Tile::Floor,
                Tile::Floor,
                Tile::Floor,
                Tile::Floor,
                Tile::Floor,
                Tile::Floor,
            ],
            lit: vec![false; 9],
            seen: vec![false; 9],
        };

        assert!(!line_of_sight(&map, IVec2::new(0, 0), IVec2::new(2, 0)));
        assert!(line_of_sight(&map, IVec2::new(0, 1), IVec2::new(1, 2)));
    }
}
