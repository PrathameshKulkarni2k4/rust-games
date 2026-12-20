//! Skid marks: short-lived dark quads laid under the car while it is sliding.
//!
//! Capped and aged, so a long session cannot fill the world with them.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::shared::{GameSet, Mode};
use crate::world::Art;

/// A pooled skid quad. `age` beyond `SKID_LIFETIME` means it is free.
#[derive(Component)]
pub struct Skid {
    pub age: f32,
}

/// Which slot of the pool this entity is.
#[derive(Component)]
pub struct SkidSlot(pub usize);

#[derive(Resource, Default)]
pub struct SkidClock {
    /// Seconds since the last quad was laid.
    timer: f32,
    /// Cursor into the pool.
    next: usize,
}

/// One pool of quads, reused forever: no allocation per skid, no entity churn.
pub fn lay_skids(
    time: Res<Time>,
    mut clock: ResMut<SkidClock>,
    mode: Res<Mode>,
    cars: Query<(&Transform, &Car), Without<SkidSlot>>,
    mut pool: Query<(&SkidSlot, &mut Skid, &mut Transform, &mut Visibility), Without<Car>>,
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

    clock.timer += time.delta_secs();
    if clock.timer < SKID_INTERVAL {
        return;
    }
    clock.timer = 0.0;

    let slot = clock.next % MAX_SKIDS;
    clock.next = clock.next.wrapping_add(1);

    for (index, mut skid, mut quad, mut visibility) in &mut pool {
        if index.0 != slot {
            continue;
        }
        quad.translation =
            transform.translation - Vec3::Y * (PLAYER_HEIGHT * 0.5 - 0.02);
        quad.rotation = Quat::from_rotation_y(car.heading);
        skid.age = 0.0;
        *visibility = Visibility::Visible;
        break;
    }
}

pub fn age_skids(
    time: Res<Time>,
    mut skids: Query<(&mut Skid, &mut Visibility)>,
) {
    for (mut skid, mut visibility) in &mut skids {
        if skid.age > SKID_LIFETIME {
            continue;
        }
        skid.age += time.delta_secs();
        if skid.age > SKID_LIFETIME {
            *visibility = Visibility::Hidden;
        }
    }
}

/// Builds the pool once. Every quad starts hidden and is recycled forever.
/// Called from world setup, which is where the Art handles are made.
pub fn spawn_skid_pool(commands: &mut Commands, art: &Art) {
    for slot in 0..MAX_SKIDS {
        commands.spawn((
            Mesh3d(art.skid_mesh.clone()),
            MeshMaterial3d(art.skid_material.clone()),
            Transform::from_xyz(0.0, -50.0, 0.0).with_scale(Vec3::new(0.55, 0.02, 1.1)),
            Visibility::Hidden,
            Skid { age: SKID_LIFETIME + 1.0 },
            SkidSlot(slot),
        ));
    }
}

pub struct EffectsPlugin;

impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkidClock>()
            .add_systems(Update, (lay_skids, age_skids).in_set(GameSet::Movement));
    }
}
