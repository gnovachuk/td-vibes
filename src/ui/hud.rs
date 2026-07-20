//! The in-run HUD: money counter, wave status, spacebar hint, and the coin
//! strike readiness chip. Each piece reads its gameplay resource and only
//! displays it; all HUD entities carry `LevelEntity` so the run teardown in
//! `gameplay::run` sweeps them up.

use bevy::prelude::*;

use crate::core::game_state::GameState;

pub mod money;
pub mod strike;
pub mod waves;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(GameState::Playing),
            (
                money::spawn_money_counter,
                waves::spawn_wave_hud,
                waves::spawn_space_hint,
                strike::spawn_strike_hud,
            ),
        )
        .add_systems(
            Update,
            (
                money::update_money_counter,
                (
                    waves::update_wave_hud,
                    waves::update_space_hint,
                    strike::update_strike_hud,
                )
                    .run_if(in_state(GameState::Playing)),
            ),
        );
    }
}
