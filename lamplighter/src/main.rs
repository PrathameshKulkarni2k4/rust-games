//! LAMPLIGHTER — P0 vertical slice.
//!
//! You are the lamplighter of a town that loses the sun. The hand lamp burns oil
//! with every step, and its light shrinks as the oil runs down. Shadows cannot
//! stand in light, so they route around it — but they will push through and take
//! the burn if that is the only way to reach you.
//!
//! Take the relic, reach the stairs, keep your oil.
//!
//! Controls:  WASD / arrows to step,  R to restart.
//!
//! Run:  cargo run

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::text::FontSize;

const TILE: f32 = 40.0;
const START_OIL: i32 = 70;
const SHADOW_INTERVAL: f32 = 0.34;
const SHADOW_HP: i32 = 3;

/// The cellar, hand-written for the slice. `#` wall, `.` floor, `S` start,
/// `E` stairs, `r` relic, `o` oil, `x` where the shadow begins.
const MAP_ROWS: [&str; 17] = [
    "#########################",
    "#S....#........#........#",
    "#.....#........#....o...#",
    "#.....#........#........#",
    "#.....#........#........#",
    "#####.#...####.#.########",
    "#.......#....#.#........#",
    "#.......#....#.#...r....#",
    "#.......#....#.#........#",
    "#.......#....#.#........#",
    "#.......######.#.########",
    "#..............#........#",
    "#.....x........#........#",
    "#..............#........#",
    "#..............#........#",
    "#.....................E.#",
    "#########################",
];

// ------------------------------------------------------------------- the map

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

fn build_map() -> Map {
    let h = MAP_ROWS.len() as i32;
    let w = MAP_ROWS[0].len() as i32;
    let mut tiles = Vec::new();
    for row in MAP_ROWS.iter() {
        for ch in row.chars() {
            tiles.push(match ch {
                '#' => Tile::Wall,
                'E' => Tile::Stairs,
                _ => Tile::Floor,
            });
        }
    }
    let lit = vec![false; tiles.len()];
    Map { w, h, tiles, lit }
}

fn find_symbol(sym: char) -> IVec2 {
    for (y, row) in MAP_ROWS.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == sym {
                return IVec2::new(x as i32, y as i32);
            }
        }
    }
    IVec2::ZERO
}

fn symbol_at(p: IVec2) -> Option<char> {
    MAP_ROWS
        .get(p.y as usize)
        .and_then(|row| row.chars().nth(p.x as usize))
}

fn world_of(p: IVec2, w: i32, h: i32) -> Vec2 {
    Vec2::new(
        (p.x as f32 - (w as f32 - 1.0) / 2.0) * TILE,
        ((h as f32 - 1.0) / 2.0 - p.y as f32) * TILE,
    )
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

/// Walk the line between two tiles; a wall in the way blocks the light.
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

/// Rebuild the lit grid: a disc of light, blocked by walls.
fn recompute_light(map: &mut Map, centre: IVec2, radius: i32) {
    let mut lit = vec![false; map.tiles.len()];

    for y in (centre.y - radius)..=(centre.y + radius) {
        for x in (centre.x - radius)..=(centre.x + radius) {
            let p = IVec2::new(x, y);
            if !map.in_bounds(p) {
                continue;
            }
            let dx = (p.x - centre.x).abs();
            let dy = (p.y - centre.y).abs();
            if dx.max(dy) > radius {
                continue;
            }
            if map.at(p) == Tile::Wall && p != centre {
                continue;
            }
            if line_of_sight(map, centre, p) {
                lit[map.idx(p)] = true;
            }
        }
    }

    map.lit = lit;
}

// -------------------------------------------------------------- shadow brains

/// Breadth-first search over tiles the shadow is willing to stand on.
/// Lit tiles are avoided, because standing in light burns.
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

/// When every route is lit, the shadow pushes through the nearest one anyway.
fn greedy_step(map: &Map, from: IVec2, to: IVec2) -> Option<IVec2> {
    let mut best: Option<IVec2> = None;
    let mut best_dist = i32::MAX;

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
        let dist = (next.x - to.x).abs() + (next.y - to.y).abs();
        if dist < best_dist {
            best_dist = dist;
            best = Some(next);
        }
    }

    best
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
    oil_taken: bool,
    phase: Phase,
    message: String,
}

impl Run {
    fn fresh() -> Self {
        Run {
            player: find_symbol('S'),
            shadow: find_symbol('x'),
            shadow_hp: SHADOW_HP,
            oil: START_OIL,
            relic: false,
            oil_taken: false,
            phase: Phase::Playing,
            message: String::from("Take the relic. Reach the stairs. Keep your oil."),
        }
    }
}

#[derive(Resource)]
struct ShadowClock(Timer);

#[derive(Component)]
struct PlayerSprite;

#[derive(Component)]
struct ShadowSprite;

#[derive(Component)]
struct RelicSprite;

#[derive(Component)]
struct OilSprite;

#[derive(Component)]
struct Hud;

#[derive(Resource)]
struct TileEntities(Vec<Entity>);

#[derive(Resource)]
struct Art {
    tile_mesh: Handle<Mesh>,
    player_mesh: Handle<Mesh>,
    shadow_mesh: Handle<Mesh>,
    wall: Handle<ColorMaterial>,
    dark: Handle<ColorMaterial>,
    lit: Handle<ColorMaterial>,
    stairs: Handle<ColorMaterial>,
    stairs_open: Handle<ColorMaterial>,
    player: Handle<ColorMaterial>,
    shadow: Handle<ColorMaterial>,
}

// ---------------------------------------------------------------------- main

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "LAMPLIGHTER".into(),
                resolution: ((25.0 * TILE) as u32, (17.0 * TILE) as u32).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(build_map())
        .insert_resource(Run::fresh())
        .insert_resource(ShadowClock(Timer::from_seconds(
            SHADOW_INTERVAL,
            TimerMode::Repeating,
        )))
        .add_systems(Startup, (setup, initial_light).chain())
        .add_systems(
            Update,
            (handle_input, shadow_step, check_end, sync_sprites, sync_pickups, refresh_tiles)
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

// --------------------------------------------------------------------- setup

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn(Camera2d);

    let map = build_map();
    let art = Art {
        tile_mesh: meshes.add(Rectangle::new(TILE, TILE)),
        player_mesh: meshes.add(Rectangle::new(TILE * 0.6, TILE * 0.6)),
        shadow_mesh: meshes.add(Rectangle::new(TILE * 0.55, TILE * 0.55)),
        wall: materials.add(Color::srgb(0.10, 0.11, 0.16)),
        dark: materials.add(Color::srgb(0.03, 0.03, 0.05)),
        lit: materials.add(Color::srgb(0.45, 0.33, 0.16)),
        stairs: materials.add(Color::srgb(0.30, 0.55, 0.50)),
        stairs_open: materials.add(Color::srgb(0.95, 0.82, 0.35)),
        player: materials.add(Color::srgb(1.00, 0.92, 0.70)),
        shadow: materials.add(Color::srgb(0.62, 0.10, 0.18)),
    };

    // One entity per tile, recoloured rather than respawned.
    let mut entities = Vec::with_capacity(map.tiles.len());
    for y in 0..map.h {
        for x in 0..map.w {
            let p = IVec2::new(x, y);
            let at = world_of(p, map.w, map.h);
            let entity = commands
                .spawn((
                    Mesh2d(art.tile_mesh.clone()),
                    MeshMaterial2d(art.dark.clone()),
                    Transform::from_xyz(at.x, at.y, -1.0),
                ))
                .id();
            entities.push(entity);
        }
    }

    let start = world_of(find_symbol('S'), map.w, map.h);
    commands.spawn((
        Mesh2d(art.player_mesh.clone()),
        MeshMaterial2d(art.player.clone()),
        Transform::from_xyz(start.x, start.y, 2.0),
        PlayerSprite,
    ));

    let spawn = world_of(find_symbol('x'), map.w, map.h);
    commands.spawn((
        Mesh2d(art.shadow_mesh.clone()),
        MeshMaterial2d(art.shadow.clone()),
        Transform::from_xyz(spawn.x, spawn.y, 1.0),
        ShadowSprite,
    ));

    let relic_at = world_of(find_symbol('r'), map.w, map.h);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(TILE * 0.5, TILE * 0.5))),
        MeshMaterial2d(materials.add(Color::srgb(1.00, 0.80, 0.15))),
        Transform::from_xyz(relic_at.x, relic_at.y, 1.5),
        Visibility::Visible,
        RelicSprite,
    ));

    let oil_at = world_of(find_symbol('o'), map.w, map.h);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(TILE * 0.4, TILE * 0.4))),
        MeshMaterial2d(materials.add(Color::srgb(0.35, 0.65, 0.95))),
        Transform::from_xyz(oil_at.x, oil_at.y, 1.5),
        Visibility::Visible,
        OilSprite,
    ));

    commands.spawn((
        Text::new("LAMPLIGHTER"),
        TextFont {
            font_size: FontSize::Px(20.0),
            ..default()
        },
        TextColor(Color::srgb(0.92, 0.86, 0.70)),
        Node {
            position_type: PositionType::Absolute,
            top: px(10.0),
            left: px(12.0),
            ..default()
        },
        Hud,
    ));

    commands.insert_resource(art);
    commands.insert_resource(TileEntities(entities));
}

// -------------------------------------------------------------------- systems

fn handle_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut run: ResMut<Run>,
    mut map: ResMut<Map>,
) {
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
    run.oil -= 1;

    match symbol_at(target) {
        Some('o') => {
            if !run.oil_taken {
                run.oil = (run.oil + 25).min(120);
                run.oil_taken = true;
                run.message = String::from("You find a jar of oil.");
            }
        }
        Some('r') => {
            run.relic = true;
            run.message = String::from("The relic is heavy. Get to the stairs.");
        }
        Some('E') => {
            if run.relic {
                run.phase = Phase::Won;
                run.message = String::from("You climb out with the relic.");
            } else {
                run.message = String::from("The stairs are sealed without the relic.");
            }
        }
        _ => {}
    }

    let radius = radius_for(run.oil);
    recompute_light(&mut map, run.player, radius);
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
            run.shadow = find_symbol('x');
            run.shadow_hp = SHADOW_HP;
            run.message = String::from("The shadow burns away, and re-forms at its start.");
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

fn initial_light(run: Res<Run>, mut map: ResMut<Map>) {
    let radius = radius_for(run.oil);
    recompute_light(&mut map, run.player, radius);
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
    mut relic: Query<&mut Visibility, (With<RelicSprite>, Without<OilSprite>)>,
    mut oil: Query<&mut Visibility, (With<OilSprite>, Without<RelicSprite>)>,
) {
    if let Ok(mut visibility) = relic.single_mut() {
        *visibility = if run.relic {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }
    if let Ok(mut visibility) = oil.single_mut() {
        *visibility = if run.oil_taken {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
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
        let wanted = match map.tiles[i] {
            Tile::Wall => art.wall.clone(),
            Tile::Stairs => {
                if run.relic {
                    art.stairs_open.clone()
                } else {
                    art.stairs.clone()
                }
            }
            Tile::Floor => {
                if map.lit[i] {
                    art.lit.clone()
                } else {
                    art.dark.clone()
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
    let status = match run.phase {
        Phase::Playing => format!(
            "oil {}   light {}   relic {}\n{}\nWASD to step   R to restart",
            run.oil,
            radius_for(run.oil),
            if run.relic { "TAKEN" } else { "not yet" },
            run.message
        ),
        Phase::Dead => format!("{}\n\nPRESS R TO TRY AGAIN", run.message),
        Phase::Won => format!("{}\n\nPRESS R TO PLAY AGAIN", run.message),
    };

    for mut text in &mut texts {
        *text = Text::new(status.clone());
    }
}

fn restart(keys: Res<ButtonInput<KeyCode>>, mut run: ResMut<Run>, mut map: ResMut<Map>, mut clock: ResMut<ShadowClock>) {
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }

    *run = Run::fresh();
    clock.0.reset();
    let radius = radius_for(run.oil);
    recompute_light(&mut map, run.player, radius);
}
