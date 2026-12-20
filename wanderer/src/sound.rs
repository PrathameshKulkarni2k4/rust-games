//! Sound. Nine short clips are generated into `assets/sounds/` — no external
//! audio sourcing, no licensing questions.
//!
//! A one-shot is one line: spawn an `AudioPlayer` with `PlaybackSettings::DESPAWN`
//! so the entity cleans itself up when the clip finishes.

use bevy::audio::{AudioSource, PlaybackSettings};
use bevy::prelude::*;

#[derive(Resource)]
pub struct Sfx {
    pub pickup: Handle<AudioSource>,
    pub enter: Handle<AudioSource>,
    pub busted: Handle<AudioSource>,
    pub siren: Handle<AudioSource>,
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load);
    }
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Sfx {
        pickup: assets.load("sounds/pickup.ogg"),
        enter: assets.load("sounds/enter.ogg"),
        busted: assets.load("sounds/busted.ogg"),
        siren: assets.load("sounds/siren.ogg"),
    });
}

/// Fire and forget. The entity despawns itself when the clip ends.
pub fn play(commands: &mut Commands, clip: &Handle<AudioSource>) {
    commands.spawn((
        AudioPlayer::new(clip.clone()),
        PlaybackSettings::DESPAWN,
    ));
}
