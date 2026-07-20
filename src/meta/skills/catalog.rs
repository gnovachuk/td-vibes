//! The skill-tree catalog: every constellation and node, as pure data.
//! Queries over owned perks live in the parent module.

use bevy::prelude::*;

use crate::gameplay::tower::TowerKind;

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
    /// Unlocks the first wave-rush stage: pressing Space during a wave makes
    /// enemies charge in at 2x speed for a coin bonus (see `waves.rs`).
    RushSpeed,
    /// Unlocks the second rush stage on top of the first: another Space press
    /// also doubles the spawn rate.
    RushSpawn,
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
    /// Additive bonus to the Frost Spire's base wind-slow fraction.
    FrostSlow(f32),
    /// Additive bonus to the Frost Spire's base critical-freeze chance.
    FrostFreeze(f32),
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
                "gen_overdrive",
                "Overdrive",
                "Press Space during a wave to send enemies charging in at double speed for a coin bonus.",
                2, -175.0, -175.0, &["gen_magnet1"], Perk::RushSpeed,
            ),
            node(
                "gen_floodgate",
                "Floodgate",
                "Press Space again to also double the spawn rate — the rest of the wave pours in twice as fast.",
                3, -290.0, -235.0, &["gen_overdrive"], Perk::RushSpawn,
            ),
            node(
                "gen_rush1",
                "Adrenaline",
                "Rushing a wave pays a 50% bigger coin bonus.",
                1, -290.0, -110.0, &["gen_overdrive"], Perk::RushBonus(0.5),
            ),
            node(
                "gen_rush2",
                "Stampede",
                "The rush bonus grows another 50%.",
                2, -335.0, 10.0, &["gen_rush1"], Perk::RushBonus(0.5),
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
    Constellation {
        name: "Tesla Coil",
        tagline: "One spark, many graves.",
        nodes: &[
            node(
                "tsl_unlock",
                "Storm License",
                "Unlocks the Tesla Coil, whose lightning chains between enemies.",
                3, 0.0, -240.0, &[], Perk::UnlockTower(TowerKind::Tesla),
            ),
            node(
                "tsl_dmg1",
                "Live Wire",
                "Tesla Coils are built with +1 base damage.",
                1, -170.0, -160.0, &["tsl_unlock"], Perk::TowerDamage(TowerKind::Tesla, 1),
            ),
            node(
                "tsl_rng1",
                "Tall Mast",
                "Tesla Coils start with +20 range.",
                1, 170.0, -160.0, &["tsl_unlock"], Perk::TowerRange(TowerKind::Tesla, 20.0),
            ),
            node(
                "tsl_rate1",
                "Fast Capacitors",
                "Tesla Coils charge 8% faster from the start.",
                2, 0.0, -130.0, &["tsl_unlock"], Perk::TowerRate(TowerKind::Tesla, 0.92),
            ),
            node(
                "tsl_dmg2",
                "High Voltage",
                "Another +1 base damage.",
                2, -270.0, -60.0, &["tsl_dmg1"], Perk::TowerDamage(TowerKind::Tesla, 1),
            ),
            node(
                "tsl_rng2",
                "Skyward Spire",
                "Another +25 base range.",
                2, 270.0, -60.0, &["tsl_rng1"], Perk::TowerRange(TowerKind::Tesla, 25.0),
            ),
            node(
                "tsl_cost1",
                "Salvaged Copper",
                "Tesla Coils cost 15% less to build.",
                2, 0.0, -20.0, &["tsl_rate1"], Perk::TowerCost(TowerKind::Tesla, 0.85),
            ),
            node(
                "tsl_dmg3",
                "Ball Lightning",
                "Another +2 base damage.",
                3, -310.0, 50.0, &["tsl_dmg2"], Perk::TowerDamage(TowerKind::Tesla, 2),
            ),
            node(
                "tsl_rate2",
                "Resonant Coil",
                "A further 10% faster charge.",
                3, 0.0, 90.0, &["tsl_cost1"], Perk::TowerRate(TowerKind::Tesla, 0.9),
            ),
            node(
                "tsl_rng3",
                "Ionosphere",
                "A further +35 base range.",
                3, 310.0, 50.0, &["tsl_rng2"], Perk::TowerRange(TowerKind::Tesla, 35.0),
            ),
            node(
                "tsl_master",
                "Tempest",
                "The storm answers: +2 more base damage.",
                4, -170.0, 140.0, &["tsl_dmg3"], Perk::TowerDamage(TowerKind::Tesla, 2),
            ),
        ],
    },
    Constellation {
        name: "Frost Spire",
        tagline: "The cold does the killing for you.",
        nodes: &[
            node(
                "fst_unlock",
                "Winter's Pact",
                "Unlocks the Frost Spire, an ice wizard whose freezing gale slows enemies — and sometimes freezes them solid.",
                3, 0.0, -240.0, &[], Perk::UnlockTower(TowerKind::Frost),
            ),
            node(
                "fst_slow1",
                "Bitter Wind",
                "Frost Spires are built with +5% wind slow.",
                1, -170.0, -160.0, &["fst_unlock"], Perk::FrostSlow(0.05),
            ),
            node(
                "fst_rng1",
                "Carrying Gale",
                "Frost Spires start with +20 range.",
                1, 170.0, -160.0, &["fst_unlock"], Perk::TowerRange(TowerKind::Frost, 20.0),
            ),
            node(
                "fst_frz1",
                "First Frost",
                "Frost Spires start with +3% freeze chance.",
                2, 0.0, -130.0, &["fst_unlock"], Perk::FrostFreeze(0.03),
            ),
            node(
                "fst_slow2",
                "Deep Chill",
                "Another +5% wind slow.",
                2, -270.0, -60.0, &["fst_slow1"], Perk::FrostSlow(0.05),
            ),
            node(
                "fst_rng2",
                "Polar Front",
                "Another +25 base range.",
                2, 270.0, -60.0, &["fst_rng1"], Perk::TowerRange(TowerKind::Frost, 25.0),
            ),
            node(
                "fst_cost1",
                "Hewn Ice",
                "Frost Spires cost 15% less to build.",
                2, 0.0, -20.0, &["fst_frz1"], Perk::TowerCost(TowerKind::Frost, 0.85),
            ),
            node(
                "fst_slow3",
                "Lasting Cold",
                "Another +7% wind slow.",
                3, -310.0, 50.0, &["fst_slow2"], Perk::FrostSlow(0.07),
            ),
            node(
                "fst_frz2",
                "Hoarfrost",
                "Another +4% freeze chance.",
                3, 0.0, 90.0, &["fst_cost1"], Perk::FrostFreeze(0.04),
            ),
            node(
                "fst_rng3",
                "Endless Winter",
                "A further +30 base range.",
                3, 310.0, 50.0, &["fst_rng2"], Perk::TowerRange(TowerKind::Frost, 30.0),
            ),
            node(
                "fst_master",
                "Heart of Winter",
                "The wizard's true name: +5% freeze chance.",
                4, -170.0, 140.0, &["fst_slow3"], Perk::FrostFreeze(0.05),
            ),
        ],
    },
];
