//! The save-slot picker, between the main menu and the rest of the game.
//!
//! Three slots, each showing where that save stands (levels beaten, skill
//! points) or "New game" for a fresh one. Picking a slot loads its file into
//! the live `Progress`/`Skills` resources, records it as the [`ActiveSlot`]
//! that all future writes go to, and routes onward: fresh saves go straight
//! to the level select, anything with history lands on the skill hub.
//!
//! Occupied slots also carry a Delete button; deleting always goes through a
//! confirmation dialog ([`PendingDelete`]) so a save can't be erased by a
//! stray click.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::palette;
use crate::meta::save::{self, ActiveSlot, SLOT_COUNT};
use crate::ui::screens::spawn_overlay;
use crate::ui::widgets::{self, Hoverable};

#[derive(Component)]
struct SaveSelectScreen;

#[derive(Component)]
struct BackButton;

/// Loads and activates this save slot.
#[derive(Component)]
struct SlotButton(usize);

/// Opens the delete-confirmation dialog for this slot.
#[derive(Component)]
struct DeleteButton(usize);

/// The confirmation dialog overlay shown over the picker.
#[derive(Component)]
struct ConfirmDialog;

/// Confirms deletion of the contained slot.
#[derive(Component)]
struct ConfirmDelete(usize);

/// Dismisses the confirmation dialog without deleting.
#[derive(Component)]
struct CancelDelete;

/// A destructive button, tinted with the enemy accent to read as a warning
/// (styled by [`style_danger_buttons`], so it is not also [`Hoverable`]).
#[derive(Component)]
struct DangerButton;

/// The slot awaiting delete confirmation; `Some` while the dialog is open,
/// which also suppresses the picker's own buttons.
#[derive(Resource, Default)]
struct PendingDelete(Option<usize>);

pub struct SaveSelectPlugin;

impl Plugin for SaveSelectPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingDelete>()
            .add_systems(OnEnter(GameState::SaveSelect), spawn_save_select)
            .add_systems(OnExit(GameState::SaveSelect), despawn_save_select)
            .add_systems(
                Update,
                (
                    handle_back,
                    handle_slot_buttons,
                    handle_delete_buttons,
                    handle_confirm,
                    handle_cancel,
                    style_danger_buttons,
                )
                    .run_if(in_state(GameState::SaveSelect)),
            );
    }
}

fn spawn_save_select(mut commands: Commands, mut pending: ResMut<PendingDelete>) {
    pending.0 = None;
    build_screen(&mut commands);
}

/// Builds the picker's overlay and slot list from the current on-disk state.
/// Called on entry and again after a deletion so the list refreshes.
fn build_screen(commands: &mut Commands) {
    let screen = spawn_overlay(commands, SaveSelectScreen, 32.0);
    commands.entity(screen).with_children(|screen| {
        screen.spawn((
            Text::new("Choose a Save"),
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
                for slot in 0..SLOT_COUNT {
                    spawn_slot_row(list, slot);
                }
            });
        widgets::spawn_text_button(screen, BackButton, "Back");
    });
}

fn spawn_slot_row(list: &mut ChildSpawnerCommands, slot: usize) {
    let summary = save::summarize_slot(slot);
    let occupied = summary.progress.is_some();
    let (status, status_alpha) = match summary.progress {
        Some((levels, points)) => (
            format!(
                "{levels} level{} beaten  ·  {points} skill point{}",
                if levels == 1 { "" } else { "s" },
                if points == 1 { "" } else { "s" },
            ),
            0.8,
        ),
        None => ("New game".to_string(), 0.6),
    };
    list.spawn(Node {
        width: Val::Px(380.0),
        column_gap: Val::Px(10.0),
        align_items: AlignItems::Stretch,
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            Button,
            SlotButton(slot),
            Hoverable,
            Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::axes(Val::Px(24.0), Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(palette::tower()),
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(format!("Save {}", slot + 1)),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(palette::background()),
            ));
            button.spawn((
                Text::new(status),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(palette::background().with_alpha(status_alpha)),
            ));
        });
        // Only occupied slots have anything to delete.
        if occupied {
            row.spawn((
                Button,
                DeleteButton(slot),
                DangerButton,
                Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(14.0)),
                    ..default()
                },
                BackgroundColor(palette::enemy()),
            ))
            .with_children(|button| {
                button.spawn((
                    Text::new("Delete"),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(palette::background()),
                ));
            });
        }
    });
}

/// The confirmation dialog, layered above the picker.
fn spawn_confirm_dialog(commands: &mut Commands, slot: usize) {
    commands
        .spawn((
            ConfirmDialog,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(24.0),
                ..default()
            },
            BackgroundColor(palette::panel().with_alpha(0.94)),
            GlobalZIndex(20),
        ))
        .with_children(|dialog| {
            dialog.spawn((
                Text::new(format!("Delete Save {}?", slot + 1)),
                TextFont {
                    font_size: FontSize::Px(34.0),
                    ..default()
                },
                TextColor(palette::ui_text()),
            ));
            dialog.spawn((
                Text::new("This permanently erases the slot's progress. This can't be undone."),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.7)),
            ));
            dialog
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(16.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Button,
                        ConfirmDelete(slot),
                        DangerButton,
                        Node {
                            padding: UiRect::axes(Val::Px(28.0), Val::Px(12.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(palette::enemy()),
                    ))
                    .with_children(|button| {
                        button.spawn((
                            Text::new("Delete"),
                            TextFont {
                                font_size: FontSize::Px(20.0),
                                ..default()
                            },
                            TextColor(palette::background()),
                        ));
                    });
                    widgets::spawn_text_button(row, CancelDelete, "Cancel");
                });
        });
}

fn despawn_save_select(
    mut commands: Commands,
    mut pending: ResMut<PendingDelete>,
    screens: Query<Entity, Or<(With<SaveSelectScreen>, With<ConfirmDialog>)>>,
) {
    pending.0 = None;
    for screen in &screens {
        commands.entity(screen).despawn();
    }
}

fn handle_back(
    buttons: Query<&Interaction, (Changed<Interaction>, With<BackButton>)>,
    pending: Res<PendingDelete>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if pending.0.is_some() {
        return;
    }
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        next_state.set(GameState::MainMenu);
    }
}

fn handle_slot_buttons(
    mut commands: Commands,
    buttons: Query<(&Interaction, &SlotButton), Changed<Interaction>>,
    pending: Res<PendingDelete>,
    mut active: ResMut<ActiveSlot>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    // A press behind the open dialog must not load a save.
    if pending.0.is_some() {
        return;
    }
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let (progress, skills) = save::load_slot(button.0);
        // Fresh saves skip the (empty) skill hub and go pick a level.
        let fresh = !progress.any_completed() && skills.is_fresh();
        active.0 = Some(button.0);
        commands.insert_resource(progress);
        commands.insert_resource(skills);
        next_state.set(if fresh {
            GameState::LevelSelect
        } else {
            GameState::Skills
        });
        return;
    }
}

fn handle_delete_buttons(
    mut commands: Commands,
    buttons: Query<(&Interaction, &DeleteButton), Changed<Interaction>>,
    mut pending: ResMut<PendingDelete>,
) {
    if pending.0.is_some() {
        return;
    }
    for (interaction, button) in &buttons {
        if *interaction == Interaction::Pressed {
            pending.0 = Some(button.0);
            spawn_confirm_dialog(&mut commands, button.0);
            return;
        }
    }
}

fn handle_confirm(
    mut commands: Commands,
    buttons: Query<(&Interaction, &ConfirmDelete), Changed<Interaction>>,
    mut pending: ResMut<PendingDelete>,
    mut active: ResMut<ActiveSlot>,
    dialogs: Query<Entity, With<ConfirmDialog>>,
    screens: Query<Entity, With<SaveSelectScreen>>,
) {
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        save::delete_slot(button.0);
        // Don't keep writing to a slot we just erased.
        if active.0 == Some(button.0) {
            active.0 = None;
        }
        pending.0 = None;
        for dialog in &dialogs {
            commands.entity(dialog).despawn();
        }
        // Rebuild the list so the slot now reads "New game".
        for screen in &screens {
            commands.entity(screen).despawn();
        }
        build_screen(&mut commands);
        return;
    }
}

fn handle_cancel(
    mut commands: Commands,
    buttons: Query<&Interaction, (Changed<Interaction>, With<CancelDelete>)>,
    mut pending: ResMut<PendingDelete>,
    dialogs: Query<Entity, With<ConfirmDialog>>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        pending.0 = None;
        for dialog in &dialogs {
            commands.entity(dialog).despawn();
        }
    }
}

fn style_danger_buttons(
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<DangerButton>),
    >,
) {
    for (interaction, mut background) in &mut buttons {
        background.0 = match interaction {
            Interaction::Hovered | Interaction::Pressed => palette::enemy_dark(),
            Interaction::None => palette::enemy(),
        };
    }
}
