//! The screen-space chrome over the skill tree: skill points, the Esc hint,
//! the paging arrows and dots, and the Play button.

use bevy::prelude::*;

use crate::core::palette;
use crate::meta::skills::{Skills, CONSTELLATIONS};
use crate::ui::widgets::{self, Hoverable};

/// Root of the UI overlay (points, arrows, dots, play button).
#[derive(Component)]
pub(super) struct SkillUi;

#[derive(Component)]
pub(super) struct PageDot(usize);

/// Steps the page by the contained delta.
#[derive(Component)]
pub(super) struct ArrowButton(pub(super) i32);

#[derive(Component)]
pub(super) struct PlayButton;

#[derive(Component)]
pub(super) struct PointsNumber;

pub(super) fn spawn_ui(commands: &mut Commands, skills: &Skills, page: usize) {
    commands
        .spawn((
            SkillUi,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(5),
        ))
        .with_children(|screen| {
            // Points, top right.
            screen
                .spawn((
                    Text::new("Skill Points  "),
                    TextFont {
                        font_size: FontSize::Px(22.0),
                        ..default()
                    },
                    TextColor(palette::ui_text()),
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(18.0),
                        right: Val::Px(24.0),
                        ..default()
                    },
                ))
                .with_children(|text| {
                    text.spawn((
                        PointsNumber,
                        TextSpan::new(skills.points.to_string()),
                        TextFont {
                            font_size: FontSize::Px(22.0),
                            ..default()
                        },
                        TextColor(palette::money()),
                    ));
                });
            screen.spawn((
                Text::new("Esc — Main Menu"),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.45)),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(22.0),
                    left: Val::Px(24.0),
                    ..default()
                },
            ));
            for (delta, label, side) in [(-1, "<", Val::Px(24.0)), (1, ">", Val::Px(24.0))] {
                let mut node = Node {
                    position_type: PositionType::Absolute,
                    top: Val::Percent(46.0),
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
                    ..default()
                };
                if delta < 0 {
                    node.left = side;
                } else {
                    node.right = side;
                }
                screen
                    .spawn((
                        Button,
                        ArrowButton(delta),
                        Hoverable,
                        node,
                        BackgroundColor(palette::tower()),
                    ))
                    .with_children(|button| {
                        button.spawn((
                            Text::new(label),
                            TextFont {
                                font_size: FontSize::Px(22.0),
                                ..default()
                            },
                            TextColor(palette::background()),
                        ));
                    });
            }
            // Bottom cluster: page dots, then the Play button and hint.
            screen
                .spawn(Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(22.0),
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|cluster| {
                    cluster
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|dots| {
                            for index in 0..CONSTELLATIONS.len() {
                                dots.spawn((
                                    PageDot(index),
                                    Node {
                                        width: Val::Px(9.0),
                                        height: Val::Px(9.0),
                                        border_radius: BorderRadius::MAX,
                                        ..default()
                                    },
                                    BackgroundColor(dot_color(index == page)),
                                ));
                            }
                        });
                    widgets::spawn_text_button(cluster, PlayButton, "Play");
                    cluster.spawn((
                        Text::new("or press Space"),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(palette::ui_text().with_alpha(0.5)),
                    ));
                });
        });
}

fn dot_color(active: bool) -> Color {
    if active {
        palette::tower()
    } else {
        palette::grid_line()
    }
}

pub(super) fn update_page_dots(
    page: Res<super::Page>,
    mut dots: Query<(&PageDot, &mut BackgroundColor)>,
) {
    if !page.is_changed() {
        return;
    }
    for (dot, mut background) in &mut dots {
        background.0 = dot_color(dot.0 == page.0);
    }
}

pub(super) fn update_points_label(
    skills: Res<Skills>,
    mut numbers: Query<&mut TextSpan, With<PointsNumber>>,
) {
    if !skills.is_changed() {
        return;
    }
    for mut span in &mut numbers {
        span.0 = skills.points.to_string();
    }
}
