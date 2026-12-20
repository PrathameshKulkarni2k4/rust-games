//! Sound. Five short clips are generated into `assets/sounds/` — no external
//! audio sourcing, no licensing questions.
//!
//! A one-shot is one line: spawn an `AudioPlayer` with `PlaybackSettings::DESPAWN`
//! so the entity cleans itself up when the clip finishes.

use bevy::audio::{AudioSink, AudioSource, PlaybackSettings};
use bevy::prelude::*;

#[derive(Resource)]
pub struct Sfx {
    pub lamp: Handle<AudioSource>,
    pub jar: Handle<AudioSource>,
    pub death: Handle<AudioSource>,
    pub win: Handle<AudioSource>,
    pub muted: bool,
}

/// The looping cellar drone.
#[derive(Component)]
pub struct DroneLoop {
    last_muted: bool,
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (load, spawn_drone))
            .add_systems(Update, (toggle_mute, drone_mute));
    }
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Sfx {
        lamp: assets.load("sounds/lamp.ogg"),
        jar: assets.load("sounds/jar.ogg"),
        death: assets.load("sounds/death.ogg"),
        win: assets.load("sounds/win.ogg"),
        muted: false,
    });
}

fn spawn_drone(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        AudioPlayer::new(assets.load("sounds/drone.ogg")),
        PlaybackSettings::LOOP,
        DroneLoop { last_muted: false },
    ));
}

/// The drone follows the mute toggle, the same way the engine does in wanderer.
pub fn drone_mute(sfx: Res<Sfx>, mut drones: Query<(&mut DroneLoop, &mut AudioSink)>) {
    for (mut drone, mut sink) in &mut drones {
        if drone.last_muted != sfx.muted {
            sink.toggle_mute();
            drone.last_muted = sfx.muted;
        }
    }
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

pub fn toggle_mute(keys: Res<ButtonInput<KeyCode>>, mut sfx: ResMut<Sfx>) {
    if keys.just_pressed(KeyCode::KeyM) {
        sfx.muted = !sfx.muted;
    }
}
