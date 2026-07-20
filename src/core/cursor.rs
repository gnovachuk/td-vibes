//! Tracks the cursor's world-space position once per frame for all systems.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[derive(Resource, Default)]
pub struct CursorWorldPos(pub Option<Vec2>);

/// True while the pointer is over interactive UI (buttons, the upgrade panel,
/// a radial menu option). Written by `ui::widgets::track_pointer_over_ui`;
/// gameplay input systems read it so world clicks don't fire through menus.
/// Living here keeps gameplay from importing UI types.
#[derive(Resource, Default)]
pub struct PointerOverUi(pub bool);

pub struct CursorPlugin;

impl Plugin for CursorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CursorWorldPos>()
            .init_resource::<PointerOverUi>()
            .add_systems(PreUpdate, update_cursor_world_pos);
    }
}

fn update_cursor_world_pos(
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform)>,
    mut cursor: ResMut<CursorWorldPos>,
) {
    cursor.0 = window
        .single()
        .ok()
        .and_then(|window| window.cursor_position())
        .zip(camera.single().ok())
        .and_then(|(pos, (camera, camera_transform))| {
            camera.viewport_to_world_2d(camera_transform, pos).ok()
        });
}
