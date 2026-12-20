//! Skid marks: short-lived dark quads laid under the car while it is sliding.
//!
//! Capped and aged, so a long session cannot fill the world with them.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::shared::{GameSet, Mode};
use crate::world::Art;

#[derive(Component)]
pub struct Skid {
    age: f32,
}

#[derive(Resource, Default)]
pub struct SkidClock(f32);

pub fn lay_skids(
    mut commands: Commands,
    time: Res<Time>,
    mut clock: ResMut<SkidClock>,
    art: Res<Art>,
    mode: Res<Mode>,
    cars: Query<(&Transform, &Car)>,
    skids: Query<&Skid>,
) {
    if *mode != Mode::Driving {
        return;
    }
    let Ok((transform, car)) = cars.single() else {
        return;
    };
    if car.speed.abs() < SKID_SPEED {
        return;
    }

    clock.0 += time.delta_secs();
    if clock.0 < SKID_INTERVAL {
        return;
    }
    clock.0 = 0.0;

    if skids.iter().count() >= MAX_SKIDS {
        return;
    }

    commands.spawn((
        Mesh3d(art.skid_mesh.clone()),
        MeshMaterial3d(art.skid_material.clone()),
        Transform::from_translation(transform.translation - Vec3::Y * (PLAYER_HEIGHT * 0.5 - 0.02))
            .with_rotation(Quat::from_rotation_y(car.heading))
            .with_scale(Vec3::new(0.55, 0.02, 1.1)),
        Skid { age: 0.0 },
    ));
}

pub fn age_skids(
    mut commands: Commands,
    time: Res<Time>,
    mut skids: Query<(Entity, &mut Skid)>,
) {
    for (entity, mut skid) in &mut skids {
        skid.age += time.delta_secs();
        if skid.age > SKID_LIFETIME {
            commands.entity(entity).despawn();
        }
    }
}

pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkidClock>()
            .add_systems(Update, (lay_skids, age_skids).in_set(GameSet::Movement));
    }
}
