//! One run: which seed it uses, where its shards are, and the only system that
//! handles starting, pausing and restarting.

use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::player::Player;
use crate::police::{Cop, Wanted};
use crate::shared::{GameSet, Mode};
use crate::sound::{play, Sfx};
use crate::ui::{Progress, RunState};
use crate::world::{shard_positions, spawn_city, spawn_shards, Art, CityEntity, Shard};

#[derive(Resource)]
pub struct Session {
    pub seed: u64,
    pub shards: Vec<Vec3>,
}

impl Session {
    pub fn new() -> Self {
        Session {
            seed: SEED,
            shards: shard_positions(SEED),
        }
    }

    /// Next run: a new seed, therefore a new hunt.
    pub fn next(&mut self) {
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.shards = shard_positions(self.seed);
    }
}

pub fn session_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    sfx: Res<Sfx>,
    art: Res<Art>,
    mut session: ResMut<Session>,
    mut progress: ResMut<Progress>,
    mut mode: ResMut<Mode>,
    mut wanted: ResMut<Wanted>,
    shards: Query<Entity, With<Shard>>,
    city: Query<Entity, With<CityEntity>>,
    cops: Query<Entity, With<Cop>>,
    mut players: Query<(&mut Transform, &mut Visibility), (With<Player>, Without<Car>)>,
    mut cars: Query<(&mut Transform, &mut Car), Without<Player>>,
) {
    match progress.state {
        RunState::Title => {
            if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
                progress.state = RunState::Playing;
                progress.message = String::from("Five shards. Go.");
                play(&mut commands, &sfx, &sfx.intro);
            }
        }
        RunState::Playing => {
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP) {
                progress.state = RunState::Paused;
            }
        }
        RunState::Paused => {
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP) {
                progress.state = RunState::Playing;
            }
        }
        RunState::Won | RunState::Lost => {
            if !keys.just_pressed(KeyCode::KeyR) {
                return;
            }

            // a clean win records the time left on the clock
            if progress.state == RunState::Won && progress.time_left > progress.best_time {
                progress.best_time = progress.time_left;
            }

            session.next();
            for entity in &shards {
                commands.entity(entity).despawn();
            }
            for entity in &cops {
                commands.entity(entity).despawn();
            }
            for entity in &city {
                commands.entity(entity).despawn();
            }
            spawn_city(&mut commands, &art, session.seed);
            spawn_shards(&mut commands, &art, &session.shards);

            progress.collected = 0;
            progress.time_left = MISSION_TIME;
            progress.state = RunState::Playing;
            progress.message = String::from("Five shards. Go.");
            *mode = Mode::OnFoot;
            wanted.heat = 0.0;

            if let Ok((mut transform, mut visibility)) = players.single_mut() {
                transform.translation = PLAYER_START;
                *visibility = Visibility::Visible;
            }
            if let Ok((mut transform, mut car)) = cars.single_mut() {
                transform.translation = CAR_START;
                transform.rotation = Quat::IDENTITY;
                car.speed = 0.0;
                car.heading = 0.0;
            }
        }
    }
}

pub struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Session::new())
            .add_systems(Update, session_input.in_set(GameSet::Input));
    }
}
