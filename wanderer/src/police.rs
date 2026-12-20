//! Heat, the wanted level, and the patrol cars that act on it.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::time::Fixed;

use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::ui::{playing, Progress};
use crate::world::Art;
use crate::shared::{GameSet, Mode};
use crate::feedback::{hit, Feedback};
use crate::sound::{play, Sfx};

#[derive(Resource)]
pub struct Wanted {
    pub heat: f32,
}

impl Wanted {
    pub fn level(&self) -> u32 {
        if self.heat < 25.0 {
            0
        } else if self.heat < 60.0 {
            1
        } else if self.heat < 110.0 {
            2
        } else {
            3
        }
    }
}

#[derive(Component)]
pub struct Cop {
    pub heading: f32,
    pub speed: f32,
}

pub fn heat_system(
    time: Res<Time>,
    mode: Res<Mode>,
    cars: Query<&Car>,
    mut wanted: ResMut<Wanted>,
) {
    let dt = time.delta_secs();
    let speed = cars.single().map(|car| car.speed.abs()).unwrap_or(0.0);

    if *mode == Mode::Driving && speed > SPEEDING {
        wanted.heat = (wanted.heat + HEAT_GAIN * dt).min(HEAT_MAX);
    } else {
        wanted.heat = (wanted.heat - HEAT_COOL * dt).max(0.0);
    }
}

pub fn spawn_cops(
    mut commands: Commands,
    sfx: Res<Sfx>,
    art: Res<Art>,
    wanted: Res<Wanted>,
    progress: Res<Progress>,
    players: Query<&Transform, (With<Player>, Without<Cop>)>,
    cops: Query<&Cop>,
) {
    let level = wanted.level();
    if level == 0 {
        return;
    }

    // Escalation: every run you have already used this session puts one more
    // patrol on the street, so the third run starts hostile.
    let target = (level + progress.runs_played).min(MAX_COPS as u32);
    if cops.iter().count() as u32 >= target {
        return;
    }

    let Ok(player) = players.single() else {
        return;
    };

    let mut best = COP_SPAWNS[0];
    let mut best_distance = -1.0;
    for spot in COP_SPAWNS.iter() {
        let distance = spot.distance(player.translation);
        if distance > best_distance {
            best_distance = distance;
            best = *spot;
        }
    }

    let cop = commands
        .spawn((
            Mesh3d(art.cube.clone()),
            MeshMaterial3d(art.cop.clone()),
            Transform::from_translation(best).with_scale(Vec3::new(2.1, 1.2, 2.7)),
            Visibility::Visible,
            Cop {
                heading: 0.0,
                speed: 0.0,
            },
        ))
        .id();

    // the light bar rides on the roof; rig.rs keeps it there and despawns it
    // with its owner
    commands.spawn((
        Mesh3d(art.cube.clone()),
        MeshMaterial3d(art.cop_light.clone()),
        Transform::from_translation(best + Vec3::Y * 0.72)
            .with_scale(Vec3::new(1.3, 0.14, 0.3)),
        Visibility::Visible,
        crate::rig::CopLightBar { owner: cop },
    ));
    play(&mut commands, &sfx, &sfx.siren);
}

/// Turn toward the target, then drive. Steering is rate-limited, which is what
/// stops a patrol car pivoting instantly like a turret.
///
/// Navigation uses the street grid: line up on the x road, run down z, turn.
/// Only within 14 units does it aim straight at you.
pub fn chase_cops(
    time: Res<Time<Fixed>>,
    wanted: Res<Wanted>,
    players: Query<&Transform, (With<Player>, Without<Cop>)>,
    mut cops: Query<(&mut Transform, &mut Cop), Without<Player>>,
) {
    if wanted.level() == 0 {
        return;
    }
    let Ok(target) = players.single() else {
        return;
    };

    let dt = time.delta_secs();
    let top_speed = COP_TOP_SPEED + wanted.level() as f32 * 3.0;

    for (mut transform, mut cop) in &mut cops {
        let here = transform.translation;
        let aim = if here.distance(target.translation) < 14.0 {
            target.translation
        } else {
            next_waypoint(here, target.translation)
        };

        let to = aim - here;
        if to.length_squared() < 0.01 {
            continue;
        }
        let heading = (-to.x).atan2(-to.z);

        let mut delta = heading - cop.heading;
        while delta > std::f32::consts::PI {
            delta -= std::f32::consts::TAU;
        }
        while delta < -std::f32::consts::PI {
            delta += std::f32::consts::TAU;
        }
        let limit = COP_TURN * dt;
        cop.heading += delta.clamp(-limit, limit);
        cop.speed = (cop.speed + COP_ACCEL * dt).min(top_speed);

        let rotation = Quat::from_rotation_y(cop.heading);
        let forward = rotation * Vec3::NEG_Z;
        transform.rotation = rotation;
        transform.translation += forward * cop.speed * dt;
        transform.translation.y = 1.0;
    }
}

/// Which road line a coordinate is nearest to.
fn nearest_line(value: f32) -> usize {
    let mut best = 0;
    let mut best_distance = f32::MAX;
    for (index, line) in ROAD_LINES.iter().enumerate() {
        let distance = (value - *line).abs();
        if distance < best_distance {
            best_distance = distance;
            best = index;
        }
    }
    best
}

/// Breadth-first search across the 6x6 grid of intersections, returning the
/// next intersection a patrol should drive to. This is what stops them grinding
/// into the same building corner: they take the corner you took.
fn next_waypoint(from: Vec3, to: Vec3) -> Vec3 {
    let n = ROAD_LINES.len();
    let start = nearest_line(from.z) * n + nearest_line(from.x);
    let goal = nearest_line(to.z) * n + nearest_line(to.x);

    if start == goal {
        return to;
    }

    let mut previous = vec![usize::MAX; n * n];
    let mut queue = VecDeque::new();
    previous[start] = start;
    queue.push_back(start);

    while let Some(current) = queue.pop_front() {
        if current == goal {
            break;
        }
        let (ci, cj) = (current % n, current / n);
        for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let ni = ci as i32 + di;
            let nj = cj as i32 + dj;
            if ni < 0 || nj < 0 || ni >= n as i32 || nj >= n as i32 {
                continue;
            }
            let index = nj as usize * n + ni as usize;
            if previous[index] == usize::MAX {
                previous[index] = current;
                queue.push_back(index);
            }
        }
    }

    if previous[goal] == usize::MAX {
        return to;
    }

    let mut node = goal;
    while previous[node] != start && node != start {
        node = previous[node];
    }
    if node == start {
        return to;
    }

    Vec3::new(ROAD_LINES[node % n], 1.0, ROAD_LINES[node / n])
}


pub fn busted(
    mut commands: Commands,
    sfx: Res<Sfx>,
    mut feedback: ResMut<Feedback>,
    mut wanted: ResMut<Wanted>,
    mut progress: ResMut<Progress>,
    players: Query<&Transform, (With<Player>, Without<Cop>)>,
    cops: Query<(Entity, &Transform), (With<Cop>, Without<Player>)>,
) {
    let Ok(player) = players.single() else {
        return;
    };

    // heat gone: the patrol gives up and disappears
    if wanted.level() == 0 {
        for (entity, _) in &cops {
            commands.entity(entity).despawn();
        }
        return;
    }

    let caught = cops
        .iter()
        .any(|(_, transform)| player.translation.distance(transform.translation) < COP_CATCH);
    if !caught {
        return;
    }

    for (entity, _) in &cops {
        commands.entity(entity).despawn();
    }
    play(&mut commands, &sfx, &sfx.busted);
    hit(&mut feedback, 0.7, 0.45);
    wanted.heat = 0.0;
    // being caught has to hurt, or there is no reason to run
    progress.time_left = (progress.time_left - BUST_PENALTY).max(0.0);
    progress.message = format!("Busted. The heat is off, and you lost {}s.", BUST_PENALTY as i32);
}

pub struct PolicePlugin;

impl Plugin for PolicePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wanted>().add_systems(
            Update,
            (heat_system, spawn_cops, busted)
                .run_if(playing)
                .in_set(GameSet::Ai),
        )
        .add_systems(
            FixedUpdate,
            chase_cops.run_if(playing).in_set(GameSet::Ai),
        );
    }
}

impl Default for Wanted {
    fn default() -> Self {
        Wanted { heat: 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_waypoint_is_always_an_intersection() {
        let from = Vec3::new(16.0, 1.0, 16.0);
        let to = Vec3::new(-70.0, 1.0, -70.0);
        let step = next_waypoint(from, to);

        assert!(crate::config::ROAD_LINES
            .iter()
            .any(|line| (step.x - *line).abs() < 0.01));
        assert!(crate::config::ROAD_LINES
            .iter()
            .any(|line| (step.z - *line).abs() < 0.01));
    }

    #[test]
    fn a_waypoint_moves_closer_to_the_target() {
        let from = Vec3::new(15.5, 1.0, 15.5);
        let to = Vec3::new(77.0, 1.0, 77.0);
        let step = next_waypoint(from, to);

        assert!(
            step.distance(to) < from.distance(to),
            "the patrol would be driving away from the player"
        );
    }

    #[test]
    fn the_same_intersection_means_drive_straight_at_them() {
        let from = Vec3::new(15.5, 1.0, 15.5);
        let to = Vec3::new(18.0, 1.0, 18.0);

        assert_eq!(next_waypoint(from, to), to);
    }
}
