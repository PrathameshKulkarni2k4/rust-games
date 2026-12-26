//! Graphics quality: one key, three levels, so lag can be measured rather than
//! guessed at.
//!
//! F1 cycles High -> No shadows -> No shadows, no bloom -> High.
//!
//! The reason this exists: the shadow pass draws every caster once per cascade,
//! and bloom is a full-screen post pass. Those two are the expensive things in
//! this scene, and being able to switch them off one at a time turns "it's
//! laggy" into "it's the shadows" or "it's the bloom".

use bevy::pbr::ScreenSpaceAmbientOcclusion;
use bevy::render::view::Msaa;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;

use crate::shared::GameSet;

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    #[default]
    High,
    NoShadows,
    Low,
}

impl Quality {
    fn next(self) -> Quality {
        match self {
            Quality::High => Quality::NoShadows,
            Quality::NoShadows => Quality::Low,
            Quality::Low => Quality::High,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Quality::High => "high",
            Quality::NoShadows => "no shadows",
            Quality::Low => "low",
        }
    }

    fn shadows(self) -> bool {
        matches!(self, Quality::High)
    }

    fn bloom(self) -> bool {
        !matches!(self, Quality::Low)
    }
}

pub fn cycle_quality(
    keys: Res<ButtonInput<KeyCode>>,
    mut quality: ResMut<Quality>,
) {
    if keys.just_pressed(KeyCode::F1) {
        *quality = quality.next();
    }
}

/// Apply the level to the sun and the camera.
pub fn apply_quality(
    quality: Res<Quality>,
    mut commands: Commands,
    mut suns: Query<&mut DirectionalLight, Without<crate::sky::Headlight>>,
    mut cameras: Query<(Entity, &mut Bloom, &mut Msaa), With<crate::camera::ThirdPersonCamera>>,
) {
    if !quality.is_changed() {
        return;
    }
    for mut sun in &mut suns {
        sun.shadow_maps_enabled = quality.shadows();
    }
    for (entity, mut bloom, mut msaa) in &mut cameras {
        bloom.intensity = if quality.bloom() { 0.15 } else { 0.0 };
        // ambient occlusion is a full-screen depth pass; it goes at the lowest level
        if quality.bloom() {
            // SSAO requires MSAA off, so they trade places
            commands.entity(entity).insert(ScreenSpaceAmbientOcclusion::default());
            *msaa = Msaa::Off;
        } else {
            commands.entity(entity).remove::<ScreenSpaceAmbientOcclusion>();
            *msaa = Msaa::Sample4;
        }
    }
}

pub struct QualityPlugin;

impl Plugin for QualityPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Quality>()
            .add_systems(Update, (cycle_quality, apply_quality).chain().in_set(GameSet::Camera));
    }
}
