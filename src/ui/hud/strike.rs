//! Bottom-left readiness chip for the Coin Strike (only shown once the skill
//! is unlocked).

use bevy::prelude::*;

use crate::core::palette;
use crate::gameplay::cannon::{StrikeCooldown, STRIKE_COST};
use crate::gameplay::economy::Money;
use crate::gameplay::level::LevelEntity;
use crate::meta::skills::Skills;

#[derive(Component)]
pub(super) struct StrikeHud;

#[derive(Component)]
pub(super) struct StrikeHudStatus;

pub(super) fn spawn_strike_hud(
    mut commands: Commands,
    skills: Res<Skills>,
    existing: Query<(), With<StrikeHud>>,
) {
    if !skills.cannon_unlocked() || !existing.is_empty() {
        return;
    }
    commands
        .spawn((
            StrikeHud,
            LevelEntity,
            Text::new(format!("Right Click — Strike  $ {STRIKE_COST}   ")),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(palette::ui_text().with_alpha(0.6)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(20.0),
                bottom: Val::Px(12.0),
                ..default()
            },
        ))
        .with_children(|text| {
            text.spawn((
                StrikeHudStatus,
                TextSpan::new("READY"),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(palette::money()),
            ));
        });
}

pub(super) fn update_strike_hud(
    cooldown: Res<StrikeCooldown>,
    money: Res<Money>,
    mut status: Query<(&mut TextSpan, &mut TextColor), With<StrikeHudStatus>>,
) {
    let (value, color) = if !cooldown.0.is_finished() {
        (
            format!("{}s", cooldown.0.remaining_secs().ceil() as u32),
            palette::ui_text().with_alpha(0.45),
        )
    } else if money.0 < STRIKE_COST {
        ("NEED FUNDS".to_string(), palette::ui_text().with_alpha(0.45))
    } else {
        ("READY".to_string(), palette::money())
    };
    for (mut span, mut text_color) in &mut status {
        if span.0 != value {
            span.0 = value.clone();
        }
        text_color.0 = color;
    }
}
