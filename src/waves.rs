//! Wave configuration (loaded from the selected level's `.ron` file), the
//! spawn scheduler, the wave HUD, and the spacebar wave controls: skip the
//! countdown, or rush the active wave at 2x enemy speed for a coin bonus.

use bevy::prelude::*;
use serde::Deserialize;

use crate::economy::Money;
use crate::enemy::{self, Dying, Enemy, EnemyKind};
use crate::game_state::GameState;
use crate::level::{Level, LevelEntity};
use crate::nexus::Nexus;
use crate::palette;
use crate::progress::Progress;
use crate::skills::{self, LastAward, Skills};
use crate::textures::CircleTexture;
use crate::theme;

/// Enemy speed multiplier while a rush is active.
const RUSH_SPEED_MULTIPLIER: f32 = 2.0;
/// Coin bonus for rushing at the very start of a wave; it scales down with
/// how much of the wave is already dealt with.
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
/// spaced `interval` seconds apart.
#[derive(Deserialize)]
pub struct SpawnGroup {
    pub enemy: EnemyKind,
    pub count: u32,
    pub start: f32,
    pub interval: f32,
}

pub fn load_config(path: &str) -> WaveConfig {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("failed to read required wave config {path}: {e}"));
    let mut config: WaveConfig = ron::from_str(&text)
        .unwrap_or_else(|e| panic!("failed to parse wave config {path}: {e}"));
    // Every level ends with a single boss. HP/speed come from LevelDef.
    config.waves.push(Wave {
        groups: vec![SpawnGroup {
            enemy: EnemyKind::Boss,
            count: 1,
            start: 0.0,
            interval: 1.0,
        }],
    });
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
    /// Whether the current wave is being rushed at 2x enemy speed.
    pub rush: bool,
    /// Total spawns scheduled for the current wave, for the rush bonus.
    total_spawns: usize,
    /// Remaining spawns for the active wave, sorted by time *descending* so
    /// the next spawn can be popped off the end.
    pending: Vec<(f32, EnemyKind)>,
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
            rush: false,
            total_spawns: 0,
            pending: Vec::new(),
            elapsed: 0.0,
        }
    }

    pub fn enemy_speed_multiplier(&self) -> f32 {
        if self.rush { RUSH_SPEED_MULTIPLIER } else { 1.0 }
    }

    /// Coin bonus for rushing now, proportional to how much of the wave
    /// (pending spawns plus enemies still alive) is left. `mult` is the
    /// skill-tree rush multiplier.
    pub fn rush_bonus(&self, living: usize, mult: f32) -> u32 {
        if self.total_spawns == 0 {
            return 0;
        }
        let remaining = (self.pending.len() + living) as f32 / self.total_spawns as f32;
        (RUSH_BONUS_MAX as f32 * mult * remaining.clamp(0.0, 1.0)).round() as u32
    }
}

/// Build the spawn schedule for one wave, sorted by time descending.
fn build_schedule(wave: &Wave) -> Vec<(f32, EnemyKind)> {
    let mut schedule: Vec<(f32, EnemyKind)> = wave
        .groups
        .iter()
        .flat_map(|group| {
            (0..group.count)
                .map(|i| (group.start + i as f32 * group.interval, group.enemy))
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
            OnEnter(GameState::Playing),
            (spawn_wave_hud, spawn_space_hint),
        )
        .add_systems(
            Update,
            (handle_space, run_waves, update_wave_hud, update_space_hint)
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
                state.elapsed = 0.0;
                state.rush = false;
                state.phase = WavePhase::Active;
            }
        }
        WavePhase::Active => {
            state.elapsed += time.delta_secs();
            // Spawns are deferred commands — they won't appear in `living`
            // until the next frame. If we treat "pending empty + living empty"
            // as cleared on the same frame we spawn (e.g. the single boss),
            // we'd skip straight to victory.
            let mut spawned_now = false;
            while state
                .pending
                .last()
                .is_some_and(|&(at, _)| at <= state.elapsed)
            {
                let (_, kind) = state.pending.pop().unwrap();
                enemy::spawn_enemy(&mut commands, &circle, &level, kind);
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
                    state.rush = false;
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

/// Space skips the countdown, or rushes the active wave (once) at 2x enemy
/// speed in exchange for a coin bonus.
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
    if !matches!(state.phase, WavePhase::Active) || state.rush {
        return;
    }
    let bonus = state.rush_bonus(living.iter().count(), skills.rush_bonus_mult());
    state.rush = true;
    money.0 += bonus;
}

// --- HUD ---------------------------------------------------------------------

#[derive(Component)]
struct WaveHudText;

#[derive(Component)]
struct WaveHudNumber;

fn spawn_wave_hud(mut commands: Commands, existing: Query<(), With<WaveHudText>>) {
    if !existing.is_empty() {
        return;
    }
    commands
        .spawn((
            LevelEntity,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(16.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|hud| {
            hud.spawn((
                WaveHudText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(palette::ui_text()),
            ))
            .with_children(|text| {
                text.spawn((
                    WaveHudNumber,
                    TextSpan::new(""),
                    TextFont {
                        font_size: FontSize::Px(28.0),
                        ..default()
                    },
                    TextColor(palette::money()),
                ));
            });
        });
}

fn update_wave_hud(
    config: Res<WaveConfig>,
    state: Res<WaveState>,
    mut label: Query<&mut Text, With<WaveHudText>>,
    mut number: Query<&mut TextSpan, With<WaveHudNumber>>,
) {
    let (prefix, value) = match &state.phase {
        WavePhase::Countdown(timer) => (
            "Next wave in ".to_string(),
            format!("{}s", timer.remaining_secs().ceil() as u32),
        ),
        WavePhase::Active => {
            let n = state.wave_index + 1;
            let total = config.waves.len();
            if n == total {
                ("BOSS ".to_string(), format!("{n}/{total}"))
            } else {
                ("Wave ".to_string(), format!("{n}/{total}"))
            }
        }
        WavePhase::Cleared(_) => ("Level cleared".to_string(), String::new()),
    };
    // Only write on change to avoid relayout every frame.
    for mut text in &mut label {
        if text.0 != prefix {
            text.0 = prefix.clone();
        }
    }
    for mut span in &mut number {
        if span.0 != value {
            span.0 = value.clone();
        }
    }
}

// --- Spacebar hint -------------------------------------------------------------

/// Root of the bottom-right hint showing what pressing space does.
#[derive(Component)]
struct SpaceHint;

#[derive(Component)]
struct SpaceHintCaption;

const SPACE_ICON_SIZE: f32 = 84.0;

fn spawn_space_hint(
    mut commands: Commands,
    assets: Res<AssetServer>,
    existing: Query<(), With<SpaceHint>>,
) {
    if !existing.is_empty() {
        return;
    }
    commands
        .spawn((
            SpaceHint,
            LevelEntity,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(20.0),
                bottom: Val::Px(10.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|hint| {
            hint.spawn((
                ImageNode {
                    // Darkened in dark mode so the caption stays readable.
                    color: theme::image_tint(),
                    ..ImageNode::new(assets.load("ui/spacebar.png"))
                },
                Node {
                    width: Val::Px(SPACE_ICON_SIZE),
                    height: Val::Px(SPACE_ICON_SIZE),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|key| {
                key.spawn((
                    Text::new("Space"),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(palette::ui_text()),
                ));
            });
            hint.spawn((
                SpaceHintCaption,
                Text::new(""),
                // Pull the caption up over the icon's transparent padding.
                Node {
                    margin: UiRect::top(Val::Px(-14.0)),
                    ..default()
                },
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.6)),
            ));
        });
}

fn update_space_hint(
    state: Res<WaveState>,
    skills: Res<Skills>,
    living: Query<(), With<Enemy>>,
    mut roots: Query<&mut Visibility, With<SpaceHint>>,
    mut captions: Query<&mut Text, With<SpaceHintCaption>>,
) {
    let caption = match &state.phase {
        WavePhase::Countdown(_) => Some("Start next wave".to_string()),
        WavePhase::Active if !state.rush => Some(format!(
            "2x speed  +$ {}",
            state.rush_bonus(living.iter().count(), skills.rush_bonus_mult())
        )),
        // Rush already running, or the level is already won.
        WavePhase::Active | WavePhase::Cleared(_) => None,
    };
    for mut visibility in &mut roots {
        *visibility = if caption.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if let Some(value) = caption {
        for mut text in &mut captions {
            if text.0 != value {
                text.0 = value.clone();
            }
        }
    }
}
