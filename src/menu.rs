//! The main menu and the level selector. Picking a level loads its wave
//! config, resets the run resources, and enters `Playing` (the level world
//! itself is spawned by `level::spawn_level_world`).

use bevy::prelude::*;

use crate::economy::{Money, STARTING_MONEY};
use crate::game_state::{GameState, QuitButton};
use crate::level::{self, Level};
use crate::palette;
use crate::progress::Progress;
use crate::skills::Skills;
use crate::theme;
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
            BackgroundColor(palette::panel().with_alpha(OVERLAY_ALPHA)),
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
            TextColor(palette::ui_text()),
        ));
        screen
            .spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(16.0),
                ..default()
            })
            .with_children(|row| {
                ui::spawn_text_button(row, PlayButton, "Play");
                theme::spawn_theme_button(row);
                ui::spawn_text_button(row, QuitButton, "Quit");
            });
    });
}

fn spawn_level_select(mut commands: Commands, progress: Res<Progress>) {
    let screen = spawn_screen(&mut commands);
    commands.entity(screen).with_children(|screen| {
        screen.spawn((
            Text::new("Select Level"),
            TextFont {
                font_size: FontSize::Px(40.0),
                ..default()
            },
            TextColor(palette::ui_text()),
        ));
        screen
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|list| {
                for (index, def) in level::LEVELS.iter().enumerate() {
                    spawn_level_button(list, index, def, &progress);
                }
            });
        ui::spawn_text_button(screen, BackButton, "Back");
    });
}

fn spawn_level_button(
    list: &mut ChildSpawnerCommands,
    index: usize,
    def: &level::LevelDef,
    progress: &Progress,
) {
    let unlocked = progress.is_unlocked(index);
    let completed = progress.completed.get(index).copied().unwrap_or(false);
    let node = Node {
        width: Val::Px(380.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(4.0),
        padding: UiRect::axes(Val::Px(24.0), Val::Px(14.0)),
        ..default()
    };
    let mut entity = list.spawn_empty();
    if unlocked {
        entity.insert((
            Button,
            LevelButton(index),
            Hoverable,
            node,
            BackgroundColor(palette::tower()),
        ));
    } else {
        // Locked: greyed out, no interaction components at all.
        entity.insert((node, BackgroundColor(palette::grid_line())));
    }
    let (title_color, tagline) = if unlocked {
        (palette::background(), def.tagline.to_string())
    } else {
        (
            palette::ui_text().with_alpha(0.35),
            format!("Locked — complete level {index} first."),
        )
    };
    entity.with_children(|button| {
        button
            .spawn(Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                width: Val::Percent(100.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new(format!("{}.  {}", index + 1, def.name)),
                    TextFont {
                        font_size: FontSize::Px(20.0),
                        ..default()
                    },
                    TextColor(title_color),
                ));
                if completed {
                    row.spawn((
                        Node {
                            padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(palette::money()),
                    ))
                    .with_children(|badge| {
                        badge.spawn((
                            Text::new("COMPLETED"),
                            TextFont {
                                font_size: FontSize::Px(11.0),
                                ..default()
                            },
                            TextColor(palette::background()),
                        ));
                    });
                }
            });
        button.spawn((
            Text::new(tagline),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            TextColor(title_color.with_alpha(if unlocked { 0.8 } else { 0.3 })),
        ));
    });
}

fn despawn_menu(mut commands: Commands, screens: Query<Entity, With<MenuScreen>>) {
    for screen in &screens {
        commands.entity(screen).despawn();
    }
}

// --- Buttons -------------------------------------------------------------------

/// A fresh save goes straight to the level select; once anything has been
/// earned, the skill screen becomes the hub between the menu and the levels.
fn handle_play(
    buttons: Query<&Interaction, (Changed<Interaction>, With<PlayButton>)>,
    progress: Res<Progress>,
    skills: Res<Skills>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        if progress.any_completed() || !skills.is_fresh() {
            next_state.set(GameState::Skills);
        } else {
            next_state.set(GameState::LevelSelect);
        }
    }
}

fn handle_back(
    buttons: Query<&Interaction, (Changed<Interaction>, With<BackButton>)>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        next_state.set(GameState::Skills);
    }
}

/// Loads the picked level's waves, resets the run resources, and starts playing.
fn handle_level_buttons(
    mut commands: Commands,
    buttons: Query<(&Interaction, &LevelButton), Changed<Interaction>>,
    progress: Res<Progress>,
    mut money: ResMut<Money>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        // Locked levels have no LevelButton, but guard anyway.
        if !progress.is_unlocked(button.0) {
            continue;
        }
        let def = &level::LEVELS[button.0];
        let config = waves::load_config(def.waves_path);
        commands.insert_resource(WaveState::new(&config));
        commands.insert_resource(config);
        commands.insert_resource(Level::new(button.0));
        money.0 = STARTING_MONEY;
        next_state.set(GameState::Playing);
        return;
    }
}
