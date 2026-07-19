//! The Skyrim-style skill screen: one constellation per tower plus the
//! General one, laid out on a horizontal strip of world-space pages that
//! snap-scrolls one constellation at a time (wheel, arrow keys, or the side
//! arrows). Nodes are flat circles joined by thin lines; hovering shows an
//! info card, clicking buys.
//!
//! This screen is the hub between runs: victories land here, and Play (or
//! Space) continues to the level select.

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use crate::audio::{PlaySound, SoundKind};
use crate::cursor::CursorWorldPos;
use crate::game_state::GameState;
use crate::palette;
use crate::skills::{Skills, CONSTELLATIONS};
use crate::textures::CircleTexture;
use crate::ui;

/// World-unit gap between constellation centers; wider than the camera's
/// guaranteed 1280 view so neighboring pages stay offscreen.
const PAGE_SPACING: f32 = 1500.0;
const NODE_RADIUS: f32 = 16.0;
const LOCKED_RADIUS: f32 = 11.0;
const EDGE_THICKNESS: f32 = 3.0;
const HOVER_SCALE: f32 = 1.2;
/// Exponential smoothing rates.
const SCROLL_ANIM_SPEED: f32 = 9.0;
const HOVER_ANIM_SPEED: f32 = 14.0;

/// Which constellation the strip is snapped (or snapping) to. Persists
/// across visits so the screen reopens where the player left it.
#[derive(Resource, Default)]
struct Page(usize);

/// Root of the world-space strip; children are the constellation pages.
#[derive(Component)]
struct TreeRoot;

#[derive(Component)]
struct NodeView {
    constellation: usize,
    node: usize,
    hovered: bool,
}

/// Root of the UI overlay (points, arrows, dots, play button).
#[derive(Component)]
struct SkillUi;

#[derive(Component)]
struct PageDot(usize);

/// Steps the page by the contained delta.
#[derive(Component)]
struct ArrowButton(i32);

#[derive(Component)]
struct PlayButton;

#[derive(Component)]
struct PointsNumber;

#[derive(Component)]
struct NodeCard;

pub struct SkillScreenPlugin;

impl Plugin for SkillScreenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Page>()
            .add_systems(OnEnter(GameState::Skills), spawn_screen)
            .add_systems(OnExit(GameState::Skills), despawn_screen)
            .add_systems(
                Update,
                (
                    scroll_input,
                    animate_scroll,
                    hover_nodes,
                    buy_nodes,
                    sync_node_card,
                    update_points_label,
                    update_page_dots,
                    handle_play,
                    handle_escape,
                )
                    .chain()
                    .run_if(in_state(GameState::Skills)),
            );
    }
}

// --- Spawning ------------------------------------------------------------------

fn spawn_screen(
    mut commands: Commands,
    circle: Res<CircleTexture>,
    skills: Res<Skills>,
    page: Res<Page>,
) {
    spawn_tree(
        &mut commands,
        &circle,
        &skills,
        -(page.0 as f32) * PAGE_SPACING,
    );
    spawn_ui(&mut commands, &skills, page.0);
}

/// Everything the screen spawns: the world-space strip, the UI overlay, and
/// any open info card.
type ScreenEntity = Or<(With<TreeRoot>, With<SkillUi>, With<NodeCard>)>;

fn despawn_screen(mut commands: Commands, roots: Query<Entity, ScreenEntity>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

/// Builds the whole world-space strip at the given x offset. Also used to
/// rebuild after a purchase, so every node/edge state is freshly derived.
fn spawn_tree(commands: &mut Commands, circle: &CircleTexture, skills: &Skills, x: f32) {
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
    constellation: &'static crate::skills::Constellation,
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

fn spawn_ui(commands: &mut Commands, skills: &Skills, page: usize) {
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
                        ui::Hoverable,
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
                    ui::spawn_text_button(cluster, PlayButton, "Play");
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

// --- Scrolling -------------------------------------------------------------------

fn scroll_input(
    mut wheel: MessageReader<MouseWheel>,
    keys: Res<ButtonInput<KeyCode>>,
    arrows: Query<(&Interaction, &ArrowButton), Changed<Interaction>>,
    mut page: ResMut<Page>,
    mut accumulated: Local<f32>,
) {
    let mut delta = 0i32;
    for event in wheel.read() {
        *accumulated += match event.unit {
            MouseScrollUnit::Line => event.y + event.x,
            MouseScrollUnit::Pixel => (event.y + event.x) / 80.0,
        };
    }
    // Scrolling down/right advances, up/left goes back.
    while *accumulated >= 1.0 {
        delta -= 1;
        *accumulated -= 1.0;
    }
    while *accumulated <= -1.0 {
        delta += 1;
        *accumulated += 1.0;
    }
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD) {
        delta += 1;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA) {
        delta -= 1;
    }
    for (interaction, arrow) in &arrows {
        if *interaction == Interaction::Pressed {
            delta += arrow.0;
        }
    }
    if delta != 0 {
        page.0 = (page.0 as i32 + delta).clamp(0, CONSTELLATIONS.len() as i32 - 1) as usize;
    }
}

fn animate_scroll(
    time: Res<Time>,
    page: Res<Page>,
    mut roots: Query<&mut Transform, With<TreeRoot>>,
) {
    let target = -(page.0 as f32) * PAGE_SPACING;
    let blend = 1.0 - (-SCROLL_ANIM_SPEED * time.delta_secs()).exp();
    for mut transform in &mut roots {
        transform.translation.x += (target - transform.translation.x) * blend;
    }
}

fn update_page_dots(page: Res<Page>, mut dots: Query<(&PageDot, &mut BackgroundColor)>) {
    if !page.is_changed() {
        return;
    }
    for (dot, mut background) in &mut dots {
        background.0 = dot_color(dot.0 == page.0);
    }
}

// --- Nodes: hover, card, buying ----------------------------------------------------

fn hover_nodes(
    time: Res<Time>,
    cursor: Res<CursorWorldPos>,
    mut nodes: Query<(&mut NodeView, &GlobalTransform, &mut Transform)>,
) {
    let blend = 1.0 - (-HOVER_ANIM_SPEED * time.delta_secs()).exp();
    for (mut view, global_transform, mut transform) in &mut nodes {
        view.hovered = cursor.0.is_some_and(|cursor| {
            cursor.distance(global_transform.translation().truncate()) <= NODE_RADIUS + 5.0
        });
        let target = if view.hovered { HOVER_SCALE } else { 1.0 };
        let scale = transform.scale.x + (target - transform.scale.x) * blend;
        transform.scale = Vec3::splat(scale);
    }
}

fn buy_nodes(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    circle: Res<CircleTexture>,
    mut skills: ResMut<Skills>,
    mut sounds: MessageWriter<PlaySound>,
    roots: Query<(Entity, &Transform), With<TreeRoot>>,
    nodes: Query<&NodeView>,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(view) = nodes.iter().find(|view| view.hovered) else {
        return;
    };
    let node = &CONSTELLATIONS[view.constellation].nodes[view.node];
    if !skills.node_available(node) || skills.points < node.cost {
        return;
    }
    skills.points -= node.cost;
    skills.unlocked.insert(node.id.to_string());
    sounds.write(PlaySound(SoundKind::Upgrade));

    // Rebuild the strip in place so every node, edge, and price restyles.
    for (entity, transform) in &roots {
        commands.entity(entity).despawn();
        spawn_tree(&mut commands, &circle, &skills, transform.translation.x);
    }
}

/// Shows an info card next to the hovered node, and removes it on unhover.
fn sync_node_card(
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

fn update_points_label(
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

// --- Leaving the screen ------------------------------------------------------------

fn handle_play(
    buttons: Query<&Interaction, (Changed<Interaction>, With<PlayButton>)>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::Space)
        || buttons.iter().any(|i| *i == Interaction::Pressed)
    {
        next_state.set(GameState::LevelSelect);
    }
}

fn handle_escape(
    keys: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next_state.set(GameState::MainMenu);
    }
}
