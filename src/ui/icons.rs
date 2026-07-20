//! Flat icons built from plain UI nodes (squares + border-radius circles),
//! so they tint with their button and need no image assets. Used by the
//! upgrade panel's path rows.

use bevy::prelude::*;

use crate::gameplay::tower::TowerKind;

/// The icon vocabulary of the upgrade panel.
#[derive(Clone, Copy)]
pub enum Icon {
    /// One heavy shell dot.
    Damage,
    /// One bullet pill.
    FireRate,
    /// A range ring.
    Range,
    /// Chain jumps: three linked dots stepping down in size.
    Chain,
    /// A heavier shell: big dot with a hollow core.
    DamageCapstone,
    /// Double shot: two bullet pills.
    FireRateCapstone,
    /// Overwatch: range ring with a target dot.
    RangeCapstone,
    /// Superconductor: the linked dots all at full size.
    ChainCapstone,
    /// Chill: three wind lines streaming sideways.
    Chill,
    /// Absolute Zero: the wind lines all at full length.
    ChillCapstone,
    /// Freeze: a snowflake reduced to a center dot and four points.
    Freeze,
    /// Glacier's Grasp: the snowflake with a heavy core.
    FreezeCapstone,
    /// Padlock, for paths capped by committing elsewhere.
    Lock,
}

/// The stat icon for a tower's upgrade path. Most kinds run damage / fire
/// rate / range; the Tesla Coil runs damage / chains / fire rate; the Frost
/// Spire runs chill / deep freeze / gale.
pub fn path_icon(kind: TowerKind, index: usize) -> Icon {
    match kind {
        TowerKind::Tesla => [Icon::Damage, Icon::Chain, Icon::FireRate][index],
        TowerKind::Frost => [Icon::Chill, Icon::Freeze, Icon::Range][index],
        _ => [Icon::Damage, Icon::FireRate, Icon::Range][index],
    }
}

pub fn capstone_icon(kind: TowerKind, index: usize) -> Icon {
    match kind {
        TowerKind::Tesla => {
            [Icon::DamageCapstone, Icon::ChainCapstone, Icon::FireRateCapstone][index]
        }
        TowerKind::Frost => [Icon::ChillCapstone, Icon::FreezeCapstone, Icon::RangeCapstone][index],
        _ => [Icon::DamageCapstone, Icon::FireRateCapstone, Icon::RangeCapstone][index],
    }
}

/// Ten level dots, filled up to the owned level, with a small gap after
/// `free_tier` to mark the commit boundary.
pub fn spawn_level_pips(
    parent: &mut ChildSpawnerCommands,
    max_level: u32,
    free_tier: u32,
    level: u32,
    color: Color,
) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(3.0),
            ..default()
        })
        .with_children(|pips| {
            for i in 0..max_level {
                let filled = i < level;
                pips.spawn((
                    Node {
                        width: Val::Px(5.0),
                        height: Val::Px(5.0),
                        margin: UiRect::left(Val::Px(if i == free_tier { 4.0 } else { 0.0 })),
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

pub fn spawn_icon(parent: &mut ChildSpawnerCommands, icon: Icon, fg: Color, bg: Color) {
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
        Icon::Chain => {
            // A bolt hopping away: dots shrinking with each jump.
            slot.with_children(|s| {
                for size in [5.5, 4.0, 2.5] {
                    s.spawn(dot(size, fg));
                }
            });
        }
        Icon::ChainCapstone => {
            // Superconductor: no falloff, every hop at full strength.
            slot.with_children(|s| {
                for _ in 0..3 {
                    s.spawn(dot(4.0, fg));
                }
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
        Icon::Chill | Icon::ChillCapstone => {
            // Wind: stacked gust lines. The capstone blows every line long.
            let widths = if matches!(icon, Icon::ChillCapstone) {
                [13.0, 13.0, 13.0]
            } else {
                [13.0, 8.0, 11.0]
            };
            slot.with_children(|s| {
                s.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    row_gap: Val::Px(2.0),
                    ..default()
                })
                .with_children(|lines| {
                    for width in widths {
                        lines.spawn((
                            Node {
                                width: Val::Px(width),
                                height: Val::Px(2.5),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(fg),
                        ));
                    }
                });
            });
        }
        Icon::Freeze | Icon::FreezeCapstone => {
            // A minimal snowflake: center dot with four points. The capstone
            // carries a heavier core.
            let core = if matches!(icon, Icon::FreezeCapstone) { 7.0 } else { 5.0 };
            slot.with_children(|s| {
                s.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(1.5),
                    ..default()
                })
                .with_children(|flake| {
                    flake.spawn(dot(3.0, fg));
                    flake
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(1.5),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(dot(3.0, fg));
                            row.spawn(dot(core, fg));
                            row.spawn(dot(3.0, fg));
                        });
                    flake.spawn(dot(3.0, fg));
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
