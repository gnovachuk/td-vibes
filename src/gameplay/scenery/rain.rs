//! Neon rain for levels that declare `Scenery::NeonRain`.
//!
//! Thin, slightly angled streaks fall fast across the board — the snowfall's
//! hurried city cousin — and every so often a drop "lands": a faint ring
//! blinks outward on the ground and fades. Sparse on purpose; the rain is
//! atmosphere, not weather.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::grid;
use crate::core::palette;
use crate::core::textures::CircleTexture;
use crate::gameplay::level::{Level, LevelEntity, Rng, Scenery};

/// Streaks per board cell.
const STREAKS_PER_CELL: f32 = 0.14;
/// Horizontal drift per unit fall — the whole rain leans one way.
const SLANT: f32 = 0.18;
/// Streaks fall in front of the world like snow does.
const RAIN_Z: f32 = 5.5;
/// Ripples live on the ground, just above the grid lines.
const RIPPLE_Z: f32 = 0.45;
const RIPPLE_LIFE: f32 = 0.7;
/// Mean seconds between ripple spawns (one drop landing somewhere).
const RIPPLE_EVERY: f32 = 0.35;

#[derive(Component)]
struct RainStreak {
    fall: f32,
    anchor_x: f32,
}

/// An expanding, fading ring where a drop landed.
#[derive(Component)]
struct Ripple {
    timer: Timer,
}

/// Countdown to the next ripple; re-seeded randomly each time.
#[derive(Resource, Default)]
struct RippleClock(f32);

pub struct RainPlugin;

impl Plugin for RainPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RippleClock>()
            .add_systems(OnEnter(GameState::Playing), spawn_rain)
            .add_systems(
                Update,
                (fall, ripple).run_if(in_state(GameState::Playing)),
            );
    }
}

fn spawn_rain(
    mut commands: Commands,
    level: Res<Level>,
    existing: Query<(), With<RainStreak>>,
) {
    // Re-entering `Playing` from a restart; the rain already exists.
    if !existing.is_empty() {
        return;
    }
    if !level.def.scenery.iter().any(|s| matches!(s, Scenery::NeonRain)) {
        return;
    }
    let half = grid::board_size() / 2.0;
    let mut rng = Rng::from_time();
    let dims = grid::dims();
    let count = ((dims.x * dims.y) as f32 * STREAKS_PER_CELL) as usize;
    for _ in 0..count {
        let anchor_x = rng.range(-half.x, half.x);
        // Longer streaks read as closer: faster and slightly brighter.
        let length = rng.range(7.0, 16.0);
        let depth = (length - 7.0) / 9.0;
        let mut transform = Transform::from_xyz(
            anchor_x,
            rng.range(-half.y, half.y),
            RAIN_Z,
        );
        // Lean the streak to match its drift direction.
        transform.rotation = Quat::from_rotation_z(SLANT);
        commands.spawn((
            RainStreak {
                fall: 170.0 + depth * 130.0 + rng.range(0.0, 30.0),
                anchor_x,
            },
            LevelEntity,
            Sprite::from_color(
                palette::snow().with_alpha(0.28 + depth * 0.25),
                Vec2::new(1.2, length),
            ),
            transform,
        ));
    }
}

fn fall(time: Res<Time>, mut streaks: Query<(&RainStreak, &mut Transform)>) {
    let half = grid::board_size() / 2.0;
    for (streak, mut transform) in &mut streaks {
        let step = streak.fall * time.delta_secs();
        transform.translation.y -= step;
        transform.translation.x -= step * SLANT;
        if transform.translation.y < -half.y - 12.0 {
            transform.translation.y = half.y + 12.0;
            transform.translation.x = streak.anchor_x;
        }
    }
}

/// Spawns the occasional landing ring at a random spot and plays each one
/// out: expanding while fading, then gone.
fn ripple(
    mut commands: Commands,
    time: Res<Time>,
    circle: Res<CircleTexture>,
    level: Res<Level>,
    mut clock: ResMut<RippleClock>,
    mut ripples: Query<(Entity, &mut Ripple, &mut Transform, &mut Sprite)>,
) {
    for (entity, mut ripple, mut transform, mut sprite) in &mut ripples {
        if ripple.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        let t = ripple.timer.fraction();
        transform.scale = Vec3::splat(0.25 + 0.75 * t);
        sprite.color = sprite.color.with_alpha(0.16 * (1.0 - t));
    }

    if !level.def.scenery.iter().any(|s| matches!(s, Scenery::NeonRain)) {
        return;
    }
    clock.0 -= time.delta_secs();
    if clock.0 > 0.0 {
        return;
    }
    let mut rng = Rng::from_time();
    clock.0 = RIPPLE_EVERY * rng.range(0.4, 1.6);
    let half = grid::board_size() / 2.0 - Vec2::splat(12.0);
    let pos = Vec2::new(rng.range(-half.x, half.x), rng.range(-half.y, half.y));
    commands.spawn((
        Ripple {
            timer: Timer::from_seconds(RIPPLE_LIFE, TimerMode::Once),
        },
        LevelEntity,
        circle.sprite(palette::neon_cyan().with_alpha(0.16), 9.0),
        Transform::from_translation(pos.extend(RIPPLE_Z)).with_scale(Vec3::splat(0.25)),
    ));
}
