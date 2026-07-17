//! The tower upgrade panel, floating next to the selected tower.
//!
//! The panel is rebuilt whenever the selection or money changes, so button
//! labels, levels, and affordability are always current. (The build picker
//! for empty spots is the radial menu — see `radial_menu.rs`.)

use bevy::prelude::*;

use crate::economy::Money;
use crate::game_state::GameState;
use crate::palette;
use crate::selection::Selection;
use crate::tower::Tower;

const PANEL_WIDTH: f32 = 230.0;
/// Rough panel height used for clamping to the window edges.
const PANEL_HEIGHT: f32 = 210.0;
/// Gap between the tower and the panel.
const PANEL_GAP: f32 = 34.0;

#[derive(Component)]
pub struct Panel;

/// Buys one level of the upgrade at this index in the tower's spec.
#[derive(Component)]
struct UpgradeButton(usize);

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
            BackgroundColor(palette::TOWER),
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(palette::BACKGROUND),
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
                (handle_upgrade_buttons, refresh_panel)
                    .chain()
                    .run_if(in_state(GameState::Playing)),
                style_hovered_buttons,
            ),
        );
    }
}

fn handle_upgrade_buttons(
    buttons: Query<(&Interaction, &UpgradeButton), Changed<Interaction>>,
    selection: Res<Selection>,
    mut money: ResMut<Money>,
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
        let upgrade = &tower.kind.spec().upgrades[button.0];
        let level = tower.upgrade_levels[button.0] as usize;
        let Some(&cost) = upgrade.level_costs.get(level) else {
            continue; // Already maxed.
        };
        if money.0 < cost {
            continue;
        }
        money.0 -= cost;
        tower.apply_upgrade(button.0);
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
    let stats = format!(
        "DMG {}   RATE {:.2}s   RNG {:.0}",
        tower.damage, tower.fire_interval, tower.range
    );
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
            BackgroundColor(palette::PANEL),
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new(spec.name),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(palette::UI_TEXT),
            ));
            panel.spawn((
                Text::new(stats),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(palette::UI_TEXT.with_alpha(0.6)),
            ));
            for (index, upgrade) in spec.upgrades.iter().enumerate() {
                let level = tower.upgrade_levels[index] as usize;
                let max_level = upgrade.level_costs.len();
                let label = format!("{}  {}/{}", upgrade.name, level, max_level);
                match upgrade.level_costs.get(level) {
                    Some(&cost) => spawn_button(
                        panel,
                        UpgradeButton(index),
                        money >= cost,
                        label,
                        format!("$ {cost}"),
                    ),
                    None => spawn_button(panel, UpgradeButton(index), false, label, "MAX".into()),
                }
            }
        });
}

fn spawn_button<B: Bundle>(
    panel: &mut ChildSpawnerCommands,
    action: B,
    enabled: bool,
    label: String,
    price: String,
) {
    let (background, foreground) = if enabled {
        (palette::TOWER, palette::BACKGROUND)
    } else {
        (palette::GRID_LINE, palette::UI_TEXT.with_alpha(0.45))
    };
    let mut button = panel.spawn((
        Button,
        action,
        Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(background),
    ));
    if enabled {
        button.insert(Hoverable);
    }
    button.with_children(|row| {
        for text in [label, price] {
            row.spawn((
                Text::new(text),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(foreground),
            ));
        }
    });
}

fn style_hovered_buttons(
    mut buttons: Query<(&Interaction, &mut BackgroundColor), (Changed<Interaction>, With<Hoverable>)>,
) {
    for (interaction, mut background) in &mut buttons {
        background.0 = match interaction {
            Interaction::Hovered | Interaction::Pressed => palette::BUTTON_HOVER,
            Interaction::None => palette::TOWER,
        };
    }
}
