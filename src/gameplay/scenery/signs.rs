//! Neon sign posts scattered through the Neon District (`Flora::Neon`) the
//! way pines are scattered through winter boards.
//!
//! Each sign is a small assembly of flat sprites: a dark mast, a glowing
//! glass rectangle in the cyan or magenta accent, and a brighter core strip
//! that carries the "tube" read. Signs breathe on their own clocks — a slow,
//! smooth brightness wave that pushes the tube past 1.0 into HDR at its
//! peaks (so the bloom catches it, each sign on its own beat), occasionally
//! broken by a rapid stutter like a tube about to give out. During a city
//! power surge (`neonfx::NeonSurge`) every sign flares far harder — the
//! street itself is what feeds the surged bloom.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::grid;
use crate::core::palette;
use crate::gameplay::level::{self, Flora, Level, LevelEntity, Rng};

use super::neonfx::NeonSurge;

/// Signs per board cell (random within range) — a busy district.
const SIGNS_PER_CELL: (f32, f32) = (0.05, 0.07);
/// Signs stand with the other street furniture.
const SIGN_Z: f32 = 0.55;

/// The glowing parts of one sign; the mast never flickers.
#[derive(Component)]
struct SignGlow {
    /// Base alpha of this part (the core strip runs brighter than the glass).
    base_alpha: f32,
    /// Per-sign clock offset so the street never stutters in unison.
    phase: f32,
    /// Radians per second of this sign's smooth brightness wave.
    pulse_speed: f32,
    /// How far past 1.0 the wave can push the color: the tube strip flares
    /// hard, the glass panel only warms.
    flare: f32,
    /// The part's accent, kept in linear space for the HDR multiply. (The
    /// Neon District's palette never flips mid-level, so spawn-time is fine.)
    accent: LinearRgba,
}

pub struct SignsPlugin;

impl Plugin for SignsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_signs)
            .add_systems(Update, flicker.run_if(in_state(GameState::Playing)));
    }
}

fn spawn_signs(
    mut commands: Commands,
    level: Res<Level>,
    existing: Query<(), With<SignGlow>>,
) {
    // Re-entering `Playing` from a restart; the signs already exist.
    if !existing.is_empty() {
        return;
    }
    if level.def.flora != Flora::Neon {
        return;
    }
    let occupied = level::occupied_cells(level.def);
    let mut rng = Rng::from_time();
    let dims = grid::dims();
    let count =
        ((dims.x * dims.y) as f32 * rng.range(SIGNS_PER_CELL.0, SIGNS_PER_CELL.1)) as u32;

    for _ in 0..count {
        let Some(base) = level::sample_free_position(&mut rng, &occupied, 14.0) else {
            continue;
        };
        let magenta = rng.next_f32() < 0.45;
        let accent = if magenta { palette::neon_magenta() } else { palette::neon_cyan() };
        let phase = rng.range(0.0, 100.0);
        let pulse_speed = rng.range(0.6, 1.4);
        let width = rng.range(14.0, 24.0);
        let height = rng.range(9.0, 14.0);
        let mast_h = rng.range(14.0, 22.0);

        // Mast, from the street up under the panel.
        commands.spawn((
            LevelEntity,
            Sprite::from_color(palette::rock(), Vec2::new(2.4, mast_h)),
            Transform::from_translation((base + Vec2::new(0.0, mast_h / 2.0)).extend(SIGN_Z)),
        ));
        // Glass panel and its brighter tube strip.
        let panel_y = mast_h + height / 2.0;
        commands.spawn((
            SignGlow {
                base_alpha: 0.5,
                phase,
                pulse_speed,
                flare: 0.5,
                accent: accent.to_linear(),
            },
            LevelEntity,
            Sprite::from_color(accent.with_alpha(0.5), Vec2::new(width, height)),
            Transform::from_translation((base + Vec2::new(0.0, panel_y)).extend(SIGN_Z + 0.01)),
        ));
        commands.spawn((
            SignGlow {
                base_alpha: 0.95,
                phase,
                pulse_speed,
                flare: 1.6,
                accent: accent.to_linear(),
            },
            LevelEntity,
            Sprite::from_color(
                accent.with_alpha(0.95),
                Vec2::new(width * 0.62, height * 0.28),
            ),
            Transform::from_translation((base + Vec2::new(0.0, panel_y)).extend(SIGN_Z + 0.02)),
        ));
    }
}

/// The street breathing: each sign rides a slow, smooth brightness wave that
/// pushes its tube past 1.0 into HDR at the peaks — enough for the bloom to
/// pick out one or two flaring signs at any moment. A power surge multiplies
/// the flare across the whole street at once. Every few seconds a sign also
/// runs a short stutter burst (rapid square-wave dips), like a tube about to
/// give out.
fn flicker(time: Res<Time>, surge: Res<NeonSurge>, mut glows: Query<(&SignGlow, &mut Sprite)>) {
    let t = time.elapsed_secs();
    for (glow, mut sprite) in &mut glows {
        let local = t + glow.phase;
        // One ~0.6s stutter window out of every ~5s, per sign.
        let in_burst = (local * 0.2).fract() < 0.12;
        let dim = if in_burst && (local * 17.0).fract() < 0.4 { 0.35 } else { 1.0 };
        // Squaring the wave keeps signs near their base glow most of the
        // time with short, smooth swells at the crest.
        let wave = 0.5 + 0.5 * (local * glow.pulse_speed).sin();
        let swell = wave * wave;
        let boost = 1.0 + glow.flare * swell * (0.35 + 3.5 * surge.0);
        let color = glow.accent * boost;
        sprite.color = Color::from(color.with_alpha(glow.base_alpha * dim));
    }
}
