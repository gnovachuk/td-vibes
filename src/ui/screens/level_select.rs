//! The level selector. Picking a level sends [`StartLevel`]; the actual
//! resource setup happens in `gameplay::run`.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::palette;
use crate::gameplay::level;
use crate::gameplay::run::StartLevel;
use crate::meta::progress::Progress;
use crate::ui::screens::spawn_overlay;
use crate::ui::widgets::{self, Hoverable};

#[derive(Component)]
struct LevelSelectScreen;

#[derive(Component)]
struct BackButton;

/// Starts the level at this index in `level::LEVELS`.
#[derive(Component)]
struct LevelButton(usize);

pub struct LevelSelectPlugin;

impl Plugin for LevelSelectPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::LevelSelect), spawn_level_select)
            .add_systems(OnExit(GameState::LevelSelect), despawn_level_select)
            .add_systems(
                Update,
                (handle_back, handle_level_buttons).run_if(in_state(GameState::LevelSelect)),
            );
    }
}

fn spawn_level_select(mut commands: Commands, progress: Res<Progress>) {
    let screen = spawn_overlay(&mut commands, LevelSelectScreen, 32.0);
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
        widgets::spawn_text_button(screen, BackButton, "Back");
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

fn despawn_level_select(mut commands: Commands, screens: Query<Entity, With<LevelSelectScreen>>) {
    for screen in &screens {
        commands.entity(screen).despawn();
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

fn handle_level_buttons(
    buttons: Query<(&Interaction, &LevelButton), Changed<Interaction>>,
    mut starts: MessageWriter<StartLevel>,
) {
    for (interaction, button) in &buttons {
        if *interaction == Interaction::Pressed {
            starts.write(StartLevel(button.0));
            return;
        }
    }
}
