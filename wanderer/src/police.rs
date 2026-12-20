//! Heat, the wanted level, and the patrol cars that act on it.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::ui::{playing, Progress};
use crate::world::Art;
use crate::shared::{GameSet, Mode};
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
    players: Query<&Transform, (With<Player>, Without<Cop>)>,
    cops: Query<&Cop>,
) {
    let level = wanted.level();
    if level == 0 || cops.iter().count() as u32 >= level {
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

    commands.spawn((
        Mesh3d(art.cube.clone()),
        MeshMaterial3d(art.cop.clone()),
        Transform::from_translation(best).with_scale(Vec3::new(2.1, 1.2, 2.7)),
        Visibility::Visible,
        Cop {
            heading: 0.0,
            speed: 0.0,
        },
    ));
    play(&mut commands, &sfx, &sfx.siren);
}

/// Turn toward the target, then drive. Steering is rate-limited, which is what
/// stops a patrol car pivoting instantly like a turret.
///
/// Navigation uses the street grid: line up on the x road, run down z, turn.
/// Only within 14 units does it aim straight at you.
pub fn chase_cops(
    time: Res<Time>,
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
            let goal_x = snap_to_road(target.translation.x);
            let goal_z = snap_to_road(target.translation.z);
            let here_z = snap_to_road(here.z);
            if (here.x - goal_x).abs() > 2.5 {
                Vec3::new(goal_x, 1.0, here_z)
            } else {
                Vec3::new(goal_x, 1.0, goal_z)
            }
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

pub fn snap_to_road(value: f32) -> f32 {
    let mut best = ROAD_LINES[0];
    let mut best_distance = (value - best).abs();
    for line in ROAD_LINES.iter() {
        let distance = (value - *line).abs();
        if distance < best_distance {
            best_distance = distance;
            best = *line;
        }
    }
    best
}

pub fn busted(
    mut commands: Commands,
    sfx: Res<Sfx>,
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
            (heat_system, spawn_cops, chase_cops, busted)
                .run_if(playing)
                .in_set(GameSet::Ai),
        );
    }
}

impl Default for Wanted {
    fn default() -> Self {
        Wanted { heat: 0.0 }
    }
}
