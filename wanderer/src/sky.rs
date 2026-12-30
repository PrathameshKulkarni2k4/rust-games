//! The sun goes round, the sky changes colour, and the car gets headlights.
//!
//! A full day is `DAY_LENGTH` seconds. The sun's height drives its brightness,
//! the sky colour and how hard the headlights work.

use bevy::color::Mix;
use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::shared::GameSet;

#[derive(Resource)]
pub struct SkyClock {
    /// 0.0 to 1.0 through one day.
    pub t: f32,
}

impl Default for SkyClock {
    fn default() -> Self {
        SkyClock { t: 0.18 }
    }
}

#[derive(Component)]
pub struct Headlight(pub usize);

pub fn advance_sky(time: Res<Time>, mut clock: ResMut<SkyClock>) {
    clock.t = (clock.t + time.delta_secs() / DAY_LENGTH).fract();
}

/// 1.0 is noon, 0.0 is midnight, with dawn and dusk in between.
fn daylight(t: f32) -> f32 {
    let elevation = (t * std::f32::consts::TAU).sin();
    ((elevation + 0.3) / 1.3).clamp(0.0, 1.0)
}

pub fn apply_sky(
    clock: Res<SkyClock>,
    mut suns: Query<(&mut DirectionalLight, &mut Transform), Without<Headlight>>,
    mut clear: ResMut<ClearColor>,
) {
    let day = daylight(clock.t);
    let elevation = (clock.t * std::f32::consts::TAU).sin();

    // Golden hour: the sun is low but still above the horizon. It is the one
    // time of day that makes a city look photographed, and it costs a colour mix.
    let golden = ((1.0 - elevation.abs() / 0.38).clamp(0.0, 1.0)) * if elevation > 0.0 { 1.0 } else { 0.0 };

    for (mut sun, mut transform) in &mut suns {
        // A floor, not zero. On the fort there are no street lamps to fall back
        // on, so at night the only light is the moon: at 1400 lux the whole
        // hillside went black and you could not see where you were standing.
        sun.illuminance = (3_200.0 + day * 11_000.0) * (1.0 - golden * 0.25);
        let warm = Color::srgb(1.0, 0.52, 0.24);
        let cool = Color::srgb(1.0, 0.62 + day * 0.33, 0.42 + day * 0.48);
        let day_colour = cool.mix(&warm, golden * 0.75);
        // moonlight is blue, so the night is readable and still reads as night
        let night = Color::srgb(0.55, 0.66, 1.0);
        sun.color = night.mix(&day_colour, (day * 1.4).clamp(0.0, 1.0));
        transform.translation = Vec3::new(elevation * 70.0, 15.0 + elevation * 55.0, 25.0);
        transform.look_at(Vec3::ZERO, Vec3::Y);
    }

    // dusk is the interesting part: warm, not just dark
    let dusk = (1.0 - (day - 0.35).abs() * 3.0).clamp(0.0, 1.0);
    // the night sky keeps a cold blue instead of going to black
    clear.0 = Color::srgb(
        0.10 + day * 0.45 + dusk * 0.20,
        0.12 + day * 0.58 + dusk * 0.06,
        0.22 + day * 0.63 - dusk * 0.05,
    );
}

/// Headlights ride on the front corners of the car and brighten as the light goes.
pub fn place_headlights(
    clock: Res<SkyClock>,
    cars: Query<(&Transform, &Car), (With<Car>, Without<Headlight>)>,
    mut lights: Query<(&Headlight, &mut Transform, &mut PointLight), Without<Car>>,
) {
    let Ok((car_transform, car)) = cars.single() else {
        return;
    };

    let day = daylight(clock.t);
    let darkness = 1.0 - day;
    let rotation = Quat::from_rotation_y(car.heading);
    let forward = rotation * Vec3::NEG_Z;
    let right = rotation * Vec3::X;

    for (headlight, mut transform, mut light) in &mut lights {
        let side = if headlight.0 == 0 { -1.0 } else { 1.0 };
        transform.translation =
            car_transform.translation + forward * 1.7 + right * (side * 0.85) + Vec3::Y * 0.45;
        light.intensity = 60_000.0 + darkness * 900_000.0;
        light.range = 18.0 + darkness * 22.0;
    }
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkyClock>()
            .add_systems(Update, advance_sky.in_set(GameSet::Rules))
            .add_systems(Update, (apply_sky, place_headlights).in_set(GameSet::Camera));
    }
}
