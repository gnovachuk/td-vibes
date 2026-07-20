//! The game camera: board fitting, zooming, and panning.
//!
//! Boards differ in size per level, so on entering `Playing` the projection's
//! auto-fit is pointed at the current board. During a run the mouse wheel
//! zooms in (bigger boards are fine detail now) and WASD pans while zoomed;
//! [`CameraRig`] holds the desired pan/zoom, and `camera_shake` composes its
//! jitter on top of the rig's pan every frame — so shake and panning never
//! fight over the transform.
//!
//! The camera also owns the post-processing stack: a gentle bloom (which the
//! HDR-boosted lightning flashes lean on), a whisper of chromatic aberration
//! (Bevy's is radial, so it grows toward the screen edges and leaves the
//! center untouched), and a soft vignette that reads as overhead lighting on
//! the board. All three are tuned to stay subtle; no tonemapper is added, so
//! the palette's exact colors are preserved.

use bevy::camera::{Hdr, ScalingMode};
use bevy::core_pipeline::tonemapping::DebandDither;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::post_process::effect_stack::{ChromaticAberration, Vignette};
use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::grid;

/// Breathing room around the board when fully zoomed out, in world units.
const FIT_PADDING: f32 = 48.0;
/// How far in the wheel can zoom (fraction of the full-board view).
const MIN_ZOOM: f32 = 0.35;
/// Zoom change per scroll-line.
const ZOOM_STEP: f32 = 0.08;
/// Pan speed at full zoom-in, world units per second (scales with zoom).
const PAN_SPEED: f32 = 1400.0;

/// The camera's rest pose: where the player has panned and how far they have
/// zoomed. `camera_shake` reads this as the base it offsets from.
#[derive(Resource)]
pub struct CameraRig {
    pub pan: Vec2,
    /// 1.0 shows the whole board; smaller is closer.
    pub zoom: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraRig>()
            .add_systems(Startup, spawn_camera)
            .add_systems(OnEnter(GameState::Playing), fit_board)
            // Menus lay themselves out for the design resolution.
            .add_systems(OnEnter(GameState::MainMenu), reset_view)
            .add_systems(OnEnter(GameState::LevelSelect), reset_view)
            .add_systems(OnEnter(GameState::Skills), reset_view)
            .add_systems(Update, zoom_and_pan.run_if(in_state(GameState::Playing)));
    }
}

fn spawn_camera(mut commands: Commands) {
    // Show at least the design resolution, whatever the window shape; extra
    // space letterboxes with the background color.
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: fit(grid::DEFAULT_GRID),
            ..OrthographicProjection::default_2d()
        }),
        // --- Post-processing stack ---
        // Bloom needs an HDR render target; sprites brighter than 1.0 (the
        // lightning flashes) glow, everything else picks up a faint diffusion.
        Hdr,
        Bloom {
            intensity: 0.3,
            prefilter: BloomPrefilter {
                threshold: 1.0,
                threshold_softness: 0.2,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::OLD_SCHOOL
        },
        // Radial color fringing, zero at the center and strongest at the
        // screen edges (fraction of the window size).
        ChromaticAberration {
            intensity: 0.005,
            ..default()
        },
        // A soft dark falloff toward the corners: cheap overhead "lighting"
        // that keeps focus on the board.
        Vignette {
            intensity: 0.79,
            radius: 0.65,
            smoothness: 1.4,
            roundness: 1.0,
            edge_compensation: 1.0,
            ..default()
        },
        // Bloom's gradients band on flat fills without dithering.
        DebandDither::Enabled,
    ));
}

fn fit(dims: IVec2) -> ScalingMode {
    let board = dims.as_vec2() * grid::TILE;
    ScalingMode::AutoMin {
        min_width: board.x + FIT_PADDING,
        min_height: board.y + FIT_PADDING,
    }
}

/// Point the auto-fit at the current board. Idempotent, so re-entering
/// `Playing` from pause or a restart doesn't disturb the player's zoom.
fn fit_board(mut cameras: Query<&mut Projection, With<Camera2d>>) {
    let Ok(mut projection) = cameras.single_mut() else {
        return;
    };
    if let Projection::Orthographic(ortho) = &mut *projection {
        ortho.scaling_mode = fit(grid::dims());
    }
}

fn reset_view(mut rig: ResMut<CameraRig>, mut cameras: Query<&mut Projection, With<Camera2d>>) {
    *rig = CameraRig::default();
    grid::set_dims(grid::DEFAULT_GRID);
    let Ok(mut projection) = cameras.single_mut() else {
        return;
    };
    if let Projection::Orthographic(ortho) = &mut *projection {
        ortho.scaling_mode = fit(grid::DEFAULT_GRID);
        ortho.scale = 1.0;
    }
}

fn zoom_and_pan(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    mut rig: ResMut<CameraRig>,
    mut cameras: Query<&mut Projection, With<Camera2d>>,
) {
    for event in wheel.read() {
        let lines = match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y / 24.0,
        };
        rig.zoom = (rig.zoom - lines * ZOOM_STEP).clamp(MIN_ZOOM, 1.0);
    }

    let mut direction = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        direction.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        direction.y -= 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
        direction.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        direction.x += 1.0;
    }
    if direction != Vec2::ZERO && rig.zoom < 0.999 {
        let step = PAN_SPEED * rig.zoom * time.delta_secs();
        rig.pan += direction.normalize() * step;
    }

    // The view shrinks with zoom, so the camera may wander by what the zoom
    // freed up; at full zoom-out it snaps back to center.
    let limit = (grid::board_size() * (1.0 - rig.zoom) / 2.0).max(Vec2::ZERO);
    rig.pan = rig.pan.clamp(-limit, limit);

    let Ok(mut projection) = cameras.single_mut() else {
        return;
    };
    if let Projection::Orthographic(ortho) = &mut *projection {
        ortho.scale = rig.zoom;
    }
}
