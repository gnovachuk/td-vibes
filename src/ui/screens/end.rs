//! The Game Over and Victory overlays. Their buttons only send run-lifecycle
//! messages (`RestartRun` / `ExitRun`); the teardown itself lives in
//! `gameplay::run`.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::palette;
use crate::gameplay::run::RestartRun;
use crate::meta::skills::LastAward;
use crate::ui::screens::{handle_exit_buttons, spawn_overlay, ExitButton};
use crate::ui::widgets::{self, QuitButton};

/// Root node of the full-screen end screen overlay.
#[derive(Component)]
struct EndScreen;

#[derive(Component)]
struct RestartButton;

pub struct EndScreenPlugin;

impl Plugin for EndScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::GameOver), spawn_game_over_screen)
            .add_systems(OnEnter(GameState::Victory), spawn_victory_screen)
            .add_systems(OnExit(GameState::GameOver), despawn_end_screen)
            .add_systems(OnExit(GameState::Victory), despawn_end_screen)
            .add_systems(
                Update,
                (handle_restart, handle_exit_buttons).run_if(
                    in_state(GameState::GameOver).or_else(in_state(GameState::Victory)),
                ),
            );
    }
}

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
    let screen = spawn_overlay(&mut commands, EndScreen, 32.0);
    commands.entity(screen).with_children(|screen| {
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
                widgets::spawn_text_button(row, RestartButton, "Restart");
                widgets::spawn_text_button(row, ExitButton(menu_target), menu_label);
                widgets::spawn_text_button(row, QuitButton, "Quit");
            });
    });
}

fn despawn_end_screen(mut commands: Commands, screens: Query<Entity, With<EndScreen>>) {
    for screen in &screens {
        commands.entity(screen).despawn();
    }
}

fn handle_restart(
    buttons: Query<&Interaction, (Changed<Interaction>, With<RestartButton>)>,
    mut restarts: MessageWriter<RestartRun>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        restarts.write(RestartRun);
    }
}
