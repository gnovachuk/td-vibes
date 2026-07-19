//! The tower upgrade panel, floating next to the selected tower.
//!
//! The panel is rebuilt whenever the selection or money changes, so button
//! labels, levels, and affordability are always current. (The build picker
//! for empty spots is the radial menu — see `radial_menu.rs`.)

use bevy::prelude::*;

use crate::audio::{PlaySound, SoundKind};
use crate::economy::Money;
use crate::game_state::GameState;
use crate::palette;
use crate::selection::Selection;
use crate::textures::CircleTexture;
use crate::tower::{self, PathStatus, Tower, FREE_TIER, MAX_LEVEL};

const PANEL_WIDTH: f32 = 250.0;
/// Rough panel height used for clamping to the window edges.
const PANEL_HEIGHT: f32 = 230.0;
/// Gap between the tower and the panel.
const PANEL_GAP: f32 = 34.0;

#[derive(Component)]
pub struct Panel;

/// Buys one level of the upgrade path at this index in the tower's spec.
#[derive(Component)]
struct UpgradeButton(usize);

/// The panel's one-line hint describing the hovered path's next level.
#[derive(Component)]
struct PathHint;

/// Marks buttons that react to hover (i.e. currently affordable actions).
/// Also used by the menu and end-screen buttons, which share the flat button style.
#[derive(Component)]
pub struct Hoverable;

/// A flat teal button with a centered label, shared by the menus and end screens.
pub fn spawn_text_button<B: Bundle>(parent: &mut ChildSpawnerCommands, action: B, label: &str) {
    parent
        .spawn((
            Button,
            action,
            Hoverable,
            Node {
                padding: UiRect::axes(Val::Px(28.0), Val::Px(12.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(palette::tower()),
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(palette::background()),
            ));
        });
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        // Purchases run before the rebuild so the panel reflects them same-frame.
        // The hover styling runs in every state: it also serves the end screens.
        app.add_systems(
            Update,
            (
                (handle_upgrade_buttons, refresh_panel, update_path_hint)
                    .chain()
                    .run_if(in_state(GameState::Playing)),
                style_hovered_buttons,
            ),
        );
    }
}

fn handle_upgrade_buttons(
    mut commands: Commands,
    buttons: Query<(&Interaction, &UpgradeButton), Changed<Interaction>>,
    selection: Res<Selection>,
    circle: Res<CircleTexture>,
    mut money: ResMut<Money>,
    mut sounds: MessageWriter<PlaySound>,
    mut towers: Query<&mut Tower>,
) {
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let Selection::Tower(tower_entity) = *selection else {
            continue;
        };
        let Ok(mut tower) = towers.get_mut(tower_entity) else {
            continue;
        };
        let PathStatus::Available(cost) = tower.path_status(button.0) else {
            continue; // Maxed or locked by a committed path.
        };
        if money.0 < cost {
            continue;
        }
        money.0 -= cost;
        tower.apply_upgrade(button.0);
        // The tower's look tracks its upgrade state.
        tower::rebuild_art(&mut commands, &circle, tower_entity, &tower);
        sounds.write(PlaySound(SoundKind::Upgrade));
    }
}

fn refresh_panel(
    mut commands: Commands,
    selection: Res<Selection>,
    money: Res<Money>,
    towers: Query<(&Tower, &Transform)>,
    old_panels: Query<Entity, With<Panel>>,
    window: Query<&Window>,
    camera: Query<(&Camera, &GlobalTransform)>,
) {
    if !selection.is_changed() && !money.is_changed() {
        return;
    }
    for entity in &old_panels {
        commands.entity(entity).despawn();
    }
    let Selection::Tower(entity) = *selection else {
        return;
    };
    let Ok((tower, tower_transform)) = towers.get(entity) else {
        return;
    };
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };
    let Ok(screen) = camera.world_to_viewport(camera_transform, tower_transform.translation)
    else {
        return;
    };
    let (window_width, window_height) = window
        .single()
        .map(|w| (w.width(), w.height()))
        .unwrap_or((f32::MAX, f32::MAX));

    // Prefer the right side of the tower; flip to the left near the edge.
    let left = if screen.x + PANEL_GAP + PANEL_WIDTH > window_width - 8.0 {
        screen.x - PANEL_GAP - PANEL_WIDTH
    } else {
        screen.x + PANEL_GAP
    };
    let top = (screen.y - PANEL_HEIGHT / 2.0).clamp(8.0, window_height - PANEL_HEIGHT - 8.0);

    spawn_upgrade_panel(&mut commands, tower, money.0, Vec2::new(left, top));
}

fn spawn_upgrade_panel(commands: &mut Commands, tower: &Tower, money: u32, position: Vec2) {
    let spec = tower.kind.spec();
    // The harvester repurposes damage as coins-per-drop and has no range.
    let stats = if tower.kind == tower::TowerKind::Harvester {
        format!(
            "YIELD {} coins   EVERY {:.1}s",
            1 + tower.damage,
            tower.fire_interval
        )
    } else {
        format!(
            "DMG {}{}   RATE {:.2}s   RNG {:.0}",
            tower.damage,
            if tower.double_shot { " x2" } else { "" },
            tower.fire_interval,
            tower.range
        )
    };
    commands
        .spawn((
            Panel,
            // Gives the panel an `Interaction` so world clicks behind it are ignored.
            Interaction::default(),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(position.x),
                top: Val::Px(position.y),
                width: Val::Px(PANEL_WIDTH),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(14.0)),
                ..default()
            },
            BackgroundColor(palette::panel()),
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new(spec.name),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(palette::ui_text()),
            ));
            panel.spawn((
                Text::new(stats),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.6)),
            ));
            for index in 0..spec.paths.len() {
                spawn_path_button(panel, tower, index, money);
            }
            // One-line hint describing the hovered path's next level; fixed
            // height so the panel doesn't jump when it appears.
            panel.spawn((
                PathHint,
                Text::new(""),
                Node {
                    height: Val::Px(15.0),
                    ..default()
                },
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.7)),
            ));
            // Explain the commitment rule while it is still ahead.
            if tower.committed.is_none() {
                panel.spawn((
                    Text::new(format!("Level {} commits; others cap at {}.", FREE_TIER + 1, FREE_TIER)),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(palette::ui_text().with_alpha(0.5)),
                ));
            }
        });
}

/// Shows what the hovered path's next level grants (e.g. "Next: +1 damage"),
/// derived straight from the level's `UpgradeEffect`.
fn update_path_hint(
    selection: Res<Selection>,
    towers: Query<&Tower>,
    buttons: Query<(&Interaction, &UpgradeButton)>,
    mut hints: Query<&mut Text, With<PathHint>>,
) {
    let Ok(mut text) = hints.single_mut() else { return };
    let Selection::Tower(entity) = *selection else { return };
    let Ok(tower) = towers.get(entity) else { return };
    let hovered = buttons
        .iter()
        .find(|(i, _)| matches!(i, Interaction::Hovered | Interaction::Pressed))
        .map(|(_, button)| button.0);
    let value = match hovered {
        Some(index) => match tower.path_status(index) {
            PathStatus::Available(_) => {
                let level = tower.path_levels[index] as usize;
                let effect = &tower.kind.spec().paths[index].levels[level].effect;
                format!("Next: {}", effect_hint(tower.kind, effect))
            }
            PathStatus::Locked => "Capped — committed to another path".to_string(),
            PathStatus::Maxed => "Fully upgraded".to_string(),
        },
        None => String::new(),
    };
    if text.0 != value {
        text.0 = value;
    }
}

/// A brief, comma-joined summary of an upgrade effect. Harvester "damage"
/// reads as coins so the hint matches what the player actually gets.
fn effect_hint(kind: tower::TowerKind, effect: &tower::UpgradeEffect) -> String {
    let harvester = kind == tower::TowerKind::Harvester;
    let mut parts = Vec::new();
    if effect.damage > 0 {
        if harvester {
            parts.push(format!("+{} coins per drop", effect.damage));
        } else {
            parts.push(format!("+{} damage", effect.damage));
        }
    }
    if effect.interval_mult < 1.0 {
        parts.push(format!(
            "{}% faster",
            ((1.0 - effect.interval_mult) * 100.0).round() as u32
        ));
    }
    if effect.range > 0.0 {
        parts.push(format!("+{:.0} range", effect.range));
    }
    if effect.double_shot {
        parts.push("Double Shot".to_string());
    }
    parts.join(", ")
}

// --- Path rows and icons ---------------------------------------------------------
//
// Each path is a single icon-driven row, read left to right: the stat icon
// (what the path improves), ten level pips with a gap at the commit boundary,
// the capstone icon (where the path ends up), and the price. The only text
// is the price tag.

/// Flat icons built from plain UI nodes (squares + border-radius circles),
/// so they tint with the button and need no image assets.
#[derive(Clone, Copy)]
enum Icon {
    /// One heavy shell dot.
    Damage,
    /// One bullet pill.
    FireRate,
    /// A range ring.
    Range,
    /// A heavier shell: big dot with a hollow core.
    DamageCapstone,
    /// Double shot: two bullet pills.
    FireRateCapstone,
    /// Overwatch: range ring with a target dot.
    RangeCapstone,
    /// Padlock, for paths capped by committing elsewhere.
    Lock,
}

/// Paths are damage / fire rate / range for every tower kind.
fn path_icon(index: usize) -> Icon {
    [Icon::Damage, Icon::FireRate, Icon::Range][index]
}

fn capstone_icon(index: usize) -> Icon {
    [Icon::DamageCapstone, Icon::FireRateCapstone, Icon::RangeCapstone][index]
}

/// One upgrade path row: stat icon, level pips, capstone icon, price.
fn spawn_path_button(
    panel: &mut ChildSpawnerCommands,
    tower: &Tower,
    index: usize,
    money: u32,
) {
    let level = tower.path_levels[index];
    let status = tower.path_status(index);
    let (enabled, price) = match status {
        PathStatus::Available(cost) => (money >= cost, Some(format!("$ {cost}"))),
        PathStatus::Locked => (false, None),
        PathStatus::Maxed => (false, Some("MAX".to_string())),
    };
    let (background, foreground) = if enabled {
        (palette::tower(), palette::background())
    } else {
        (palette::grid_line(), palette::ui_text().with_alpha(0.45))
    };
    let mut button = panel.spawn((
        Button,
        UpgradeButton(index),
        Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(9.0)),
            ..default()
        },
        BackgroundColor(background),
    ));
    if enabled {
        button.insert(Hoverable);
    }
    button.with_children(|row| {
        row.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|left| {
            spawn_icon(left, path_icon(index), foreground, background);
            spawn_level_pips(left, level, foreground);
        });
        row.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|right| {
            match status {
                PathStatus::Available(_) => {
                    spawn_icon(right, capstone_icon(index), foreground, background);
                }
                PathStatus::Locked => spawn_icon(right, Icon::Lock, foreground, background),
                PathStatus::Maxed => {}
            }
            if let Some(price) = price {
                right.spawn((
                    Text::new(price),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(foreground),
                ));
            }
        });
    });
}

/// Ten level dots, filled up to the owned level, with a small gap after the
/// free tier to mark the commit boundary.
fn spawn_level_pips(parent: &mut ChildSpawnerCommands, level: u32, color: Color) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(3.0),
            ..default()
        })
        .with_children(|pips| {
            for i in 0..MAX_LEVEL {
                let filled = i < level;
                pips.spawn((
                    Node {
                        width: Val::Px(5.0),
                        height: Val::Px(5.0),
                        margin: UiRect::left(Val::Px(if i == FREE_TIER { 4.0 } else { 0.0 })),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(color.with_alpha(if filled { 1.0 } else { 0.25 })),
                ));
            }
        });
}

/// The fixed square every icon is drawn inside of.
const ICON_BOX: f32 = 16.0;

fn spawn_icon(parent: &mut ChildSpawnerCommands, icon: Icon, fg: Color, bg: Color) {
    let mut slot = parent.spawn(Node {
        width: Val::Px(ICON_BOX),
        height: Val::Px(ICON_BOX),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        column_gap: Val::Px(2.0),
        ..default()
    });
    let dot = |size: f32, color: Color| {
        (
            Node {
                width: Val::Px(size),
                height: Val::Px(size),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(color),
        )
    };
    let ring = |size: f32| {
        (
            Node {
                width: Val::Px(size),
                height: Val::Px(size),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::MAX,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BorderColor::all(fg),
        )
    };
    let pill = || {
        (
            Node {
                width: Val::Px(5.0),
                height: Val::Px(12.0),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(fg),
        )
    };
    match icon {
        Icon::Damage => {
            slot.with_children(|s| {
                s.spawn(dot(11.0, fg));
            });
        }
        Icon::DamageCapstone => {
            // Heavy shell: a bigger dot with a hollow (background-colored) core.
            slot.with_children(|s| {
                s.spawn(dot(14.0, fg)).with_children(|d| {
                    d.spawn((
                        Node {
                            width: Val::Px(6.0),
                            height: Val::Px(6.0),
                            margin: UiRect::AUTO,
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(bg),
                    ));
                });
            });
        }
        Icon::FireRate => {
            slot.with_children(|s| {
                s.spawn(pill());
            });
        }
        Icon::FireRateCapstone => {
            // Double shot: two bullets side by side.
            slot.with_children(|s| {
                s.spawn(pill());
                s.spawn(pill());
            });
        }
        Icon::Range => {
            slot.with_children(|s| {
                s.spawn(ring(13.0));
            });
        }
        Icon::RangeCapstone => {
            // Overwatch: the ring gains a target dot.
            slot.with_children(|s| {
                s.spawn(ring(15.0)).with_children(|r| {
                    r.spawn(dot(5.0, fg));
                });
            });
        }
        Icon::Lock => {
            // Shackle (hollow arch) over a solid body.
            slot.with_children(|s| {
                s.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|lock| {
                    lock.spawn((
                        Node {
                            width: Val::Px(8.0),
                            height: Val::Px(7.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::top(Val::Px(4.0)),
                            margin: UiRect::bottom(Val::Px(-2.0)),
                            ..default()
                        },
                        BorderColor::all(fg),
                    ));
                    lock.spawn((
                        Node {
                            width: Val::Px(11.0),
                            height: Val::Px(8.0),
                            border_radius: BorderRadius::all(Val::Px(1.5)),
                            ..default()
                        },
                        BackgroundColor(fg),
                    ));
                });
            });
        }
    }
}

fn style_hovered_buttons(
    mut buttons: Query<(&Interaction, &mut BackgroundColor), (Changed<Interaction>, With<Hoverable>)>,
) {
    for (interaction, mut background) in &mut buttons {
        background.0 = match interaction {
            Interaction::Hovered | Interaction::Pressed => palette::button_hover(),
            Interaction::None => palette::tower(),
        };
    }
}
