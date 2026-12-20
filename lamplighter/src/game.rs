//! The run: your oil, your lamps, your relic, the shadows hunting you, and
//! everything that can end it.

use bevy::prelude::*;

use crate::config::*;
use crate::map::{build, greedy_step, radius_for, recompute_light, shadow_next, Map, Tile};
use crate::feedback::{hit, Feedback};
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
    /// Ignores you while a lamp is nearby: it goes for your light first.
    Hunter,
}

impl ShadowKind {
    pub fn hp(self) -> i32 {
        match self {
            ShadowKind::Stalker => SHADOW_HP,
            ShadowKind::Brute => SHADOW_HP * 2,
            ShadowKind::Swarm => 1,
            ShadowKind::Hunter => HUNTER_HP,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ShadowKind::Stalker => "stalker",
            ShadowKind::Brute => "brute",
            ShadowKind::Swarm => "swarm",
            ShadowKind::Hunter => "hunter",
        }
    }
}

/// A planted lamp. Radius is per-lamp now, so there are two kinds on the floor.
#[derive(Clone, Copy)]
pub struct Lamp {
    pub pos: IVec2,
    pub radius: i32,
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
    pub lamps: Vec<Lamp>,
    pub jars: Vec<IVec2>,
    pub jars_taken: Vec<bool>,
    pub jar_value: Vec<i32>,
    pub has_vault: bool,
    pub phase: Phase,
    pub message: String,
    pub seed: u64,
    pub steps: u32,
    pub depth: u32,
    pub tick: u32,
    pub difficulty: usize,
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
            jar_value: Vec::new(),
            has_vault: false,
            phase: Phase::Title,
            message: String::from("Take the relic. Reach the stairs. Keep your oil."),
            seed,
            steps: 0,
            depth,
            tick: 0,
            difficulty: 1,
        }
    }
}

/// The closest lamp to a point, if any. A hunter walks toward this.
pub fn nearest_lamp(from: IVec2, lamps: &[Lamp]) -> Option<IVec2> {
    lamps
        .iter()
        .map(|lamp| lamp.pos)
        .min_by_key(|position| (*position - from).abs().element_sum())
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
    // ---- plant a lamp: E is small and cheap, Q is wide and expensive
    let plant = if keys.just_pressed(KeyCode::KeyE) {
        Some((LAMP_COST, LAMP_RADIUS, "lamp"))
    } else if keys.just_pressed(KeyCode::KeyQ) {
        Some((WIDE_LAMP_COST, WIDE_LAMP_RADIUS, "wide lamp"))
    } else {
        None
    };

    if let Some((cost, radius, name)) = plant {
        let here = run.player;
        let already = run.lamps.iter().any(|lamp| lamp.pos == here);
        if already {
            run.message = String::from("There is already a lamp here.");
        } else if run.oil < cost {
            run.message = format!("Not enough oil for a {name} ({cost}).");
        } else {
            run.oil -= cost;
            run.lamps.push(Lamp { pos: here, radius });
            play(&mut commands, &sfx, &sfx.lamp);
            run.message = format!("You plant a {name}. This ground is yours.");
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
            let value = run.jar_value.get(index).copied().unwrap_or(OIL_PER_JAR);
            run.oil += value;
            play(&mut commands, &sfx, &sfx.jar);
            run.message = if value > OIL_PER_JAR {
                format!("The vault. +{value} oil.")
            } else {
                format!("You find a jar of oil. +{value}.")
            };
        }
    }

    if map.at(target) == Tile::Stairs {
        if run.relic {
            run.phase = Phase::Won;
            play(&mut commands, &sfx, &sfx.win);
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
    mut feedback: ResMut<Feedback>,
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
                if run.lamps.iter().any(|lamp| lamp.pos == target) {
                    run.lamps.retain(|lamp| lamp.pos != target);
                    smashed = true;
                    break;
                }
            }
            if smashed {
                play(&mut commands, &sfx, &sfx.lamp);
                hit(&mut feedback, 0.4, 0.22);
                run.message = String::from("A brute smashes a lamp. That light is gone.");
                recompute_light(&mut map, &run);
                continue;
            }
        }

        // a hunter goes for your light before it comes for you
        let mut target = player;
        if shadow.kind == ShadowKind::Hunter {
            if let Some(lamp) = nearest_lamp(shadow.pos, &run.lamps) {
                if (lamp - shadow.pos).abs().element_sum() == 1 {
                    run.lamps.retain(|planted| planted.pos != lamp);
                    play(&mut commands, &sfx, &sfx.lamp);
                    hit(&mut feedback, 0.4, 0.22);
                    run.message = String::from("A hunter snuffs out a lamp.");
                    recompute_light(&mut map, &run);
                    continue;
                }
                target = lamp;
            }
        }

        let next = shadow_next(&map, shadow.pos, target)
            .or_else(|| greedy_step(&map, shadow.pos, target));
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
            play(&mut commands, &sfx, &sfx.death);
            hit(&mut feedback, 0.85, 0.5);
            run.message = String::from("It reaches you in the dark.");
        }

        run.shadows[index] = shadow;
    }
}

pub fn check_end(mut commands: Commands, sfx: Res<Sfx>, mut run: ResMut<Run>) {
    if run.phase == Phase::Playing && run.oil <= 0 {
        run.oil = 0;
        run.phase = Phase::Dead;
        play(&mut commands, &sfx, &sfx.death);
        run.message = String::from("The lamp gutters out.");
    }
}

/// Title, pause, and the restart between runs. This is the only system that runs
/// in every phase, which is why it owns the transitions.
pub fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut feedback: ResMut<Feedback>,
    mut map: ResMut<Map>,
    mut run: ResMut<Run>,
    mut clock: ResMut<ShadowClock>,
) {
    match run.phase {
        Phase::Title => {
            // pick a difficulty before descending
            if keys.just_pressed(KeyCode::Digit1) {
                run.difficulty = 0;
            }
            if keys.just_pressed(KeyCode::Digit2) {
                run.difficulty = 1;
            }
            if keys.just_pressed(KeyCode::Digit3) {
                run.difficulty = 2;
            }

            if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
                run.oil = DIFFICULTY_OIL[run.difficulty.min(2)];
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hunter_picks_the_nearest_lamp() {
        let lamps = vec![
            Lamp {
                pos: IVec2::new(10, 0),
                radius: 3,
            },
            Lamp {
                pos: IVec2::new(2, 1),
                radius: 5,
            },
        ];

        assert_eq!(nearest_lamp(IVec2::ZERO, &lamps), Some(IVec2::new(2, 1)));
        assert_eq!(nearest_lamp(IVec2::ZERO, &[]), None);
    }

    #[test]
    fn light_radius_shrinks_with_oil() {
        assert_eq!(crate::map::radius_for(80), 3);
        assert_eq!(crate::map::radius_for(41), 3);
        assert_eq!(crate::map::radius_for(40), 2);
        assert_eq!(crate::map::radius_for(21), 2);
        assert_eq!(crate::map::radius_for(20), 1);
        assert_eq!(crate::map::radius_for(0), 1);
    }

    #[test]
    fn difficulty_runs_from_generous_to_cruel() {
        assert!(crate::config::DIFFICULTY_OIL[0] > crate::config::DIFFICULTY_OIL[1]);
        assert!(crate::config::DIFFICULTY_OIL[1] > crate::config::DIFFICULTY_OIL[2]);
    }
}
