//! Tower catalog (kinds, stats, upgrades) and firing behavior.
//!
//! New tower types are added by extending `TowerKind` and defining a
//! `TowerSpec` for it — placement UI and combat pick them up automatically.

use std::time::Duration;

use bevy::prelude::*;

use crate::enemy::Enemy;
use crate::game_state::GameState;
use crate::grid;
use crate::palette;
use crate::projectile::spawn_projectile;

const TOWER_SIZE: f32 = 30.0;

// --- Catalog ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TowerKind {
    Basic,
    Sniper,
}

/// Every kind offered in the build picker.
pub const ALL_TOWER_KINDS: &[TowerKind] = &[TowerKind::Basic, TowerKind::Sniper];

pub struct TowerSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub cost: u32,
    pub damage: i32,
    pub range: f32,
    pub fire_interval: f32,
    pub upgrades: &'static [UpgradeSpec],
}

pub struct UpgradeSpec {
    pub name: &'static str,
    /// Cost of each successive level; the length is the max level.
    pub level_costs: &'static [u32],
    pub effect: UpgradeEffect,
}

#[derive(Clone, Copy)]
pub enum UpgradeEffect {
    /// Flat damage added per level.
    Damage(i32),
    /// Fire interval multiplier per level (below 1.0 shoots faster).
    FireInterval(f32),
    /// Flat range added per level.
    Range(f32),
}

const BASIC_TOWER: TowerSpec = TowerSpec {
    name: "Basic Tower",
    description: "Steady single-target shots at the nearest enemy in range.",
    cost: 50,
    damage: 1,
    range: 150.0,
    fire_interval: 0.8,
    upgrades: &[
        UpgradeSpec {
            name: "Damage",
            level_costs: &[40, 70, 110],
            effect: UpgradeEffect::Damage(1),
        },
        UpgradeSpec {
            name: "Fire Rate",
            level_costs: &[30, 55, 90],
            effect: UpgradeEffect::FireInterval(0.8),
        },
        UpgradeSpec {
            name: "Range",
            level_costs: &[30, 60],
            effect: UpgradeEffect::Range(30.0),
        },
    ],
};

const SNIPER_TOWER: TowerSpec = TowerSpec {
    name: "Sniper Tower",
    description: "Slow, precise shots that hit hard from very far away.",
    cost: 100,
    damage: 5,
    range: 400.0,
    fire_interval: 3.0,
    upgrades: &[
        UpgradeSpec {
            name: "Damage",
            level_costs: &[60, 100, 150],
            effect: UpgradeEffect::Damage(3),
        },
        UpgradeSpec {
            name: "Fire Rate",
            level_costs: &[50, 85],
            effect: UpgradeEffect::FireInterval(0.8),
        },
        UpgradeSpec {
            name: "Range",
            level_costs: &[40, 70],
            effect: UpgradeEffect::Range(60.0),
        },
    ],
};

impl TowerKind {
    pub fn spec(self) -> &'static TowerSpec {
        match self {
            TowerKind::Basic => &BASIC_TOWER,
            TowerKind::Sniper => &SNIPER_TOWER,
        }
    }
}

// --- Components and systems --------------------------------------------------

#[derive(Component)]
pub struct Tower {
    pub kind: TowerKind,
    pub cell: IVec2,
    pub damage: i32,
    pub range: f32,
    pub fire_interval: f32,
    /// Purchased level of each upgrade, parallel to `spec().upgrades`.
    pub upgrade_levels: Vec<u32>,
    cooldown: Timer,
}

impl Tower {
    /// Buys one level of the given upgrade (affordability checked by the caller).
    pub fn apply_upgrade(&mut self, index: usize) {
        self.upgrade_levels[index] += 1;
        match self.kind.spec().upgrades[index].effect {
            UpgradeEffect::Damage(add) => self.damage += add,
            UpgradeEffect::FireInterval(mult) => {
                self.fire_interval *= mult;
                self.cooldown
                    .set_duration(Duration::from_secs_f32(self.fire_interval));
            }
            UpgradeEffect::Range(add) => self.range += add,
        }
    }
}

pub fn spawn_tower(commands: &mut Commands, kind: TowerKind, cell: IVec2) -> Entity {
    let spec = kind.spec();
    let mut transform = Transform::from_translation(grid::grid_to_world(cell).extend(3.0));
    // The sniper is a diamond (rotated square) so kinds are distinguishable
    // while sharing the single tower accent color.
    if kind == TowerKind::Sniper {
        transform.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    }
    commands
        .spawn((
            Tower {
                kind,
                cell,
                damage: spec.damage,
                range: spec.range,
                fire_interval: spec.fire_interval,
                upgrade_levels: vec![0; spec.upgrades.len()],
                cooldown: Timer::from_seconds(spec.fire_interval, TimerMode::Repeating),
            },
            Sprite::from_color(palette::TOWER, Vec2::splat(TOWER_SIZE)),
            transform,
        ))
        .id()
}

pub struct TowerPlugin;

impl Plugin for TowerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            fire_at_enemies.run_if(in_state(GameState::Playing)),
        );
    }
}

fn fire_at_enemies(
    mut commands: Commands,
    time: Res<Time>,
    mut towers: Query<(&mut Tower, &Transform)>,
    enemies: Query<(Entity, &Transform), With<Enemy>>,
) {
    for (mut tower, tower_transform) in &mut towers {
        if !tower.cooldown.tick(time.delta()).just_finished() {
            continue;
        }
        let tower_pos = tower_transform.translation.truncate();
        let nearest = enemies
            .iter()
            .map(|(entity, t)| (entity, tower_pos.distance(t.translation.truncate())))
            .filter(|(_, dist)| *dist <= tower.range)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((target, _)) = nearest {
            spawn_projectile(&mut commands, tower_pos, target, tower.damage);
        }
    }
}
