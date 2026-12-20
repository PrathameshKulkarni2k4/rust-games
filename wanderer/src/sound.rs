//! Sound. Nine short clips are generated into `assets/sounds/` — no external
//! audio sourcing, no licensing questions.
//!
//! A one-shot is one line: spawn an `AudioPlayer` with `PlaybackSettings::DESPAWN`
//! so the entity cleans itself up when the clip finishes.

use bevy::audio::{AudioSink, AudioSource, PlaybackSettings};
use bevy::prelude::*;

use crate::car::Car;
use crate::config::*;
use crate::shared::Mode;

#[derive(Resource)]
pub struct Sfx {
    pub pickup: Handle<AudioSource>,
    pub enter: Handle<AudioSource>,
    pub busted: Handle<AudioSource>,
    pub siren: Handle<AudioSource>,
    pub intro: Handle<AudioSource>,
    pub siren_loop: Handle<AudioSource>,
    pub muted: bool,
}

/// The looping police siren. Starts when a patrol is on you, stops when the
/// heat dies down.
#[derive(Component)]
pub struct SirenLoop {
    playing: bool,
}

/// The looping engine drone. Its playback speed follows the car.
#[derive(Component)]
pub struct EngineLoop {
    playing: bool,
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        // .chain() matters: spawn_siren reads the Sfx resource that load inserts
        app.add_systems(Startup, (load, spawn_engine, spawn_siren).chain())
            .add_systems(Update, (toggle_mute, engine_audio, siren_audio));
    }
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Sfx {
        pickup: assets.load("sounds/pickup.ogg"),
        enter: assets.load("sounds/enter.ogg"),
        busted: assets.load("sounds/busted.ogg"),
        siren: assets.load("sounds/siren.ogg"),
        intro: assets.load("sounds/intro.ogg"),
        siren_loop: assets.load("sounds/siren_loop.ogg"),
        muted: false,
    });
}

/// Fire and forget, unless the player has muted the game. The entity despawns
/// itself when the clip ends.
pub fn play(commands: &mut Commands, sfx: &Sfx, clip: &Handle<AudioSource>) {
    if sfx.muted {
        return;
    }
    commands.spawn((
        AudioPlayer::new(clip.clone()),
        PlaybackSettings::DESPAWN,
    ));
}

fn spawn_siren(mut commands: Commands, sfx: Res<Sfx>) {
    commands.spawn((
        AudioPlayer::new(sfx.siren_loop.clone()),
        PlaybackSettings::LOOP,
        SirenLoop { playing: false },
    ));
}

/// Wails only while somebody is actually chasing you.
pub fn siren_audio(
    sfx: Res<Sfx>,
    wanted: Res<crate::police::Wanted>,
    mut sirens: Query<(&mut SirenLoop, &mut AudioSink)>,
) {
    let wanted_now = wanted.level() > 0 && !sfx.muted;

    for (mut siren, sink) in &mut sirens {
        if siren.playing != wanted_now {
            sink.toggle_playback();
            siren.playing = wanted_now;
        }
    }
}

fn spawn_engine(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        AudioPlayer::new(assets.load("sounds/engine.ogg")),
        PlaybackSettings::LOOP,
        EngineLoop { playing: false },
    ));
}

/// Pitch follows the throttle: idle rumble on foot, a rising drone at speed.
pub fn engine_audio(
    sfx: Res<Sfx>,
    mode: Res<Mode>,
    cars: Query<&Car>,
    mut engines: Query<(&mut EngineLoop, &mut AudioSink)>,
) {
    let speed = cars.single().map(|car| car.speed.abs()).unwrap_or(0.0);

    // Only while you are actually driving, and only if sound is on. A drone that
    // runs on the title screen is just noise.
    let should_play = *mode == Mode::Driving && !sfx.muted;

    for (mut engine, sink) in &mut engines {
        if engine.playing != should_play {
            sink.toggle_playback();
            engine.playing = should_play;
        }
        if should_play {
            sink.set_speed(0.62 + (speed / CAR_MAX_FORWARD).min(1.0) * 0.95);
        }
    }
}

pub fn toggle_mute(keys: Res<ButtonInput<KeyCode>>, mut sfx: ResMut<Sfx>) {
    if keys.just_pressed(KeyCode::KeyM) {
        sfx.muted = !sfx.muted;
    }
}
