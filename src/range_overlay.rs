//! Range overlay: a translucent circle with an animated dashed border.
//!
//! Shown for the currently selected tower, and while hovering a tower option
//! in the radial build menu (previewing that kind's range from the spot).

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use crate::game_state::GameState;
use crate::level::BuildSpot;
use crate::palette;
use crate::radial_menu::RadialOption;
use crate::selection::Selection;
use crate::textures::CircleTexture;
use crate::tower::Tower;

const FILL_ALPHA: f32 = 0.08;
const DASH_ALPHA: f32 = 0.55;
const DASH_LENGTH: f32 = 10.0;
const DASH_GAP: f32 = 8.0;
const DASH_THICKNESS: f32 = 2.0;
/// How fast the dashed border travels around the circle, in radians/second.
const ROTATION_SPEED: f32 = 0.35;

/// Below towers (z 3) but above the path tiles and build spots (z 1).
const FILL_Z: f32 = 2.2;
const RING_Z: f32 = 2.3;

#[derive(Component)]
pub struct RangeOverlay;

/// Parent of the dash sprites; rotating it animates the border.
#[derive(Component)]
struct DashRing;

pub struct RangeOverlayPlugin;

impl Plugin for RangeOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (sync_overlay, rotate_dash_rings).run_if(in_state(GameState::Playing)),
        );
    }
}

fn sync_overlay(
    mut commands: Commands,
    mut current: Local<Option<(Vec2, f32)>>,
    selection: Res<Selection>,
    circle: Res<CircleTexture>,
    towers: Query<(&Tower, &Transform)>,
    options: Query<&RadialOption>,
    spots: Query<&Transform, With<BuildSpot>>,
    overlays: Query<Entity, With<RangeOverlay>>,
) {
    let target = match *selection {
        Selection::Tower(entity) => towers
            .get(entity)
            .ok()
            .map(|(tower, transform)| (transform.translation.truncate(), tower.range)),
        Selection::BuildSpot(entity) => options
            .iter()
            .find(|option| option.hovered)
            .zip(spots.get(entity).ok())
            .map(|(option, transform)| {
                (transform.translation.truncate(), option.kind.spec().range)
            }),
        Selection::None => None,
    };
    if target == *current {
        return;
    }
    *current = target;

    for overlay in &overlays {
        commands.entity(overlay).despawn();
    }
    let Some((center, range)) = target else {
        return;
    };
    // Rangeless towers (the Harvester) have nothing to preview.
    if range <= 0.0 {
        return;
    }

    commands.spawn((
        RangeOverlay,
        circle.sprite(palette::tower().with_alpha(FILL_ALPHA), range),
        Transform::from_translation(center.extend(FILL_Z)),
    ));

    let dash_count = ((TAU * range / (DASH_LENGTH + DASH_GAP)).floor() as usize).max(8);
    commands
        .spawn((
            RangeOverlay,
            DashRing,
            Transform::from_translation(center.extend(RING_Z)),
            Visibility::default(),
        ))
        .with_children(|ring| {
            for i in 0..dash_count {
                let angle = i as f32 * TAU / dash_count as f32;
                ring.spawn((
                    Sprite::from_color(
                        palette::tower().with_alpha(DASH_ALPHA),
                        Vec2::new(DASH_LENGTH, DASH_THICKNESS),
                    ),
                    Transform::from_translation((Vec2::from_angle(angle) * range).extend(0.0))
                        .with_rotation(Quat::from_rotation_z(angle + FRAC_PI_2)),
                ));
            }
        });
}

fn rotate_dash_rings(time: Res<Time>, mut rings: Query<&mut Transform, With<DashRing>>) {
    for mut transform in &mut rings {
        transform.rotate_z(ROTATION_SPEED * time.delta_secs());
    }
}
