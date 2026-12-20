//! LAMPLIGHTER — P1.
//!
//! A top-down roguelike where light is a currency you spend to buy ground.
//!
//! You are the lamplighter of a town that loses the sun. Each night you descend
//! into a cellar you have never seen, with a can of oil. Every step burns oil,
//! and the hand lamp shrinks as it empties. Shadows cannot stand in light, so
//! they route around it — and your planted lamps are walls you paid for.
//!
//! Take the relic. Reach the stairs. Keep enough oil to get out.
//!
//! Controls:  WASD / arrows step,  E plant a lamp,  R descend somewhere new.
//!
//! Run:  cargo run -p lamplighter

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::text::FontSize;

// ------------------------------------------------------------------- tuning

const MAP_W: i32 = 45;
const MAP_H: i32 = 31;
const TILE: f32 = 20.0;

const START_OIL: i32 = 80;
const OIL_PER_JAR: i32 = 25;
const LAMP_COST: i32 = 20;
const LAMP_RADIUS: i32 = 3;
const RELIC_STEP_COST: i32 = 2;

const SHADOW_INTERVAL: f32 = 0.30;
const SHADOW_HP: i32 = 3;

const ROOM_COUNT: i32 = 9;
const MAX_JARS: usize = 4;

const SEED: u64 = 0x5EED_1234_ABCD_9876;

// --------------------------------------------------------------- the cellar

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tile {
    Wall,
    Floor,
    Stairs,
}

#[derive(Resource)]
struct Map {
    w: i32,
    h: i32,
    tiles: Vec<Tile>,
    lit: Vec<bool>,
    seen: Vec<bool>,
}

impl Map {
    fn idx(&self, p: IVec2) -> usize {
        (p.y * self.w + p.x) as usize
    }

    fn in_bounds(&self, p: IVec2) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.w && p.y < self.h
    }

    fn at(&self, p: IVec2) -> Tile {
        if self.in_bounds(p) {
            self.tiles[self.idx(p)]
        } else {
            Tile::Wall
        }
    }
}

/// Deterministic generator: same seed, same cellar, no `rand` crate.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / 16_777_216.0
    }

    fn range(&mut self, low: i32, high: i32) -> i32 {
        if high <= low {
            return low;
        }
        low + (self.next() * (high - low) as f32) as i32
    }
}

fn world_of(p: IVec2, w: i32, h: i32) -> Vec2 {
    Vec2::new(
        (p.x as f32 - (w as f32 - 1.0) / 2.0) * TILE,
        ((h as f32 - 1.0) / 2.0 - p.y as f32) * TILE,
    )
}

// ---------------------------------------------------------------- run state

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Playing,
    Dead,
    Won,
}

#[derive(Resource)]
struct Run {
    player: IVec2,
    shadow: IVec2,
    shadow_hp: i32,
    oil: i32,
    relic: bool,
    relic_at: IVec2,
    lamps: Vec<IVec2>,
    jars: Vec<IVec2>,
    jars_taken: Vec<bool>,
    phase: Phase,
    message: String,
    seed: u64,
    steps: u32,
}

impl Run {
    fn fresh(seed: u64) -> Self {
        Run {
            player: IVec2::ZERO,
            shadow: IVec2::ZERO,
            shadow_hp: SHADOW_HP,
            oil: START_OIL,
            relic: false,
            relic_at: IVec2::ZERO,
            lamps: Vec::new(),
            jars: Vec::new(),
            jars_taken: Vec::new(),
            phase: Phase::Playing,
            message: String::from("Take the relic. Reach the stairs. Keep your oil."),
            seed,
            steps: 0,
        }
    }
}

/// Generate a cellar and fill in where everything starts.
fn build(seed: u64) -> (Map, Run) {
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

    let centre = |room: &(i32, i32, i32, i32)| IVec2::new(room.0 + room.2 / 2, room.1 + room.3 / 2);

    let player = centre(&rooms[0]);
    let stairs = centre(&rooms[rooms.len() - 1]);
    let relic_at = centre(&rooms[rooms.len() / 2]);
    tiles[(stairs.y * MAP_W + stairs.x) as usize] = Tile::Stairs;

    // the shadow starts in whichever room is furthest from you
    let mut shadow = centre(&rooms[1]);
    let mut furthest = 0;
    for room in rooms.iter() {
        let spot = centre(room);
        let distance = (spot - player).abs().element_sum();
        if distance > furthest {
            furthest = distance;
            shadow = spot;
        }
    }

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

    let mut run = Run::fresh(seed);
    run.player = player;
    run.shadow = shadow;
    run.relic_at = relic_at;
    run.jars_taken = vec![false; jars.len()];
    run.jars = jars;

    (map, run)
}

// ------------------------------------------------------------ light and sight

fn radius_for(oil: i32) -> i32 {
    if oil > 40 {
        3
    } else if oil > 20 {
        2
    } else {
        1
    }
}

fn line_of_sight(map: &Map, a: IVec2, b: IVec2) -> bool {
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
fn recompute_light(map: &mut Map, run: &Run) {
    let count = map.tiles.len();
    let mut lit = vec![false; count];
    let mut seen = map.seen.clone();

    let mut sources: Vec<(IVec2, i32)> = vec![(run.player, radius_for(run.oil))];
    for lamp in run.lamps.iter() {
        sources.push((*lamp, LAMP_RADIUS));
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

// ------------------------------------------------------------- shadow brains

fn shadow_next(map: &Map, from: IVec2, to: IVec2) -> Option<IVec2> {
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

fn greedy_step(map: &Map, from: IVec2, to: IVec2) -> Option<IVec2> {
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

// --------------------------------------------------------------------- setup

#[derive(Component)]
struct PlayerSprite;

#[derive(Component)]
struct ShadowSprite;

#[derive(Component)]
struct RelicSprite;

#[derive(Component)]
struct JarSprite(usize);

#[derive(Component)]
struct Hud;

#[derive(Resource)]
struct ShadowClock(Timer);

#[derive(Resource)]
struct TileEntities(Vec<Entity>);

#[derive(Resource)]
struct Art {
    unseen: Handle<ColorMaterial>,
    wall: Handle<ColorMaterial>,
    dark: Handle<ColorMaterial>,
    lit: Handle<ColorMaterial>,
    stairs: Handle<ColorMaterial>,
    stairs_open: Handle<ColorMaterial>,
    player: Handle<ColorMaterial>,
    shadow: Handle<ColorMaterial>,
    lamp: Handle<ColorMaterial>,
    relic: Handle<ColorMaterial>,
    jar: Handle<ColorMaterial>,
}

fn main() {
    let (map, run) = build(SEED);

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "LAMPLIGHTER".into(),
                resolution: ((MAP_W as f32 * TILE) as u32, (MAP_H as f32 * TILE) as u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(map)
        .insert_resource(run)
        .insert_resource(ShadowClock(Timer::from_seconds(
            SHADOW_INTERVAL,
            TimerMode::Repeating,
        )))
        .add_systems(Startup, (setup, initial_light).chain())
        .add_systems(
            Update,
            (
                handle_input,
                shadow_step,
                check_end,
                sync_sprites,
                sync_pickups,
                refresh_tiles,
            )
                .chain()
                .run_if(is_playing),
        )
        .add_systems(Update, update_hud)
        .add_systems(Update, restart.run_if(is_over))
        .run();
}

fn is_playing(run: Res<Run>) -> bool {
    run.phase == Phase::Playing
}

fn is_over(run: Res<Run>) -> bool {
    run.phase != Phase::Playing
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    map: Res<Map>,
    run: Res<Run>,
) {
    commands.spawn(Camera2d);

    let tile_mesh = meshes.add(Rectangle::new(TILE, TILE));

    let art = Art {
        unseen: materials.add(Color::srgb(0.015, 0.015, 0.02)),
        wall: materials.add(Color::srgb(0.13, 0.14, 0.19)),
        dark: materials.add(Color::srgb(0.05, 0.05, 0.07)),
        lit: materials.add(Color::srgb(0.46, 0.33, 0.15)),
        stairs: materials.add(Color::srgb(0.25, 0.45, 0.42)),
        stairs_open: materials.add(Color::srgb(0.95, 0.82, 0.35)),
        player: materials.add(Color::srgb(1.00, 0.92, 0.70)),
        shadow: materials.add(Color::srgb(0.62, 0.10, 0.18)),
        lamp: materials.add(Color::srgb(1.00, 0.72, 0.30)),
        relic: materials.add(Color::srgb(1.00, 0.80, 0.15)),
        jar: materials.add(Color::srgb(0.35, 0.65, 0.95)),
    };

    let mut entities = Vec::with_capacity(map.tiles.len());
    for y in 0..map.h {
        for x in 0..map.w {
            let at = world_of(IVec2::new(x, y), map.w, map.h);
            let entity = commands
                .spawn((
                    Mesh2d(tile_mesh.clone()),
                    MeshMaterial2d(art.unseen.clone()),
                    Transform::from_xyz(at.x, at.y, -1.0),
                ))
                .id();
            entities.push(entity);
        }
    }

    let player_at = world_of(run.player, map.w, map.h);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(TILE * 0.6, TILE * 0.6))),
        MeshMaterial2d(art.player.clone()),
        Transform::from_xyz(player_at.x, player_at.y, 2.0),
        PlayerSprite,
    ));

    let shadow_at = world_of(run.shadow, map.w, map.h);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(TILE * 0.55, TILE * 0.55))),
        MeshMaterial2d(art.shadow.clone()),
        Transform::from_xyz(shadow_at.x, shadow_at.y, 1.0),
        ShadowSprite,
    ));

    let relic_at = world_of(run.relic_at, map.w, map.h);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(TILE * 0.5, TILE * 0.5))),
        MeshMaterial2d(art.relic.clone()),
        Transform::from_xyz(relic_at.x, relic_at.y, 1.5),
        Visibility::Visible,
        RelicSprite,
    ));

    for index in 0..MAX_JARS {
        commands.spawn((
            Mesh2d(meshes.add(Rectangle::new(TILE * 0.4, TILE * 0.4))),
            MeshMaterial2d(art.jar.clone()),
            Transform::from_xyz(0.0, 0.0, 1.5),
            Visibility::Hidden,
            JarSprite(index),
        ));
    }

    commands.spawn((
        Text::new("LAMPLIGHTER"),
        TextFont {
            font_size: FontSize::Px(18.0),
            ..default()
        },
        TextColor(Color::srgb(0.92, 0.86, 0.70)),
        Node {
            position_type: PositionType::Absolute,
            top: px(8.0),
            left: px(10.0),
            ..default()
        },
        Hud,
    ));

    commands.insert_resource(art);
    commands.insert_resource(TileEntities(entities));
}

fn initial_light(mut map: ResMut<Map>, run: Res<Run>) {
    recompute_light(&mut map, &run);
}

// -------------------------------------------------------------------- systems

fn handle_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut run: ResMut<Run>,
    mut map: ResMut<Map>,
) {
    // ---- plant a lamp
    if keys.just_pressed(KeyCode::KeyE) {
        let here = run.player;
        let already = run.lamps.iter().any(|lamp| *lamp == here);
        if already {
            run.message = String::from("There is already a lamp here.");
        } else if run.oil < LAMP_COST {
            run.message = String::from("Not enough oil for a lamp.");
        } else {
            run.oil -= LAMP_COST;
            run.lamps.push(here);
            run.message = String::from("You plant a lamp. This ground is yours.");
            recompute_light(&mut map, &run);
        }
        return;
    }

    // ---- step
    let mut dir = IVec2::ZERO;
    if keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowUp) {
        dir.y -= 1;
    }
    if keys.just_pressed(KeyCode::KeyS) || keys.just_pressed(KeyCode::ArrowDown) {
        dir.y += 1;
    }
    if keys.just_pressed(KeyCode::KeyA) || keys.just_pressed(KeyCode::ArrowLeft) {
        dir.x -= 1;
    }
    if keys.just_pressed(KeyCode::KeyD) || keys.just_pressed(KeyCode::ArrowRight) {
        dir.x += 1;
    }
    if dir == IVec2::ZERO {
        return;
    }

    let target = run.player + dir;
    if map.at(target) == Tile::Wall {
        return;
    }

    run.player = target;
    run.steps += 1;
    run.oil -= if run.relic { RELIC_STEP_COST } else { 1 };

    // ---- pickups
    if target == run.relic_at && !run.relic {
        run.relic = true;
        run.message = String::from("The relic is heavy. Every step now costs two oil.");
    }

    for index in 0..run.jars.len() {
        if !run.jars_taken[index] && run.jars[index] == target {
            run.jars_taken[index] = true;
            run.oil += OIL_PER_JAR;
            run.message = format!("You find a jar of oil. +{OIL_PER_JAR}.");
        }
    }

    if map.at(target) == Tile::Stairs {
        if run.relic {
            run.phase = Phase::Won;
            run.message = String::from("You climb out with the relic.");
        } else {
            run.message = String::from("The stairs are sealed without the relic.");
        }
    }

    recompute_light(&mut map, &run);
}

fn shadow_step(
    time: Res<Time>,
    mut clock: ResMut<ShadowClock>,
    mut run: ResMut<Run>,
    map: Res<Map>,
) {
    clock.0.tick(time.delta());
    if !clock.0.just_finished() {
        return;
    }

    let next = shadow_next(&map, run.shadow, run.player)
        .or_else(|| greedy_step(&map, run.shadow, run.player));

    let Some(step) = next else {
        return;
    };

    run.shadow = step;

    if map.lit[map.idx(step)] {
        run.shadow_hp -= 1;
        if run.shadow_hp <= 0 {
            // it burns away and re-forms where it started, so light buys time
            // rather than safety
            let mut spot = run.shadow;
            let mut furthest = -1;
            for y in 0..map.h {
                for x in 0..map.w {
                    let p = IVec2::new(x, y);
                    if map.tiles[map.idx(p)] == Tile::Wall {
                        continue;
                    }
                    let distance = (p - run.player).abs().element_sum();
                    if distance > furthest {
                        furthest = distance;
                        spot = p;
                    }
                }
            }
            run.shadow = spot;
            run.shadow_hp = SHADOW_HP;
            run.message = String::from("The shadow burns away, and re-forms far off.");
        }
    }

    if run.shadow == run.player {
        run.phase = Phase::Dead;
        run.message = String::from("It reaches you in the dark.");
    }
}

fn check_end(mut run: ResMut<Run>) {
    if run.phase == Phase::Playing && run.oil <= 0 {
        run.oil = 0;
        run.phase = Phase::Dead;
        run.message = String::from("The lamp gutters out.");
    }
}

fn sync_sprites(
    run: Res<Run>,
    map: Res<Map>,
    mut players: Query<&mut Transform, With<PlayerSprite>>,
    mut shadows: Query<&mut Transform, (With<ShadowSprite>, Without<PlayerSprite>)>,
) {
    if let Ok(mut transform) = players.single_mut() {
        let at = world_of(run.player, map.w, map.h);
        transform.translation.x = at.x;
        transform.translation.y = at.y;
    }
    if let Ok(mut transform) = shadows.single_mut() {
        let at = world_of(run.shadow, map.w, map.h);
        transform.translation.x = at.x;
        transform.translation.y = at.y;
    }
}

fn sync_pickups(
    run: Res<Run>,
    map: Res<Map>,
    mut relics: Query<(&mut Transform, &mut Visibility), (With<RelicSprite>, Without<JarSprite>)>,
    mut jars: Query<(&JarSprite, &mut Transform, &mut Visibility), Without<RelicSprite>>,
) {
    if let Ok((mut transform, mut visibility)) = relics.single_mut() {
        let at = world_of(run.relic_at, map.w, map.h);
        transform.translation.x = at.x;
        transform.translation.y = at.y;
        *visibility = if run.relic {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }

    for (marker, mut transform, mut visibility) in &mut jars {
        let index = marker.0;
        if index < run.jars.len() && !run.jars_taken[index] {
            let at = world_of(run.jars[index], map.w, map.h);
            transform.translation.x = at.x;
            transform.translation.y = at.y;
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}

fn refresh_tiles(
    map: Res<Map>,
    run: Res<Run>,
    art: Res<Art>,
    tiles: Res<TileEntities>,
    mut materials: Query<&mut MeshMaterial2d<ColorMaterial>>,
) {
    for (i, entity) in tiles.0.iter().enumerate() {
        let wanted = if !map.seen[i] {
            art.unseen.clone()
        } else {
            match map.tiles[i] {
                Tile::Wall => art.wall.clone(),
                Tile::Stairs => {
                    if run.relic {
                        art.stairs_open.clone()
                    } else {
                        art.stairs.clone()
                    }
                }
                Tile::Floor => {
                    let here = IVec2::new(i as i32 % map.w, i as i32 / map.w);
                    if run.lamps.iter().any(|lamp| *lamp == here) {
                        art.lamp.clone()
                    } else if map.lit[i] {
                        art.lit.clone()
                    } else {
                        art.dark.clone()
                    }
                }
            }
        };

        if let Ok(mut material) = materials.get_mut(*entity) {
            if material.0 != wanted {
                material.0 = wanted;
            }
        }
    }
}

fn update_hud(run: Res<Run>, mut texts: Query<&mut Text, With<Hud>>) {
    let body = match run.phase {
        Phase::Playing => format!(
            "oil {}   light {}   lamps {}   relic {}   cellar {}\n{}\nWASD step   E lamp ({} oil)   R descend",
            run.oil,
            radius_for(run.oil),
            run.lamps.len(),
            if run.relic { "TAKEN" } else { "not yet" },
            run.seed % 10_000,
            run.message,
            LAMP_COST
        ),
        Phase::Dead => format!("{}\n\nPRESS R TO DESCEND AGAIN", run.message),
        Phase::Won => format!(
            "{}\n\nOut in {} steps. PRESS R FOR A NEW CELLAR",
            run.message, run.steps
        ),
    };

    for mut text in &mut texts {
        *text = Text::new(body.clone());
    }
}

fn restart(
    keys: Res<ButtonInput<KeyCode>>,
    mut map: ResMut<Map>,
    mut run: ResMut<Run>,
    mut clock: ResMut<ShadowClock>,
) {
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }

    let seed = run.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let (new_map, new_run) = build(seed);
    *map = new_map;
    *run = new_run;
    clock.0.reset();
    recompute_light(&mut map, &run);
}
