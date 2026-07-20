//! The level catalog: paths, build spots, scenery, wave files, and boss
//! tuning. Pure data — the world spawner lives in the parent module.

use bevy::prelude::*;

use crate::core::grid;

pub struct LevelDef {
    pub name: &'static str,
    pub tagline: &'static str,
    /// Board dimensions in cells. Bigger boards zoom the camera out to fit
    /// (and let the player zoom back in — see `core::camera`).
    pub grid: IVec2,
    /// The enemy walking routes, one per spawn entrance, each a list of
    /// grid-cell corners in walking order. Every path must end on the same
    /// cell — the nexus. Most levels have one path; Frozen Reach attacks
    /// from two fronts at once.
    pub paths: &'static [&'static [IVec2]],
    /// Cells where towers may be placed.
    pub build_spots: &'static [IVec2],
    /// Which family of scattered ground dressing the level wears.
    pub flora: Flora,
    /// Hand-placed visual features unique to this level. Purely cosmetic:
    /// declared as data here so levels can be dressed up without new spawn
    /// code per level.
    pub scenery: &'static [Scenery],
    /// Wave configuration file for this level.
    pub waves_path: &'static str,
    /// What ends the level (see [`Finale`]).
    pub finale: Finale,
    /// Level soundtrack. `None` falls back to the global ambient loop.
    pub music: Option<Music>,
    /// Final-wave boss total HP, *per boss* (one spawns per path),
    /// distributed across its multi-phase durability stack — armor plates,
    /// then shells, then the bare body (see `enemy::catalog::boss_layers`).
    /// The plates soak non-piercing hits, so effective toughness against a
    /// sniper-less board is higher than the raw number.
    pub boss_hp: i32,
    /// How many armor plates wrap the final boss (its tough outer rings). Two
    /// speed-surging shells always sit beneath them; fewer plates means fewer
    /// rings and a softer armor wall (see `enemy::catalog::boss_layers`).
    pub boss_plates: usize,
    /// Final-wave boss walk speed in world units per second.
    pub boss_speed: f32,
}

/// A level's soundtrack: one looping track for the build-up waves and a
/// second that takes over the moment the final (boss) wave begins.
pub struct Music {
    pub theme: &'static str,
    pub boss: &'static str,
}

/// How a level ends.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Finale {
    /// The classic: one boss per entrance path, appended after the scripted
    /// waves (HP/speed from the `boss_*` fields).
    Bosses,
    /// No boss at all: the wave file's own last wave IS the finale — an
    /// overwhelming, accelerating swarm that simply must be out-damaged
    /// (Neon District's "Flood").
    Flood,
}

/// The scattered-decoration family a level wears (see `spawn_decorations`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Flora {
    /// Green bushes, warm rocks, swaying grass.
    Meadow,
    /// Frosted pines, cold stone, snow drifts, and pale frost-tufts.
    Winter,
    /// The night city: concrete blocks, dark weeds in the cracks, and
    /// flickering neon sign posts (see `scenery::signs`). A level wearing
    /// this flora also switches the whole game to the NEON palette while it
    /// is loaded (see `core::palette` and `gameplay::run`).
    Neon,
}

/// A purely cosmetic feature on a level's board. Levels declare scenery as
/// data (like waypoints), so dressing up a level never needs new spawn code.
pub enum Scenery {
    /// A one-cell-wide river. Corners work like path waypoints; rendered
    /// with an animated shader in `scenery::water`, beneath the path, so
    /// crossings read as bridges.
    River(&'static [IVec2]),
    /// A frozen lake: an organically wobbled ellipse centered on a cell,
    /// with half-extents in tiles. Rendered by `scenery::ice` — flat pale
    /// ice with drifting sheen and hairline cracks.
    FrozenLake { center: IVec2, half_extents: Vec2 },
    /// Gentle ambient snowfall across the whole board (see `scenery::snow`).
    Snowfall,
    /// An engineered city canal of luminous coolant, one cell wide. Corners
    /// work like path waypoints; rendered by `scenery::canal` beneath the
    /// roads, so every crossing reads as a bridge. Unlike `River` it runs
    /// dead straight between tight corner fillets — a channel, not a stream.
    Canal(&'static [IVec2]),
    /// A floating holographic billboard: a translucent panel of scrolling
    /// glyph blocks hovering over `cell`, `size` in tiles, in the cyan or
    /// magenta accent (see `scenery::holo`).
    Billboard { cell: IVec2, size: Vec2, magenta: bool },
    /// Thin angled rain streaks drifting across the whole board, with faint
    /// ripple rings where drops land (see `scenery::rain`).
    NeonRain,
    /// A faint scan ring that periodically sweeps out from the nexus across
    /// the board (see `scenery::neonfx`).
    ScanPulse,
    /// Rare, brief horizontal shimmer bands crossing the board — the city's
    /// holo-grid hiccuping (see `scenery::neonfx`).
    Glitch,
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
// nexus health (see `follow_path` in enemy/systems.rs).

// Frozen Reach (level 4) tuning
// ------------------------------
// A 34x19 board with two long roads (~48 and ~41 tiles) converging on a
// central nexus. The final wave sends one boss down EACH road at once, so
// the defense is split across two fronts — but the transit is much longer
// than on the small boards, 13 spots are available, and the 12 heavy waves
// fund the biggest economy in the game, so each twin carries HP close to a
// single-boss level's. Winnable with near-perfect play and a skilled tree.

pub const LEVELS: &[LevelDef] = &[
    LevelDef {
        name: "Meadow Loop",
        tagline: "A long, winding path. Learn the ropes.",
        grid: grid::DEFAULT_GRID,
        paths: &[&[
            IVec2::new(0, 8),
            IVec2::new(5, 8),
            IVec2::new(5, 3),
            IVec2::new(12, 3),
            IVec2::new(12, 10),
            IVec2::new(18, 10),
            IVec2::new(18, 6),
            IVec2::new(23, 6),
        ]],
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
        flora: Flora::Meadow,
        // A river winding down the middle pocket of the loop, slipping under
        // the path once so the crossing reads as a bridge.
        scenery: &[Scenery::River(&[
            IVec2::new(8, 13),
            IVec2::new(8, 7),
            IVec2::new(9, 7),
            IVec2::new(9, 0),
        ])],
        waves_path: "assets/levels/level1.ron",
        finale: Finale::Bosses,
        music: None,
        boss_hp: 50,
        boss_plates: 1,
        boss_speed: 36.0,
    },
    LevelDef {
        name: "The Gauntlet",
        tagline: "A short, direct run and relentless waves.",
        grid: grid::DEFAULT_GRID,
        paths: &[&[
            IVec2::new(0, 3),
            IVec2::new(19, 3),
            IVec2::new(19, 11),
            IVec2::new(23, 11),
        ]],
        build_spots: &[
            IVec2::new(4, 4),
            IVec2::new(9, 2),
            IVec2::new(13, 4),
            IVec2::new(16, 7),
            IVec2::new(16, 10),
            IVec2::new(21, 9),
        ],
        flora: Flora::Meadow,
        scenery: &[],
        waves_path: "assets/levels/level2.ron",
        finale: Finale::Bosses,
        music: None,
        boss_hp: 150,
        boss_plates: 2,
        boss_speed: 34.0,
    },
    LevelDef {
        name: "Final Stand",
        tagline: "Barely any road, barely any ground. Good luck.",
        grid: grid::DEFAULT_GRID,
        paths: &[&[
            IVec2::new(0, 9),
            IVec2::new(14, 9),
            IVec2::new(14, 6),
            IVec2::new(23, 6),
        ]],
        build_spots: &[
            IVec2::new(4, 10),
            IVec2::new(8, 8),
            IVec2::new(12, 7),
            IVec2::new(17, 4),
            IVec2::new(20, 7),
        ],
        flora: Flora::Meadow,
        scenery: &[],
        waves_path: "assets/levels/level3.ron",
        finale: Finale::Bosses,
        music: None,
        boss_hp: 475,
        boss_plates: 2,
        boss_speed: 28.0,
    },
    LevelDef {
        name: "Frozen Reach",
        tagline: "Two fronts, one heart. The cold does not wait.",
        // The showpiece board: half again as large as the others, so the two
        // roads have room to really wind. Zoom in and pan with WASD.
        grid: IVec2::new(34, 19),
        // Both armies converge on a nexus at the heart of the lake country:
        // the west road switchbacks through the pinewood; the east road
        // hooks far around the ridge before doubling back.
        paths: &[
            &[
                IVec2::new(0, 14),
                IVec2::new(7, 14),
                IVec2::new(7, 6),
                IVec2::new(3, 6),
                IVec2::new(3, 3),
                IVec2::new(11, 3),
                IVec2::new(11, 8),
                IVec2::new(14, 8),
                IVec2::new(14, 12),
                IVec2::new(17, 12),
                IVec2::new(17, 9),
            ],
            &[
                IVec2::new(33, 4),
                IVec2::new(27, 4),
                IVec2::new(27, 9),
                IVec2::new(31, 9),
                IVec2::new(31, 15),
                IVec2::new(23, 15),
                IVec2::new(23, 9),
                IVec2::new(17, 9),
            ],
        ],
        // The four spots ringing the nexus see both roads; the rest guard
        // one front each — switchback pockets west, the ridge hook east.
        build_spots: &[
            IVec2::new(16, 10),
            IVec2::new(18, 11),
            IVec2::new(18, 8),
            IVec2::new(15, 9),
            IVec2::new(8, 12),
            IVec2::new(5, 5),
            IVec2::new(12, 5),
            IVec2::new(9, 9),
            IVec2::new(28, 5),
            IVec2::new(26, 8),
            IVec2::new(30, 12),
            IVec2::new(24, 13),
            IVec2::new(21, 12),
        ],
        flora: Flora::Winter,
        scenery: &[
            // A river runs the whole board, north rim to the southern edge,
            // sliding under the west road three times — three bridges.
            Scenery::River(&[
                IVec2::new(20, 18),
                IVec2::new(20, 13),
                IVec2::new(13, 13),
                IVec2::new(13, 5),
                IVec2::new(8, 5),
                IVec2::new(8, 0),
            ]),
            // The great lake in the southern lowlands...
            Scenery::FrozenLake {
                center: IVec2::new(17, 2),
                half_extents: Vec2::new(3.6, 2.0),
            },
            // ...a hushed pond up in the north-west corner...
            Scenery::FrozenLake {
                center: IVec2::new(2, 17),
                half_extents: Vec2::new(2.4, 1.3),
            },
            // ...and a small tarn inside the eastern hook.
            Scenery::FrozenLake {
                center: IVec2::new(26, 12),
                half_extents: Vec2::new(1.9, 1.2),
            },
            Scenery::Snowfall,
        ],
        waves_path: "assets/levels/level4.ron",
        finale: Finale::Bosses,
        music: Some(Music {
            theme: "sounds/frozen_theme.wav",
            boss: "sounds/frozen_boss.wav",
        }),
        // Twin bosses again, but the roads are now ~48 and ~41 tiles with 13
        // spots, so each boss carries more HP than the old small board.
        boss_hp: 520,
        boss_plates: 2,
        boss_speed: 26.0,
    },
    LevelDef {
        name: "Neon District",
        tagline: "The city never sleeps. Neither do they.",
        // A 32x18 night city wound into one grand spiral: a single road
        // coiling four laps toward a nexus in the heart of the district.
        // Adjacent laps run two cells apart (96 world units center to
        // center) — just past a stock coil's 90 arc reach, so the first
        // Chains-path reach upgrade is the moment a Tesla starts arcing
        // clean across two laps of traffic. Canals of luminous coolant
        // thread under the road; the whole level runs on the NEON palette.
        grid: IVec2::new(32, 18),
        paths: &[&[
            IVec2::new(0, 15),
            IVec2::new(29, 15),
            IVec2::new(29, 2),
            IVec2::new(2, 2),
            IVec2::new(2, 13),
            IVec2::new(27, 13),
            IVec2::new(27, 4),
            IVec2::new(4, 4),
            IVec2::new(4, 11),
            IVec2::new(25, 11),
            IVec2::new(25, 6),
            IVec2::new(6, 6),
            IVec2::new(6, 9),
            IVec2::new(16, 9),
        ]],
        // Every spot sits in a gap ring between laps, so all of them see
        // two lanes of the spiral; the inner ring spots are the Tesla
        // goldmine (three lanes within chain reach).
        build_spots: &[
            IVec2::new(8, 14),
            IVec2::new(17, 14),
            IVec2::new(24, 14),
            IVec2::new(10, 3),
            IVec2::new(18, 3),
            IVec2::new(3, 8),
            IVec2::new(28, 9),
            IVec2::new(11, 12),
            IVec2::new(20, 12),
            IVec2::new(13, 5),
            IVec2::new(21, 5),
            IVec2::new(8, 10),
            IVec2::new(19, 10),
            IVec2::new(13, 7),
            IVec2::new(16, 10),
        ],
        flora: Flora::Neon,
        scenery: &[
            // The main artery: a coolant canal running the full height of
            // the district, sliding under seven stretches of road.
            Scenery::Canal(&[IVec2::new(12, 17), IVec2::new(12, 0)]),
            // The east dock channel, hooking down to the south edge.
            Scenery::Canal(&[
                IVec2::new(31, 8),
                IVec2::new(24, 8),
                IVec2::new(24, 0),
            ]),
            // The west channel, climbing from the edge into the north bank.
            Scenery::Canal(&[
                IVec2::new(0, 7),
                IVec2::new(9, 7),
                IVec2::new(9, 17),
            ]),
            // Holo billboards floating over the empty blocks.
            Scenery::Billboard {
                cell: IVec2::new(20, 8),
                size: Vec2::new(2.4, 1.5),
                magenta: false,
            },
            Scenery::Billboard {
                cell: IVec2::new(7, 12),
                size: Vec2::new(1.9, 1.3),
                magenta: true,
            },
            Scenery::Billboard {
                cell: IVec2::new(22, 3),
                size: Vec2::new(2.1, 1.3),
                magenta: false,
            },
            Scenery::Billboard {
                cell: IVec2::new(15, 16),
                size: Vec2::new(2.2, 1.2),
                magenta: true,
            },
            Scenery::Billboard {
                cell: IVec2::new(30, 12),
                size: Vec2::new(1.6, 1.1),
                magenta: false,
            },
            Scenery::NeonRain,
            Scenery::ScanPulse,
            Scenery::Glitch,
        ],
        waves_path: "assets/levels/level5.ron",
        // No boss: the wave file's own last wave is The Flood — an
        // accelerating swarm that simply must be out-damaged.
        finale: Finale::Flood,
        music: Some(Music {
            // One 98 BPM track carries the whole level; the "boss" slot
            // points at the same file so the finale hand-off is seamless.
            theme: "sounds/neon_theme.wav",
            boss: "sounds/neon_theme.wav",
        }),
        // Unused — the Flood finale spawns no boss.
        boss_hp: 0,
        boss_plates: 0,
        boss_speed: 0.0,
    },
];
