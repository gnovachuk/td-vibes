//! Money resource and the on-screen counter.

use bevy::prelude::*;

use crate::game_state::GameState;
use crate::level::LevelEntity;
use crate::palette;

pub const STARTING_MONEY: u32 = 100;

#[derive(Resource)]
pub struct Money(pub u32);

#[derive(Component)]
struct MoneyLabel;

pub struct EconomyPlugin;

impl Plugin for EconomyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Money(STARTING_MONEY))
            .add_systems(OnEnter(GameState::Playing), spawn_money_counter)
            .add_systems(Update, update_money_counter);
    }
}

fn spawn_money_counter(
    mut commands: Commands,
    money: Res<Money>,
    existing: Query<(), With<MoneyLabel>>,
) {
    // Re-entering `Playing` from a restart; the counter already exists.
    if !existing.is_empty() {
        return;
    }
    commands.spawn((
        LevelEntity,
        MoneyLabel,
        Text::new(format!("$ {}", money.0)),
        TextFont {
            font_size: FontSize::Px(28.0),
            ..default()
        },
        TextColor(palette::money()),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(16.0),
            left: Val::Px(20.0),
            ..default()
        },
    ));
}

fn update_money_counter(money: Res<Money>, mut label: Query<&mut Text, With<MoneyLabel>>) {
    if money.is_changed() {
        for mut text in &mut label {
            text.0 = format!("$ {}", money.0);
        }
    }
}
