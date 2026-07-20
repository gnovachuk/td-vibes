//! Towers, split by concern:
//!
//! - [`catalog`] — kinds, base stats, and the upgrade-path data tables.
//! - [`upgrades`] — the [`Tower`] component and the commit/capstone rules.
//! - [`combat`] — aiming, firing, and the harvester's coin drops.
//! - [`art`] — the tiered sprite-layer looks (rebuilt after each upgrade).
//!
//! Each tower has three upgrade paths (damage / fire rate / range), ten
//! levels each. Levels 1–5 of every path are freely mixable; buying level 6
//! in a path *commits* the tower to it. The other paths stay available up to
//! level 5 but can never pass it. Level 10 is the committed path's capstone
//! with a signature perk (e.g. Double Shot).

mod art;
mod bolt;
mod catalog;
mod combat;
mod frost;
mod upgrades;

use bevy::prelude::*;

pub use art::rebuild_art;
pub use catalog::{
    Targeting, TowerKind, UpgradeEffect, ALL_TOWER_KINDS, FREE_TIER, MAX_LEVEL, PATH_COUNT,
};
pub use frost::{Chilled, FrostOverlay, Frozen};
pub use upgrades::{PathStatus, Tower};

use crate::core::game_state::GameState;
use crate::core::grid;
use crate::core::textures::CircleTexture;
use crate::meta::skills::Skills;

pub struct TowerPlugin;

impl Plugin for TowerPlugin {
    fn build(&self, app: &mut App) {
        frost::register(app);
        app.add_systems(
            Update,
            (
                combat::aim_and_fire,
                combat::harvest,
                combat::zap,
                combat::advance_chains,
                bolt::animate_bolts,
            )
                .run_if(in_state(GameState::Playing)),
        );
    }
}

pub fn spawn_tower(
    commands: &mut Commands,
    circle: &CircleTexture,
    kind: TowerKind,
    cell: IVec2,
    skills: &Skills,
) -> Entity {
    let tower = Tower::new(kind, cell, skills);
    let (body, ..) = art::body_colors(kind);
    // The Tesla reads as a round coil footing, the Frost Spire as a round
    // snowdrift plinth; the rest keep the square base.
    let base_sprite = if matches!(kind, TowerKind::Tesla | TowerKind::Frost) {
        circle.sprite(body, art::base_size(kind) / 2.0)
    } else {
        Sprite::from_color(body, Vec2::splat(art::base_size(kind)))
    };
    let mut entity = commands.spawn((
        base_sprite,
        Transform::from_translation(grid::grid_to_world(cell).extend(3.0)),
    ));
    entity.with_children(|parent| art::spawn_tower_art(parent, circle, &tower));
    entity.insert(tower);
    entity.id()
}
