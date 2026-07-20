//! The title screen.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::palette;
use crate::ui::screens::spawn_overlay;
use crate::ui::widgets::{self, QuitButton};

#[derive(Component)]
struct MainMenuScreen;

#[derive(Component)]
struct PlayButton;

pub struct MainMenuPlugin;

impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::MainMenu), spawn_main_menu)
            .add_systems(OnExit(GameState::MainMenu), despawn_main_menu)
            .add_systems(Update, handle_play.run_if(in_state(GameState::MainMenu)));
    }
}

fn spawn_main_menu(mut commands: Commands) {
    let screen = spawn_overlay(&mut commands, MainMenuScreen, 32.0);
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
                widgets::spawn_text_button(row, PlayButton, "Play");
                widgets::spawn_theme_button(row);
                widgets::spawn_text_button(row, QuitButton, "Quit");
            });
    });
}

fn despawn_main_menu(mut commands: Commands, screens: Query<Entity, With<MainMenuScreen>>) {
    for screen in &screens {
        commands.entity(screen).despawn();
    }
}

/// Play opens the save-slot picker; routing onward (skill hub vs. level
/// select) happens there once a slot is loaded.
fn handle_play(
    buttons: Query<&Interaction, (Changed<Interaction>, With<PlayButton>)>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        next_state.set(GameState::SaveSelect);
    }
}
