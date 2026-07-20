//! Wave configuration (loaded from the selected level's `.ron` file), the
//! spawn scheduler, and the spacebar wave controls: skip the countdown, then
//! rush the active wave in two paid stages — first press doubles enemy
//! speed, second press also doubles the spawn rate — each for a coin bonus.
//! The wave HUD and spacebar hint live in `crate::ui::hud::waves`.

use bevy::prelude::*;
use serde::Deserialize;

use crate::core::game_state::GameState;
use crate::core::textures::CircleTexture;
use crate::gameplay::economy::Money;
use crate::gameplay::enemy::{self, Dying, Enemy, EnemyKind};
use crate::gameplay::level::{Finale, Level};
use crate::gameplay::nexus::Nexus;
use crate::meta::progress::Progress;
use crate::meta::skills::{self, LastAward, Skills};

/// Enemy speed multiplier while a rush is active (stage 1+).
const RUSH_SPEED_MULTIPLIER: f32 = 2.0;
/// Spawn-schedule speedup at rush stage 2: remaining gaps between spawns
/// halve, so the rest of the wave arrives twice as densely.
const RUSH_SPAWN_MULTIPLIER: f32 = 2.0;
/// The number of paid rush stages per wave.
const RUSH_STAGES: u8 = 2;
/// The per-wave difficulty ramp: enemies gain one more durability layer
/// (shells on light kinds, armor plates on Brutes — see
/// `enemy::catalog::Layer`) every this-many waves, so waves 1..N stay plain
/// as an intro and the first layered wave is the (N+1)th. Coins only drop on
/// final death, so deeper layers raise threat WITHOUT feeding the player's
/// economy (unlike adding more enemies, which pays coins and funds towers).
const WAVES_PER_LAYER: usize = 3;
/// Cap on wave-granted layers, so late waves stay readable.
const MAX_WAVE_LAYERS: u32 = 3;
/// Coin bonus for a rush stage bought at the very start of a wave; it scales
/// down with how much of the wave is already dealt with.
const RUSH_BONUS_MAX: u32 = 40;
/// Breather between the boss dying and the victory screen appearing.
const VICTORY_DELAY: f32 = 2.5;

// --- Configuration -----------------------------------------------------------

#[derive(Resource, Deserialize)]
pub struct WaveConfig {
    /// Grace period before wave 1 so the player can build.
    pub first_wave_delay: f32,
    /// Delay between a wave being cleared and the next one starting.
    pub time_between_waves: f32,
    pub waves: Vec<Wave>,
}

#[derive(Deserialize)]
pub struct Wave {
    pub groups: Vec<SpawnGroup>,
}

/// `count` spawns of `enemy`, starting `start` seconds into the wave and
/// spaced `interval` seconds apart, entering from path `side` (levels with
/// one path can omit it).
#[derive(Deserialize)]
pub struct SpawnGroup {
    pub enemy: EnemyKind,
    pub count: u32,
    pub start: f32,
    pub interval: f32,
    #[serde(default)]
    pub side: usize,
}

/// Loads a level's wave file. A [`Finale::Bosses`] level gets the boss wave
/// appended — one boss per entrance path, simultaneously, HP/speed from
/// LevelDef. A [`Finale::Flood`] level's file already ends with its finale.
pub fn load_config(path: &str, path_count: usize, finale: Finale) -> WaveConfig {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("failed to read required wave config {path}: {e}"));
    let mut config: WaveConfig = ron::from_str(&text)
        .unwrap_or_else(|e| panic!("failed to parse wave config {path}: {e}"));
    if finale == Finale::Bosses {
        config.waves.push(Wave {
            groups: (0..path_count)
                .map(|side| SpawnGroup {
                    enemy: EnemyKind::Boss,
                    count: 1,
                    start: 0.0,
                    interval: 1.0,
                    side,
                })
                .collect(),
        });
    }
    config
}

// --- State -------------------------------------------------------------------

pub enum WavePhase {
    /// Waiting for the next wave; the wave at `wave_index` starts when the
    /// countdown expires.
    Countdown(Timer),
    /// The wave at `wave_index` is spawning or being fought.
    Active,
    /// The boss is dead and the level is won; a short breather before the
    /// victory screen appears.
    Cleared(Timer),
}

#[derive(Resource)]
pub struct WaveState {
    /// Index into `WaveConfig::waves` of the current (or next) wave.
    pub wave_index: usize,
    pub phase: WavePhase,
    /// How far the current wave has been rushed: 0 normal, 1 enemies move at
    /// 2x, 2 enemies also spawn twice as fast. Each stage is bought with a
    /// spacebar press and pays a coin bonus.
    pub rush: u8,
    /// Total spawns scheduled for the current wave, for the rush bonus.
    total_spawns: usize,
    /// Durability layers granted to this wave's non-boss enemies (see
    /// `WAVES_PER_LAYER`), refreshed when a wave goes active.
    extra_layers: u32,
    /// Remaining spawns for the active wave — `(time, kind, side)` — sorted
    /// by time *descending* so the next spawn can be popped off the end.
    pending: Vec<(f32, EnemyKind, usize)>,
    /// Seconds since the active wave started.
    elapsed: f32,
}

impl WaveState {
    pub fn new(config: &WaveConfig) -> Self {
        Self {
            wave_index: 0,
            phase: WavePhase::Countdown(Timer::from_seconds(
                config.first_wave_delay,
                TimerMode::Once,
            )),
            rush: 0,
            total_spawns: 0,
            extra_layers: 0,
            pending: Vec::new(),
            elapsed: 0.0,
        }
    }

    pub fn enemy_speed_multiplier(&self) -> f32 {
        if self.rush >= 1 { RUSH_SPEED_MULTIPLIER } else { 1.0 }
    }

    /// How fast the spawn schedule's clock runs (stage 2 halves the time
    /// between remaining spawns).
    fn spawn_rate_multiplier(&self) -> f32 {
        if self.rush >= RUSH_STAGES { RUSH_SPAWN_MULTIPLIER } else { 1.0 }
    }

    /// Coin bonus for buying a rush stage now, proportional to how much of
    /// the wave (pending spawns plus enemies still alive) is left. `mult` is
    /// the skill-tree rush multiplier.
    pub fn rush_bonus(&self, living: usize, mult: f32) -> u32 {
        if self.total_spawns == 0 {
            return 0;
        }
        let remaining = (self.pending.len() + living) as f32 / self.total_spawns as f32;
        (RUSH_BONUS_MAX as f32 * mult * remaining.clamp(0.0, 1.0)).round() as u32
    }
}

/// Durability layers for non-boss enemies in the wave at `wave_index`
/// (0-based): wave 1 is plain, then one more layer every `WAVES_PER_LAYER`
/// waves, capped at `MAX_WAVE_LAYERS`.
fn wave_extra_layers(wave_index: usize) -> u32 {
    ((wave_index / WAVES_PER_LAYER) as u32).min(MAX_WAVE_LAYERS)
}

/// Build the spawn schedule for one wave, sorted by time descending.
fn build_schedule(wave: &Wave) -> Vec<(f32, EnemyKind, usize)> {
    let mut schedule: Vec<(f32, EnemyKind, usize)> = wave
        .groups
        .iter()
        .flat_map(|group| {
            (0..group.count)
                .map(|i| (group.start + i as f32 * group.interval, group.enemy, group.side))
        })
        .collect();
    schedule.sort_by(|a, b| b.0.total_cmp(&a.0));
    schedule
}

// --- Systems -----------------------------------------------------------------

pub struct WavesPlugin;

impl Plugin for WavesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (handle_space, run_waves)
                .chain()
                .run_if(in_state(GameState::Playing)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn run_waves(
    mut commands: Commands,
    time: Res<Time>,
    config: Res<WaveConfig>,
    level: Res<Level>,
    circle: Res<CircleTexture>,
    mut state: ResMut<WaveState>,
    mut progress: ResMut<Progress>,
    mut skills: ResMut<Skills>,
    living: Query<(), Or<(With<Enemy>, With<Dying>)>>,
    nexus: Query<&Nexus>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    match &mut state.phase {
        WavePhase::Countdown(timer) => {
            if timer.tick(time.delta()).is_finished() {
                state.pending = build_schedule(&config.waves[state.wave_index]);
                state.total_spawns = state.pending.len();
                state.extra_layers = wave_extra_layers(state.wave_index);
                state.elapsed = 0.0;
                state.rush = 0;
                state.phase = WavePhase::Active;
            }
        }
        WavePhase::Active => {
            // At rush stage 2 the schedule clock runs double speed, which
            // halves the remaining gaps between spawns.
            let spawn_rate = state.spawn_rate_multiplier();
            state.elapsed += time.delta_secs() * spawn_rate;
            // Spawns are deferred commands — they won't appear in `living`
            // until the next frame. If we treat "pending empty + living empty"
            // as cleared on the same frame we spawn (e.g. the single boss),
            // we'd skip straight to victory.
            let mut spawned_now = false;
            while state
                .pending
                .last()
                .is_some_and(|&(at, ..)| at <= state.elapsed)
            {
                let (_, kind, side) = state.pending.pop().unwrap();
                enemy::spawn_enemy(&mut commands, &circle, &level, kind, side, state.extra_layers);
                spawned_now = true;
            }
            // A dead nexus is never a victory: when the boss reaches it, the
            // boss despawns and the field empties on the same frame, which
            // would otherwise read as "final wave cleared". Defeat is
            // handled by `check_defeat`.
            if nexus.iter().any(|n| n.hp <= 0) {
                return;
            }
            let cleared = !spawned_now && state.pending.is_empty() && living.is_empty();
            if cleared {
                if state.wave_index + 1 >= config.waves.len() {
                    // Let the boss's death land before the victory screen.
                    state.phase =
                        WavePhase::Cleared(Timer::from_seconds(VICTORY_DELAY, TimerMode::Once));
                } else {
                    state.wave_index += 1;
                    state.rush = 0;
                    state.phase = WavePhase::Countdown(Timer::from_seconds(
                        config.time_between_waves,
                        TimerMode::Once,
                    ));
                }
            }
        }
        WavePhase::Cleared(timer) => {
            if timer.tick(time.delta()).is_finished() {
                // First clears pay full skill points; replays a trickle.
                let first = !progress.completed.get(level.index).copied().unwrap_or(false);
                let award = if first {
                    skills::FIRST_CLEAR_POINTS
                } else {
                    skills::REPLAY_POINTS
                };
                skills.points += award;
                commands.insert_resource(LastAward(award));
                progress.mark_completed(level.index);
                next_state.set(GameState::Victory);
            }
        }
    }
}

/// Space skips the countdown; during an active wave each further press buys
/// the next rush stage for a coin bonus — first 2x enemy speed, then 2x
/// spawn rate on top. Which stages are available is gated by the General
/// skill tree (Overdrive, then Floodgate); with neither unlocked, pressing
/// Space during a wave does nothing.
fn handle_space(
    keys: Res<ButtonInput<KeyCode>>,
    skills: Res<Skills>,
    mut state: ResMut<WaveState>,
    mut money: ResMut<Money>,
    living: Query<(), With<Enemy>>,
) {
    if !keys.just_pressed(KeyCode::Space) {
        return;
    }
    if let WavePhase::Countdown(timer) = &mut state.phase {
        let duration = timer.duration();
        timer.set_elapsed(duration);
        return;
    }
    if !matches!(state.phase, WavePhase::Active) || state.rush >= skills.max_rush_stage() {
        return;
    }
    let bonus = state.rush_bonus(living.iter().count(), skills.rush_bonus_mult());
    state.rush += 1;
    money.0 += bonus;
}
