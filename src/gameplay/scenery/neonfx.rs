//! Ambient one-off effects for the Neon District: the city-wide power surge
//! and the rare glitch shimmer.
//!
//! Power surge ([`NeonSurge`]): every ~10 seconds the district's grid spikes
//! — the camera's whole post-processing stack (bloom, chromatic aberration,
//! vignette) eases up to a hand-tuned "overdriven" set of values, holds for a
//! beat, and eases back down. The surge level is published as a resource so
//! other neon dressing (the street signs in `signs.rs`) can flare in sync,
//! which is what actually feeds the boosted bloom. Base values are captured
//! from the camera when a surge starts and restored exactly when it ends, so
//! the effect never drifts the defaults (and plays nice with the dev tools).
//!
//! Glitch (`Scenery::Glitch`): once in a while, one or two board-wide
//! magenta shimmer bands blink across the screen for a fraction of a second
//! — the holo-grid hiccuping. Deliberately rare and faint.

use bevy::post_process::bloom::Bloom;
use bevy::post_process::effect_stack::{ChromaticAberration, Vignette};
use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::grid;
use crate::core::palette;
use crate::gameplay::level::{Flora, Level, LevelEntity, Rng, Scenery};

/// Glitch bands sit above everything in the world, below the UI.
const GLITCH_Z: f32 = 8.5;
/// Mean seconds between glitch moments (randomized widely).
const GLITCH_EVERY: f32 = 11.0;
const GLITCH_LIFE: f32 = 0.14;

/// Seconds between power surges (randomized within the range) — a rare
/// event, not a metronome.
const SURGE_EVERY: (f32, f32) = (20.0, 35.0);
/// The surge envelope: a long, creeping ease up, a proper hold overdriven,
/// then an ease back down that takes its time but resolves quicker than the
/// build-up did.
const SURGE_RISE: f32 = 6.0;
const SURGE_HOLD: f32 = 3.0;
const SURGE_FALL: f32 = 4.0;
/// How fast a surge bleeds off when the level ends or the game pauses
/// mid-spike (per second).
const SURGE_CANCEL: f32 = 2.0;

/// The post-FX stack at full surge — the hand-tuned "overdriven" look.
/// Only the fields that differ from the camera's defaults are listed; the
/// rest lerp from themselves to themselves.
const SURGE_BLOOM_INTENSITY: f32 = 1.0;
const SURGE_CA_INTENSITY: f32 = 0.04;
const SURGE_VIGNETTE_INTENSITY: f32 = 0.8;
const SURGE_VIGNETTE_RADIUS: f32 = 0.51;
const SURGE_VIGNETTE_SMOOTHNESS: f32 = 2.67;
const SURGE_VIGNETTE_EDGE: f32 = 0.59;

/// The district's current power-surge level, 0 (calm) to 1 (full spike).
/// Written by [`run_power_surge`]; read by the sign flares in `signs.rs`.
#[derive(Resource, Default)]
pub struct NeonSurge(pub f32);

#[derive(Component)]
struct GlitchBand {
    timer: Timer,
}

/// Countdown clocks; ticking only while the level declares the effect.
#[derive(Resource, Default)]
struct FxClocks {
    glitch: f32,
    /// Seconds until the next surge begins.
    surge_wait: f32,
    /// Seconds into the current surge; `None` between surges.
    surge_age: Option<f32>,
}

/// The camera's own post-FX values, captured when a surge starts so the ramp
/// lerps from (and restores to) exactly what was there — including any
/// dev-tool tweaks.
struct FxBase {
    bloom_intensity: f32,
    ca_intensity: f32,
    vignette_intensity: f32,
    vignette_radius: f32,
    vignette_smoothness: f32,
    vignette_edge: f32,
}

pub struct NeonFxPlugin;

impl Plugin for NeonFxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FxClocks>()
            .init_resource::<NeonSurge>()
            .add_systems(Update, run_glitch.run_if(in_state(GameState::Playing)))
            // Ungated: a surge must keep easing back down after the level
            // ends or the game pauses mid-spike.
            .add_systems(Update, run_power_surge);
    }
}

/// Smoothstep for the surge ramps.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Drives the surge clock and eases the camera's post-FX stack toward the
/// overdriven values and back. Runs in every state so an interrupted surge
/// always bleeds off and the camera lands back on its exact defaults.
fn run_power_surge(
    time: Res<Time>,
    state: Res<State<GameState>>,
    level: Option<Res<Level>>,
    mut clocks: ResMut<FxClocks>,
    mut surge: ResMut<NeonSurge>,
    mut base: Local<Option<FxBase>>,
    mut cameras: Query<(&mut Bloom, &mut ChromaticAberration, &mut Vignette)>,
) {
    let dt = time.delta_secs();
    let active = *state.get() == GameState::Playing
        && level.is_some_and(|level| level.def.flora == Flora::Neon);

    // Advance the clock into a target surge level.
    let mut target = 0.0;
    if active {
        match clocks.surge_age {
            Some(age) => {
                let age = age + dt;
                if age >= SURGE_RISE + SURGE_HOLD + SURGE_FALL {
                    clocks.surge_age = None;
                    let mut rng = Rng::from_time();
                    clocks.surge_wait = rng.range(SURGE_EVERY.0, SURGE_EVERY.1);
                } else {
                    clocks.surge_age = Some(age);
                    target = if age < SURGE_RISE {
                        smooth(age / SURGE_RISE)
                    } else if age < SURGE_RISE + SURGE_HOLD {
                        1.0
                    } else {
                        1.0 - smooth((age - SURGE_RISE - SURGE_HOLD) / SURGE_FALL)
                    };
                }
            }
            None => {
                clocks.surge_wait -= dt;
                if clocks.surge_wait <= 0.0 {
                    clocks.surge_age = Some(0.0);
                }
            }
        }
    } else {
        // Not a neon level (or not playing): cancel any surge in flight.
        clocks.surge_age = None;
    }

    // The applied level chases the target so cancellation is a fade too.
    let s = if active {
        target
    } else {
        (surge.0 - SURGE_CANCEL * dt).max(0.0)
    };
    if s == 0.0 && surge.0 == 0.0 {
        return; // Calm and already restored: leave the camera alone.
    }
    surge.0 = s;

    let Ok((mut bloom, mut ca, mut vignette)) = cameras.single_mut() else {
        return;
    };
    // First surge frame: remember what the stack looked like at rest.
    let rest = base.get_or_insert_with(|| FxBase {
        bloom_intensity: bloom.intensity,
        ca_intensity: ca.intensity,
        vignette_intensity: vignette.intensity,
        vignette_radius: vignette.radius,
        vignette_smoothness: vignette.smoothness,
        vignette_edge: vignette.edge_compensation,
    });
    let lerp = |from: f32, to: f32| from + (to - from) * s;
    bloom.intensity = lerp(rest.bloom_intensity, SURGE_BLOOM_INTENSITY);
    ca.intensity = lerp(rest.ca_intensity, SURGE_CA_INTENSITY);
    vignette.intensity = lerp(rest.vignette_intensity, SURGE_VIGNETTE_INTENSITY);
    vignette.radius = lerp(rest.vignette_radius, SURGE_VIGNETTE_RADIUS);
    vignette.smoothness = lerp(rest.vignette_smoothness, SURGE_VIGNETTE_SMOOTHNESS);
    vignette.edge_compensation = lerp(rest.vignette_edge, SURGE_VIGNETTE_EDGE);
    // Fully settled: the stack is back to its exact rest values. Forget the
    // capture so tweaks made between surges (dev tools) become the new base.
    if s == 0.0 {
        *base = None;
    }
}

fn run_glitch(
    mut commands: Commands,
    time: Res<Time>,
    level: Res<Level>,
    mut clocks: ResMut<FxClocks>,
    mut bands: Query<(Entity, &mut GlitchBand, &mut Sprite)>,
) {
    for (entity, mut band, mut sprite) in &mut bands {
        if band.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        // A hard blink-out halfway through reads more "digital" than a fade.
        let visible = band.timer.fraction() < 0.5;
        sprite.color = sprite.color.with_alpha(if visible { 0.07 } else { 0.035 });
    }

    if !level.def.scenery.iter().any(|s| matches!(s, Scenery::Glitch)) {
        return;
    }
    clocks.glitch -= time.delta_secs();
    if clocks.glitch > 0.0 {
        return;
    }
    let mut rng = Rng::from_time();
    clocks.glitch = GLITCH_EVERY * rng.range(0.5, 1.8);
    let board = grid::board_size();
    let bands_now = 1 + (rng.next_f32() * 2.0) as u32;
    for _ in 0..bands_now {
        let y = rng.range(-board.y / 2.0, board.y / 2.0);
        let height = rng.range(3.0, 9.0);
        commands.spawn((
            GlitchBand {
                timer: Timer::from_seconds(GLITCH_LIFE, TimerMode::Once),
            },
            LevelEntity,
            Sprite::from_color(
                palette::neon_magenta().with_alpha(0.07),
                Vec2::new(board.x + 40.0, height),
            ),
            Transform::from_xyz(rng.range(-8.0, 8.0), y, GLITCH_Z),
        ));
    }
}
