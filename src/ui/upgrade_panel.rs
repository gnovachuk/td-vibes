//! The tower upgrade panel, floating next to the selected tower.
//!
//! The panel is rebuilt only when its *content* would differ: selection
//! changes, an upgrade is bought, or affordability flips a row's styling.
//! Money ticking up from coin pickups leaves it alone, so the node tree is
//! stable under the cursor. (The build picker for empty spots is the radial
//! menu — see `radial_menu.rs`.)

use bevy::prelude::*;

use crate::core::audio::{PlaySound, SoundKind};
use crate::core::game_state::GameState;
use crate::core::palette;
use crate::core::textures::CircleTexture;
use crate::gameplay::economy::Money;
use crate::gameplay::selection::Selection;
use crate::gameplay::tower::{self, PathStatus, Targeting, Tower, FREE_TIER, MAX_LEVEL, PATH_COUNT};
use crate::ui::icons::{self, Icon};
use crate::ui::widgets::Hoverable;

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

/// Cycles the selected tower's targeting priority.
#[derive(Component)]
struct TargetingButton;

/// The panel's one-line hint describing the hovered path's next level.
#[derive(Component)]
struct PathHint;

pub struct UpgradePanelPlugin;

impl Plugin for UpgradePanelPlugin {
    fn build(&self, app: &mut App) {
        // Purchases run before the rebuild so the panel reflects them same-frame.
        app.add_systems(
            Update,
            (
                handle_upgrade_buttons,
                handle_targeting_button,
                refresh_panel,
                update_path_hint,
            )
                .chain()
                .run_if(in_state(GameState::Playing)),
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

/// Cycles the selected tower's targeting priority on click. The panel picks
/// up the change on its next refresh (targeting is in the signature).
fn handle_targeting_button(
    buttons: Query<&Interaction, (Changed<Interaction>, With<TargetingButton>)>,
    selection: Res<Selection>,
    mut towers: Query<&mut Tower>,
) {
    if !buttons.iter().any(|i| *i == Interaction::Pressed) {
        return;
    }
    let Selection::Tower(entity) = *selection else {
        return;
    };
    if let Ok(mut tower) = towers.get_mut(entity) {
        tower.targeting = tower.targeting.next();
    }
}

/// Everything the panel's node tree depends on. The panel is torn down and
/// rebuilt only when this changes, not on every money tick.
#[derive(Clone, Copy, PartialEq)]
struct PanelSignature {
    tower: Entity,
    levels: [u32; PATH_COUNT],
    committed: Option<usize>,
    targeting: Targeting,
    /// Per-path "can afford the next level" — drives row colors.
    affordable: [bool; PATH_COUNT],
}

fn signature(entity: Entity, tower: &Tower, money: u32) -> PanelSignature {
    let mut affordable = [false; PATH_COUNT];
    for (index, slot) in affordable.iter_mut().enumerate().take(tower.kind.spec().paths.len()) {
        *slot = matches!(tower.path_status(index), PathStatus::Available(cost) if money >= cost);
    }
    PanelSignature {
        tower: entity,
        levels: tower.path_levels,
        committed: tower.committed,
        targeting: tower.targeting,
        affordable,
    }
}

fn refresh_panel(
    mut commands: Commands,
    selection: Res<Selection>,
    money: Res<Money>,
    mut last: Local<Option<PanelSignature>>,
    towers: Query<(&Tower, &Transform)>,
    old_panels: Query<Entity, With<Panel>>,
    window: Query<&Window>,
    camera: Query<(&Camera, &GlobalTransform)>,
) {
    let target = match *selection {
        Selection::Tower(entity) => towers
            .get(entity)
            .ok()
            .map(|(tower, transform)| (entity, tower, transform)),
        _ => None,
    };
    let sig = target.map(|(entity, tower, _)| signature(entity, tower, money.0));
    // Skip when nothing the panel shows has changed (the existence check
    // catches the panel being despawned externally, e.g. by a run teardown).
    let panel_exists = !old_panels.is_empty();
    if sig == *last && panel_exists == sig.is_some() {
        return;
    }
    *last = sig;

    for entity in &old_panels {
        commands.entity(entity).despawn();
    }
    let Some((_, tower, tower_transform)) = target else {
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
    } else if tower.kind == tower::TowerKind::Tesla {
        format!(
            "DMG {}{}   RATE {:.2}s\nJUMPS {} @ {:.0}%   REACH {:.0}",
            tower.damage,
            if tower.double_shot { " x2" } else { "" },
            tower.fire_interval,
            tower.jumps,
            tower.retention * 100.0,
            tower.chain_radius
        )
    } else if tower.kind == tower::TowerKind::Frost {
        format!(
            "SLOW {:.0}%   FREEZE {:.0}%\nRNG {:.0}   CONE {:.0}°",
            tower.slow * 100.0,
            tower.freeze_chance * 100.0,
            tower.range,
            tower.cone.to_degrees()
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
            // Targeting selector — which enemy this tower prefers. Harvesters
            // don't shoot, so they skip it.
            if tower.kind != tower::TowerKind::Harvester {
                spawn_targeting_row(panel, tower.targeting);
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
    if effect.jumps > 0 {
        parts.push(format!(
            "+{} chain jump{}",
            effect.jumps,
            if effect.jumps > 1 { "s" } else { "" }
        ));
    }
    if effect.retention >= 1.0 {
        parts.push("jumps keep full damage".to_string());
    } else if effect.retention > 0.0 {
        parts.push(format!(
            "+{}% chain power",
            (effect.retention * 100.0).round() as u32
        ));
    }
    if effect.chain_radius > 0.0 {
        parts.push(format!("+{:.0} jump range", effect.chain_radius));
    }
    if effect.slow > 0.0 {
        parts.push(format!("+{:.0}% slow", effect.slow * 100.0));
    }
    if effect.chill_linger > 0.0 {
        parts.push(format!("+{:.1}s chill linger", effect.chill_linger));
    }
    if effect.freeze_chance > 0.0 {
        parts.push(format!(
            "+{:.0}% freeze chance",
            effect.freeze_chance * 100.0
        ));
    }
    if effect.cone > 0.0 {
        parts.push(format!("+{:.0}° cone", effect.cone));
    }
    if effect.double_shot {
        if kind == tower::TowerKind::Tesla {
            parts.push("Twin bolts".to_string());
        } else {
            parts.push("Double Shot".to_string());
        }
    }
    parts.join(", ")
}

// --- Path rows -------------------------------------------------------------------
//
// Each path is a single icon-driven row, read left to right: the stat icon
// (what the path improves), ten level pips with a gap at the commit boundary,
// the capstone icon (where the path ends up), and the price. The only text
// is the price tag.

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
            icons::spawn_icon(left, icons::path_icon(tower.kind, index), foreground, background);
            icons::spawn_level_pips(left, MAX_LEVEL, FREE_TIER, level, foreground);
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
                    icons::spawn_icon(
                        right,
                        icons::capstone_icon(tower.kind, index),
                        foreground,
                        background,
                    );
                }
                PathStatus::Locked => icons::spawn_icon(right, Icon::Lock, foreground, background),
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

/// A single click-to-cycle row: "Target: <mode>". Cheap text, no icons —
/// the label already reads plainly.
fn spawn_targeting_row(panel: &mut ChildSpawnerCommands, targeting: Targeting) {
    panel
        .spawn((
            Button,
            TargetingButton,
            Hoverable,
            Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(9.0)),
                ..default()
            },
            BackgroundColor(palette::background()),
        ))
        .with_children(|row| {
            row.spawn((
                Text::new("Target"),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(palette::ui_text().with_alpha(0.7)),
            ));
            row.spawn((
                Text::new(targeting.label()),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(palette::ui_text()),
            ));
        });
}
