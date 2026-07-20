//! The match money resource. The on-screen counter lives in
//! `crate::ui::hud::money`.

use bevy::prelude::*;

pub const STARTING_MONEY: u32 = 100;

#[derive(Resource)]
pub struct Money(pub u32);

pub struct EconomyPlugin;

impl Plugin for EconomyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Money(STARTING_MONEY));
    }
}
