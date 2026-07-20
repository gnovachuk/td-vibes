//! Top-center wave status text and the bottom-right spacebar hint.

use bevy::prelude::*;

use crate::core::palette;
use crate::core::theme;
use crate::gameplay::enemy::Enemy;
use crate::gameplay::level::LevelEntity;
use crate::gameplay::waves::{WaveConfig, WavePhase, WaveState};
use crate::meta::skills::Skills;

#[derive(Component)]
pub(super) struct WaveHudText;

#[derive(Component)]
pub(super) struct WaveHudNumber;

pub(super) fn spawn_wave_hud(mut commands: Commands, existing: Query<(), With<WaveHudText>>) {
    if !existing.is_empty() {
        return;
    }
    commands
        .spawn((
            LevelEntity,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(16.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|hud| {
            hud.spawn((
                WaveHudText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(palette::ui_text()),
            ))
            .with_children(|text| {
                text.spawn((
                    WaveHudNumber,
                    TextSpan::new(""),
                    TextFont {
                        font_size: FontSize::Px(28.0),
                        ..default()
                    },
                    TextColor(palette::money()),
                ));
            });
        });
}

pub(super) fn update_wave_hud(
    config: Res<WaveConfig>,
    state: Res<WaveState>,
    mut label: Query<&mut Text, With<WaveHudText>>,
    mut number: Query<&mut TextSpan, With<WaveHudNumber>>,
) {
    let (prefix, value) = match &state.phase {
        WavePhase::Countdown(timer) => (
            "Next wave in ".to_string(),
            format!("{}s", timer.remaining_secs().ceil() as u32),
        ),
        WavePhase::Active => {
            let n = state.wave_index + 1;
            let total = config.waves.len();
            if n == total {
                ("BOSS ".to_string(), format!("{n}/{total}"))
            } else {
                ("Wave ".to_string(), format!("{n}/{total}"))
            }
        }
        WavePhase::Cleared(_) => ("Level cleared".to_string(), String::new()),
    };
    // Only write on change to avoid relayout every frame.
    for mut text in &mut label {
        if text.0 != prefix {
            text.0 = prefix.clone();
        }
    }
    for mut span in &mut number {
        if span.0 != value {
            span.0 = value.clone();
        }
    }
}

// --- Spacebar hint -------------------------------------------------------------

/// Root of the bottom-right hint showing what pressing space does.
#[derive(Component)]
pub(super) struct SpaceHint;

#[derive(Component)]
pub(super) struct SpaceHintCaption;

const SPACE_ICON_SIZE: f32 = 84.0;

pub(super) fn spawn_space_hint(
    mut commands: Commands,
    assets: Res<AssetServer>,
    existing: Query<(), With<SpaceHint>>,
) {
    if !existing.is_empty() {
        return;
    }
    commands
        .spawn((
            SpaceHint,
            LevelEntity,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(20.0),
                bottom: Val::Px(10.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|hint| {
            hint.spawn((
                ImageNode {
                    // Darkened in dark mode so the caption stays readable.
                    color: theme::image_tint(),
                    ..ImageNode::new(assets.load("ui/spacebar.png"))
                },
                Node {
                    width: Val::Px(SPACE_ICON_SIZE),
                    height: Val::Px(SPACE_ICON_SIZE),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|key| {
                key.spawn((
                    Text::new("Space"),
                    TextFont {
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(palette::ui_text()),
                ));
            });
            hint.spawn((
                SpaceHintCaption,
                Text::new(""),
                // Pull the caption up over the icon's transparent padding.
                Node {
                    margin: UiRect::top(Val::Px(-14.0)),
                    ..default()
                },
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.6)),
            ));
        });
}

pub(super) fn update_space_hint(
    state: Res<WaveState>,
    skills: Res<Skills>,
    living: Query<(), With<Enemy>>,
    mut roots: Query<&mut Visibility, With<SpaceHint>>,
    mut captions: Query<&mut Text, With<SpaceHintCaption>>,
) {
    let caption = match &state.phase {
        WavePhase::Countdown(_) => Some("Start next wave".to_string()),
        // Each press buys the next rush stage: speed first, then spawn rate.
        // Available stages are gated by the skill tree; the hint hides once
        // the player is out of unlocked stages (or never had any).
        WavePhase::Active if state.rush < skills.max_rush_stage() => Some(format!(
            "{}  +$ {}",
            if state.rush == 0 { "2x speed" } else { "2x spawn rate" },
            state.rush_bonus(living.iter().count(), skills.rush_bonus_mult())
        )),
        // Fully rushed, no rush unlocked, or the level is already won.
        WavePhase::Active | WavePhase::Cleared(_) => None,
    };
    for mut visibility in &mut roots {
        *visibility = if caption.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if let Some(value) = caption {
        for mut text in &mut captions {
            if text.0 != value {
                text.0 = value.clone();
            }
        }
    }
}
