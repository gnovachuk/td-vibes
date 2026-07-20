//! Tiered tower looks, built from flat sprite layers.
//!
//! A fresh tower already has a complete look (base, shade, platform, hub,
//! barrel). Milestones on the *total* number of upgrades add flat layers:
//!   2+  light inner plate     6+  corner studs        12+ side armor plates
//!   4+  octagonal star base   9+  light platform ring 16+ platform beads
//! Committing shapes the turret itself (wider / twin / longer barrel, growing
//! with the committed level), and the capstone adds a final flourish.

use bevy::prelude::*;

use crate::core::palette;
use crate::core::textures::CircleTexture;

use super::catalog::{TowerKind, FREE_TIER};
use super::combat::Turret;
use super::upgrades::Tower;

const TOWER_SIZE: f32 = 30.0;

/// The sniper's square core is smaller so its rotated-diamond layer dominates
/// the silhouette.
pub(super) fn base_size(kind: TowerKind) -> f32 {
    match kind {
        TowerKind::Basic => TOWER_SIZE,
        TowerKind::Sniper => 22.0,
        TowerKind::Harvester => 28.0,
        TowerKind::Tesla => 26.0,
        TowerKind::Frost => 28.0,
    }
}

/// The (body, light, dark) trio a tower kind is painted with: slate teal for
/// most, dusty violet for the Tesla Coil, and cold steel blue for the Frost
/// Spire, so the special towers read at a glance.
pub(super) fn body_colors(kind: TowerKind) -> (Color, Color, Color) {
    match kind {
        TowerKind::Tesla => (palette::tesla(), palette::tesla_light(), palette::tesla_dark()),
        TowerKind::Frost => (
            palette::icetower(),
            palette::icetower_light(),
            palette::icetower_dark(),
        ),
        _ => (palette::tower(), palette::tower_light(), palette::tower_dark()),
    }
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

pub(super) fn spawn_tower_art(
    parent: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    tower: &Tower,
) {
    let kind = tower.kind;
    // The Tesla is a round lightning coil and the Frost Spire an ice wizard,
    // not boxy turrets, so each gets its own layered look instead of the
    // shared square-footprint one.
    if kind == TowerKind::Tesla {
        spawn_tesla_tower(parent, circle, tower);
        return;
    }
    if kind == TowerKind::Frost {
        spawn_frost_tower(parent, circle, tower);
        return;
    }
    let total = tower.total_upgrades();
    let size = base_size(kind);
    let (body, light, dark) = body_colors(kind);
    let star_size = match kind {
        TowerKind::Basic => 26.0,
        TowerKind::Sniper => 28.0,
        TowerKind::Harvester => 25.0,
        TowerKind::Tesla | TowerKind::Frost => 23.0,
    };

    // The sniper's diamond is its identity: present from level 0. The basic
    // tower earns its star layer at 4 upgrades.
    if kind == TowerKind::Sniper || total >= 4 {
        parent.spawn((
            Sprite::from_color(body, Vec2::splat(star_size)),
            Transform::from_xyz(0.0, 0.0, 0.005)
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
        ));
    }
    // Bottom shade strip: always, it grounds the silhouette.
    parent.spawn((
        Sprite::from_color(dark, Vec2::new(size, size * 0.23)),
        Transform::from_xyz(0.0, -size * 0.385, 0.01),
    ));
    if total >= 2 {
        parent.spawn((
            Sprite::from_color(light, Vec2::splat(size * 0.62)),
            Transform::from_xyz(0.0, 0.0, 0.015)
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
        ));
    }
    if total >= 6 {
        let stud = size * 0.16;
        let offset = size / 2.0 - stud / 2.0;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            parent.spawn((
                Sprite::from_color(dark, Vec2::splat(stud)),
                Transform::from_xyz(x * offset, y * offset, 0.018),
            ));
        }
    }
    if total >= 9 {
        parent.spawn((
            circle.sprite(light, size * 0.34),
            Transform::from_xyz(0.0, 0.0, 0.02),
        ));
    }
    // Platform disc: always.
    parent.spawn((
        circle.sprite(dark, size * 0.27),
        Transform::from_xyz(0.0, 0.0, 0.03),
    ));
    if total >= 16 {
        // Four pale beads around the platform rim.
        let r = size * 0.31;
        for angle in [0.25_f32, 0.75, 1.25, 1.75] {
            let (sin, cos) = (angle * std::f32::consts::PI).sin_cos();
            parent.spawn((
                circle.sprite(light, 1.75),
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
            // Tesla and Frost never reach here (they return above).
            TowerKind::Tesla => spawn_tesla_head(turret, circle, tower),
            TowerKind::Frost => {}
        });
}

/// The Frost Spire: an ice wizard on a snowdrift plinth — the most detailed
/// tower silhouette in the game. The static body is the robed figure seen
/// from above-and-behind: a snow ring on the round base, a tapering robe in
/// the spire's steel blue with a pale trim and a belt, two shoulder pads,
/// and a deep hood with a frost-pale face. The rotating turret is the staff
/// arm: a wooden stave topped with a glowing ice crystal (drawn as a rotated
/// square so it reads as a gem) that leads the wind cone.
///
/// Growth: shoulder crystals appear at 4+ total upgrades, orbiting ice
/// shards at 9+, and a beaded snow ring at 16+. Committing shapes the
/// wizard: chill grows the crystal and wraps it in a swirl (capstone: an
/// aurora halo behind the hood); deep freeze crowns the hood with ice spikes
/// (capstone: a third, taller spike); gale lengthens the stave and hangs a
/// streamer from its tip (capstone: a second streamer).
fn spawn_frost_tower(
    parent: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    tower: &Tower,
) {
    let total = tower.total_upgrades();
    let size = base_size(TowerKind::Frost);
    let (body, light, dark) = body_colors(TowerKind::Frost);
    let committed = tower.committed.filter(|_| tower.committed_level() > FREE_TIER);
    let level = tower.committed_level();
    let capstone = tower.capstone();

    // --- Snowdrift plinth (on the round base sprite) ---
    parent.spawn((
        circle.sprite(palette::snow(), size * 0.46),
        Transform::from_xyz(0.0, -1.0, 0.004),
    ));
    if total >= 16 {
        // Beads of packed snow around the drift's rim.
        let r = size * 0.46;
        for k in 0..6 {
            let angle = std::f32::consts::TAU * (k as f32 + 0.5) / 6.0;
            let (sin, cos) = angle.sin_cos();
            parent.spawn((
                circle.sprite(palette::ice_light(), 1.6),
                Transform::from_xyz(cos * r, -1.0 + sin * r * 0.6, 0.005),
            ));
        }
    }

    // --- The robe, hem to hood ---
    // Hem: the widest, darkest sweep grounding the figure.
    parent.spawn((
        circle.sprite(dark, size * 0.36),
        Transform::from_xyz(0.0, -4.5, 0.01),
    ));
    // Body of the robe.
    parent.spawn((
        circle.sprite(body, size * 0.30),
        Transform::from_xyz(0.0, -1.5, 0.015),
    ));
    // Pale front panel of the robe.
    parent.spawn((
        Sprite::from_color(light, Vec2::new(4.5, 12.0)),
        Transform::from_xyz(0.0, -3.0, 0.018),
    ));
    // Belt with an ice buckle.
    parent.spawn((
        Sprite::from_color(dark, Vec2::new(13.0, 2.4)),
        Transform::from_xyz(0.0, -3.5, 0.02),
    ));
    parent.spawn((
        Sprite::from_color(palette::ice_light(), Vec2::splat(2.6)),
        Transform::from_xyz(0.0, -3.5, 0.022)
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
    ));
    // Shoulder pads.
    for x in [-5.5, 5.5] {
        parent.spawn((
            circle.sprite(dark, 3.4),
            Transform::from_xyz(x, 2.5, 0.024),
        ));
    }
    if total >= 4 {
        // Shoulder crystals: small ice gems set into the pads.
        for x in [-5.5, 5.5] {
            parent.spawn((
                Sprite::from_color(palette::ice(), Vec2::splat(2.4)),
                Transform::from_xyz(x, 3.0, 0.026)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
        }
    }

    // --- The hood ---
    if capstone == Some(0) {
        // Absolute Zero: a pale aurora halo behind the hood.
        parent.spawn((
            circle.sprite(palette::ice().with_alpha(0.5), 8.5),
            Transform::from_xyz(0.0, 5.0, 0.027),
        ));
    }
    parent.spawn((
        circle.sprite(dark, 5.2),
        Transform::from_xyz(0.0, 5.0, 0.03),
    ));
    // The face inside the hood: frost-pale, lit from below by the crystal.
    parent.spawn((
        circle.sprite(palette::ice_light(), 3.0),
        Transform::from_xyz(0.0, 4.4, 0.034),
    ));
    // Hood lip shadow over the brow.
    parent.spawn((
        Sprite::from_color(dark, Vec2::new(6.0, 2.2)),
        Transform::from_xyz(0.0, 6.3, 0.036),
    ));
    if committed == Some(1) {
        // Deep freeze: a crown of ice spikes on the hood, growing with level.
        let spikes = if capstone == Some(1) { 3 } else { 2 };
        let tall = 3.0 + (level as f32 - 5.0) * 0.35;
        for i in 0..spikes {
            let x = (i as f32 - (spikes - 1) as f32 / 2.0) * 3.4;
            let h = if i == 1 { tall + 1.5 } else { tall };
            parent.spawn((
                Sprite::from_color(palette::ice(), Vec2::new(1.8, h)),
                Transform::from_xyz(x, 8.0 + h / 2.0, 0.032),
            ));
        }
    }

    if total >= 9 {
        // Loose ice shards drifting around the wizard.
        for (x, y, s) in [(-10.5, 1.0, 2.2), (10.0, -2.5, 1.8), (-7.5, -8.0, 1.5)] {
            parent.spawn((
                Sprite::from_color(palette::ice(), Vec2::splat(s)),
                Transform::from_xyz(x, y, 0.028)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
        }
    }

    // --- The staff arm (rotates to lead the wind cone) ---
    parent
        .spawn((Turret, Transform::from_xyz(0.0, 0.0, 0.1), Visibility::default()))
        .with_children(|turret| {
            // Gale lengthens the stave toward its capstone reach.
            let stave = match committed {
                Some(2) => 15.0 + (level as f32 - 5.0) * 1.0, // 16 -> 20
                _ => 14.0,
            };
            // Gloved hand gripping the stave off the right shoulder.
            turret.spawn((
                circle.sprite(light, 2.2),
                Transform::from_xyz(4.5, 3.5, 0.012),
            ));
            // The wooden stave, leaning forward from the hand.
            turret.spawn((
                Sprite::from_color(palette::trunk(), Vec2::new(2.0, stave)),
                Transform::from_xyz(4.5, 3.5 + stave / 2.0, 0.01),
            ));
            // Chill swells the crystal; everyone else keeps the modest gem.
            let gem = match committed {
                Some(0) => 3.2 + (level as f32 - 5.0) * 0.35, // 3.6 -> 5.0
                _ => 3.2,
            };
            let tip = 3.5 + stave;
            if committed == Some(0) {
                // A swirl of cold air wrapping the charged crystal.
                turret.spawn((
                    circle.sprite(palette::ice().with_alpha(0.45), gem + 2.6),
                    Transform::from_xyz(4.5, tip, 0.014),
                ));
            }
            // Crystal socket, then the gem itself as a rotated square.
            turret.spawn((
                circle.sprite(dark, gem + 1.2),
                Transform::from_xyz(4.5, tip, 0.016),
            ));
            turret.spawn((
                Sprite::from_color(palette::ice(), Vec2::splat(gem * 1.5)),
                Transform::from_xyz(4.5, tip, 0.02)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
            // The glint that makes the gem read as lit from within.
            turret.spawn((
                circle.sprite(palette::ice_light(), 1.4),
                Transform::from_xyz(3.7, tip + 0.8, 0.024),
            ));
            if committed == Some(2) {
                // Gale: streamers snapping from the stave tip in the wind.
                let streamers = if capstone == Some(2) { 2 } else { 1 };
                for i in 0..streamers {
                    let y = tip - 2.0 - i as f32 * 3.0;
                    turret.spawn((
                        Sprite::from_color(palette::ice_light(), Vec2::new(6.5, 1.4)),
                        Transform::from_xyz(8.5, y, 0.012)
                            .with_rotation(Quat::from_rotation_z(-0.25)),
                    ));
                }
            }
        });
}

/// The Tesla Coil's whole body: a round coil footing, a tapering stack of
/// windings wrapping a central mast, and the charged head on top. Skips the
/// shared square turret layers so the silhouette reads as a lightning tower.
fn spawn_tesla_tower(
    parent: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    tower: &Tower,
) {
    let total = tower.total_upgrades();
    let size = base_size(TowerKind::Tesla);
    let (body, light, dark) = body_colors(TowerKind::Tesla);
    const BASE_Y: f32 = -4.0;

    // Round coil footing (replaces the boxy base + shade strip).
    parent.spawn((
        circle.sprite(dark, size * 0.5),
        Transform::from_xyz(0.0, BASE_Y, 0.005),
    ));
    parent.spawn((
        circle.sprite(body, size * 0.42),
        Transform::from_xyz(0.0, BASE_Y, 0.008),
    ));
    if total >= 2 {
        parent.spawn((
            circle.sprite(light, size * 0.28),
            Transform::from_xyz(0.0, BASE_Y, 0.01),
        ));
    }
    // Pale beads ring the footing at higher totals (echoes the shared tiers).
    if total >= 9 {
        let r = size * 0.44;
        for k in 0..6 {
            let angle = std::f32::consts::PI * (0.15 + k as f32 * 0.3);
            let (sin, cos) = angle.sin_cos();
            parent.spawn((
                circle.sprite(light, 1.5),
                Transform::from_xyz(cos * r, BASE_Y + sin * r * 0.55, 0.012),
            ));
        }
    }

    // Central mast the windings wrap around.
    parent.spawn((
        Sprite::from_color(dark, Vec2::new(2.6, 20.0)),
        Transform::from_xyz(0.0, 0.5, 0.02),
    ));

    // Coil windings: stacked bars, widest at the bottom, tapering upward.
    // More windings appear as the tower levels, so it visibly grows.
    let windings = if total >= 12 { 5 } else if total >= 6 { 4 } else { 3 };
    for i in 0..windings {
        let y = -8.0 + i as f32 * 3.2;
        let width = 16.0 - i as f32 * 2.2;
        parent.spawn((
            Sprite::from_color(dark, Vec2::new(width, 2.8)),
            Transform::from_xyz(0.0, y, 0.04),
        ));
        parent.spawn((
            Sprite::from_color(light, Vec2::new((width - 3.0).max(2.0), 1.0)),
            Transform::from_xyz(0.0, y + 0.3, 0.045),
        ));
    }

    // The charged head crowns the coil (static — the coil never rotates).
    parent
        .spawn((Turret, Transform::from_xyz(0.0, 0.0, 0.1), Visibility::default()))
        .with_children(|turret| spawn_tesla_head(turret, circle, tower));
}

/// The Tesla Coil's charged head: a bolt-accent orb crowning the coil.
/// Committing to damage swells the orb inside a storm ring; committing to
/// chains grows conductor prongs around it (one more every other level);
/// committing to rate splits it into twin orbs.
fn spawn_tesla_head(
    turret: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    tower: &Tower,
) {
    let committed = tower.committed.filter(|_| tower.committed_level() > FREE_TIER);
    let level = tower.committed_level();
    let capstone = tower.capstone();

    match committed {
        // Damage: the orb swells inside a dark storm ring.
        Some(0) => {
            let orb = 5.0 + (level as f32 - 5.0) * 0.5; // 5.5 → 7.5
            turret.spawn((
                circle.sprite(palette::tesla_dark(), orb + 2.5),
                Transform::from_xyz(0.0, 6.5, 0.015),
            ));
            turret.spawn((
                circle.sprite(palette::bolt(), orb),
                Transform::from_xyz(0.0, 6.5, 0.02),
            ));
            if capstone == Some(0) {
                turret.spawn((
                    circle.sprite(palette::tesla_light(), orb - 3.0),
                    Transform::from_xyz(0.0, 6.5, 0.03),
                ));
            }
        }
        // Chains: conductor prongs fan out around the orb as the path grows.
        Some(1) => {
            turret.spawn((
                circle.sprite(palette::bolt(), 5.0),
                Transform::from_xyz(0.0, 6.5, 0.02),
            ));
            let prongs = 2 + (level.saturating_sub(6) / 2) as usize; // 2 → 4
            for i in 0..prongs {
                let angle = std::f32::consts::PI * (0.25 + 0.5 * i as f32 / (prongs - 1).max(1) as f32);
                let (sin, cos) = angle.sin_cos();
                let tip = Vec2::new(cos * 10.0, 6.5 + sin * 9.0);
                turret.spawn((
                    Sprite::from_color(palette::tesla_dark(), Vec2::new(2.2, 6.5)),
                    Transform::from_translation(tip.extend(0.015))
                        .with_rotation(Quat::from_rotation_z(angle - std::f32::consts::FRAC_PI_2)),
                ));
                if capstone == Some(1) {
                    turret.spawn((
                        circle.sprite(palette::bolt(), 1.8),
                        Transform::from_translation((tip + Vec2::new(cos, sin) * 3.5).extend(0.025)),
                    ));
                }
            }
        }
        // Rate: twin orbs on a shared crossbar.
        Some(2) => {
            turret.spawn((
                Sprite::from_color(palette::tesla_dark(), Vec2::new(15.0, 2.5)),
                Transform::from_xyz(0.0, 6.0, 0.015),
            ));
            for x in [-5.5, 5.5] {
                turret.spawn((
                    circle.sprite(palette::bolt(), 4.0),
                    Transform::from_xyz(x, 6.5, 0.02),
                ));
            }
            if capstone == Some(2) {
                turret.spawn((
                    circle.sprite(palette::bolt(), 2.75),
                    Transform::from_xyz(0.0, 9.0, 0.025),
                ));
            }
        }
        // Uncommitted: a single modest orb crowning the coil.
        _ => {
            turret.spawn((
                circle.sprite(palette::bolt(), 5.0),
                Transform::from_xyz(0.0, 6.5, 0.02),
            ));
        }
    }
    // The glint that makes the orb read as charged glass.
    turret.spawn((
        circle.sprite(palette::tesla_light(), 1.6),
        Transform::from_xyz(-1.6, 8.0, 0.04),
    ));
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
