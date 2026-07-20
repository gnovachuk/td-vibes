//! The pause overlay (Escape during play).

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::palette;
use crate::ui::screens::{handle_exit_buttons, spawn_overlay, ExitButton};
use crate::ui::widgets;

#[derive(Component)]
struct PauseScreen;

/// Unpauses back into `Playing`.
#[derive(Component)]
struct ResumeButton;

pub struct PauseScreenPlugin;

impl Plugin for PauseScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Paused), spawn_pause_screen)
            .add_systems(OnExit(GameState::Paused), despawn_pause_screen)
            .add_systems(
                Update,
                (handle_resume, handle_exit_buttons).run_if(in_state(GameState::Paused)),
            );
    }
}

fn spawn_pause_screen(mut commands: Commands) {
    let screen = spawn_overlay(&mut commands, PauseScreen, 28.0);
    commands.entity(screen).with_children(|screen| {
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
                widgets::spawn_text_button(row, ResumeButton, "Resume");
                widgets::spawn_theme_button(row);
                widgets::spawn_text_button(
                    row,
                    ExitButton(GameState::LevelSelect),
                    "Level Select",
                );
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
