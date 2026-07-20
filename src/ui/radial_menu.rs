//! Radial tower picker: shown in the world around a selected build spot.
//!
//! A center circle sits on the spot with lines radiating out to one satellite
//! circle per tower kind. Hovering a satellite smoothly enlarges it and shows
//! an info card (name, description, cost); clicking it buys the tower.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use crate::core::audio::{PlaySound, SoundKind};
use crate::core::cursor::CursorWorldPos;
use crate::core::game_state::GameState;
use crate::core::palette;
use crate::core::textures::CircleTexture;
use crate::gameplay::economy::Money;
use crate::gameplay::level::BuildSpot;
use crate::gameplay::selection::{HoverPreview, Selection};
use crate::gameplay::tower::{self, TowerKind, ALL_TOWER_KINDS};
use crate::meta::skills::Skills;

pub const OPTION_RADIUS: f32 = 20.0;
const CENTER_RADIUS: f32 = 11.0;
const MENU_RADIUS: f32 = 68.0;
const LINE_THICKNESS: f32 = 2.0;
const HOVER_SCALE: f32 = 1.3;
/// Exponential smoothing rate for the hover scale animation.
const HOVER_ANIM_SPEED: f32 = 14.0;

const MENU_Z: f32 = 8.0;

/// Root entity of the open menu; children are the lines, center, and options.
#[derive(Component)]
pub struct RadialMenu;

#[derive(Component)]
pub struct RadialOption {
    pub kind: TowerKind,
    pub hovered: bool,
    /// Kinds not yet unlocked in the skill tree show greyed with a padlock.
    pub locked: bool,
}

#[derive(Component)]
pub struct InfoCard;

pub struct RadialMenuPlugin;

impl Plugin for RadialMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                sync_menu_to_selection,
                hover_options,
                publish_hover_preview,
                click_options,
                recolor_options_on_money_change,
                sync_info_card,
            )
                .chain()
                .run_if(in_state(GameState::Playing)),
        );
    }
}

fn option_color(kind: TowerKind, money: u32, skills: &Skills) -> Color {
    if skills.tower_unlocked(kind) && money >= skills.tower_cost(kind) {
        // Tesla and Frost options preview their towers' own colors.
        match kind {
            TowerKind::Tesla => palette::tesla(),
            TowerKind::Frost => palette::icetower(),
            _ => palette::tower(),
        }
    } else {
        palette::grid_line()
    }
}

fn sync_menu_to_selection(
    mut commands: Commands,
    selection: Res<Selection>,
    money: Res<Money>,
    circle: Res<CircleTexture>,
    skills: Res<Skills>,
    spots: Query<(&BuildSpot, &Transform)>,
    menus: Query<Entity, With<RadialMenu>>,
) {
    if !selection.is_changed() {
        return;
    }
    for menu in &menus {
        commands.entity(menu).despawn();
    }
    let Selection::BuildSpot(spot_entity) = *selection else {
        return;
    };
    let Ok((_, spot_transform)) = spots.get(spot_entity) else {
        return;
    };
    let center = spot_transform.translation.truncate();

    commands
        .spawn((
            RadialMenu,
            Transform::from_translation(center.extend(MENU_Z)),
            Visibility::default(),
        ))
        .with_children(|menu| {
            for (i, &kind) in ALL_TOWER_KINDS.iter().enumerate() {
                let angle = FRAC_PI_2 + i as f32 * TAU / ALL_TOWER_KINDS.len() as f32;
                let offset = Vec2::from_angle(angle) * MENU_RADIUS;

                menu.spawn((
                    Sprite::from_color(
                        palette::grid_line(),
                        Vec2::new(MENU_RADIUS, LINE_THICKNESS),
                    ),
                    Transform::from_translation((offset / 2.0).extend(0.0))
                        .with_rotation(Quat::from_rotation_z(angle)),
                ));
                let locked = !skills.tower_unlocked(kind);
                let mut option = menu.spawn((
                    RadialOption {
                        kind,
                        hovered: false,
                        locked,
                    },
                    circle.sprite(option_color(kind, money.0, &skills), OPTION_RADIUS),
                    Transform::from_translation(offset.extend(0.2)),
                ));
                if locked {
                    // A small flat padlock: hollow shackle over a solid body.
                    option.with_children(|lock| {
                        let color = palette::ui_text().with_alpha(0.55);
                        lock.spawn((
                            circle.sprite(color, 4.0),
                            Transform::from_xyz(0.0, 3.5, 0.01),
                        ));
                        lock.spawn((
                            circle.sprite(palette::grid_line(), 2.25),
                            Transform::from_xyz(0.0, 3.5, 0.02),
                        ));
                        lock.spawn((
                            Sprite::from_color(color, Vec2::new(10.0, 8.0)),
                            Transform::from_xyz(0.0, -2.0, 0.03),
                        ));
                    });
                }
            }
            menu.spawn((
                circle.sprite(palette::build_spot(), CENTER_RADIUS),
                Transform::from_xyz(0.0, 0.0, 0.1),
            ));
        });
}

fn hover_options(
    time: Res<Time>,
    cursor: Res<CursorWorldPos>,
    mut options: Query<(&mut RadialOption, &GlobalTransform, &mut Transform)>,
) {
    let blend = 1.0 - (-HOVER_ANIM_SPEED * time.delta_secs()).exp();
    for (mut option, global_transform, mut transform) in &mut options {
        option.hovered = cursor.0.is_some_and(|cursor| {
            let center = global_transform.translation().truncate();
            cursor.distance(center) <= OPTION_RADIUS * transform.scale.x.max(1.0)
        });
        let target = if option.hovered { HOVER_SCALE } else { 1.0 };
        let scale = transform.scale.x + (target - transform.scale.x) * blend;
        transform.scale = Vec3::splat(scale);
    }
}

/// Mirrors the hovered option's kind into [`HoverPreview`] so the range
/// overlay (gameplay) can preview it without querying menu entities.
fn publish_hover_preview(
    options: Query<&RadialOption>,
    mut preview: ResMut<HoverPreview>,
) {
    let hovered = options
        .iter()
        .find(|option| option.hovered)
        .map(|option| option.kind);
    if preview.0 != hovered {
        preview.0 = hovered;
    }
}

#[allow(clippy::too_many_arguments)]
fn click_options(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    circle: Res<CircleTexture>,
    skills: Res<Skills>,
    options: Query<&RadialOption>,
    mut selection: ResMut<Selection>,
    mut money: ResMut<Money>,
    mut sounds: MessageWriter<PlaySound>,
    mut spots: Query<&mut BuildSpot>,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Selection::BuildSpot(spot_entity) = *selection else {
        return;
    };
    for option in &options {
        if !option.hovered {
            continue;
        }
        let Ok(mut spot) = spots.get_mut(spot_entity) else {
            return;
        };
        let cost = skills.tower_cost(option.kind);
        if option.locked || spot.occupied || money.0 < cost {
            return;
        }
        money.0 -= cost;
        spot.occupied = true;
        let tower_entity =
            tower::spawn_tower(&mut commands, &circle, option.kind, spot.cell, &skills);
        *selection = Selection::Tower(tower_entity);
        sounds.write(PlaySound(SoundKind::TowerPlace));
        return;
    }
}

fn recolor_options_on_money_change(
    money: Res<Money>,
    skills: Res<Skills>,
    mut options: Query<(&RadialOption, &mut Sprite)>,
) {
    if !money.is_changed() {
        return;
    }
    for (option, mut sprite) in &mut options {
        sprite.color = option_color(option.kind, money.0, &skills);
    }
}

/// Shows an info card next to the hovered option, and removes it on unhover.
fn sync_info_card(
    mut commands: Commands,
    mut shown_kind: Local<Option<TowerKind>>,
    skills: Res<Skills>,
    options: Query<(&RadialOption, &GlobalTransform)>,
    cards: Query<Entity, With<InfoCard>>,
    window: Query<&Window>,
    camera: Query<(&Camera, &GlobalTransform)>,
) {
    let hovered = options
        .iter()
        .find(|(option, _)| option.hovered);
    let hovered_kind = hovered.map(|(option, _)| option.kind);
    if hovered_kind == *shown_kind {
        return;
    }
    *shown_kind = hovered_kind;

    for card in &cards {
        commands.entity(card).despawn();
    }
    let Some((option, option_transform)) = hovered else {
        return;
    };
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };
    let Ok(screen) = camera.world_to_viewport(camera_transform, option_transform.translation())
    else {
        return;
    };

    const CARD_WIDTH: f32 = 200.0;
    let window_width = window.single().map(|w| w.width()).unwrap_or(f32::MAX);
    // Flip the card to the left of the option when near the right edge.
    let left = if screen.x + 40.0 + CARD_WIDTH > window_width - 8.0 {
        screen.x - 40.0 - CARD_WIDTH
    } else {
        screen.x + 40.0
    };

    let spec = option.kind.spec();
    commands
        .spawn((
            InfoCard,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(left),
                top: Val::Px((screen.y - 40.0).max(8.0)),
                width: Val::Px(CARD_WIDTH),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(palette::panel()),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new(spec.name),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(palette::ui_text()),
            ));
            card.spawn((
                Text::new(spec.description),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.7)),
            ));
            if option.locked {
                card.spawn((
                    Text::new("Locked — unlock in the skill tree"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(palette::ui_text().with_alpha(0.6)),
                ));
            } else {
                card.spawn((
                    Text::new(format!("$ {}", skills.tower_cost(option.kind))),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(palette::money()),
                ));
            }
        });
}
