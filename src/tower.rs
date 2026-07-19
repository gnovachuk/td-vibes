//! Tower catalog (kinds, stats, upgrade paths) and firing behavior.
//!
//! Each tower has three upgrade paths (damage / fire rate / range), ten
//! levels each. Levels 1–5 of every path are freely mixable; buying level 6
//! in a path *commits* the tower to it. The other paths stay available up to
//! level 5 but can never pass it. Level 10 is the committed path's capstone
//! with a signature perk (e.g. Double Shot).
//!
//! Tower art is tiered: even a fresh tower has a full silhouette, and every
//! few upgrades add a layer; committing specializes the turret and the
//! capstone adds a final flourish. See `spawn_tower_art`.

use std::time::Duration;

use bevy::prelude::*;

use crate::audio::{PlaySound, SoundKind};
use crate::coins;
use crate::enemy::Enemy;
use crate::game_state::GameState;
use crate::grid;
use crate::palette;
use crate::projectile::spawn_projectile;
use crate::skills::Skills;
use crate::textures::CircleTexture;

const TOWER_SIZE: f32 = 30.0;

pub const PATH_COUNT: usize = 3;
/// Levels above this commit the tower; other paths cap here once committed.
pub const FREE_TIER: u32 = 5;
pub const MAX_LEVEL: u32 = 10;

// --- Catalog ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TowerKind {
    Basic,
    Sniper,
    /// Shoots nothing; periodically drops coins instead (see `harvest`).
    Harvester,
}

/// Every kind offered in the build picker. Kinds other than Basic appear
/// locked until their skill-tree unlock is bought (see `skills.rs`).
pub const ALL_TOWER_KINDS: &[TowerKind] =
    &[TowerKind::Basic, TowerKind::Sniper, TowerKind::Harvester];

/// What one upgrade level grants. Capstones combine several fields.
#[derive(Clone, Copy)]
pub struct UpgradeEffect {
    pub damage: i32,
    /// Fire interval multiplier (1.0 = unchanged, below 1.0 shoots faster).
    pub interval_mult: f32,
    pub range: f32,
    pub double_shot: bool,
}

pub const NO_EFFECT: UpgradeEffect = UpgradeEffect {
    damage: 0,
    interval_mult: 1.0,
    range: 0.0,
    double_shot: false,
};

const fn dmg(damage: i32) -> UpgradeEffect {
    UpgradeEffect { damage, ..NO_EFFECT }
}

const fn rate(interval_mult: f32) -> UpgradeEffect {
    UpgradeEffect { interval_mult, ..NO_EFFECT }
}

const fn rng(range: f32) -> UpgradeEffect {
    UpgradeEffect { range, ..NO_EFFECT }
}

pub struct LevelSpec {
    pub cost: u32,
    pub effect: UpgradeEffect,
}

const fn lvl(cost: u32, effect: UpgradeEffect) -> LevelSpec {
    LevelSpec { cost, effect }
}

/// One upgrade path. The panel identifies paths purely by icon (see
/// `ui::path_icon`), so there is no display name; level 6 (index 5) is the
/// commit point and level 10 the capstone.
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
    /// Order: damage, fire rate, range. At most `PATH_COUNT` entries; the
    /// Harvester only has two (yield and tempo).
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
        // Fire rate — capstone "Double Shot": two shells per volley.
        PathSpec {
            levels: [
                lvl(15, rate(0.93)),
                lvl(20, rate(0.93)),
                lvl(30, rate(0.93)),
                lvl(40, rate(0.93)),
                lvl(55, rate(0.93)),
                lvl(70, rate(0.9)),
                lvl(85, rate(0.9)),
                lvl(100, rate(0.88)),
                lvl(120, rate(0.88)),
                lvl(
                    150,
                    UpgradeEffect {
                        double_shot: true,
                        interval_mult: 0.95,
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
    description: "Slow, precise shots that hit hard from very far away.",
    cost: 100,
    damage: 5,
    range: 400.0,
    fire_interval: 3.0,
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

impl TowerKind {
    pub fn spec(self) -> &'static TowerSpec {
        match self {
            TowerKind::Basic => &BASIC_TOWER,
            TowerKind::Sniper => &SNIPER_TOWER,
            TowerKind::Harvester => &HARVESTER_TOWER,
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
    pub double_shot: bool,
    /// Current level in each path, parallel to `spec().paths`.
    pub path_levels: [u32; PATH_COUNT],
    /// Set once any path passes `FREE_TIER`; caps the other paths at it.
    pub committed: Option<usize>,
    cooldown: Timer,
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
        self.double_shot |= effect.double_shot;
        if effect.interval_mult != 1.0 {
            self.fire_interval *= effect.interval_mult;
            self.cooldown
                .set_duration(Duration::from_secs_f32(self.fire_interval));
        }
    }

    /// The committed path's level, if committed (0 otherwise).
    fn committed_level(&self) -> u32 {
        self.committed.map_or(0, |path| self.path_levels[path])
    }

    /// The committed path's index once its capstone (level 10) is bought.
    fn capstone(&self) -> Option<usize> {
        self.committed
            .filter(|&path| self.path_levels[path] >= MAX_LEVEL)
    }
}

/// The rotating head of a tower (barrel and hub). Child of the tower body;
/// `aim_and_fire` turns it toward the current target.
#[derive(Component)]
pub struct Turret;

/// Radians per second of exponential smoothing for turret aim.
const TURRET_TURN_SPEED: f32 = 12.0;

pub fn spawn_tower(
    commands: &mut Commands,
    circle: &CircleTexture,
    kind: TowerKind,
    cell: IVec2,
    skills: &Skills,
) -> Entity {
    let spec = kind.spec();
    // Meta perks from the skill tree improve the base stats a tower is built
    // with; in-match upgrades then stack on top.
    let fire_interval = spec.fire_interval * skills.tower_interval_mult(kind);
    let tower = Tower {
        kind,
        cell,
        damage: spec.damage + skills.tower_damage_bonus(kind),
        range: spec.range + skills.tower_range_bonus(kind),
        fire_interval,
        double_shot: false,
        path_levels: [0; PATH_COUNT],
        committed: None,
        cooldown: Timer::from_seconds(fire_interval, TimerMode::Repeating),
    };
    let mut entity = commands.spawn((
        Sprite::from_color(palette::tower(), Vec2::splat(base_size(kind))),
        Transform::from_translation(grid::grid_to_world(cell).extend(3.0)),
    ));
    entity.with_children(|parent| spawn_tower_art(parent, circle, &tower));
    entity.insert(tower);
    entity.id()
}

/// Despawns the tower's art children and rebuilds them for its current
/// upgrade state. Called after each upgrade purchase.
pub fn rebuild_art(
    commands: &mut Commands,
    circle: &CircleTexture,
    entity: Entity,
    tower: &Tower,
) {
    commands.entity(entity).despawn_related::<Children>();
    commands
        .entity(entity)
        .with_children(|parent| spawn_tower_art(parent, circle, tower));
}

/// The sniper's square core is smaller so its rotated-diamond layer dominates
/// the silhouette.
fn base_size(kind: TowerKind) -> f32 {
    match kind {
        TowerKind::Basic => TOWER_SIZE,
        TowerKind::Sniper => 22.0,
        TowerKind::Harvester => 28.0,
    }
}

// --- Tower art ---------------------------------------------------------------
//
// A fresh tower already has a complete look (base, shade, platform, hub,
// barrel). Milestones on the *total* number of upgrades add flat layers:
//   2+  light inner plate     6+  corner studs        12+ side armor plates
//   4+  octagonal star base   9+  light platform ring 16+ platform beads
// Committing shapes the turret itself (wider / twin / longer barrel, growing
// with the committed level), and the capstone adds a final flourish.

fn spawn_tower_art(parent: &mut ChildSpawnerCommands, circle: &CircleTexture, tower: &Tower) {
    let kind = tower.kind;
    let total = tower.total_upgrades();
    let size = base_size(kind);
    let star_size = match kind {
        TowerKind::Basic => 26.0,
        TowerKind::Sniper => 28.0,
        TowerKind::Harvester => 25.0,
    };

    // The sniper's diamond is its identity: present from level 0. The basic
    // tower earns its star layer at 4 upgrades.
    if kind == TowerKind::Sniper || total >= 4 {
        parent.spawn((
            Sprite::from_color(palette::tower(), Vec2::splat(star_size)),
            Transform::from_xyz(0.0, 0.0, 0.005)
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
        ));
    }
    // Bottom shade strip: always, it grounds the silhouette.
    parent.spawn((
        Sprite::from_color(palette::tower_dark(), Vec2::new(size, size * 0.23)),
        Transform::from_xyz(0.0, -size * 0.385, 0.01),
    ));
    if total >= 2 {
        parent.spawn((
            Sprite::from_color(palette::tower_light(), Vec2::splat(size * 0.62)),
            Transform::from_xyz(0.0, 0.0, 0.015)
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
        ));
    }
    if total >= 6 {
        let stud = size * 0.16;
        let offset = size / 2.0 - stud / 2.0;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            parent.spawn((
                Sprite::from_color(palette::tower_dark(), Vec2::splat(stud)),
                Transform::from_xyz(x * offset, y * offset, 0.018),
            ));
        }
    }
    if total >= 9 {
        parent.spawn((
            circle.sprite(palette::tower_light(), size * 0.34),
            Transform::from_xyz(0.0, 0.0, 0.02),
        ));
    }
    // Platform disc: always.
    parent.spawn((
        circle.sprite(palette::tower_dark(), size * 0.27),
        Transform::from_xyz(0.0, 0.0, 0.03),
    ));
    if total >= 16 {
        // Four pale beads around the platform rim.
        let r = size * 0.31;
        for angle in [0.25_f32, 0.75, 1.25, 1.75] {
            let (sin, cos) = (angle * std::f32::consts::PI).sin_cos();
            parent.spawn((
                circle.sprite(palette::tower_light(), 1.75),
                Transform::from_xyz(cos * r, sin * r, 0.035),
            ));
        }
    }

    parent
        .spawn((Turret, Transform::from_xyz(0.0, 0.0, 0.1), Visibility::default()))
        .with_children(|turret| match kind {
            TowerKind::Basic => spawn_basic_turret(turret, circle, tower),
            TowerKind::Sniper => spawn_sniper_turret(turret, circle, tower),
            TowerKind::Harvester => spawn_harvester_head(turret, circle, tower),
        });
}

/// The harvester's static head: a gold coin medallion. Committing to yield
/// stacks side coins; committing to tempo rings the medallion with pips; the
/// capstone adds a full gold rim.
fn spawn_harvester_head(
    turret: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    tower: &Tower,
) {
    let committed = tower.committed.filter(|_| tower.committed_level() > FREE_TIER);
    let capstone = tower.capstone();

    if capstone.is_some() {
        turret.spawn((
            circle.sprite(palette::money(), 8.5),
            Transform::from_xyz(0.0, 0.0, 0.005),
        ));
        turret.spawn((
            circle.sprite(palette::tower_dark(), 7.0),
            Transform::from_xyz(0.0, 0.0, 0.008),
        ));
    }
    turret.spawn((
        circle.sprite(palette::money(), 5.5),
        Transform::from_xyz(0.0, 0.0, 0.01),
    ));
    turret.spawn((
        circle.sprite(palette::tower_light(), 1.75),
        Transform::from_xyz(-1.5, 1.5, 0.02),
    ));
    match committed {
        // Yield: a spilling stack of coins beside the medallion.
        Some(0) => {
            for (x, y) in [(-8.5, -5.0), (8.5, -5.0), (0.0, -9.5)] {
                turret.spawn((
                    circle.sprite(palette::money(), 3.0),
                    Transform::from_xyz(x, y, 0.015),
                ));
            }
        }
        // Tempo: clockwork pips orbiting the medallion.
        Some(1) => {
            for angle in [0.5_f32, 1.166, 1.833] {
                let (sin, cos) = (angle * std::f32::consts::TAU).sin_cos();
                turret.spawn((
                    circle.sprite(palette::tower_light(), 2.0),
                    Transform::from_xyz(cos * 9.5, sin * 9.5, 0.015),
                ));
            }
        }
        _ => {}
    }
}

fn spawn_basic_turret(
    turret: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    tower: &Tower,
) {
    let total = tower.total_upgrades();
    let committed = tower.committed.filter(|_| tower.committed_level() > FREE_TIER);
    let level = tower.committed_level();
    let capstone = tower.capstone();

    match committed {
        // Damage: the barrel widens into a siege cannon.
        Some(0) => {
            let width = 5.5 + (level as f32 - 5.0) * 0.7; // 6.2 → 9.0
            turret.spawn((
                Sprite::from_color(palette::tower_dark(), Vec2::new(width, 16.0)),
                Transform::from_xyz(0.0, 9.0, 0.01),
            ));
            if level >= 8 {
                turret.spawn((
                    Sprite::from_color(palette::tower_dark(), Vec2::new(width + 3.0, 5.0)),
                    Transform::from_xyz(0.0, 17.5, 0.02),
                ));
            }
            if capstone == Some(0) {
                // Muzzle brake wings.
                for x in [-1.0, 1.0] {
                    turret.spawn((
                        Sprite::from_color(palette::tower_dark(), Vec2::new(3.0, 7.0)),
                        Transform::from_xyz(x * (width / 2.0 + 2.5), 16.0, 0.015),
                    ));
                }
                turret.spawn((
                    circle.sprite(palette::tower_light(), 2.5),
                    Transform::from_xyz(0.0, 17.5, 0.03),
                ));
            }
        }
        // Fire rate: twin barrels from commitment on.
        Some(1) => {
            for x in [-4.5, 4.5] {
                turret.spawn((
                    Sprite::from_color(palette::tower_dark(), Vec2::new(4.0, 14.0)),
                    Transform::from_xyz(x, 8.0, 0.01),
                ));
                if level >= 8 {
                    turret.spawn((
                        circle.sprite(palette::tower_light(), 2.0),
                        Transform::from_xyz(x, 15.0, 0.02),
                    ));
                }
            }
            if capstone == Some(1) {
                // Ammo drum between the barrels.
                turret.spawn((
                    circle.sprite(palette::tower_dark(), 3.5),
                    Transform::from_xyz(0.0, 5.0, 0.025),
                ));
                turret.spawn((
                    circle.sprite(palette::tower_light(), 1.5),
                    Transform::from_xyz(0.0, 5.0, 0.03),
                ));
            }
        }
        // Range: the barrel stretches into a watchtower gun.
        Some(2) => {
            let length = 16.0 + (level as f32 - 5.0) * 1.8; // 17.8 → 25
            turret.spawn((
                Sprite::from_color(palette::tower_dark(), Vec2::new(4.5, length)),
                Transform::from_xyz(0.0, length / 2.0 + 1.0, 0.01),
            ));
            turret.spawn((
                circle.sprite(palette::tower_light(), 2.5),
                Transform::from_xyz(0.0, length, 0.02),
            ));
            if capstone == Some(2) {
                // Sighting dish at the muzzle.
                turret.spawn((
                    circle.sprite(palette::tower_light(), 4.0),
                    Transform::from_xyz(0.0, length + 3.0, 0.015),
                ));
                turret.spawn((
                    circle.sprite(palette::tower_dark(), 1.75),
                    Transform::from_xyz(0.0, length + 3.0, 0.02),
                ));
            }
        }
        // Uncommitted: a solid stub cannon that grows a little.
        _ => {
            let length = if total >= 5 { 14.0 } else { 12.0 };
            turret.spawn((
                Sprite::from_color(palette::tower_dark(), Vec2::new(5.5, length)),
                Transform::from_xyz(0.0, length / 2.0 + 1.0, 0.01),
            ));
            turret.spawn((
                circle.sprite(palette::tower_light(), 2.75),
                Transform::from_xyz(0.0, length + 1.0, 0.02),
            ));
        }
    }
    // Turret hub: always present so the head reads as a machine.
    turret.spawn((
        circle.sprite(palette::tower_light(), 4.5),
        Transform::from_xyz(0.0, 0.0, 0.03),
    ));
    turret.spawn((
        circle.sprite(palette::tower_dark(), 2.0),
        Transform::from_xyz(0.0, 0.0, 0.04),
    ));
}

fn spawn_sniper_turret(
    turret: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    tower: &Tower,
) {
    let total = tower.total_upgrades();
    let committed = tower.committed.filter(|_| tower.committed_level() > FREE_TIER);
    let level = tower.committed_level();
    let capstone = tower.capstone();

    match committed {
        // Damage: anti-materiel barrel, thickening toward the capstone.
        Some(0) => {
            let width = 3.5 + (level as f32 - 5.0) * 0.4; // 3.9 → 5.5
            turret.spawn((
                Sprite::from_color(palette::tower_dark(), Vec2::new(width, 30.0)),
                Transform::from_xyz(0.0, 11.0, 0.01),
            ));
            turret.spawn((
                circle.sprite(palette::tower_light(), 3.0),
                Transform::from_xyz(0.0, 9.0, 0.02),
            ));
            if level >= 8 {
                turret.spawn((
                    Sprite::from_color(palette::tower_dark(), Vec2::new(width + 2.5, 4.0)),
                    Transform::from_xyz(0.0, 26.0, 0.02),
                ));
            }
            if capstone == Some(0) {
                turret.spawn((
                    circle.sprite(palette::tower_light(), 2.0),
                    Transform::from_xyz(0.0, 26.0, 0.03),
                ));
            }
        }
        // Fire rate: twin slim bolts.
        Some(1) => {
            for x in [-3.0, 3.0] {
                turret.spawn((
                    Sprite::from_color(palette::tower_dark(), Vec2::new(2.75, 26.0)),
                    Transform::from_xyz(x, 10.0, 0.01),
                ));
                if level >= 8 {
                    turret.spawn((
                        circle.sprite(palette::tower_light(), 1.75),
                        Transform::from_xyz(x, 23.0, 0.02),
                    ));
                }
            }
            if capstone == Some(1) {
                turret.spawn((
                    circle.sprite(palette::tower_dark(), 3.0),
                    Transform::from_xyz(0.0, 6.0, 0.025),
                ));
                turret.spawn((
                    circle.sprite(palette::tower_light(), 1.25),
                    Transform::from_xyz(0.0, 6.0, 0.03),
                ));
            }
        }
        // Range: the barrel keeps stretching; beads mark the sight line.
        Some(2) => {
            let length = 28.0 + (level as f32 - 5.0) * 2.4; // 30.4 → 40
            turret.spawn((
                Sprite::from_color(palette::tower_dark(), Vec2::new(3.0, length)),
                Transform::from_xyz(0.0, length / 2.0, 0.01),
            ));
            for y in [12.0, length - 4.0] {
                turret.spawn((
                    circle.sprite(palette::tower_light(), 2.25),
                    Transform::from_xyz(0.0, y, 0.02),
                ));
            }
            if capstone == Some(2) {
                turret.spawn((
                    circle.sprite(palette::tower_light(), 3.5),
                    Transform::from_xyz(0.0, length + 2.0, 0.015),
                ));
                turret.spawn((
                    circle.sprite(palette::tower_dark(), 1.5),
                    Transform::from_xyz(0.0, length + 2.0, 0.02),
                ));
            }
        }
        // Uncommitted: a proper rifle with a scope from the start.
        _ => {
            let length = if total >= 5 { 26.0 } else { 22.0 };
            turret.spawn((
                Sprite::from_color(palette::tower_dark(), Vec2::new(3.5, length)),
                Transform::from_xyz(0.0, length / 2.0 + 2.0, 0.01),
            ));
            turret.spawn((
                circle.sprite(palette::tower_light(), 3.0),
                Transform::from_xyz(0.0, 10.0, 0.02),
            ));
            if total >= 3 {
                turret.spawn((
                    circle.sprite(palette::tower_light(), 1.75),
                    Transform::from_xyz(0.0, length + 2.0, 0.02),
                ));
            }
        }
    }
    // Turret hub: always present.
    turret.spawn((
        circle.sprite(palette::tower_dark(), 4.5),
        Transform::from_xyz(0.0, 0.0, 0.03),
    ));
    turret.spawn((
        circle.sprite(palette::tower_light(), 1.75),
        Transform::from_xyz(0.0, 0.0, 0.04),
    ));
}

pub struct TowerPlugin;

impl Plugin for TowerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (aim_and_fire, harvest).run_if(in_state(GameState::Playing)),
        );
    }
}

/// Harvesters drop a burst of `1 + damage` coins every cooldown, reusing the
/// tower's generic stat plumbing (so in-match upgrades and meta perks apply).
fn harvest(
    mut commands: Commands,
    time: Res<Time>,
    circle: Res<CircleTexture>,
    mut towers: Query<(&mut Tower, &Transform)>,
) {
    for (mut tower, transform) in &mut towers {
        if tower.kind != TowerKind::Harvester {
            continue;
        }
        tower.cooldown.tick(time.delta());
        if !tower.cooldown.just_finished() {
            continue;
        }
        let pos = transform.translation.truncate();
        let count = (1 + tower.damage).max(1) as usize;
        coins::spawn_coin_burst(&mut commands, &circle, pos, time.elapsed_secs() * 7.3, count);
    }
}

/// Every frame: pick the nearest enemy in range, swing the turret toward it,
/// and fire when the cooldown elapses. Double Shot towers also hit the
/// second-nearest enemy (or the same target twice if it is alone).
fn aim_and_fire(
    mut commands: Commands,
    time: Res<Time>,
    mut sounds: MessageWriter<PlaySound>,
    mut towers: Query<(&mut Tower, &Transform, &Children), Without<Turret>>,
    mut turrets: Query<&mut Transform, With<Turret>>,
    enemies: Query<(Entity, &Transform), (With<Enemy>, Without<Turret>, Without<Tower>)>,
) {
    let blend = 1.0 - (-TURRET_TURN_SPEED * time.delta_secs()).exp();
    for (mut tower, tower_transform, children) in &mut towers {
        // Harvesters don't shoot; `harvest` owns their cooldown.
        if tower.kind == TowerKind::Harvester {
            continue;
        }
        tower.cooldown.tick(time.delta());
        let tower_pos = tower_transform.translation.truncate();
        let mut in_range: Vec<(Entity, Vec2, f32)> = enemies
            .iter()
            .map(|(entity, t)| {
                let pos = t.translation.truncate();
                (entity, pos, tower_pos.distance(pos))
            })
            .filter(|(_, _, dist)| *dist <= tower.range)
            .collect();
        in_range.sort_by(|a, b| a.2.total_cmp(&b.2));
        let Some(&(target, target_pos, _)) = in_range.first() else {
            continue;
        };

        // Turret art points up (+Y), so aim is the angle to the target
        // minus a quarter turn.
        let dir = target_pos - tower_pos;
        let aim = Quat::from_rotation_z(dir.y.atan2(dir.x) - std::f32::consts::FRAC_PI_2);
        for child in children.iter() {
            if let Ok(mut turret_transform) = turrets.get_mut(child) {
                turret_transform.rotation = turret_transform.rotation.slerp(aim, blend);
            }
        }

        if tower.cooldown.just_finished() {
            spawn_projectile(&mut commands, tower_pos, target, tower.damage);
            if tower.double_shot {
                let second = in_range.get(1).map(|&(entity, ..)| entity).unwrap_or(target);
                spawn_projectile(&mut commands, tower_pos, second, tower.damage);
            }
            sounds.write(PlaySound(SoundKind::TowerFire));
        }
    }
}
