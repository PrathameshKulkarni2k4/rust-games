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
use crate::world::{shard_positions, spawn_city_props, spawn_shards, Art, CityEntity, Shard};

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
    // R between attempts: another run in the same session
    if matches!(progress.state, RunState::Won | RunState::Lost)
        && keys.just_pressed(KeyCode::KeyR)
    {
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
        spawn_city_props(&mut commands, &art, session.seed);
        spawn_shards(&mut commands, &art, &session.shards);

        progress.collected = 0;
        progress.time_left = MISSION_TIME;
        progress.state = RunState::Playing;
        progress.run_settled = false;
        progress.message = String::from("Five shards. Go.");
        *mode = Mode::OnFoot;
        wanted.heat = 0.0;

        if let Ok((mut transform, mut visibility)) = players.single_mut() {
            transform.translation = crate::lohgad::player_spawn();
            *visibility = Visibility::Hidden;
        }
        if let Ok((mut transform, mut car)) = cars.single_mut() {
            transform.translation = CAR_START;
            transform.rotation = Quat::IDENTITY;
            car.speed = 0.0;
            car.heading = 0.0;
        }
        return;
    }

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
        // handled above, before the match: R here means "another run"
        RunState::Won | RunState::Lost => {}
        RunState::Summary => {
            if !keys.just_pressed(KeyCode::KeyR) {
                return;
            }

            // a fresh session: attempts restored, totals cleared
            progress.attempts_left = ATTEMPTS;
            progress.runs_played = 0;
            progress.shards_session = 0;
            progress.best_run = 0;
            progress.cash = 0;
            progress.run_settled = false;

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
            spawn_city_props(&mut commands, &art, session.seed);
            spawn_shards(&mut commands, &art, &session.shards);

            progress.collected = 0;
            progress.time_left = MISSION_TIME;
            progress.state = RunState::Playing;
            progress.run_settled = false;
            progress.message = String::from("Five shards. Go.");
            *mode = Mode::OnFoot;
            wanted.heat = 0.0;

            if let Ok((mut transform, mut visibility)) = players.single_mut() {
                transform.translation = crate::lohgad::player_spawn();
                *visibility = Visibility::Hidden;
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
