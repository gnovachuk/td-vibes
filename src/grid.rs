//! Grid configuration, coordinate conversion helpers, and the grid-line background.

use bevy::prelude::*;

use crate::palette;

pub const TILE: f32 = 48.0;
pub const GRID_WIDTH: i32 = 24;
pub const GRID_HEIGHT: i32 = 14;

const LINE_THICKNESS: f32 = 0.5;

/// Bottom-left corner of the grid in world space (grid is centered on the origin).
fn grid_origin() -> Vec2 {
    Vec2::new(
        -(GRID_WIDTH as f32) * TILE / 2.0,
        -(GRID_HEIGHT as f32) * TILE / 2.0,
    )
}

/// World-space center of a grid cell.
pub fn grid_to_world(cell: IVec2) -> Vec2 {
    grid_origin() + (cell.as_vec2() + 0.5) * TILE
}

/// Grid cell containing a world-space point (may be out of bounds).
pub fn world_to_grid(pos: Vec2) -> IVec2 {
    ((pos - grid_origin()) / TILE).floor().as_ivec2()
}

pub struct GridPlugin;

impl Plugin for GridPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_grid_lines);
    }
}

fn spawn_grid_lines(mut commands: Commands) {
    let width = GRID_WIDTH as f32 * TILE;
    let height = GRID_HEIGHT as f32 * TILE;
    let origin = grid_origin();

    for x in 0..=GRID_WIDTH {
        commands.spawn((
            Sprite::from_color(palette::grid_line(), Vec2::new(LINE_THICKNESS, height)),
            Transform::from_xyz(origin.x + x as f32 * TILE, 0.0, 0.0),
        ));
    }
    for y in 0..=GRID_HEIGHT {
        commands.spawn((
            Sprite::from_color(palette::grid_line(), Vec2::new(width, LINE_THICKNESS)),
            Transform::from_xyz(0.0, origin.y + y as f32 * TILE, 0.0),
        ));
    }
}
