//! Grid configuration and coordinate conversion helpers.
//!
//! Boards can differ in size per level, so the dimensions live in
//! process-wide atomics (set by `gameplay::run` when a level is chosen —
//! the same pattern as the palette's theme flag) rather than constants:
//! the two dozen spawn systems can convert coordinates without threading a
//! resource through. The grid *lines* are part of the level world and are
//! spawned by `gameplay::level`.

use std::sync::atomic::{AtomicI32, Ordering};

use bevy::prelude::*;

pub const TILE: f32 = 48.0;

/// The default board, sized to the 1280x720 design resolution; menus and
/// levels that don't say otherwise use it.
pub const DEFAULT_GRID: IVec2 = IVec2::new(24, 14);

static GRID_WIDTH: AtomicI32 = AtomicI32::new(DEFAULT_GRID.x);
static GRID_HEIGHT: AtomicI32 = AtomicI32::new(DEFAULT_GRID.y);

/// The current board dimensions in cells.
pub fn dims() -> IVec2 {
    IVec2::new(
        GRID_WIDTH.load(Ordering::Relaxed),
        GRID_HEIGHT.load(Ordering::Relaxed),
    )
}

pub fn set_dims(dims: IVec2) {
    GRID_WIDTH.store(dims.x, Ordering::Relaxed);
    GRID_HEIGHT.store(dims.y, Ordering::Relaxed);
}

/// The board's world-space size.
pub fn board_size() -> Vec2 {
    dims().as_vec2() * TILE
}

/// Bottom-left corner of the grid in world space (grid is centered on the origin).
fn grid_origin() -> Vec2 {
    -board_size() / 2.0
}

/// World-space center of a grid cell.
pub fn grid_to_world(cell: IVec2) -> Vec2 {
    grid_origin() + (cell.as_vec2() + 0.5) * TILE
}

/// Grid cell containing a world-space point (may be out of bounds).
pub fn world_to_grid(pos: Vec2) -> IVec2 {
    ((pos - grid_origin()) / TILE).floor().as_ivec2()
}
