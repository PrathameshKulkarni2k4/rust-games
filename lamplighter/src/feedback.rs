//! Feel: a shake and a flash, both decaying, both driven from one resource.
//!
//! The camera in this game is static, so the shake is applied to it in a single
//! system — there is no follow rig to fight with.

use bevy::prelude::*;

use crate::shared::GameSet;

#[derive(Resource, Default)]
pub struct Feedback {
    pub shake: f32,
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

/// The only thing that moves the camera.
pub fn shake_camera(feedback: Res<Feedback>, time: Res<Time>, mut cameras: Query<&mut Transform, With<Camera2d>>) {
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };

    if feedback.shake <= 0.0 {
        camera.translation.x = 0.0;
        camera.translation.y = 0.0;
        return;
    }

    let elapsed = time.elapsed_secs();
    let amplitude = feedback.shake * 14.0;
    camera.translation.x = (elapsed * 41.0).sin() * amplitude;
    camera.translation.y = (elapsed * 57.0).cos() * amplitude;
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
            .add_systems(Update, (decay.in_set(GameSet::Ui), shake_camera.in_set(GameSet::Render)));
    }
}
