//! The main menu and the level selector. Picking a level loads its wave
//! config, resets the run resources, and enters `Playing` (the level world
//! itself is spawned by `level::spawn_level_world`).

use bevy::prelude::*;

use crate::economy::{Money, STARTING_MONEY};
use crate::game_state::{GameState, QuitButton};
use crate::level::{self, Level};
use crate::palette;
use crate::ui::{self, Hoverable};
use crate::waves::{self, WaveState};

const OVERLAY_ALPHA: f32 = 0.85;

/// Root node of the currently shown menu screen.
#[derive(Component)]
struct MenuScreen;

#[derive(Component)]
struct PlayButton;

#[derive(Component)]
struct BackButton;

/// Starts the level at this index in `level::LEVELS`.
#[derive(Component)]
struct LevelButton(usize);

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::MainMenu), spawn_main_menu)
            .add_systems(OnExit(GameState::MainMenu), despawn_menu)
            .add_systems(OnEnter(GameState::LevelSelect), spawn_level_select)
            .add_systems(OnExit(GameState::LevelSelect), despawn_menu)
            .add_systems(
                Update,
                (
                    handle_play.run_if(in_state(GameState::MainMenu)),
                    (handle_back, handle_level_buttons)
                        .run_if(in_state(GameState::LevelSelect)),
                ),
            );
    }
}

// --- Screens -------------------------------------------------------------------

fn spawn_screen(commands: &mut Commands) -> Entity {
    commands
        .spawn((
            MenuScreen,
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
            GlobalZIndex(10),
        ))
        .id()
}

fn spawn_main_menu(mut commands: Commands) {
    let screen = spawn_screen(&mut commands);
    commands.entity(screen).with_children(|screen| {
        screen.spawn((
            Text::new("Tower Defense"),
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
                ui::spawn_text_button(row, PlayButton, "Play");
                ui::spawn_text_button(row, QuitButton, "Quit");
            });
    });
}

fn spawn_level_select(mut commands: Commands) {
    let screen = spawn_screen(&mut commands);
    commands.entity(screen).with_children(|screen| {
        screen.spawn((
            Text::new("Select Level"),
            TextFont {
                font_size: FontSize::Px(40.0),
                ..default()
            },
            TextColor(palette::UI_TEXT),
        ));
        screen
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|list| {
                for (index, def) in level::LEVELS.iter().enumerate() {
                    spawn_level_button(list, index, def);
                }
            });
        ui::spawn_text_button(screen, BackButton, "Back");
    });
}

fn spawn_level_button(list: &mut ChildSpawnerCommands, index: usize, def: &level::LevelDef) {
    list.spawn((
        Button,
        LevelButton(index),
        Hoverable,
        Node {
            width: Val::Px(380.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            padding: UiRect::axes(Val::Px(24.0), Val::Px(14.0)),
            ..default()
        },
        BackgroundColor(palette::TOWER),
    ))
    .with_children(|button| {
        button.spawn((
            Text::new(format!("{}.  {}", index + 1, def.name)),
            TextFont {
                font_size: FontSize::Px(20.0),
                ..default()
            },
            TextColor(palette::BACKGROUND),
        ));
        button.spawn((
            Text::new(def.tagline),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            TextColor(palette::BACKGROUND.with_alpha(0.8)),
        ));
    });
}

fn despawn_menu(mut commands: Commands, screens: Query<Entity, With<MenuScreen>>) {
    for screen in &screens {
        commands.entity(screen).despawn();
    }
}

// --- Buttons -------------------------------------------------------------------

fn handle_play(
    buttons: Query<&Interaction, (Changed<Interaction>, With<PlayButton>)>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        next_state.set(GameState::LevelSelect);
    }
}

fn handle_back(
    buttons: Query<&Interaction, (Changed<Interaction>, With<BackButton>)>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        next_state.set(GameState::MainMenu);
    }
}

/// Loads the picked level's waves, resets the run resources, and starts playing.
fn handle_level_buttons(
    mut commands: Commands,
    buttons: Query<(&Interaction, &LevelButton), Changed<Interaction>>,
    mut money: ResMut<Money>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let def = &level::LEVELS[button.0];
        let config = waves::load_config(def.waves_path);
        commands.insert_resource(WaveState::new(&config));
        commands.insert_resource(config);
        commands.insert_resource(Level::new(def));
        money.0 = STARTING_MONEY;
        next_state.set(GameState::Playing);
        return;
    }
}
