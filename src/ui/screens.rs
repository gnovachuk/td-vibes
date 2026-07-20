//! Full-screen overlays, one module per screen. Shared here: the overlay
//! root builder and the exit button that hands control to `gameplay::run`.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::palette;
use crate::gameplay::run::ExitRun;

pub mod end;
pub mod level_select;
pub mod main_menu;
pub mod pause;
pub mod save_select;
pub mod skill_screen;

const OVERLAY_ALPHA: f32 = 0.85;

/// A full-screen, centered-column overlay root with the given marker.
fn spawn_overlay<M: Component>(commands: &mut Commands, marker: M, row_gap: f32) -> Entity {
    commands
        .spawn((
            marker,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(row_gap),
                ..default()
            },
            BackgroundColor(palette::panel().with_alpha(OVERLAY_ALPHA)),
            // Above the money counter, wave HUD, and any leftover panels.
            GlobalZIndex(10),
        ))
        .id()
}

/// Tears down the current run (via [`ExitRun`]) and goes to the contained
/// menu state. Used by the pause and end screens.
#[derive(Component)]
struct ExitButton(GameState);

fn handle_exit_buttons(
    buttons: Query<(&Interaction, &ExitButton), Changed<Interaction>>,
    mut exits: MessageWriter<ExitRun>,
) {
    for (interaction, button) in &buttons {
        if *interaction == Interaction::Pressed {
            exits.write(ExitRun(button.0));
        }
    }
}
