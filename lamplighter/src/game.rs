//! The run: your oil, your lamps, your relic, and everything that can end it.

use bevy::prelude::*;

use crate::config::*;
use crate::map::{
    build, greedy_step, radius_for, recompute_light, shadow_next, Map, Tile,
};
use crate::shared::GameSet;
use crate::sound::{play, Sfx};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Playing,
    Dead,
    Won,
}

/// Three ways the dark can come at you.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShadowKind {
    /// The default: one step per turn, three turns of light to burn it out.
    Stalker,
    /// Slow, but it smashes your lamps instead of chasing you.
    Brute,
    /// Fast and fragile: one touch of light destroys it.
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

#[derive(Resource)]
pub struct Run {
    pub player: IVec2,
    pub shadow: IVec2,
    pub shadow_hp: i32,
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
    pub shadow_kind: ShadowKind,
    pub tick: u32,
}

impl Run {
    pub fn fresh(seed: u64, depth: u32) -> Self {
        Run {
            player: IVec2::ZERO,
            shadow: IVec2::ZERO,
            shadow_hp: SHADOW_HP,
            // deeper cellars hand you less oil
            oil: (START_OIL - depth as i32 * 5).max(45),
            relic: false,
            relic_at: IVec2::ZERO,
            lamps: Vec::new(),
            jars: Vec::new(),
            jars_taken: Vec::new(),
            phase: Phase::Playing,
            message: String::from("Take the relic. Reach the stairs. Keep your oil."),
            seed,
            steps: 0,
            depth,
            shadow_kind: ShadowKind::Stalker,
            tick: 0,
        }
    }
}

#[derive(Resource)]
pub struct ShadowClock(pub Timer);

pub fn handle_input(
    mut commands: Commands,
    sfx: Res<Sfx>,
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

    // a brute is slow: it acts every other turn
    if run.shadow_kind == ShadowKind::Brute && run.tick % 2 != 0 {
        return;
    }

    // a brute would rather smash a lamp than chase you
    if run.shadow_kind == ShadowKind::Brute {
        for step in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            let target = run.shadow + step;
            if run.lamps.iter().any(|lamp| *lamp == target) {
                run.lamps.retain(|lamp| *lamp != target);
                play(&mut commands, &sfx.lamp);
                run.message = String::from("A brute smashes a lamp. That light is gone.");
                recompute_light(&mut map, &run);
                return;
            }
        }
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
            // it burns away and re-forms at the furthest floor tile, so light
            // buys time rather than safety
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
            run.shadow_hp = run.shadow_kind.hp();
            run.message = String::from("The shadow burns away, and re-forms far off.");
        }
    }

    if run.shadow == run.player {
        run.phase = Phase::Dead;
        play(&mut commands, &sfx.death);
        run.message = String::from("It reaches you in the dark.");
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

pub fn restart(
    keys: Res<ButtonInput<KeyCode>>,
    mut map: ResMut<Map>,
    mut run: ResMut<Run>,
    mut clock: ResMut<ShadowClock>,
) {
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }

    let next_depth = if run.phase == Phase::Won {
        run.depth + 1
    } else {
        run.depth
    };
    let seed = run.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let (new_map, new_run) = build(seed, next_depth);
    *map = new_map;
    *run = new_run;
    clock.0.reset();
    recompute_light(&mut map, &run);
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
        .add_systems(
            Update,
            (
                handle_input.in_set(GameSet::Input),
                shadow_step.in_set(GameSet::Ai),
                check_end.in_set(GameSet::Rules),
            )
                .chain()
                .run_if(is_playing),
        )
        .add_systems(Update, restart.run_if(is_over).in_set(GameSet::Rules));
    }
}

pub fn is_playing(run: Res<Run>) -> bool {
    run.phase == Phase::Playing
}

pub fn is_over(run: Res<Run>) -> bool {
    run.phase != Phase::Playing
}
