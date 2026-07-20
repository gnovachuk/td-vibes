//! Top-left money counter.

use bevy::prelude::*;

use crate::core::palette;
use crate::gameplay::economy::Money;
use crate::gameplay::level::LevelEntity;

#[derive(Component)]
pub(super) struct MoneyLabel;

pub(super) fn spawn_money_counter(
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

pub(super) fn update_money_counter(
    money: Res<Money>,
    mut label: Query<&mut Text, With<MoneyLabel>>,
) {
    if money.is_changed() {
        for mut text in &mut label {
            text.0 = format!("$ {}", money.0);
        }
    }
}
