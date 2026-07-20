//! Ambient snowfall for levels that declare `Scenery::Snowfall`.
//!
//! A few dozen flat snow-colored dots drift down the board, each with its
//! own speed, size, and a gentle sine sway; flakes wrap back to the top so
//! the fall never ends. Deliberately sparse and slow — a hush, not a storm.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::grid;
use crate::core::palette;
use crate::core::textures::CircleTexture;
use crate::gameplay::level::{Level, LevelEntity, Rng, Scenery};

/// Flakes per board cell — density stays even across board sizes.
const FLAKES_PER_CELL: f32 = 0.27;
/// Above towers and enemies, below bolts and UI — snow falls in front.
const SNOW_Z: f32 = 5.5;

#[derive(Component)]
struct Snowflake {
    /// Fall speed in world units per second.
    fall: f32,
    /// Sway amplitude and angular frequency of the horizontal drift.
    sway: f32,
    frequency: f32,
    phase: f32,
    /// The flake's anchor column; sway oscillates around it.
    anchor_x: f32,
}

pub struct SnowPlugin;

impl Plugin for SnowPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_snow)
            .add_systems(Update, drift.run_if(in_state(GameState::Playing)));
    }
}

fn spawn_snow(
    mut commands: Commands,
    circle: Res<CircleTexture>,
    level: Res<Level>,
    existing: Query<(), With<Snowflake>>,
) {
    // Re-entering `Playing` from a restart; the snow already exists.
    if !existing.is_empty() {
        return;
    }
    if !level.def.scenery.iter().any(|s| matches!(s, Scenery::Snowfall)) {
        return;
    }
    let dims = grid::dims();
    let half_width = grid::board_size().x / 2.0;
    let half_height = grid::board_size().y / 2.0;
    let mut rng = Rng::from_time();
    let flakes = ((dims.x * dims.y) as f32 * FLAKES_PER_CELL) as usize;
    for _ in 0..flakes {
        let anchor_x = rng.range(-half_width, half_width);
        let size = rng.range(1.4, 3.2);
        // Bigger flakes read as closer: they fall faster and show stronger.
        let depth = (size - 1.4) / 1.8;
        commands.spawn((
            Snowflake {
                fall: 14.0 + depth * 22.0 + rng.range(0.0, 6.0),
                sway: rng.range(4.0, 11.0),
                frequency: rng.range(0.4, 0.9),
                phase: rng.range(0.0, std::f32::consts::TAU),
                anchor_x,
            },
            LevelEntity,
            circle.sprite(palette::snow().with_alpha(0.5 + depth * 0.4), size),
            Transform::from_xyz(anchor_x, rng.range(-half_height, half_height), SNOW_Z),
        ));
    }
}

fn drift(time: Res<Time>, mut flakes: Query<(&Snowflake, &mut Transform)>) {
    let half_height = grid::board_size().y / 2.0;
    let t = time.elapsed_secs();
    for (flake, mut transform) in &mut flakes {
        transform.translation.y -= flake.fall * time.delta_secs();
        transform.translation.x =
            flake.anchor_x + (t * flake.frequency + flake.phase).sin() * flake.sway;
        // Slip off the bottom edge, return above the top.
        if transform.translation.y < -half_height - 8.0 {
            transform.translation.y = half_height + 8.0;
        }
    }
}
