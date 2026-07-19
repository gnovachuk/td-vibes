//! The level catalog (paths, build spots, wave files) and the level world
//! spawner, including ambient decorations (bushes, rocks) scattered
//! over unoccupied cells. The selected level's world is spawned on entering
//! `Playing` and torn down (via the `LevelEntity` marker) when returning to
//! the menu.

use std::collections::HashSet;

use bevy::prelude::*;

use crate::game_state::GameState;
use crate::grid::{self, GRID_HEIGHT, GRID_WIDTH, TILE};
use crate::palette;
use crate::textures::{Decoration, DecorationTextures};

pub struct LevelDef {
    pub name: &'static str,
    pub tagline: &'static str,
    /// Grid-cell corners of the enemy path, in walking order.
    pub waypoints: &'static [IVec2],
    /// Cells where towers may be placed.
    pub build_spots: &'static [IVec2],
    /// Hand-placed visual features unique to this level. Purely cosmetic:
    /// declared as data here so levels can be dressed up without new spawn
    /// code per level.
    pub scenery: &'static [Scenery],
    /// Wave configuration file for this level.
    pub waves_path: &'static str,
    /// Final-wave boss HP. Tuned to be just barely killable with perfect play
    /// (see boss-tuning notes below).
    pub boss_hp: i32,
    /// Final-wave boss walk speed in world units per second.
    pub boss_speed: f32,
}

/// A purely cosmetic feature on a level's board. Levels declare scenery as
/// data (like waypoints), so dressing up a level never needs new spawn code.
pub enum Scenery {
    /// A one-cell-wide river. Corners work like path waypoints; rendered
    /// with an animated shader in `water.rs`, beneath the path, so crossings
    /// read as bridges.
    River(&'static [IVec2]),
}

// Boss tuning (barely possible with perfect play)
// -----------------------------------------------
// Money after clearing all normal waves, collecting every coin ($5 each), and
// rushing every wave at the start for the max $40 bonus:
//   L1: $100 start + $1470 kills + $200 rush = $1770
//   L2: $100 + $4025 + $280 = $4405
//   L3: $100 + $7685 + $360 = $8145
// Optimal single-target end board (fill every build spot with Basics, then
// greedily buy the upgrade with the best DPS-per-dollar — damage/fire-rate
// first). Maxed Basic = 4 dmg / 0.4096s ≈ 9.77 DPS for $535:
//   L1 (8 spots, money-capped): ~42.3 total DPS
//   L2 (6 spots, all maxed):    ~58.6 total DPS
//   L3 (5 spots, all maxed):    ~48.8 total DPS  (leftover cash can't buy spots)
// Path length (TILE=48): L1=1872, L2=1488, L3=1248.
// Transit time = path / boss_speed. Effective damage ≈
//   total_dps × transit × coverage × 0.85 shot efficiency
// Coverage is the fraction of the path towers can actually shoot (winding /
// short maps + finite range); 0.85 folds in projectile flight lag.
// The original tuning took ~93% of that theoretical maximum, but playtesting
// (maxed towers in every slot, multiple layouts) showed the coverage and
// efficiency terms were far too optimistic. Halved HP still left the boss at
// ~25% when it reached the nexus, so real boards deliver only ~35% of the
// modeled damage. Current values are ~70% of what the halved bosses took:
//   L1: model ≈ 1400 → halved 700 → 500 HP
//   L2: model ≈ 1500 → halved 750 → 525 HP
//   L3: model ≈ 1350 → halved 675 → 475 HP
// L3's HP is slightly below L2's because five spots and a short path cap the
// damage window; the slower speed keeps the fight long, but placement has to
// be near-perfect for towers to keep coverage that high.
// A boss that reaches the nexus destroys it outright regardless of remaining
// nexus health (see `follow_path` in enemy.rs).

pub const LEVELS: &[LevelDef] = &[
    LevelDef {
        name: "Meadow Loop",
        tagline: "A long, winding path. Learn the ropes.",
        waypoints: &[
            IVec2::new(0, 8),
            IVec2::new(5, 8),
            IVec2::new(5, 3),
            IVec2::new(12, 3),
            IVec2::new(12, 10),
            IVec2::new(18, 10),
            IVec2::new(18, 6),
            IVec2::new(23, 6),
        ],
        build_spots: &[
            IVec2::new(2, 7),
            IVec2::new(7, 4),
            IVec2::new(10, 2),
            IVec2::new(11, 8),
            IVec2::new(13, 6),
            IVec2::new(15, 9),
            IVec2::new(19, 8),
            IVec2::new(20, 5),
        ],
        // A river winding down the middle pocket of the loop, slipping under
        // the path once so the crossing reads as a bridge.
        scenery: &[Scenery::River(&[
            IVec2::new(8, 13),
            IVec2::new(8, 7),
            IVec2::new(9, 7),
            IVec2::new(9, 0),
        ])],
        waves_path: "assets/levels/level1.ron",
        boss_hp: 500,
        boss_speed: 36.0,
    },
    LevelDef {
        name: "The Gauntlet",
        tagline: "A short, direct run and relentless waves.",
        waypoints: &[
            IVec2::new(0, 3),
            IVec2::new(19, 3),
            IVec2::new(19, 11),
            IVec2::new(23, 11),
        ],
        build_spots: &[
            IVec2::new(4, 4),
            IVec2::new(9, 2),
            IVec2::new(13, 4),
            IVec2::new(16, 7),
            IVec2::new(16, 10),
            IVec2::new(21, 9),
        ],
        scenery: &[],
        waves_path: "assets/levels/level2.ron",
        boss_hp: 525,
        boss_speed: 34.0,
    },
    LevelDef {
        name: "Final Stand",
        tagline: "Barely any road, barely any ground. Good luck.",
        waypoints: &[
            IVec2::new(0, 9),
            IVec2::new(14, 9),
            IVec2::new(14, 6),
            IVec2::new(23, 6),
        ],
        build_spots: &[
            IVec2::new(4, 10),
            IVec2::new(8, 8),
            IVec2::new(12, 7),
            IVec2::new(17, 4),
            IVec2::new(20, 7),
        ],
        scenery: &[],
        waves_path: "assets/levels/level3.ron",
        boss_hp: 475,
        boss_speed: 28.0,
    },
];

/// The currently selected level, inserted by the level selector.
#[derive(Resource)]
pub struct Level {
    /// Index into [`LEVELS`], used to record completion in `Progress`.
    pub index: usize,
    pub def: &'static LevelDef,
    /// Path waypoints converted to world space, in walking order.
    pub waypoints: Vec<Vec2>,
}

impl Level {
    pub fn new(index: usize) -> Self {
        let def = &LEVELS[index];
        Self {
            index,
            def,
            waypoints: def.waypoints.iter().map(|&c| grid::grid_to_world(c)).collect(),
        }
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

/// Cells taken by the path, build spots, or scenery — unavailable for
/// scattered decorations.
pub(crate) fn occupied_cells(def: &LevelDef) -> HashSet<IVec2> {
    let mut cells: HashSet<IVec2> = path_cells(def.waypoints)
        .into_iter()
        .chain(def.build_spots.iter().copied())
        .collect();
    for feature in def.scenery {
        let Scenery::River(corners) = feature;
        cells.extend(path_cells(corners));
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
    level: Res<Level>,
    decorations: Res<DecorationTextures>,
    existing: Query<(), With<BuildSpot>>,
) {
    // Re-entering `Playing` from a restart; the world already exists.
    if !existing.is_empty() {
        return;
    }
    spawn_decorations(&mut commands, &decorations, level.def);
    for cell in path_cells(level.def.waypoints) {
        commands.spawn((
            LevelEntity,
            Sprite::from_color(palette::path(), Vec2::splat(TILE)),
            Transform::from_translation(grid::grid_to_world(cell).extend(1.0)),
        ));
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

// --- Decorations -----------------------------------------------------------------

/// How many of each decoration to scatter per level (random within range).
const BUSH_COUNT: (f32, f32) = (16.0, 24.0);
const ROCK_COUNT: (f32, f32) = (9.0, 14.0);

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
    let half_board = Vec2::new(
        GRID_WIDTH as f32 * TILE / 2.0 - half_extent,
        GRID_HEIGHT as f32 * TILE / 2.0 - half_extent,
    );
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

/// Scatter bushes and rocks at free-form positions clear of the path and
/// build spots. Layout is re-rolled each time a level world is spawned.
fn spawn_decorations(commands: &mut Commands, decorations: &DecorationTextures, def: &LevelDef) {
    let occupied = occupied_cells(def);
    let mut rng = Rng::from_time();

    let bushes = rng.range(BUSH_COUNT.0, BUSH_COUNT.1) as u32;
    for _ in 0..bushes {
        if let Some(pos) = sample_free_position(&mut rng, &occupied, 23.0) {
            spawn_decoration(commands, decorations, Decoration::Bush, palette::bush(), &mut rng, pos, (34.0, 46.0));
        }
    }
    let rocks = rng.range(ROCK_COUNT.0, ROCK_COUNT.1) as u32;
    for _ in 0..rocks {
        if let Some(pos) = sample_free_position(&mut rng, &occupied, 12.0) {
            spawn_decoration(commands, decorations, Decoration::Rock, palette::rock(), &mut rng, pos, (16.0, 24.0));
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
