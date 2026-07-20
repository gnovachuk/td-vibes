//! Enemies, split by concern:
//!
//! - [`catalog`] — kinds and their base stats.
//! - [`systems`] — spawning, path following, health bars, and death.
//! - [`art`] — the creature detailing layered over each body.
//!
//! New enemy types are added by extending `EnemyKind` and defining an
//! `EnemySpec` for it — waves and combat pick them up automatically.

mod art;
mod catalog;
mod systems;

use bevy::prelude::*;

pub use catalog::EnemyKind;
pub use systems::{spawn_enemy, Dying, Enemy};

use crate::core::game_state::GameState;

pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                systems::follow_path,
                systems::phase_cycle,
                systems::update_health_bars,
                systems::shed_layer_rings,
                systems::start_death,
                systems::animate_death,
                systems::animate_death_bits,
            )
                .run_if(in_state(GameState::Playing)),
        );
    }
}
