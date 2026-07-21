//! A custom in-game cursor: a small reticle drawn from flat UI nodes.
//!
//! The OS pointer is hidden and this ring-and-dot follows it, so the cursor
//! matches the game's flat look and sits dead-center over the point coins
//! gravitate toward. It reads `palette::ui_text()` at spawn, so it contrasts
//! the board in either theme, and `core::theme` remaps it on a flip like any
//! other bordered node. Kept in `ui` so `core::cursor` (which only tracks the
//! world position) stays free of node trees.

use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};

use crate::core::palette;

/// Reticle diameter, in logical pixels.
const SIZE: f32 = 22.0;

#[derive(Component)]
struct CursorReticle;

pub struct CursorVisualPlugin;

impl Plugin for CursorVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (hide_os_cursor, spawn_reticle))
            .add_systems(PreUpdate, follow_pointer);
    }
}

fn hide_os_cursor(mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    if let Ok(mut options) = cursor.single_mut() {
        options.visible = false;
    }
}

fn spawn_reticle(mut commands: Commands) {
    let ink = palette::ui_text();
    commands
        .spawn((
            CursorReticle,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(SIZE),
                height: Val::Px(SIZE),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            // Draw above every other UI layer.
            GlobalZIndex(i32::MAX),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            // The ring: a hollow circle filling the reticle box.
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(SIZE),
                    height: Val::Px(SIZE),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BorderColor::all(ink),
            ));
            // The center dot marks the exact hotspot.
            root.spawn((
                Node {
                    width: Val::Px(3.0),
                    height: Val::Px(3.0),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(ink),
            ));
        });
}

fn follow_pointer(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut reticle: Query<(&mut Node, &mut Visibility), With<CursorReticle>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Ok((mut node, mut visibility)) = reticle.single_mut() else {
        return;
    };
    match window.cursor_position() {
        Some(point) => {
            node.left = Val::Px(point.x - SIZE / 2.0);
            node.top = Val::Px(point.y - SIZE / 2.0);
            *visibility = Visibility::Visible;
        }
        // Pointer left the window — fall back to nothing on screen.
        None => *visibility = Visibility::Hidden,
    }
}
