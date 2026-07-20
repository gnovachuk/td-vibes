//! The [`Tower`] component and the upgrade rules: free tier, path
//! commitment, and capstones.

use std::time::Duration;

use bevy::prelude::*;

use crate::meta::skills::Skills;

use super::catalog::{Targeting, TowerKind, FREE_TIER, MAX_LEVEL, PATH_COUNT};

#[derive(Component)]
pub struct Tower {
    pub kind: TowerKind,
    pub cell: IVec2,
    pub damage: i32,
    pub range: f32,
    pub fire_interval: f32,
    /// Projectile travel speed (world units/sec); grown by the fire-rate path.
    pub projectile_speed: f32,
    pub double_shot: bool,
    /// Chain jumps after the first hit (Tesla only).
    pub jumps: u32,
    /// Fraction of the previous hit's damage each jump keeps (Tesla only).
    pub retention: f32,
    /// Maximum arc distance between consecutive strikes (Tesla only).
    pub chain_radius: f32,
    /// Wind-slow fraction applied to enemies in the cone (Frost only;
    /// 1.0 stops them dead).
    pub slow: f32,
    /// Seconds the chill lingers after an enemy leaves the wind (Frost only).
    pub chill_linger: f32,
    /// Per-tick chance of a critical full freeze (Frost only).
    pub freeze_chance: f32,
    /// Full width of the wind cone in radians (Frost only).
    pub cone: f32,
    /// Current level in each path, parallel to `spec().paths`.
    pub path_levels: [u32; PATH_COUNT],
    /// Set once any path passes `FREE_TIER`; caps the other paths at it.
    pub committed: Option<usize>,
    /// Which enemy this tower prioritizes (player-set per tower).
    pub targeting: Targeting,
    /// Shared by firing (`combat::aim_and_fire`) and the harvester's coin
    /// drops (`combat::harvest`).
    pub(super) cooldown: Timer,
}

/// Whether a path's next level can currently be bought.
pub enum PathStatus {
    /// Next level available at this cost.
    Available(u32),
    /// At the free-tier cap because another path was committed to.
    Locked,
    Maxed,
}

impl Tower {
    /// A fresh tower. Meta perks from the skill tree improve the base stats a
    /// tower is built with; in-match upgrades then stack on top.
    pub fn new(kind: TowerKind, cell: IVec2, skills: &Skills) -> Self {
        let spec = kind.spec();
        let fire_interval = spec.fire_interval * skills.tower_interval_mult(kind);
        Self {
            kind,
            cell,
            damage: spec.damage + skills.tower_damage_bonus(kind),
            range: spec.range + skills.tower_range_bonus(kind),
            fire_interval,
            projectile_speed: spec.projectile_speed,
            double_shot: false,
            jumps: spec.jumps,
            retention: spec.retention,
            chain_radius: spec.chain_radius,
            slow: (spec.slow + skills.frost_slow_bonus(kind)).min(1.0),
            chill_linger: spec.chill_linger,
            freeze_chance: spec.freeze_chance + skills.frost_freeze_bonus(kind),
            cone: spec.cone.to_radians(),
            path_levels: [0; PATH_COUNT],
            committed: None,
            targeting: Targeting::default(),
            cooldown: Timer::from_seconds(fire_interval, TimerMode::Repeating),
        }
    }

    pub fn total_upgrades(&self) -> u32 {
        self.path_levels.iter().sum()
    }

    pub fn path_status(&self, path: usize) -> PathStatus {
        let level = self.path_levels[path];
        if level >= MAX_LEVEL {
            return PathStatus::Maxed;
        }
        // Committing elsewhere caps this path at the free tier, but levels
        // below the cap stay purchasable.
        if level >= FREE_TIER && self.committed.is_some_and(|committed| committed != path) {
            return PathStatus::Locked;
        }
        PathStatus::Available(self.kind.spec().paths[path].levels[level as usize].cost)
    }

    /// Buys one level of the given path (affordability checked by the caller).
    /// Passing `FREE_TIER` commits the tower to this path.
    pub fn apply_upgrade(&mut self, path: usize) {
        let level = self.path_levels[path] as usize;
        let effect = self.kind.spec().paths[path].levels[level].effect;
        self.path_levels[path] += 1;
        if self.path_levels[path] > FREE_TIER {
            self.committed = Some(path);
        }
        self.damage += effect.damage;
        self.range += effect.range;
        self.projectile_speed += effect.projectile_speed;
        self.double_shot |= effect.double_shot;
        self.jumps += effect.jumps;
        self.retention = (self.retention + effect.retention).min(1.0);
        self.chain_radius += effect.chain_radius;
        self.slow = (self.slow + effect.slow).min(1.0);
        self.chill_linger += effect.chill_linger;
        self.freeze_chance = (self.freeze_chance + effect.freeze_chance).min(0.95);
        self.cone += effect.cone.to_radians();
        if effect.interval_mult != 1.0 {
            self.fire_interval *= effect.interval_mult;
            self.cooldown
                .set_duration(Duration::from_secs_f32(self.fire_interval));
        }
    }

    /// The committed path's level, if committed (0 otherwise).
    pub(super) fn committed_level(&self) -> u32 {
        self.committed.map_or(0, |path| self.path_levels[path])
    }

    /// The committed path's index once its capstone (level 10) is bought.
    pub(super) fn capstone(&self) -> Option<usize> {
        self.committed
            .filter(|&path| self.path_levels[path] >= MAX_LEVEL)
    }
}
