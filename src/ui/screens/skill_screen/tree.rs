//! The world-space constellation strip (pages, edges, nodes) and the info
//! card shown next to the hovered node.

use bevy::prelude::*;

use crate::core::palette;
use crate::core::textures::CircleTexture;
use crate::meta::skills::{Constellation, Skills, CONSTELLATIONS};

use super::{NODE_RADIUS, PAGE_SPACING};

const LOCKED_RADIUS: f32 = 11.0;
const EDGE_THICKNESS: f32 = 3.0;

/// Root of the world-space strip; children are the constellation pages.
#[derive(Component)]
pub(super) struct TreeRoot;

#[derive(Component)]
pub(super) struct NodeView {
    pub(super) constellation: usize,
    pub(super) node: usize,
    pub(super) hovered: bool,
}

#[derive(Component)]
pub(super) struct NodeCard;

/// Builds the whole world-space strip at the given x offset. Also used to
/// rebuild after a purchase, so every node/edge state is freshly derived.
pub(super) fn spawn_tree(
    commands: &mut Commands,
    circle: &CircleTexture,
    skills: &Skills,
    x: f32,
) {
    commands
        .spawn((
            TreeRoot,
            Transform::from_xyz(x, 0.0, 0.0),
            Visibility::default(),
        ))
        .with_children(|root| {
            for (index, constellation) in CONSTELLATIONS.iter().enumerate() {
                root.spawn((
                    Transform::from_xyz(index as f32 * PAGE_SPACING, 0.0, 0.0),
                    Visibility::default(),
                ))
                .with_children(|page| spawn_page(page, circle, skills, index, constellation));
            }
        });
}

fn spawn_page(
    page: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    skills: &Skills,
    constellation_index: usize,
    constellation: &'static Constellation,
) {
    page.spawn((
        Text2d::new(constellation.name),
        TextFont {
            font_size: FontSize::Px(36.0),
            ..default()
        },
        TextColor(palette::ui_text()),
        Transform::from_xyz(0.0, 312.0, 0.6),
    ));
    page.spawn((
        Text2d::new(constellation.tagline),
        TextFont {
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextColor(palette::ui_text().with_alpha(0.55)),
        Transform::from_xyz(0.0, 280.0, 0.6),
    ));

    // Edges first (z 0), then nodes (z 0.5) on top.
    for node in constellation.nodes {
        for req in node.requires {
            let Some(from) = constellation.nodes.iter().find(|n| n.id == *req) else {
                continue;
            };
            let delta = node.pos - from.pos;
            let color = if skills.has(node.id) {
                palette::tower()
            } else if skills.has(from.id) {
                palette::build_spot()
            } else {
                palette::grid_line()
            };
            page.spawn((
                Sprite::from_color(color, Vec2::new(delta.length(), EDGE_THICKNESS)),
                Transform::from_translation(from.pos.midpoint(node.pos).extend(0.0))
                    .with_rotation(Quat::from_rotation_z(delta.y.atan2(delta.x))),
            ));
        }
    }

    for (node_index, node) in constellation.nodes.iter().enumerate() {
        let owned = skills.has(node.id);
        let available = skills.node_available(node);
        let affordable = skills.points >= node.cost;

        let mut entity = page.spawn((
            NodeView {
                constellation: constellation_index,
                node: node_index,
                hovered: false,
            },
            Transform::from_translation(node.pos.extend(0.5)),
            Visibility::default(),
        ));
        entity.with_children(|view| {
            if owned {
                view.spawn(circle.sprite(palette::tower(), NODE_RADIUS));
                view.spawn((
                    circle.sprite(palette::tower_light(), 5.0),
                    Transform::from_xyz(0.0, 0.0, 0.01),
                ));
            } else if available {
                // A ring (colored disc with a background core) plus the price.
                let ring = if affordable {
                    palette::tower()
                } else {
                    palette::grid_line()
                };
                view.spawn(circle.sprite(ring, NODE_RADIUS));
                view.spawn((
                    circle.sprite(palette::background(), NODE_RADIUS - 3.5),
                    Transform::from_xyz(0.0, 0.0, 0.01),
                ));
                view.spawn((
                    Text2d::new(node.cost.to_string()),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    TextColor(if affordable {
                        palette::money()
                    } else {
                        palette::ui_text().with_alpha(0.45)
                    }),
                    Transform::from_xyz(0.0, 0.0, 0.02),
                ));
            } else {
                view.spawn(circle.sprite(palette::grid_line(), LOCKED_RADIUS));
            }
            let label_alpha = if owned {
                0.9
            } else if available {
                0.7
            } else {
                0.4
            };
            view.spawn((
                Text2d::new(node.name),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(label_alpha)),
                Transform::from_xyz(0.0, -(NODE_RADIUS + 15.0), 0.02),
            ));
        });
    }
}

/// Shows an info card next to the hovered node, and removes it on unhover.
pub(super) fn sync_node_card(
    mut commands: Commands,
    mut shown: Local<Option<(usize, usize)>>,
    skills: Res<Skills>,
    nodes: Query<(&NodeView, &GlobalTransform)>,
    cards: Query<Entity, With<NodeCard>>,
    window: Query<&Window>,
    camera: Query<(&Camera, &GlobalTransform)>,
) {
    let hovered = nodes.iter().find(|(view, _)| view.hovered);
    let hovered_key = hovered.map(|(view, _)| (view.constellation, view.node));
    // Also refresh in place after a purchase (ownership state changed).
    if hovered_key == *shown && !skills.is_changed() {
        return;
    }
    *shown = hovered_key;

    for card in &cards {
        commands.entity(card).despawn();
    }
    let Some((view, node_transform)) = hovered else {
        return;
    };
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };
    let Ok(screen) = camera.world_to_viewport(camera_transform, node_transform.translation())
    else {
        return;
    };

    const CARD_WIDTH: f32 = 230.0;
    let window_width = window.single().map(|w| w.width()).unwrap_or(f32::MAX);
    let left = if screen.x + 34.0 + CARD_WIDTH > window_width - 8.0 {
        screen.x - 34.0 - CARD_WIDTH
    } else {
        screen.x + 34.0
    };

    let node = &CONSTELLATIONS[view.constellation].nodes[view.node];
    let (status, status_color) = if skills.has(node.id) {
        ("Unlocked".to_string(), palette::tower())
    } else if !skills.node_available(node) {
        (
            "Requires a connected skill".to_string(),
            palette::ui_text().with_alpha(0.55),
        )
    } else if skills.points < node.cost {
        (
            format!("{} skill points — not enough", node.cost),
            palette::ui_text().with_alpha(0.55),
        )
    } else {
        (
            format!(
                "{} skill point{} — click to unlock",
                node.cost,
                if node.cost == 1 { "" } else { "s" }
            ),
            palette::money(),
        )
    };

    commands
        .spawn((
            NodeCard,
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
            GlobalZIndex(6),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new(node.name),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(palette::ui_text()),
            ));
            card.spawn((
                Text::new(node.blurb),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.7)),
            ));
            card.spawn((
                Text::new(status),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(status_color),
            ));
        });
}
