//! The run: your oil, your lamps, your relic, the shadows hunting you, and
//! everything that can end it.

use bevy::prelude::*;

use crate::config::*;
use crate::map::{build, greedy_step, radius_for, recompute_light, shadow_next, Map, Tile};
use crate::save::{store, Best};
use crate::shared::GameSet;
use crate::sound::{play, Sfx};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Title,
    Playing,
    Paused,
    Dead,
    Won,
}

/// Three ways the dark can come at you.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShadowKind {
    /// One step per turn, three turns of light to burn it out.
    Stalker,
    /// Half speed, twice the light to kill — and it smashes your lamps.
    Brute,
    /// One touch of light destroys it, but it moves every turn.
    Swarm,
}

impl ShadowKind {
    pub fn hp(self) -> i32 {
        match self {
            ShadowKind::Stalker => SHADOW_HP,
            ShadowKind::Brute => SHADOW_HP * 2,
            ShadowKind::Swarm => 1,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ShadowKind::Stalker => "stalker",
            ShadowKind::Brute => "brute",
            ShadowKind::Swarm => "swarm",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Shadow {
    pub pos: IVec2,
    pub kind: ShadowKind,
    pub hp: i32,
}

#[derive(Resource)]
pub struct Run {
    pub player: IVec2,
    pub shadows: Vec<Shadow>,
    pub oil: i32,
    pub relic: bool,
    pub relic_at: IVec2,
    pub lamps: Vec<IVec2>,
    pub jars: Vec<IVec2>,
    pub jars_taken: Vec<bool>,
    pub phase: Phase,
    pub message: String,
    pub seed: u64,
    pub steps: u32,
    pub depth: u32,
    pub tick: u32,
}

impl Run {
    pub fn fresh(seed: u64, depth: u32) -> Self {
        Run {
            player: IVec2::ZERO,
            shadows: Vec::new(),
            oil: (START_OIL - depth as i32 * 5).max(45),
            relic: false,
            relic_at: IVec2::ZERO,
            lamps: Vec::new(),
            jars: Vec::new(),
            jars_taken: Vec::new(),
            phase: Phase::Title,
            message: String::from("Take the relic. Reach the stairs. Keep your oil."),
            seed,
            steps: 0,
            depth,
            tick: 0,
        }
    }
}

#[derive(Resource)]
pub struct ShadowClock(pub Timer);

/// The floor tile furthest from you — where a burnt-out shadow re-forms.
fn furthest_floor(map: &Map, from: IVec2) -> IVec2 {
    let mut best = from;
    let mut furthest = -1;
    for y in 0..map.h {
        for x in 0..map.w {
            let p = IVec2::new(x, y);
            if map.tiles[map.idx(p)] == Tile::Wall {
                continue;
            }
            let distance = (p - from).abs().element_sum();
            if distance > furthest {
                furthest = distance;
                best = p;
            }
        }
    }
    best
}

pub fn handle_input(
    mut commands: Commands,
    sfx: Res<Sfx>,
    keys: Res<ButtonInput<KeyCode>>,
    mut run: ResMut<Run>,
    mut map: ResMut<Map>,
    mut best: ResMut<Best>,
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
            play(&mut commands, &sfx.lamp);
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
    play(&mut commands, &sfx.step);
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
            play(&mut commands, &sfx.jar);
            run.message = format!("You find a jar of oil. +{OIL_PER_JAR}.");
        }
    }

    if map.at(target) == Tile::Stairs {
        if run.relic {
            run.phase = Phase::Won;
            play(&mut commands, &sfx.win);
            best.wins += 1;
            let cleared = run.depth + 1;
            if cleared > best.depth {
                best.depth = cleared;
            }
            store(&best);
            run.message = String::from("You climb out with the relic.");
        } else {
            run.message = String::from("The stairs are sealed without the relic.");
        }
    }

    recompute_light(&mut map, &run);
}

pub fn shadow_step(
    mut commands: Commands,
    sfx: Res<Sfx>,
    time: Res<Time>,
    mut clock: ResMut<ShadowClock>,
    mut run: ResMut<Run>,
    mut map: ResMut<Map>,
) {
    clock.0.tick(time.delta());
    if !clock.0.just_finished() {
        return;
    }

    run.tick = run.tick.wrapping_add(1);
    let player = run.player;

    for index in 0..run.shadows.len() {
        let mut shadow = run.shadows[index];

        // a brute is slow: it acts every other turn
        if shadow.kind == ShadowKind::Brute && run.tick % 2 != 0 {
            continue;
        }

        // a brute would rather smash a lamp than chase you
        if shadow.kind == ShadowKind::Brute {
            let mut smashed = false;
            for step in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                let target = shadow.pos + step;
                if run.lamps.iter().any(|lamp| *lamp == target) {
                    run.lamps.retain(|lamp| *lamp != target);
                    smashed = true;
                    break;
                }
            }
            if smashed {
                play(&mut commands, &sfx.lamp);
                run.message = String::from("A brute smashes a lamp. That light is gone.");
                recompute_light(&mut map, &run);
                continue;
            }
        }

        let next = shadow_next(&map, shadow.pos, player)
            .or_else(|| greedy_step(&map, shadow.pos, player));
        let Some(step) = next else {
            continue;
        };

        shadow.pos = step;

        if map.lit[map.idx(step)] {
            shadow.hp -= 1;
            if shadow.hp <= 0 {
                shadow.pos = furthest_floor(&map, player);
                shadow.hp = shadow.kind.hp();
                run.message = String::from("A shadow burns away, and re-forms far off.");
            }
        }

        if shadow.pos == player {
            run.phase = Phase::Dead;
            play(&mut commands, &sfx.death);
            run.message = String::from("It reaches you in the dark.");
        }

        run.shadows[index] = shadow;
    }
}

pub fn check_end(mut commands: Commands, sfx: Res<Sfx>, mut run: ResMut<Run>) {
    if run.phase == Phase::Playing && run.oil <= 0 {
        run.oil = 0;
        run.phase = Phase::Dead;
        play(&mut commands, &sfx.death);
        run.message = String::from("The lamp gutters out.");
    }
}

/// Title, pause, and the restart between runs. This is the only system that runs
/// in every phase, which is why it owns the transitions.
pub fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut map: ResMut<Map>,
    mut run: ResMut<Run>,
    mut clock: ResMut<ShadowClock>,
) {
    match run.phase {
        Phase::Title => {
            if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
                run.phase = Phase::Playing;
                run.message =
                    String::from("Take the relic. Reach the stairs. Keep your oil.");
            }
        }
        Phase::Playing => {
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP) {
                run.phase = Phase::Paused;
            }
        }
        Phase::Paused => {
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP) {
                run.phase = Phase::Playing;
            }
        }
        Phase::Dead | Phase::Won => {
            if keys.just_pressed(KeyCode::KeyR) {
                let next_depth = if run.phase == Phase::Won {
                    run.depth + 1
                } else {
                    run.depth
                };
                let seed = run.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let (new_map, new_run) = build(seed, next_depth);
                *map = new_map;
                *run = new_run;
                run.phase = Phase::Playing;
                clock.0.reset();
                recompute_light(&mut map, &run);
            }
        }
    }
}

pub fn is_playing(run: Res<Run>) -> bool {
    run.phase == Phase::Playing
}

pub fn is_over(run: Res<Run>) -> bool {
    matches!(run.phase, Phase::Dead | Phase::Won)
}

/// Shown in the HUD: how far your light reaches right now.
pub fn light_radius(run: &Run) -> i32 {
    radius_for(run.oil)
}

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ShadowClock(Timer::from_seconds(
            SHADOW_INTERVAL,
            TimerMode::Repeating,
        )))
        .add_systems(Update, menu_input.in_set(GameSet::Input))
        .add_systems(
            Update,
            (
                handle_input.in_set(GameSet::Input),
                shadow_step.in_set(GameSet::Ai),
                check_end.in_set(GameSet::Rules),
            )
                .chain()
                .run_if(is_playing),
        );
    }
}
