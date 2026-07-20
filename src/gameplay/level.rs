//! The selected level's world: the `Level` resource, the world spawner, and
//! ambient decorations (bushes, rocks) scattered over unoccupied cells. The
//! level *data* lives in [`catalog`]. The world is spawned on entering
//! `Playing` and torn down (via the `LevelEntity` marker) by `gameplay::run`
//! when leaving.

mod catalog;

use std::collections::HashSet;

use bevy::prelude::*;

pub use catalog::{Finale, Flora, LevelDef, Scenery, LEVELS};

use crate::core::curve;
use crate::core::game_state::GameState;
use crate::core::grid::{self, TILE};
use crate::core::palette;
use crate::core::textures::{Decoration, DecorationTextures};

/// The currently selected level, inserted by `gameplay::run` on `StartLevel`.
#[derive(Resource)]
pub struct Level {
    /// Index into [`LEVELS`], used to record completion in `Progress`.
    pub index: usize,
    pub def: &'static LevelDef,
    /// The walking routes in world space, one per spawn entrance. All routes
    /// end at the nexus cell.
    pub paths: Vec<Vec<Vec2>>,
}

impl Level {
    pub fn new(index: usize) -> Self {
        let def = &LEVELS[index];
        // Dims must be set before any grid<->world conversion below.
        grid::set_dims(def.grid);
        Self {
            index,
            def,
            paths: def
                .paths
                .iter()
                .map(|path| path.iter().map(|&c| grid::grid_to_world(c)).collect())
                .collect(),
        }
    }

    /// Where the nexus stands: the shared final waypoint of every path.
    pub fn nexus_position(&self) -> Vec2 {
        *self.paths[0].last().expect("path has waypoints")
    }
}

/// Marks entities belonging to the current level's world (board, nexus, HUD);
/// they are despawned when returning to the menu.
#[derive(Component)]
pub struct LevelEntity;

/// A cell where a tower may be built.
#[derive(Component)]
pub struct BuildSpot {
    pub cell: IVec2,
    pub occupied: bool,
}

pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_level_world);
    }
}

/// Cells taken by the paths, build spots, or scenery — unavailable for
/// scattered decorations.
pub(crate) fn occupied_cells(def: &LevelDef) -> HashSet<IVec2> {
    let mut cells: HashSet<IVec2> = def
        .paths
        .iter()
        .flat_map(|path| path_cells(path))
        .chain(def.build_spots.iter().copied())
        .collect();
    for feature in def.scenery {
        match feature {
            Scenery::River(corners) | Scenery::Canal(corners) => {
                cells.extend(path_cells(corners))
            }
            Scenery::Billboard { cell, size, .. } => {
                // The panel's footprint plus a one-cell skirt for its mast.
                let (rx, ry) = ((size.x / 2.0).ceil() as i32, (size.y / 2.0).ceil() as i32);
                for dy in -ry..=ry {
                    for dx in -rx..=rx {
                        cells.insert(*cell + IVec2::new(dx, dy));
                    }
                }
            }
            Scenery::FrozenLake { center, half_extents } => {
                // Every cell whose center falls inside the (slightly padded)
                // ellipse, so trees and grass stay off the ice.
                let pad = 0.6;
                let reach = *half_extents + Vec2::splat(pad);
                let (rx, ry) = (reach.x.ceil() as i32, reach.y.ceil() as i32);
                for dy in -ry..=ry {
                    for dx in -rx..=rx {
                        let norm = Vec2::new(dx as f32 / reach.x, dy as f32 / reach.y);
                        if norm.length_squared() <= 1.0 {
                            cells.insert(*center + IVec2::new(dx, dy));
                        }
                    }
                }
            }
            Scenery::Snowfall | Scenery::NeonRain | Scenery::ScanPulse | Scenery::Glitch => {}
        }
    }
    cells
}

/// Expand the waypoint corners into every cell the path covers.
pub(crate) fn path_cells(waypoints: &[IVec2]) -> Vec<IVec2> {
    let mut cells = vec![waypoints[0]];
    for pair in waypoints.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let step = (to - from).signum();
        let mut cell = from;
        while cell != to {
            cell += step;
            cells.push(cell);
        }
    }
    cells
}

fn spawn_level_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    level: Res<Level>,
    decorations: Res<DecorationTextures>,
    existing: Query<(), With<BuildSpot>>,
) {
    // Re-entering `Playing` from a restart; the world already exists.
    if !existing.is_empty() {
        return;
    }
    spawn_grid_lines(&mut commands);
    spawn_decorations(&mut commands, &decorations, level.def);
    for path in level.def.paths {
        spawn_road(&mut commands, &mut meshes, &mut materials, path);
    }
    for &cell in level.def.build_spots {
        // A sage square with a background-colored inset creates a subtle outline.
        commands
            .spawn((
                LevelEntity,
                BuildSpot { cell, occupied: false },
                Sprite::from_color(palette::build_spot(), Vec2::splat(TILE - 10.0)),
                Transform::from_translation(grid::grid_to_world(cell).extend(1.0)),
            ))
            .with_children(|parent| {
                parent.spawn((
                    Sprite::from_color(palette::background(), Vec2::splat(TILE - 14.0)),
                    Transform::from_xyz(0.0, 0.0, 0.1),
                ));
            });
    }
}

/// Grid lines are part of the level world now that boards differ in size;
/// menus are full-screen overlays, so nothing shows behind them anyway.
fn spawn_grid_lines(commands: &mut Commands) {
    const LINE_THICKNESS: f32 = 0.5;
    let dims = grid::dims();
    let board = grid::board_size();
    let origin = -board / 2.0;

    for x in 0..=dims.x {
        commands.spawn((
            LevelEntity,
            Sprite::from_color(palette::grid_line(), Vec2::new(LINE_THICKNESS, board.y)),
            Transform::from_xyz(origin.x + x as f32 * TILE, 0.0, 0.0),
        ));
    }
    for y in 0..=dims.y {
        commands.spawn((
            LevelEntity,
            Sprite::from_color(palette::grid_line(), Vec2::new(board.x, LINE_THICKNESS)),
            Transform::from_xyz(0.0, origin.y + y as f32 * TILE, 0.0),
        ));
    }
}

// --- The road --------------------------------------------------------------------

/// How tightly corners turn: up to just over half a tile, so a 90° bend
/// reads as a gentle quarter-circle but the road stays inside its cells.
const CORNER_RADIUS: f32 = TILE * 0.62;
/// The rim peeking out from under the road surface on each side.
const ROAD_RIM: f32 = 3.0;

/// One walking route rendered as a smooth ribbon: the grid-corner polyline
/// gets its corners rounded into arcs, is resampled, and extruded into two
/// stacked meshes — a `path_edge` rim with the actual `path` surface on top.
/// Replaces the old per-cell square tiles, whose hard corners looked stamped.
fn spawn_road(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    corners: &[IVec2],
) {
    let mut points: Vec<Vec2> = corners.iter().map(|&c| grid::grid_to_world(c)).collect();
    // Run the entrance end off the board edge so arrivals read as coming
    // from beyond the map, and tuck the far end under the nexus.
    let entrance_dir = (points[0] - points[1]).normalize_or(Vec2::X);
    points[0] += entrance_dir * TILE;
    let center = curve::resample(&curve::round_corners(&points, CORNER_RADIUS, 8), 6.0);

    for (half_width, color, z) in [
        (TILE * 0.5 + ROAD_RIM, palette::path_edge(), 0.9),
        (TILE * 0.5, palette::path(), 1.0),
    ] {
        commands.spawn((
            LevelEntity,
            Mesh2d(meshes.add(curve::ribbon_mesh(&center, half_width))),
            MeshMaterial2d(materials.add(ColorMaterial::from(color))),
            Transform::from_xyz(0.0, 0.0, z),
        ));
    }
}

// --- Decorations -----------------------------------------------------------------

/// How many of each decoration to scatter per level (random within range).
const BUSH_COUNT: (f32, f32) = (16.0, 24.0);
const ROCK_COUNT: (f32, f32) = (9.0, 14.0);
const DRIFT_COUNT: (f32, f32) = (12.0, 18.0);

/// Decorations sit above the grid lines (z 0) but below path tiles and
/// build spots (z 1).
const DECORATION_Z: f32 = 0.5;

/// Tiny xorshift PRNG; enough for scatter without pulling in a rand crate.
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// A fresh generator seeded from the wall clock.
    pub(crate) fn from_time() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(0);
        Self::new(seed)
    }

    pub(crate) fn next_f32(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u32 << 24) as f32
    }

    pub(crate) fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

/// Picks a world position anywhere on the board (not snapped to the grid)
/// whose footprint stays clear of path and build-spot cells. `half_extent`
/// is half the width/height of the thing being placed; rejection-sampled,
/// so it returns `None` if no clear spot was found after a few tries.
pub(crate) fn sample_free_position(
    rng: &mut Rng,
    occupied: &HashSet<IVec2>,
    half_extent: f32,
) -> Option<Vec2> {
    let half_board = grid::board_size() / 2.0 - Vec2::splat(half_extent);
    for _ in 0..24 {
        let pos = Vec2::new(
            rng.range(-half_board.x, half_board.x),
            rng.range(-half_board.y, half_board.y),
        );
        let clear = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
            .iter()
            .all(|&(dx, dy)| {
                let corner = pos + Vec2::new(dx, dy) * half_extent;
                !occupied.contains(&grid::world_to_grid(corner))
            });
        if clear {
            return Some(pos);
        }
    }
    None
}

/// Scatter the level's flora at free-form positions clear of the paths and
/// build spots. Layout is re-rolled each time a level world is spawned.
fn spawn_decorations(commands: &mut Commands, decorations: &DecorationTextures, def: &LevelDef) {
    let occupied = occupied_cells(def);
    let mut rng = Rng::from_time();
    // Bigger boards get proportionally more scatter so density stays even.
    let area = (def.grid.x * def.grid.y) as f32
        / (grid::DEFAULT_GRID.x * grid::DEFAULT_GRID.y) as f32;

    match def.flora {
        catalog::Flora::Meadow => {
            let bushes = (rng.range(BUSH_COUNT.0, BUSH_COUNT.1) * area) as u32;
            for _ in 0..bushes {
                if let Some(pos) = sample_free_position(&mut rng, &occupied, 23.0) {
                    spawn_decoration(commands, decorations, Decoration::Bush, palette::bush(), &mut rng, pos, (34.0, 46.0));
                }
            }
            let rocks = (rng.range(ROCK_COUNT.0, ROCK_COUNT.1) * area) as u32;
            for _ in 0..rocks {
                if let Some(pos) = sample_free_position(&mut rng, &occupied, 12.0) {
                    spawn_decoration(commands, decorations, Decoration::Rock, palette::rock(), &mut rng, pos, (16.0, 24.0));
                }
            }
        }
        catalog::Flora::Winter => {
            // Pines are spawned by `scenery::trees` (they sway in a shader).
            // Low snow drifts hugging the ground between the trees.
            let drifts = (rng.range(DRIFT_COUNT.0, DRIFT_COUNT.1) * area) as u32;
            for _ in 0..drifts {
                if let Some(pos) = sample_free_position(&mut rng, &occupied, 18.0) {
                    let width = rng.range(30.0, 52.0);
                    let mut transform = Transform::from_translation(pos.extend(DECORATION_Z - 0.05));
                    transform.rotation = Quat::from_rotation_z(rng.range(-0.15, 0.15));
                    commands.spawn((
                        LevelEntity,
                        decorations.sprite(Decoration::Bush, palette::snow(), width),
                        transform.with_scale(Vec3::new(1.0, 0.45, 1.0)),
                    ));
                }
            }
            let rocks = (rng.range(ROCK_COUNT.0, ROCK_COUNT.1) * area) as u32;
            for _ in 0..rocks {
                if let Some(pos) = sample_free_position(&mut rng, &occupied, 12.0) {
                    spawn_decoration(commands, decorations, Decoration::Rock, palette::rock(), &mut rng, pos, (16.0, 24.0));
                }
            }
        }
        catalog::Flora::Neon => {
            // Concrete: the rock silhouette in the city's cold stone tone,
            // scattered as planters and rubble between the blocks. The neon
            // sign posts are spawned by `scenery::signs` (they flicker).
            let blocks = (rng.range(ROCK_COUNT.0, ROCK_COUNT.1) * 1.4 * area) as u32;
            for _ in 0..blocks {
                if let Some(pos) = sample_free_position(&mut rng, &occupied, 12.0) {
                    spawn_decoration(commands, decorations, Decoration::Rock, palette::rock(), &mut rng, pos, (14.0, 26.0));
                }
            }
        }
    }
}

/// Spawns one AI-generated silhouette sprite (bush/rock; see
/// `textures::DecorationTextures`), tinted to an exact palette color, with a
/// random size in `size_range` and a slight tilt for a hand-placed feel.
fn spawn_decoration(
    commands: &mut Commands,
    decorations: &DecorationTextures,
    kind: Decoration,
    color: Color,
    rng: &mut Rng,
    center: Vec2,
    size_range: (f32, f32),
) {
    let size = rng.range(size_range.0, size_range.1);
    let mut transform = Transform::from_translation(center.extend(DECORATION_Z));
    transform.rotation = Quat::from_rotation_z(rng.range(-0.2, 0.2));
    commands.spawn((
        LevelEntity,
        decorations.sprite(kind, color, size),
        transform,
    ));
}
