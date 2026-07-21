//! Top-left money counter.

use bevy::prelude::*;

use crate::core::fonts;
use crate::core::palette;
use crate::gameplay::economy::Money;
use crate::gameplay::level::LevelEntity;
use crate::ui::icons;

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
    // A gold gem (the same one the coins wear) sits left of the amount.
    commands
        .spawn((
            LevelEntity,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(16.0),
                left: Val::Px(20.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(9.0),
                ..default()
            },
        ))
        .with_children(|row| {
            icons::spawn_gem(row, 22.0);
            row.spawn((
                MoneyLabel,
                Text::new(money.0.to_string()),
                fonts::weighted(28.0, 600),
                TextColor(palette::money()),
            ));
        });
}

pub(super) fn update_money_counter(
    money: Res<Money>,
    mut label: Query<&mut Text, With<MoneyLabel>>,
) {
    if money.is_changed() {
        for mut text in &mut label {
            text.0 = money.0.to_string();
        }
    }
}
