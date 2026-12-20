//! Sound. Short generated clips in `assets/sounds/` — no external sourcing, no
//! licensing questions.
//!
//! There is deliberately **no continuous engine loop**. A drone that plays the
//! whole time you are driving is the single most fatiguing thing in the mix, and
//! a loop I cannot audition is a liability rather than an asset. The car is
//! silent; the world reacts to events instead.
//!
//! A one-shot is one line: spawn an `AudioPlayer` with `PlaybackSettings::DESPAWN`
//! so the entity cleans itself up when the clip finishes.

use bevy::audio::{AudioSink, AudioSource, PlaybackSettings};
use bevy::prelude::*;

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

/// The looping police siren: on while somebody is chasing you, off when the heat
/// dies down.
#[derive(Component)]
pub struct SirenLoop {
    playing: bool,
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (load, spawn_siren).chain())
            .add_systems(Update, (toggle_mute, siren_audio));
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

/// Fire and forget, unless the player has muted the game.
pub fn play(commands: &mut Commands, sfx: &Sfx, clip: &Handle<AudioSource>) {
    if sfx.muted {
        return;
    }
    commands.spawn((AudioPlayer::new(clip.clone()), PlaybackSettings::DESPAWN));
}

pub fn toggle_mute(keys: Res<ButtonInput<KeyCode>>, mut sfx: ResMut<Sfx>) {
    if keys.just_pressed(KeyCode::KeyM) {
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
