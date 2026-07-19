//! Game flow: the `GameState` states, the Game Over / Victory end screens,
//! the in-place restart, and the return to the level selector.

use bevy::prelude::*;

use crate::cannon::Blast;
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
use crate::skills::LastAward;
use crate::theme;
use crate::tower::Tower;
use crate::ui::{self, Panel};
use crate::waves::{WaveConfig, WaveState};

const OVERLAY_ALPHA: f32 = 0.85;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    #[default]
    MainMenu,
    /// The skill-tree hub (see `skill_screen.rs`); victories land here.
    Skills,
    LevelSelect,
    Playing,
    /// Escape during play. Gameplay systems all gate on `Playing`, so the
    /// whole simulation freezes while the pause overlay is up.
    Paused,
    GameOver,
    Victory,
}

/// Root node of the full-screen end screen overlay.
#[derive(Component)]
struct EndScreen;

/// Root node of the pause overlay.
#[derive(Component)]
struct PauseScreen;

#[derive(Component)]
pub struct RestartButton;

/// Tears down the current level and goes to the contained menu state
/// (level select from Game Over / pause, the skill screen from Victory).
#[derive(Component)]
struct MenuButton(GameState);

/// Unpauses back into `Playing`.
#[derive(Component)]
struct ResumeButton;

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
            .add_systems(OnEnter(GameState::Paused), spawn_pause_screen)
            .add_systems(OnExit(GameState::Paused), despawn_pause_screen)
            .add_systems(
                Update,
                (
                    toggle_pause.run_if(
                        in_state(GameState::Playing).or_else(in_state(GameState::Paused)),
                    ),
                    handle_resume.run_if(in_state(GameState::Paused)),
                    handle_restart.run_if(
                        in_state(GameState::GameOver).or_else(in_state(GameState::Victory)),
                    ),
                    handle_menu.run_if(
                        in_state(GameState::GameOver)
                            .or_else(in_state(GameState::Victory))
                            .or_else(in_state(GameState::Paused)),
                    ),
                    handle_quit.run_if(
                        in_state(GameState::GameOver)
                            .or_else(in_state(GameState::Victory))
                            .or_else(in_state(GameState::MainMenu)),
                    ),
                ),
            );
    }
}

// --- Pause -----------------------------------------------------------------------

/// Escape toggles between `Playing` and `Paused`.
fn toggle_pause(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    next_state.set(match state.get() {
        GameState::Playing => GameState::Paused,
        _ => GameState::Playing,
    });
}

fn spawn_pause_screen(mut commands: Commands) {
    commands
        .spawn((
            PauseScreen,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(28.0),
                ..default()
            },
            BackgroundColor(palette::panel().with_alpha(OVERLAY_ALPHA)),
            GlobalZIndex(10),
        ))
        .with_children(|screen| {
            screen.spawn((
                Text::new("Paused"),
                TextFont {
                    font_size: FontSize::Px(56.0),
                    ..default()
                },
                TextColor(palette::ui_text()),
            ));
            screen
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(16.0),
                    ..default()
                })
                .with_children(|row| {
                    ui::spawn_text_button(row, ResumeButton, "Resume");
                    theme::spawn_theme_button(row);
                    ui::spawn_text_button(row, MenuButton(GameState::LevelSelect), "Level Select");
                });
            screen.spawn((
                Text::new("Returning to level select does not save this level's progress."),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.6)),
            ));
        });
}

fn despawn_pause_screen(mut commands: Commands, screens: Query<Entity, With<PauseScreen>>) {
    for screen in &screens {
        commands.entity(screen).despawn();
    }
}

fn handle_resume(
    buttons: Query<&Interaction, (Changed<Interaction>, With<ResumeButton>)>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        next_state.set(GameState::Playing);
    }
}

// --- End screens ---------------------------------------------------------------

fn spawn_game_over_screen(commands: Commands) {
    spawn_end_screen(commands, "Game Over", None, GameState::LevelSelect, "Menu");
}

/// Victory routes to the skill screen and shows the skill points just earned.
fn spawn_victory_screen(commands: Commands, award: Option<Res<LastAward>>) {
    let subtitle = award.map(|award| {
        format!(
            "+{} skill point{}",
            award.0,
            if award.0 == 1 { "" } else { "s" }
        )
    });
    spawn_end_screen(commands, "Victory", subtitle, GameState::Skills, "Continue");
}

fn spawn_end_screen(
    mut commands: Commands,
    title: &str,
    subtitle: Option<String>,
    menu_target: GameState,
    menu_label: &str,
) {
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
            BackgroundColor(palette::panel().with_alpha(OVERLAY_ALPHA)),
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
                TextColor(palette::ui_text()),
            ));
            if let Some(subtitle) = subtitle {
                screen.spawn((
                    Text::new(subtitle),
                    Node {
                        margin: UiRect::top(Val::Px(-18.0)),
                        ..default()
                    },
                    TextFont {
                        font_size: FontSize::Px(22.0),
                        ..default()
                    },
                    TextColor(palette::money()),
                ));
            }
            screen
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(16.0),
                    ..default()
                })
                .with_children(|row| {
                    ui::spawn_text_button(row, RestartButton, "Restart");
                    ui::spawn_text_button(row, MenuButton(menu_target), menu_label);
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
    With<Blast>,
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

/// Tears down the whole level world and goes to the button's menu state.
fn handle_menu(
    mut commands: Commands,
    buttons: Query<(&Interaction, &MenuButton), Changed<Interaction>>,
    transient: Query<Entity, Transient>,
    level_entities: Query<Entity, With<LevelEntity>>,
    mut selection: ResMut<Selection>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Some(target) = buttons
        .iter()
        .find(|(interaction, _)| **interaction == Interaction::Pressed)
        .map(|(_, button)| button.0)
    else {
        return;
    };
    for entity in transient.iter().chain(level_entities.iter()) {
        commands.entity(entity).despawn();
    }
    *selection = Selection::None;
    next_state.set(target);
}

fn handle_quit(
    buttons: Query<&Interaction, (Changed<Interaction>, With<QuitButton>)>,
    mut exit: MessageWriter<AppExit>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        exit.write(AppExit::Success);
    }
}
