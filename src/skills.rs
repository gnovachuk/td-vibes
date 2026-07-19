//! Meta-progression skill trees ("constellations"), Skyrim style.
//!
//! One constellation per tower kind plus a General one. Nodes are bought with
//! skill points earned by clearing levels (3 for a first clear, 1 for a
//! replay). Unlocks are permanent — no respec — and persist in `save.ron`
//! (see `save.rs`). Everything here is plain data plus fold-style queries;
//! the screen that renders it lives in `skill_screen.rs`.

use std::collections::HashSet;

use bevy::prelude::*;

use crate::tower::TowerKind;

pub const FIRST_CLEAR_POINTS: u32 = 3;
pub const REPLAY_POINTS: u32 = 1;

/// Each `CoinMagnet` perk widens the cursor's coin attraction radius by this
/// factor (they stack multiplicatively).
const MAGNET_FACTOR: f32 = 1.6;

// --- Catalog -----------------------------------------------------------------

/// What one skill node grants. Perks are permanent and apply to every run.
#[derive(Clone, Copy, PartialEq)]
pub enum Perk {
    /// Makes the kind buyable in the build menu.
    UnlockTower(TowerKind),
    /// Flat base-damage bonus. For the Harvester, "damage" is extra coins
    /// per drop (see `tower::harvest`).
    TowerDamage(TowerKind, i32),
    /// Flat base-range bonus.
    TowerRange(TowerKind, f32),
    /// Base fire-interval multiplier (< 1.0 shoots or drops faster).
    TowerRate(TowerKind, f32),
    /// Build-cost multiplier (< 1.0 is cheaper).
    TowerCost(TowerKind, f32),
    NexusHp(i32),
    /// Additive bonus to the wave-rush coin bonus (0.5 = +50%).
    RushBonus(f32),
    /// Widens the cursor's coin attraction radius (stacks).
    CoinMagnet,
    /// Coins fly to the cursor from anywhere on the field.
    AutoCollect,
    /// Unlocks the right-click coin strike (see `cannon.rs`).
    Cannon,
    /// Flat bonus to the strike's damage.
    CannonDamage(i32),
    /// Strike cooldown multiplier (< 1.0 recharges faster).
    CannonCooldown(f32),
}

pub struct SkillNode {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// Price in skill points.
    pub cost: u32,
    /// Layout position inside the constellation, world units from its center.
    pub pos: Vec2,
    /// Buyable once *any* of these node ids is owned. Empty = root node.
    pub requires: &'static [&'static str],
    pub perk: Perk,
}

pub struct Constellation {
    pub name: &'static str,
    pub tagline: &'static str,
    pub nodes: &'static [SkillNode],
}

#[allow(clippy::too_many_arguments)]
const fn node(
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    cost: u32,
    x: f32,
    y: f32,
    requires: &'static [&'static str],
    perk: Perk,
) -> SkillNode {
    SkillNode {
        id,
        name,
        blurb,
        cost,
        pos: Vec2::new(x, y),
        requires,
        perk,
    }
}

pub const CONSTELLATIONS: &[Constellation] = &[
    Constellation {
        name: "General",
        tagline: "Field-wide perks for any battle plan.",
        nodes: &[
            node(
                "gen_magnet1",
                "Magnet",
                "Coins are drawn to the cursor from much farther away.",
                1, 0.0, -240.0, &[], Perk::CoinMagnet,
            ),
            node(
                "gen_magnet2",
                "Magnet II",
                "The pull reaches farther still.",
                2, 0.0, -140.0, &["gen_magnet1"], Perk::CoinMagnet,
            ),
            node(
                "gen_collect",
                "Collector",
                "Coins fly to the cursor from anywhere on the field.",
                3, 0.0, -40.0, &["gen_magnet2"], Perk::AutoCollect,
            ),
            node(
                "gen_cannon",
                "Coin Strike",
                "Right-click during a level to spend $100 on a devastating blast at the cursor.",
                3, 0.0, 70.0, &["gen_collect"], Perk::Cannon,
            ),
            node(
                "gen_cannon_dmg",
                "Heavy Shells",
                "Coin Strike deals +15 damage.",
                2, -110.0, 160.0, &["gen_cannon"], Perk::CannonDamage(15),
            ),
            node(
                "gen_cannon_cd",
                "Quick Requisition",
                "Coin Strike recharges 30% faster.",
                2, 110.0, 160.0, &["gen_cannon"], Perk::CannonCooldown(0.7),
            ),
            node(
                "gen_cannon_dmg2",
                "Annihilation",
                "Coin Strike deals +25 more damage.",
                3, 0.0, 240.0, &["gen_cannon_dmg", "gen_cannon_cd"], Perk::CannonDamage(25),
            ),
            node(
                "gen_rush1",
                "Adrenaline",
                "Rushing a wave pays a 50% bigger coin bonus.",
                1, -180.0, -170.0, &["gen_magnet1"], Perk::RushBonus(0.5),
            ),
            node(
                "gen_rush2",
                "Stampede",
                "The rush bonus grows another 50%.",
                2, -270.0, -70.0, &["gen_rush1"], Perk::RushBonus(0.5),
            ),
            node(
                "gen_hp1",
                "Bulwark",
                "The Nexus starts with +2 HP.",
                1, 180.0, -170.0, &["gen_magnet1"], Perk::NexusHp(2),
            ),
            node(
                "gen_hp2",
                "Rampart",
                "The Nexus gains another +3 HP.",
                2, 270.0, -70.0, &["gen_hp1"], Perk::NexusHp(3),
            ),
            node(
                "gen_hp3",
                "Sanctum",
                "The Nexus gains a further +5 HP.",
                3, 310.0, 40.0, &["gen_hp2"], Perk::NexusHp(5),
            ),
        ],
    },
    Constellation {
        name: "Basic Tower",
        tagline: "Cheap, steady, everywhere.",
        nodes: &[
            node(
                "bas_dmg1",
                "Hardened Shells",
                "Basic Towers are built with +1 base damage.",
                1, 0.0, -240.0, &[], Perk::TowerDamage(TowerKind::Basic, 1),
            ),
            node(
                "bas_rate1",
                "Oiled Gears",
                "Basic Towers fire 8% faster from the start.",
                1, -170.0, -160.0, &["bas_dmg1"], Perk::TowerRate(TowerKind::Basic, 0.92),
            ),
            node(
                "bas_rng1",
                "Spotter",
                "Basic Towers start with +15 range.",
                1, 170.0, -160.0, &["bas_dmg1"], Perk::TowerRange(TowerKind::Basic, 15.0),
            ),
            node(
                "bas_dmg2",
                "Piercing Rounds",
                "Another +1 base damage.",
                2, 0.0, -130.0, &["bas_dmg1"], Perk::TowerDamage(TowerKind::Basic, 1),
            ),
            node(
                "bas_cost1",
                "Mass Production",
                "Basic Towers cost 15% less to build.",
                2, -270.0, -60.0, &["bas_rate1"], Perk::TowerCost(TowerKind::Basic, 0.85),
            ),
            node(
                "bas_rate2",
                "Autoloader",
                "Another 8% faster fire rate.",
                2, -150.0, -40.0, &["bas_rate1"], Perk::TowerRate(TowerKind::Basic, 0.92),
            ),
            node(
                "bas_rng2",
                "Watchpost",
                "Another +20 base range.",
                2, 150.0, -40.0, &["bas_rng1"], Perk::TowerRange(TowerKind::Basic, 20.0),
            ),
            node(
                "bas_dmg3",
                "Siege Doctrine",
                "Another +1 base damage.",
                3, 0.0, -10.0, &["bas_dmg2"], Perk::TowerDamage(TowerKind::Basic, 1),
            ),
            node(
                "bas_cost2",
                "Assembly Line",
                "Build cost drops another 15%.",
                2, -310.0, 50.0, &["bas_cost1"], Perk::TowerCost(TowerKind::Basic, 0.85),
            ),
            node(
                "bas_rate3",
                "Overclock",
                "A further 10% faster fire rate.",
                3, -150.0, 80.0, &["bas_rate2"], Perk::TowerRate(TowerKind::Basic, 0.9),
            ),
            node(
                "bas_rng3",
                "Skyline",
                "A further +25 base range.",
                3, 150.0, 80.0, &["bas_rng2"], Perk::TowerRange(TowerKind::Basic, 25.0),
            ),
            node(
                "bas_master",
                "Master Smith",
                "The finest basic armament: +2 base damage.",
                4, 0.0, 120.0, &["bas_dmg3"], Perk::TowerDamage(TowerKind::Basic, 2),
            ),
        ],
    },
    Constellation {
        name: "Sniper Tower",
        tagline: "Patient, surgical, far-reaching.",
        nodes: &[
            node(
                "snp_unlock",
                "Field Permit",
                "Unlocks the Sniper Tower in the build menu.",
                2, 0.0, -240.0, &[], Perk::UnlockTower(TowerKind::Sniper),
            ),
            node(
                "snp_dmg1",
                "Heavy Caliber",
                "Snipers are built with +2 base damage.",
                1, -170.0, -160.0, &["snp_unlock"], Perk::TowerDamage(TowerKind::Sniper, 2),
            ),
            node(
                "snp_rng1",
                "Long Glass",
                "Snipers start with +40 range.",
                1, 170.0, -160.0, &["snp_unlock"], Perk::TowerRange(TowerKind::Sniper, 40.0),
            ),
            node(
                "snp_rate1",
                "Bolt Cycle",
                "Snipers fire 10% faster from the start.",
                2, 0.0, -130.0, &["snp_unlock"], Perk::TowerRate(TowerKind::Sniper, 0.9),
            ),
            node(
                "snp_dmg2",
                "Hollow Points",
                "Another +2 base damage.",
                2, -270.0, -60.0, &["snp_dmg1"], Perk::TowerDamage(TowerKind::Sniper, 2),
            ),
            node(
                "snp_rng2",
                "Eagle Eye",
                "Another +60 base range.",
                2, 270.0, -60.0, &["snp_rng1"], Perk::TowerRange(TowerKind::Sniper, 60.0),
            ),
            node(
                "snp_cost1",
                "Field Kit",
                "Snipers cost 15% less to build.",
                2, 0.0, -20.0, &["snp_rate1"], Perk::TowerCost(TowerKind::Sniper, 0.85),
            ),
            node(
                "snp_dmg3",
                "Executioner",
                "Another +3 base damage.",
                3, -310.0, 50.0, &["snp_dmg2"], Perk::TowerDamage(TowerKind::Sniper, 3),
            ),
            node(
                "snp_rate2",
                "Silent Rhythm",
                "A further 12% faster fire rate.",
                3, 0.0, 90.0, &["snp_cost1"], Perk::TowerRate(TowerKind::Sniper, 0.88),
            ),
            node(
                "snp_rng3",
                "Horizon",
                "A further +80 base range.",
                3, 310.0, 50.0, &["snp_rng2"], Perk::TowerRange(TowerKind::Sniper, 80.0),
            ),
            node(
                "snp_master",
                "One Shot",
                "The marksman's creed: +4 base damage.",
                4, -170.0, 140.0, &["snp_dmg3"], Perk::TowerDamage(TowerKind::Sniper, 4),
            ),
        ],
    },
    Constellation {
        name: "Harvester",
        tagline: "Plants coins instead of bullets.",
        nodes: &[
            node(
                "hrv_unlock",
                "Land Grant",
                "Unlocks the Harvester, a tower that grows coins instead of shooting.",
                3, 0.0, -240.0, &[], Perk::UnlockTower(TowerKind::Harvester),
            ),
            node(
                "hrv_yield1",
                "Rich Soil",
                "Harvesters drop +1 coin per harvest.",
                1, -170.0, -150.0, &["hrv_unlock"], Perk::TowerDamage(TowerKind::Harvester, 1),
            ),
            node(
                "hrv_tempo1",
                "Quick Hands",
                "Harvests come 10% sooner.",
                1, 170.0, -150.0, &["hrv_unlock"], Perk::TowerRate(TowerKind::Harvester, 0.9),
            ),
            node(
                "hrv_cost1",
                "Cheap Timber",
                "Harvesters cost 15% less to build.",
                2, 0.0, -120.0, &["hrv_unlock"], Perk::TowerCost(TowerKind::Harvester, 0.85),
            ),
            node(
                "hrv_yield2",
                "Fertile Rows",
                "Another +1 coin per harvest.",
                2, -260.0, -50.0, &["hrv_yield1"], Perk::TowerDamage(TowerKind::Harvester, 1),
            ),
            node(
                "hrv_tempo2",
                "Well-Worn Paths",
                "Another 12% faster harvests.",
                2, 260.0, -50.0, &["hrv_tempo1"], Perk::TowerRate(TowerKind::Harvester, 0.88),
            ),
            node(
                "hrv_cost2",
                "Prefab Frames",
                "Build cost drops another 15%.",
                2, 0.0, -10.0, &["hrv_cost1"], Perk::TowerCost(TowerKind::Harvester, 0.85),
            ),
            node(
                "hrv_yield3",
                "Bumper Crop",
                "A further +1 coin per harvest.",
                3, -300.0, 50.0, &["hrv_yield2"], Perk::TowerDamage(TowerKind::Harvester, 1),
            ),
            node(
                "hrv_tempo3",
                "Clockwork Harvest",
                "A further 15% faster harvests.",
                3, 300.0, 50.0, &["hrv_tempo2"], Perk::TowerRate(TowerKind::Harvester, 0.85),
            ),
            node(
                "hrv_master",
                "Golden Harvest",
                "The land gives its best: +1 more coin per harvest.",
                4, 0.0, 90.0, &["hrv_cost2"], Perk::TowerDamage(TowerKind::Harvester, 1),
            ),
        ],
    },
];

// --- State -------------------------------------------------------------------

/// The player's meta progression: spendable points and owned node ids.
/// Loaded from / written to disk by `save.rs`.
#[derive(Resource, Default)]
pub struct Skills {
    pub points: u32,
    pub unlocked: HashSet<String>,
}

impl Skills {
    pub fn has(&self, id: &str) -> bool {
        self.unlocked.contains(id)
    }

    /// A node is buyable when it isn't owned and its prerequisites are met
    /// (any one of `requires`, or none for roots). Affordability is separate.
    pub fn node_available(&self, node: &SkillNode) -> bool {
        !self.has(node.id)
            && (node.requires.is_empty() || node.requires.iter().any(|req| self.has(req)))
    }

    /// True until the player has earned or spent anything; used to route the
    /// main menu straight to the level select on a fresh save.
    pub fn is_fresh(&self) -> bool {
        self.points == 0 && self.unlocked.is_empty()
    }

    fn perks(&self) -> impl Iterator<Item = &'static Perk> + '_ {
        CONSTELLATIONS
            .iter()
            .flat_map(|constellation| constellation.nodes.iter())
            .filter(|node| self.has(node.id))
            .map(|node| &node.perk)
    }

    pub fn tower_unlocked(&self, kind: TowerKind) -> bool {
        kind == TowerKind::Basic
            || self.perks().any(|perk| *perk == Perk::UnlockTower(kind))
    }

    pub fn tower_damage_bonus(&self, kind: TowerKind) -> i32 {
        self.perks()
            .filter_map(|perk| match perk {
                Perk::TowerDamage(k, amount) if *k == kind => Some(amount),
                _ => None,
            })
            .sum()
    }

    pub fn tower_range_bonus(&self, kind: TowerKind) -> f32 {
        self.perks()
            .filter_map(|perk| match perk {
                Perk::TowerRange(k, amount) if *k == kind => Some(amount),
                _ => None,
            })
            .sum()
    }

    pub fn tower_interval_mult(&self, kind: TowerKind) -> f32 {
        self.perks()
            .filter_map(|perk| match perk {
                Perk::TowerRate(k, mult) if *k == kind => Some(mult),
                _ => None,
            })
            .product()
    }

    /// The kind's build price with cost perks applied.
    pub fn tower_cost(&self, kind: TowerKind) -> u32 {
        let mult: f32 = self
            .perks()
            .filter_map(|perk| match perk {
                Perk::TowerCost(k, mult) if *k == kind => Some(mult),
                _ => None,
            })
            .product();
        (kind.spec().cost as f32 * mult).round() as u32
    }

    pub fn nexus_bonus_hp(&self) -> i32 {
        self.perks()
            .filter_map(|perk| match perk {
                Perk::NexusHp(amount) => Some(amount),
                _ => None,
            })
            .sum()
    }

    pub fn rush_bonus_mult(&self) -> f32 {
        1.0 + self
            .perks()
            .filter_map(|perk| match perk {
                Perk::RushBonus(bonus) => Some(bonus),
                _ => None,
            })
            .sum::<f32>()
    }

    /// Multiplier on the coin attraction radius from magnet perks.
    pub fn magnet_mult(&self) -> f32 {
        let tiers = self.perks().filter(|perk| **perk == Perk::CoinMagnet).count();
        MAGNET_FACTOR.powi(tiers as i32)
    }

    pub fn auto_collect(&self) -> bool {
        self.perks().any(|perk| *perk == Perk::AutoCollect)
    }

    pub fn cannon_unlocked(&self) -> bool {
        self.perks().any(|perk| *perk == Perk::Cannon)
    }

    pub fn cannon_damage_bonus(&self) -> i32 {
        self.perks()
            .filter_map(|perk| match perk {
                Perk::CannonDamage(amount) => Some(amount),
                _ => None,
            })
            .sum()
    }

    pub fn cannon_cooldown_mult(&self) -> f32 {
        self.perks()
            .filter_map(|perk| match perk {
                Perk::CannonCooldown(mult) => Some(mult),
                _ => None,
            })
            .product()
    }
}

/// Skill points granted by the most recent victory, shown on the victory
/// screen. Written by `waves::run_waves`.
#[derive(Resource)]
pub struct LastAward(pub u32);
