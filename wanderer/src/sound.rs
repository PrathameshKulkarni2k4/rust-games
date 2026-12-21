//! Sound. Short generated clips in `assets/sounds/` — no external sourcing, no
//! licensing questions.
//!
//! The engine drone exists but is deliberately quiet and only runs while you are
//! actually driving. Every looping sound here starts its bookkeeping flag at
//! `true`, because an AudioPlayer begins playing the moment it spawns - a flag
//! that says otherwise is how the siren once wailed on the title screen.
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
    pub engine: Handle<AudioSource>,
    pub muted: bool,
}

/// The looping engine drone. Pitch follows the throttle.
#[derive(Component)]
pub struct EngineLoop {
    playing: bool,
}

/// The looping police siren: on while somebody is chasing you, off when the heat
/// dies down.
#[derive(Component)]
pub struct SirenLoop {
    playing: bool,
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (load, spawn_siren, spawn_engine).chain())
            .add_systems(Update, (toggle_mute, siren_audio, engine_audio));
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
        engine: assets.load("sounds/engine.ogg"),
        muted: false,
    });
}

fn spawn_siren(mut commands: Commands, sfx: Res<Sfx>) {
    commands.spawn((
        AudioPlayer::new(sfx.siren_loop.clone()),
        PlaybackSettings::LOOP,
        // `true`, not `false`: an AudioPlayer starts playing the moment it
        // spawns, so the flag has to match reality or the first comparison sees
        // "already off" and never turns it off. That is why the siren wailed on
        // the title screen with the wanted level at none.
        SirenLoop { playing: true },
    ));
}

fn spawn_engine(mut commands: Commands, sfx: Res<Sfx>) {
    commands.spawn((
        AudioPlayer::new(sfx.engine.clone()),
        PlaybackSettings::LOOP,
        // starts playing, so the flag starts true and frame one turns it off
        EngineLoop { playing: true },
    ));
}

/// Idle rumble only while you are in the car, and never while muted.
pub fn engine_audio(
    sfx: Res<Sfx>,
    mode: Res<Mode>,
    cars: Query<&Car>,
    mut engines: Query<(&mut EngineLoop, &mut AudioSink)>,
) {
    let speed = cars.single().map(|car| car.speed.abs()).unwrap_or(0.0);
    let should_play = *mode == Mode::Driving && !sfx.muted;

    for (mut engine, sink) in &mut engines {
        if engine.playing != should_play {
            sink.toggle_playback();
            engine.playing = should_play;
        }
        if should_play {
            sink.set_speed(0.55 + (speed / CAR_MAX_FORWARD).min(1.0) * 0.75);
        }
    }
}

/// Fire and forget, unless the player has muted the game.
pub fn play(commands: &mut Commands, sfx: &Sfx, clip: &Handle<AudioSource>) {
    if sfx.muted {
        return;
    }
    commands.spawn((AudioPlayer::new(clip.clone()), PlaybackSettings::DESPAWN));
}

pub fn toggle_mute(keys: Res<ButtonInput<KeyCode>>, mut sfx: ResMut<Sfx>) {
    if keys.just_pressed(KeyCode::KeyN) {
        sfx.muted = !sfx.muted;
    }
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
