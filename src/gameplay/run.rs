//! Run lifecycle: the command messages UI sends to start, restart, or leave a
//! level, and the systems that execute them.
//!
//! UI never mutates the simulation directly. A button handler writes one of
//! the messages below and the systems here own the actual work — inserting
//! the level resources, resetting run state, or tearing the world down. This
//! keeps every way of entering/leaving a run in one place.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::palette;
use crate::gameplay::cannon::Blast;
use crate::gameplay::coins::Coin;
use crate::gameplay::economy::{Money, STARTING_MONEY};
use crate::gameplay::enemy::{Dying, Enemy};
use crate::gameplay::level::{BuildSpot, Flora, Level, LevelEntity};
use crate::gameplay::nexus::Nexus;
use crate::gameplay::projectile::Projectile;
use crate::gameplay::range_overlay::RangeOverlay;
use crate::gameplay::selection::Selection;
use crate::gameplay::tower::Tower;
use crate::gameplay::waves::{self, WaveConfig, WaveState};
use crate::meta::progress::Progress;
use crate::ui::radial_menu::{InfoCard, RadialMenu};
use crate::ui::upgrade_panel::Panel;

/// Load the level at this index into [`crate::gameplay::level::LEVELS`] and
/// enter `Playing`. Sent by the level select screen.
#[derive(Message)]
pub struct StartLevel(pub usize);

/// Reset the current level in place (money, waves, nexus, towers) and resume
/// `Playing`. Sent by the end screens.
#[derive(Message)]
pub struct RestartRun;

/// Tear down the whole level world and go to the given menu state. Sent by
/// the pause and end screens.
#[derive(Message)]
pub struct ExitRun(pub GameState);

pub struct RunPlugin;

impl Plugin for RunPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<StartLevel>()
            .add_message::<RestartRun>()
            .add_message::<ExitRun>()
            .add_systems(
                Update,
                (
                    start_level,
                    // Wave resources only exist once a level has been loaded.
                    restart_run.run_if(resource_exists::<WaveConfig>),
                    exit_run,
                ),
            );
    }
}

/// Everything despawned on restart: gameplay entities plus any transient
/// selection UI (menus, panels, overlays, info cards).
type Transient = Or<(
    With<Enemy>,
    With<Dying>,
    With<Projectile>,
    With<Coin>,
    With<Tower>,
    With<RadialMenu>,
    With<InfoCard>,
    With<Panel>,
    With<RangeOverlay>,
    With<Blast>,
)>;

fn start_level(
    mut commands: Commands,
    mut messages: MessageReader<StartLevel>,
    progress: Res<Progress>,
    mut money: ResMut<Money>,
    mut clear_color: ResMut<ClearColor>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    for &StartLevel(index) in messages.read() {
        if !progress.is_unlocked(index) {
            continue;
        }
        let level = Level::new(index);
        // The Neon District owns its palette: the whole game reads NEON
        // while it is loaded, regardless of the player's theme. Must be set
        // before `Playing`'s OnEnter systems spawn the world.
        palette::set_neon(level.def.flora == Flora::Neon);
        clear_color.0 = palette::background();
        let config =
            waves::load_config(level.def.waves_path, level.def.paths.len(), level.def.finale);
        money.0 = STARTING_MONEY;
        commands.insert_resource(WaveState::new(&config));
        commands.insert_resource(config);
        commands.insert_resource(level);
        next_state.set(GameState::Playing);
    }
}

fn restart_run(
    mut commands: Commands,
    mut messages: MessageReader<RestartRun>,
    transient: Query<Entity, Transient>,
    config: Res<WaveConfig>,
    mut money: ResMut<Money>,
    mut selection: ResMut<Selection>,
    mut wave_state: ResMut<WaveState>,
    mut nexus: Query<&mut Nexus>,
    mut spots: Query<&mut BuildSpot>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if messages.read().next().is_none() {
        return;
    }
    for entity in &transient {
        commands.entity(entity).despawn();
    }
    money.0 = STARTING_MONEY;
    *selection = Selection::None;
    *wave_state = WaveState::new(&config);
    for mut nexus in &mut nexus {
        nexus.hp = nexus.max_hp;
    }
    for mut spot in &mut spots {
        spot.occupied = false;
    }
    next_state.set(GameState::Playing);
}

fn exit_run(
    mut commands: Commands,
    mut messages: MessageReader<ExitRun>,
    transient: Query<Entity, Transient>,
    level_entities: Query<Entity, With<LevelEntity>>,
    mut selection: ResMut<Selection>,
    mut clear_color: ResMut<ClearColor>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Some(&ExitRun(target)) = messages.read().last() else {
        return;
    };
    // Some entities (e.g. the cannon `Blast`) are both `Transient` and
    // `LevelEntity`, so dedupe before despawning or the overlap despawns them
    // twice (a recursive despawn of an already-freed index warns loudly).
    let mut seen = std::collections::HashSet::new();
    for entity in transient.iter().chain(level_entities.iter()) {
        if seen.insert(entity) {
            commands.entity(entity).despawn();
        }
    }
    // Leaving a run always restores the player's chosen theme (only the
    // Neon District ever overrides it).
    palette::set_neon(false);
    clear_color.0 = palette::background();
    *selection = Selection::None;
    next_state.set(target);
}
