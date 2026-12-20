//! Feel: the two cheapest ways to make an event land are a shake and a flash.
//!
//! Both live in one resource, both decay every frame, and neither touches the
//! camera transform directly — `follow_camera` reads the shake and adds it to its
//! own target, so there is still only one authority over the rig.

use bevy::prelude::*;

use crate::shared::GameSet;

#[derive(Resource, Default)]
pub struct Feedback {
    /// 0.0 calm, ~0.7 a hard knock.
    pub shake: f32,
    /// 0.0 clear, ~0.6 a white flash.
    pub flash: f32,
}

#[derive(Component)]
pub struct FlashOverlay;

pub fn setup_overlay(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 0.95, 0.85, 0.0)),
        FlashOverlay,
    ));
}

pub fn decay(
    time: Res<Time>,
    mut feedback: ResMut<Feedback>,
    mut overlay: Query<&mut BackgroundColor, With<FlashOverlay>>,
) {
    let dt = time.delta_secs();
    feedback.shake = (feedback.shake - dt * 2.4).max(0.0);
    feedback.flash = (feedback.flash - dt * 2.8).max(0.0);

    if let Ok(mut background) = overlay.single_mut() {
        background.0 = Color::srgba(1.0, 0.95, 0.85, feedback.flash.min(1.0) * 0.55);
    }
}

/// A deterministic wobble: two incommensurate sines, so it never looks like a
/// clean oscillation.
pub fn shake_offset(feedback: &Feedback, elapsed: f32) -> Vec3 {
    if feedback.shake <= 0.0 {
        return Vec3::ZERO;
    }
    let amplitude = feedback.shake * 0.85;
    Vec3::new(
        (elapsed * 37.0).sin(),
        (elapsed * 51.0).cos(),
        (elapsed * 29.0).sin(),
    ) * amplitude
}

pub fn hit(feedback: &mut Feedback, shake: f32, flash: f32) {
    feedback.shake = feedback.shake.max(shake);
    feedback.flash = feedback.flash.max(flash);
}

pub struct FeedbackPlugin;

impl Plugin for FeedbackPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Feedback>()
            .add_systems(Startup, setup_overlay)
            .add_systems(Update, decay.in_set(GameSet::Ui));
    }
}
