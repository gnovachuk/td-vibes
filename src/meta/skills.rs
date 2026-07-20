//! Meta-progression skill trees ("constellations"), Skyrim style.
//!
//! One constellation per tower kind plus a General one. Nodes are bought with
//! skill points earned by clearing levels (3 for a first clear, 1 for a
//! replay). Unlocks are permanent — no respec — and persist in `save.ron`
//! (see `meta::save`). The [`catalog`] holds the data; this module holds the
//! [`Skills`] resource and its fold-style perk queries. The screen that
//! renders it lives in `ui::screens::skill_screen`.

mod catalog;

use std::collections::HashSet;

use bevy::prelude::*;

pub use catalog::{Constellation, Perk, SkillNode, CONSTELLATIONS};

use crate::gameplay::tower::TowerKind;

pub const FIRST_CLEAR_POINTS: u32 = 3;
pub const REPLAY_POINTS: u32 = 1;

/// Each `CoinMagnet` perk widens the cursor's coin attraction radius by this
/// factor (they stack multiplicatively).
const MAGNET_FACTOR: f32 = 1.6;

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

    /// Highest wave-rush stage the skill tree has unlocked: 0 = can't rush,
    /// 1 = enemies charge at 2x speed, 2 = the spawn rate also doubles. The
    /// stages are sequential, so stage 2 requires stage 1 (enforced by the
    /// node prerequisites in the General constellation).
    pub fn max_rush_stage(&self) -> u8 {
        let mut stage = 0;
        if self.perks().any(|perk| *perk == Perk::RushSpeed) {
            stage = 1;
            if self.perks().any(|perk| *perk == Perk::RushSpawn) {
                stage = 2;
            }
        }
        stage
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

    /// Additive bonus to the Frost Spire's base wind slow. Zero for other
    /// kinds so `Tower::new` can call it unconditionally.
    pub fn frost_slow_bonus(&self, kind: TowerKind) -> f32 {
        if kind != TowerKind::Frost {
            return 0.0;
        }
        self.perks()
            .filter_map(|perk| match perk {
                Perk::FrostSlow(amount) => Some(amount),
                _ => None,
            })
            .sum()
    }

    /// Additive bonus to the Frost Spire's base critical-freeze chance.
    pub fn frost_freeze_bonus(&self, kind: TowerKind) -> f32 {
        if kind != TowerKind::Frost {
            return 0.0;
        }
        self.perks()
            .filter_map(|perk| match perk {
                Perk::FrostFreeze(amount) => Some(amount),
                _ => None,
            })
            .sum()
    }
}

/// Skill points granted by the most recent victory, shown on the victory
/// screen. Written by `waves::run_waves`.
#[derive(Resource)]
pub struct LastAward(pub u32);
