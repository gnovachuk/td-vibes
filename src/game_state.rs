//! Game flow: the `GameState` states, the Game Over / Victory end screens,
//! the in-place restart, and the return to the level selector.

use bevy::prelude::*;

use crate::coins::Coin;
use crate::economy::{Money, STARTING_MONEY};
use crate::enemy::{Dying, Enemy};
use crate::level::{BuildSpot, LevelEntity};
use crate::nexus::Nexus;
use crate::palette;
use crate::projectile::Projectile;
use crate::radial_menu::{InfoCard, RadialMenu};
use crate::range_overlay::RangeOverlay;
use crate::selection::Selection;
use crate::tower::Tower;
use crate::ui::{self, Panel};
use crate::waves::{WaveConfig, WaveState};

const OVERLAY_ALPHA: f32 = 0.85;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    #[default]
    MainMenu,
    LevelSelect,
    Playing,
    GameOver,
    Victory,
}

/// Root node of the full-screen end screen overlay.
#[derive(Component)]
struct EndScreen;

#[derive(Component)]
pub struct RestartButton;

/// Returns to the level selector, tearing down the current level.
#[derive(Component)]
struct MenuButton;

/// Exits the app; also used by the main menu.
#[derive(Component)]
pub struct QuitButton;

pub struct GameStatePlugin;

impl Plugin for GameStatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GameState>()
            .add_systems(OnEnter(GameState::GameOver), spawn_game_over_screen)
            .add_systems(OnEnter(GameState::Victory), spawn_victory_screen)
            .add_systems(OnExit(GameState::GameOver), despawn_end_screen)
            .add_systems(OnExit(GameState::Victory), despawn_end_screen)
            .add_systems(
                Update,
                (
                    (handle_restart, handle_menu)
                        .run_if(in_state(GameState::GameOver).or_else(in_state(GameState::Victory))),
                    handle_quit.run_if(
                        in_state(GameState::GameOver)
                            .or_else(in_state(GameState::Victory))
                            .or_else(in_state(GameState::MainMenu)),
                    ),
                ),
            );
    }
}

// --- End screens ---------------------------------------------------------------

fn spawn_game_over_screen(commands: Commands) {
    spawn_end_screen(commands, "Game Over");
}

fn spawn_victory_screen(commands: Commands) {
    spawn_end_screen(commands, "Victory");
}

fn spawn_end_screen(mut commands: Commands, title: &str) {
    commands
        .spawn((
            EndScreen,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(32.0),
                ..default()
            },
            BackgroundColor(palette::PANEL.with_alpha(OVERLAY_ALPHA)),
            // Above the money counter, wave HUD, and any leftover panels.
            GlobalZIndex(10),
        ))
        .with_children(|screen| {
            screen.spawn((
                Text::new(title),
                TextFont {
                    font_size: FontSize::Px(56.0),
                    ..default()
                },
                TextColor(palette::UI_TEXT),
            ));
            screen
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(16.0),
                    ..default()
                })
                .with_children(|row| {
                    ui::spawn_text_button(row, RestartButton, "Restart");
                    ui::spawn_text_button(row, MenuButton, "Menu");
                    ui::spawn_text_button(row, QuitButton, "Quit");
                });
        });
}

fn despawn_end_screen(mut commands: Commands, screens: Query<Entity, With<EndScreen>>) {
    for screen in &screens {
        commands.entity(screen).despawn();
    }
}

// --- Restart, menu, and quit -----------------------------------------------------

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
)>;

fn handle_restart(
    mut commands: Commands,
    buttons: Query<&Interaction, (Changed<Interaction>, With<RestartButton>)>,
    transient: Query<Entity, Transient>,
    config: Res<WaveConfig>,
    mut money: ResMut<Money>,
    mut selection: ResMut<Selection>,
    mut wave_state: ResMut<WaveState>,
    mut nexus: Query<&mut Nexus>,
    mut spots: Query<&mut BuildSpot>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if !buttons.iter().any(|i| *i == Interaction::Pressed) {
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

/// Tears down the whole level world and returns to the level selector.
fn handle_menu(
    mut commands: Commands,
    buttons: Query<&Interaction, (Changed<Interaction>, With<MenuButton>)>,
    transient: Query<Entity, Transient>,
    level_entities: Query<Entity, With<LevelEntity>>,
    mut selection: ResMut<Selection>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if !buttons.iter().any(|i| *i == Interaction::Pressed) {
        return;
    }
    for entity in transient.iter().chain(level_entities.iter()) {
        commands.entity(entity).despawn();
    }
    *selection = Selection::None;
    next_state.set(GameState::LevelSelect);
}

fn handle_quit(
    buttons: Query<&Interaction, (Changed<Interaction>, With<QuitButton>)>,
    mut exit: MessageWriter<AppExit>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        exit.write(AppExit::Success);
    }
}
