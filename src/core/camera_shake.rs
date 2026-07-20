//! Trauma-based camera shake.
//!
//! Gameplay adds trauma via [`CameraShake::add`]; every frame the trauma
//! decays and the camera is offset by layered sine waves scaled by trauma²,
//! so shakes ramp in hard and ease out smoothly instead of cutting off. The
//! camera's rest pose is the [`CameraRig`]'s pan (the player may have zoomed
//! and panned), so the offset is written absolutely on top of it — nothing
//! accumulates.

use bevy::prelude::*;

use crate::core::camera::CameraRig;

/// Trauma lost per second.
const DECAY: f32 = 1.3;
/// Camera offset in world units at full trauma.
const MAX_OFFSET: f32 = 12.0;
/// Camera roll in radians at full trauma.
const MAX_ANGLE: f32 = 0.010;

#[derive(Resource, Default)]
pub struct CameraShake {
    trauma: f32,
}

impl CameraShake {
    /// Adds trauma in 0..1; effects scale with trauma², so small bumps stay
    /// subtle and only big hits really rattle the screen.
    pub fn add(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).min(1.0);
    }
}

pub struct CameraShakePlugin;

impl Plugin for CameraShakePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraShake>()
            // Runs in every state so a shake keeps easing out over the
            // pause or game-over overlay instead of freezing mid-jolt.
            .add_systems(Update, apply_shake);
    }
}

fn apply_shake(
    time: Res<Time>,
    rig: Res<CameraRig>,
    mut shake: ResMut<CameraShake>,
    mut cameras: Query<&mut Transform, With<Camera2d>>,
) {
    let Ok(mut transform) = cameras.single_mut() else {
        return;
    };
    shake.trauma = (shake.trauma - DECAY * time.delta_secs()).max(0.0);
    let amount = shake.trauma * shake.trauma;
    if amount < 1e-4 {
        transform.translation.x = rig.pan.x;
        transform.translation.y = rig.pan.y;
        transform.rotation = Quat::IDENTITY;
        return;
    }
    // Layered sines at incommensurate frequencies read as smooth random
    // motion (~4-6 Hz) with no discontinuities.
    let t = time.elapsed_secs();
    let x = (t * 27.0).sin() + 0.5 * (t * 41.3 + 1.7).sin();
    let y = (t * 31.7 + 4.2).sin() + 0.5 * (t * 38.9 + 2.3).sin();
    transform.translation.x = rig.pan.x + x / 1.5 * MAX_OFFSET * amount;
    transform.translation.y = rig.pan.y + y / 1.5 * MAX_OFFSET * amount;
    transform.rotation = Quat::from_rotation_z((t * 23.0 + 0.9).sin() * MAX_ANGLE * amount);
}
