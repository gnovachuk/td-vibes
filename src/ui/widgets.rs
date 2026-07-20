//! Shared UI building blocks: the flat text button, hover styling, the quit
//! button, the theme toggle, and the pointer-over-UI probe that keeps world
//! clicks from firing through menus.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::core::cursor::{CursorWorldPos, PointerOverUi};
use crate::core::game_state::GameState;
use crate::core::palette;
use crate::core::theme::{self, ThemeButton, ThemeButtonLabel};
use crate::ui::radial_menu::{RadialOption, OPTION_RADIUS};

/// Marks buttons that react to hover (i.e. currently affordable actions).
#[derive(Component)]
pub struct Hoverable;

/// Exits the app; used by the main menu and the end screens.
#[derive(Component)]
pub struct QuitButton;

pub struct WidgetsPlugin;

impl Plugin for WidgetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, track_pointer_over_ui).add_systems(
            Update,
            (
                style_hovered_buttons,
                handle_quit.run_if(
                    in_state(GameState::GameOver)
                        .or_else(in_state(GameState::Victory))
                        .or_else(in_state(GameState::MainMenu)),
                ),
            ),
        );
    }
}

fn button_node() -> Node {
    Node {
        padding: UiRect::axes(Val::Px(28.0), Val::Px(12.0)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// A flat teal button with a centered label, shared by the menus and end screens.
pub fn spawn_text_button<B: Bundle>(parent: &mut ChildSpawnerCommands, action: B, label: &str) {
    parent
        .spawn((
            Button,
            action,
            Hoverable,
            button_node(),
            BackgroundColor(palette::tower()),
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(palette::background()),
            ));
        });
}

/// The theme toggle: a [`spawn_text_button`] variant whose label is marked so
/// `theme::handle_theme_button` can rewrite it in place after a flip.
pub fn spawn_theme_button(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((
            Button,
            ThemeButton,
            Hoverable,
            button_node(),
            BackgroundColor(palette::tower()),
        ))
        .with_children(|button| {
            button.spawn((
                ThemeButtonLabel,
                Text::new(theme::theme_button_label()),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(palette::background()),
            ));
        });
}

fn style_hovered_buttons(
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<Hoverable>),
    >,
) {
    for (interaction, mut background) in &mut buttons {
        background.0 = match interaction {
            Interaction::Hovered | Interaction::Pressed => palette::button_hover(),
            Interaction::None => palette::tower(),
        };
    }
}

fn handle_quit(
    buttons: Query<&Interaction, (Changed<Interaction>, With<QuitButton>)>,
    mut exit: MessageWriter<AppExit>,
) {
    if buttons.iter().any(|i| *i == Interaction::Pressed) {
        exit.write(AppExit::Success);
    }
}

/// Updates [`PointerOverUi`] with a purely geometric test: the cursor over
/// any interactive node's rectangle, or over a radial menu option. Geometry
/// (rather than `Interaction` values) is used because a freshly rebuilt
/// panel's `Interaction` stays `None` until the next focus pass, which would
/// let a rapid click fall through to the world and clear the selection.
fn track_pointer_over_ui(
    window: Query<&Window, With<PrimaryWindow>>,
    cursor: Res<CursorWorldPos>,
    interactive: Query<(&ComputedNode, &UiGlobalTransform), With<Interaction>>,
    options: Query<(&GlobalTransform, &Transform), With<RadialOption>>,
    mut flag: ResMut<PointerOverUi>,
) {
    let over_node = window
        .single()
        .ok()
        .and_then(|w| w.physical_cursor_position())
        .is_some_and(|point| {
            interactive
                .iter()
                .any(|(node, transform)| node.contains_point(*transform, point))
        });
    let over_option = cursor.0.is_some_and(|world_pos| {
        options.iter().any(|(global_transform, transform)| {
            let center = global_transform.translation().truncate();
            world_pos.distance(center) <= OPTION_RADIUS * transform.scale.x.max(1.0)
        })
    });
    flag.0 = over_node || over_option;
}
