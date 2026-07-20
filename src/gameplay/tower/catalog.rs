//! The tower catalog: kinds, base stats, and the upgrade-path data tables.
//! Pure data — behavior lives in the sibling modules.

pub const PATH_COUNT: usize = 3;
/// Levels above this commit the tower; other paths cap here once committed.
pub const FREE_TIER: u32 = 5;
pub const MAX_LEVEL: u32 = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TowerKind {
    Basic,
    Sniper,
    /// Shoots nothing; periodically drops coins instead (see `combat::harvest`).
    Harvester,
    /// Chain lightning: the bolt arcs from the target to nearby enemies,
    /// losing power per jump (see `combat::zap`).
    Tesla,
    /// The Frost Spire, an ice wizard: blows a constant cone of freezing
    /// wind at its target. Enemies in the cone are slowed and can crit-freeze
    /// solid for a moment (see `frost.rs`). Deals no damage.
    Frost,
}

/// Every kind offered in the build picker. Kinds other than Basic appear
/// locked until their skill-tree unlock is bought (see `meta::skills`).
pub const ALL_TOWER_KINDS: &[TowerKind] = &[
    TowerKind::Basic,
    TowerKind::Sniper,
    TowerKind::Harvester,
    TowerKind::Tesla,
    TowerKind::Frost,
];

/// Which enemy a tower prefers when several are in range. "Goal" distance is
/// measured *along each enemy's route*, so the ordering is meaningful even on
/// levels where enemies march in from two sides toward one nexus.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Targeting {
    /// Nearest to the nexus — the classic "let nothing leak" default.
    #[default]
    First,
    /// Farthest from the nexus (freshest into the map).
    Last,
    /// Lowest remaining health — finish off the nearly-dead.
    Weakest,
    /// Highest remaining health — chip down the tanks.
    Strongest,
}

impl Targeting {
    pub const ALL: [Targeting; 4] = [
        Targeting::First,
        Targeting::Last,
        Targeting::Weakest,
        Targeting::Strongest,
    ];

    /// Short label for the tower panel's targeting selector.
    pub fn label(self) -> &'static str {
        match self {
            Targeting::First => "Closest to goal",
            Targeting::Last => "Furthest from goal",
            Targeting::Weakest => "Lowest health",
            Targeting::Strongest => "Strongest",
        }
    }

    /// The next mode in the cycle, for the panel's click-to-change button.
    pub fn next(self) -> Targeting {
        let index = Targeting::ALL.iter().position(|&m| m == self).unwrap_or(0);
        Targeting::ALL[(index + 1) % Targeting::ALL.len()]
    }
}

/// What one upgrade level grants. Capstones combine several fields.
#[derive(Clone, Copy)]
pub struct UpgradeEffect {
    pub damage: i32,
    /// Fire interval multiplier (1.0 = unchanged, below 1.0 shoots faster).
    pub interval_mult: f32,
    /// Additive bonus to projectile travel speed (world units/sec). The Basic
    /// tower's fire-rate path uses it, so faster-firing shots also fly faster.
    pub projectile_speed: f32,
    pub range: f32,
    /// Basic: two shells per volley. Tesla: two bolts per volley.
    pub double_shot: bool,
    /// Extra chain jumps (Tesla only).
    pub jumps: u32,
    /// Additive bonus to chain retention — the fraction of the previous
    /// hit's damage each jump keeps (Tesla only, clamped at 1.0).
    pub retention: f32,
    /// Additive bonus to the maximum gap a bolt can arc across between
    /// consecutive strikes (Tesla only) — lets the chain reach enemies that
    /// are more spread out.
    pub chain_radius: f32,
    /// Additive bonus to the wind's slow fraction (Frost only; 1.0 total =
    /// enemies in the cone stop dead).
    pub slow: f32,
    /// Additive bonus to how long the chill lingers on an enemy after it
    /// leaves the wind (Frost only, seconds).
    pub chill_linger: f32,
    /// Additive bonus to the per-tick chance of a critical full freeze
    /// (Frost only).
    pub freeze_chance: f32,
    /// Additive bonus to the wind cone's full width (Frost only, degrees).
    pub cone: f32,
}

pub const NO_EFFECT: UpgradeEffect = UpgradeEffect {
    damage: 0,
    interval_mult: 1.0,
    projectile_speed: 0.0,
    range: 0.0,
    double_shot: false,
    jumps: 0,
    retention: 0.0,
    chain_radius: 0.0,
    slow: 0.0,
    chill_linger: 0.0,
    freeze_chance: 0.0,
    cone: 0.0,
};

const fn dmg(damage: i32) -> UpgradeEffect {
    UpgradeEffect { damage, ..NO_EFFECT }
}

const fn rate(interval_mult: f32) -> UpgradeEffect {
    UpgradeEffect { interval_mult, ..NO_EFFECT }
}

/// A fire-rate step that also quickens the shots themselves — the Basic
/// tower's tempo path tightens interval *and* projectile speed together.
const fn rate_speed(interval_mult: f32, projectile_speed: f32) -> UpgradeEffect {
    UpgradeEffect { interval_mult, projectile_speed, ..NO_EFFECT }
}

const fn rng(range: f32) -> UpgradeEffect {
    UpgradeEffect { range, ..NO_EFFECT }
}

const fn jump(jumps: u32) -> UpgradeEffect {
    UpgradeEffect { jumps, ..NO_EFFECT }
}

const fn ret(retention: f32) -> UpgradeEffect {
    UpgradeEffect { retention, ..NO_EFFECT }
}

/// A chill step: deeper slow plus a longer linger after leaving the wind.
const fn chill(slow: f32, chill_linger: f32) -> UpgradeEffect {
    UpgradeEffect { slow, chill_linger, ..NO_EFFECT }
}

const fn freeze(freeze_chance: f32) -> UpgradeEffect {
    UpgradeEffect { freeze_chance, ..NO_EFFECT }
}

/// A gale step: longer reach plus a wider wind cone.
const fn gale(range: f32, cone: f32) -> UpgradeEffect {
    UpgradeEffect { range, cone, ..NO_EFFECT }
}

pub struct LevelSpec {
    pub cost: u32,
    pub effect: UpgradeEffect,
}

const fn lvl(cost: u32, effect: UpgradeEffect) -> LevelSpec {
    LevelSpec { cost, effect }
}

/// One upgrade path. The panel identifies paths purely by icon (see
/// `ui::icons::path_icon`), so there is no display name; level 6 (index 5)
/// is the commit point and level 10 the capstone.
pub struct PathSpec {
    pub levels: [LevelSpec; MAX_LEVEL as usize],
}

pub struct TowerSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub cost: u32,
    pub damage: i32,
    pub range: f32,
    pub fire_interval: f32,
    /// Base projectile travel speed (world units/sec), grown by upgrades.
    /// Unused by the Harvester (no shots) and the Tesla (instant bolts).
    pub projectile_speed: f32,
    /// Piercing shots ignore armor-plate mitigation and pop shell layers
    /// outright (see `enemy::Enemy::apply_damage`). The Sniper's specialty.
    pub pierce: bool,
    /// Base chain jumps after the first hit (Tesla only; 0 elsewhere).
    pub jumps: u32,
    /// Base chain retention per jump (Tesla only; 0 elsewhere).
    pub retention: f32,
    /// Base maximum arc distance between consecutive strikes (Tesla only; 0
    /// elsewhere). Grown by the chains path's reach nodes.
    pub chain_radius: f32,
    /// Base wind-slow fraction (Frost only; 0 elsewhere). 0.35 = enemies in
    /// the cone move at 65% speed.
    pub slow: f32,
    /// Base seconds the chill lingers after an enemy leaves the wind
    /// (Frost only).
    pub chill_linger: f32,
    /// Base per-tick chance of a critical full freeze (Frost only).
    pub freeze_chance: f32,
    /// Base full width of the wind cone in degrees (Frost only).
    pub cone: f32,
    /// Order: damage, fire rate, range (Tesla: damage, chains, fire rate;
    /// Frost: chill, deep freeze, gale). At most `PATH_COUNT` entries; the
    /// Harvester only has two.
    pub paths: &'static [PathSpec],
}

// Balance notes: totals per committed path roughly match the old 5-level
// system (basic damage path still ends around 15 total damage), just spread
// over ten smaller, cheaper steps. Uncommitted paths cap at level 5, which is
// about the old free tier's power.

const BASIC_TOWER: TowerSpec = TowerSpec {
    name: "Basic Tower",
    description: "Steady single-target shots at the nearest enemy in range.",
    cost: 50,
    damage: 1,
    range: 150.0,
    fire_interval: 0.8,
    projectile_speed: 400.0,
    pierce: false,
    jumps: 0,
    retention: 0.0,
    chain_radius: 0.0,
    slow: 0.0,
    chill_linger: 0.0,
    freeze_chance: 0.0,
    cone: 0.0,
    paths: &[
        // Damage — capstone "Siege Shells".
        PathSpec {
            levels: [
                lvl(15, dmg(1)),
                lvl(25, dmg(1)),
                lvl(35, dmg(1)),
                lvl(50, dmg(1)),
                lvl(65, dmg(1)),
                lvl(80, dmg(1)),
                lvl(95, dmg(1)),
                lvl(115, dmg(2)),
                lvl(135, dmg(2)),
                lvl(165, dmg(3)),
            ],
        },
        // Fire rate — tighter interval *and* faster shells each step (so shots
        // land before targets slip away). Capstone "Double Shot": two shells
        // per volley, faster still.
        PathSpec {
            levels: [
                lvl(15, rate_speed(0.93, 20.0)),
                lvl(20, rate_speed(0.93, 20.0)),
                lvl(30, rate_speed(0.93, 25.0)),
                lvl(40, rate_speed(0.93, 25.0)),
                lvl(55, rate_speed(0.93, 30.0)),
                lvl(70, rate_speed(0.9, 30.0)),
                lvl(85, rate_speed(0.9, 35.0)),
                lvl(100, rate_speed(0.88, 35.0)),
                lvl(120, rate_speed(0.88, 40.0)),
                lvl(
                    150,
                    UpgradeEffect {
                        double_shot: true,
                        interval_mult: 0.95,
                        projectile_speed: 60.0,
                        ..NO_EFFECT
                    },
                ),
            ],
        },
        // Range — capstone "Overwatch": +55 range, +2 damage.
        PathSpec {
            levels: [
                lvl(12, rng(10.0)),
                lvl(18, rng(10.0)),
                lvl(25, rng(10.0)),
                lvl(32, rng(10.0)),
                lvl(40, rng(10.0)),
                lvl(50, rng(18.0)),
                lvl(60, rng(18.0)),
                lvl(72, rng(22.0)),
                lvl(85, rng(22.0)),
                lvl(
                    105,
                    UpgradeEffect {
                        range: 55.0,
                        damage: 2,
                        ..NO_EFFECT
                    },
                ),
            ],
        },
    ],
};

const SNIPER_TOWER: TowerSpec = TowerSpec {
    name: "Sniper Tower",
    description: "Slow, piercing shots from very far away. Punches straight through armor and pops shells whole.",
    cost: 100,
    damage: 5,
    range: 400.0,
    fire_interval: 3.0,
    projectile_speed: 400.0,
    pierce: true,
    jumps: 0,
    retention: 0.0,
    chain_radius: 0.0,
    slow: 0.0,
    chill_linger: 0.0,
    freeze_chance: 0.0,
    cone: 0.0,
    paths: &[
        // Damage — capstone "Deadeye".
        PathSpec {
            levels: [
                lvl(20, dmg(2)),
                lvl(35, dmg(2)),
                lvl(50, dmg(2)),
                lvl(65, dmg(2)),
                lvl(80, dmg(3)),
                lvl(100, dmg(3)),
                lvl(120, dmg(3)),
                lvl(140, dmg(4)),
                lvl(165, dmg(4)),
                lvl(200, dmg(8)),
            ],
        },
        // Fire rate — capstone "Rapid Bolt": 40% faster.
        PathSpec {
            levels: [
                lvl(20, rate(0.93)),
                lvl(30, rate(0.93)),
                lvl(40, rate(0.93)),
                lvl(55, rate(0.93)),
                lvl(70, rate(0.93)),
                lvl(85, rate(0.9)),
                lvl(100, rate(0.9)),
                lvl(120, rate(0.9)),
                lvl(140, rate(0.88)),
                lvl(170, rate(0.6)),
            ],
        },
        // Range — capstone "Farsight": covers the whole board, +2 damage.
        PathSpec {
            levels: [
                lvl(15, rng(25.0)),
                lvl(22, rng(25.0)),
                lvl(30, rng(25.0)),
                lvl(40, rng(25.0)),
                lvl(50, rng(25.0)),
                lvl(62, rng(40.0)),
                lvl(75, rng(40.0)),
                lvl(90, rng(40.0)),
                lvl(105, rng(50.0)),
                lvl(
                    130,
                    UpgradeEffect {
                        range: 500.0,
                        damage: 2,
                        ..NO_EFFECT
                    },
                ),
            ],
        },
    ],
};

// The Harvester repurposes the generic stat fields: `damage` is extra coins
// per drop (drops are `1 + damage` coins of $5), and `fire_interval` is the
// seconds between drops. It has no range and only two upgrade paths.
const HARVESTER_TOWER: TowerSpec = TowerSpec {
    name: "Harvester",
    description: "Grows a coin crop instead of shooting. Skim its coins to fund the defense.",
    cost: 70,
    damage: 0,
    range: 0.0,
    fire_interval: 5.0,
    projectile_speed: 0.0,
    pierce: false,
    jumps: 0,
    retention: 0.0,
    chain_radius: 0.0,
    slow: 0.0,
    chill_linger: 0.0,
    freeze_chance: 0.0,
    cone: 0.0,
    paths: &[
        // Yield — capstone "Motherlode": +3 coins per drop.
        PathSpec {
            levels: [
                lvl(15, dmg(1)),
                lvl(25, dmg(1)),
                lvl(40, dmg(1)),
                lvl(55, dmg(1)),
                lvl(70, dmg(1)),
                lvl(85, dmg(1)),
                lvl(100, dmg(1)),
                lvl(120, dmg(1)),
                lvl(140, dmg(2)),
                lvl(170, dmg(3)),
            ],
        },
        // Tempo — capstone "Perpetual Motion": drops 30% sooner.
        PathSpec {
            levels: [
                lvl(15, rate(0.93)),
                lvl(25, rate(0.93)),
                lvl(35, rate(0.93)),
                lvl(50, rate(0.93)),
                lvl(65, rate(0.93)),
                lvl(80, rate(0.9)),
                lvl(95, rate(0.9)),
                lvl(115, rate(0.88)),
                lvl(135, rate(0.88)),
                lvl(160, rate(0.7)),
            ],
        },
    ],
};

// Balance notes: single-target the Tesla is mediocre (3 dmg / 1.6s ≈ 1.9 DPS
// for $120 vs the Basic's 1.25 for $50), but each jump multiplies that against
// clumps — at base (2 jumps, 60% retention) a dense train takes 1 + 0.6 +
// 0.36 ≈ 2x the listed damage per volley. The chains path is the identity
// path; Superconductor (no falloff) makes every jump a full hit.
const TESLA_TOWER: TowerSpec = TowerSpec {
    name: "Tesla Coil",
    description: "Chain lightning arcs to nearby enemies, fading with each jump. Hunts the thickest clump.",
    cost: 120,
    damage: 3,
    range: 140.0,
    fire_interval: 1.6,
    projectile_speed: 0.0,
    pierce: false,
    jumps: 2,
    retention: 0.6,
    chain_radius: 90.0,
    slow: 0.0,
    chill_linger: 0.0,
    freeze_chance: 0.0,
    cone: 0.0,
    paths: &[
        // Damage — capstone "Thunderhead": one enormous flat hit.
        PathSpec {
            levels: [
                lvl(20, dmg(1)),
                lvl(30, dmg(1)),
                lvl(45, dmg(1)),
                lvl(60, dmg(1)),
                lvl(75, dmg(1)),
                lvl(90, dmg(1)),
                lvl(110, dmg(2)),
                lvl(130, dmg(2)),
                lvl(150, dmg(2)),
                lvl(190, dmg(4)),
            ],
        },
        // Chains — extra jumps, retention, and arc reach so the bolt keeps up
        // with longer, more spread-out trains. Capstone "Superconductor":
        // jumps lose no damage and arc the farthest.
        PathSpec {
            levels: [
                lvl(20, jump(1)),
                lvl(30, UpgradeEffect { retention: 0.05, chain_radius: 12.0, ..NO_EFFECT }),
                lvl(40, ret(0.05)),
                lvl(55, UpgradeEffect { jumps: 1, chain_radius: 14.0, ..NO_EFFECT }),
                lvl(70, ret(0.05)),
                lvl(85, UpgradeEffect { jumps: 1, chain_radius: 16.0, ..NO_EFFECT }),
                lvl(100, ret(0.05)),
                lvl(120, UpgradeEffect { retention: 0.05, chain_radius: 18.0, ..NO_EFFECT }),
                lvl(140, jump(1)),
                lvl(
                    175,
                    UpgradeEffect {
                        jumps: 2,
                        // Additive past 1.0; clamped in `apply_upgrade`.
                        retention: 1.0,
                        chain_radius: 40.0,
                        ..NO_EFFECT
                    },
                ),
            ],
        },
        // Fire rate — a steep tempo path (roughly a 2.5x volley rate once
        // committed). Capstone "Overcharge": two bolts per volley.
        PathSpec {
            levels: [
                lvl(20, rate(0.90)),
                lvl(28, rate(0.90)),
                lvl(38, rate(0.90)),
                lvl(50, rate(0.88)),
                lvl(65, rate(0.88)),
                lvl(80, rate(0.86)),
                lvl(95, rate(0.86)),
                lvl(115, rate(0.84)),
                lvl(135, rate(0.84)),
                lvl(
                    165,
                    UpgradeEffect {
                        double_shot: true,
                        interval_mult: 0.90,
                        ..NO_EFFECT
                    },
                ),
            ],
        },
    ],
};

// Balance notes: the Frost Spire deals zero damage, so its whole value is
// tempo — 35% slow in the cone buys every other tower extra shots per pass.
// The chill path marches the slow toward a full stop (capstone: 100%, a wall
// of wind); deep freeze turns it into a crit machine (rolls every 1.5s of
// continuous wind, hard 5s refreeze immunity keeps it from chain-stunning);
// gale trades depth for coverage. `damage`, `fire_interval`, and
// `projectile_speed` are unused.
const FROST_TOWER: TowerSpec = TowerSpec {
    name: "Frost Spire",
    description: "An ice wizard whose freezing gale slows everything it touches — and sometimes freezes an enemy solid.",
    cost: 90,
    damage: 0,
    range: 130.0,
    fire_interval: 1.0,
    projectile_speed: 0.0,
    pierce: false,
    jumps: 0,
    retention: 0.0,
    chain_radius: 0.0,
    slow: 0.35,
    chill_linger: 0.8,
    freeze_chance: 0.10,
    cone: 34.0,
    paths: &[
        // Chill — deeper slow and a longer linger. Capstone "Absolute Zero":
        // the wind reaches a 100% slow, stopping enemies dead while blown on.
        PathSpec {
            levels: [
                lvl(15, chill(0.05, 0.1)),
                lvl(25, chill(0.05, 0.1)),
                lvl(35, chill(0.05, 0.15)),
                lvl(50, chill(0.05, 0.15)),
                lvl(65, chill(0.05, 0.2)),
                lvl(80, chill(0.06, 0.2)),
                lvl(95, chill(0.06, 0.25)),
                lvl(115, chill(0.08, 0.25)),
                lvl(135, chill(0.08, 0.3)),
                lvl(165, chill(0.12, 0.5)),
            ],
        },
        // Deep freeze — the critical-freeze chance climbs. Capstone
        // "Glacier's Grasp": nearly every roll lands.
        PathSpec {
            levels: [
                lvl(20, freeze(0.03)),
                lvl(30, freeze(0.03)),
                lvl(40, freeze(0.03)),
                lvl(55, freeze(0.03)),
                lvl(70, freeze(0.03)),
                lvl(85, freeze(0.04)),
                lvl(100, freeze(0.04)),
                lvl(120, freeze(0.04)),
                lvl(140, freeze(0.04)),
                lvl(175, freeze(0.13)),
            ],
        },
        // Gale — longer reach and a wider cone. Capstone "North Wind":
        // a broad storm front.
        PathSpec {
            levels: [
                lvl(12, gale(8.0, 3.0)),
                lvl(18, gale(8.0, 3.0)),
                lvl(25, gale(8.0, 3.0)),
                lvl(32, gale(8.0, 3.0)),
                lvl(40, gale(8.0, 3.0)),
                lvl(50, gale(8.0, 3.0)),
                lvl(60, gale(8.0, 3.0)),
                lvl(72, gale(8.0, 3.0)),
                lvl(85, gale(8.0, 3.0)),
                lvl(105, gale(30.0, 12.0)),
            ],
        },
    ],
};

impl TowerKind {
    pub fn spec(self) -> &'static TowerSpec {
        match self {
            TowerKind::Basic => &BASIC_TOWER,
            TowerKind::Sniper => &SNIPER_TOWER,
            TowerKind::Harvester => &HARVESTER_TOWER,
            TowerKind::Tesla => &TESLA_TOWER,
            TowerKind::Frost => &FROST_TOWER,
        }
    }
}
