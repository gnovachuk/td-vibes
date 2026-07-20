//! Soft drop shadows under the board's actors — towers, enemies, and the
//! nexus — cast down-right as if lit from the top-left. Each shadow is one
//! feathered dark blob (see `core::textures::ShadowTexture`) parented to its
//! caster, so pieces read as sitting *on* the board instead of painted flat.

use bevy::prelude::*;

use crate::core::textures::ShadowTexture;
use crate::gameplay::enemy::Enemy;
use crate::gameplay::nexus::Nexus;
use crate::gameplay::tower::Tower;

/// Where a shadow falls relative to its caster, as a fraction of the
/// caster's footprint: light from the top-left, shadow down-right.
const LIGHT_OFFSET: Vec2 = Vec2::new(0.10, -0.13);
/// Peak darkness at the shadow's center (feathers to zero at the rim).
const SHADOW_ALPHA: f32 = 0.20;
/// Shadow diameter relative to the caster's footprint.
const SPREAD: f32 = 1.3;
/// Approximate footprint of every tower body (see `tower::art::base_size`).
const TOWER_FOOTPRINT: f32 = 30.0;
const NEXUS_FOOTPRINT: f32 = 38.0;

/// Marks shadow blobs so other systems (e.g. the Phase drone's blink, which
/// re-tints every child sprite) can leave them alone.
#[derive(Component)]
pub struct Shadow;

pub struct ShadowsPlugin;

impl Plugin for ShadowsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (attach_to_spawns, restore_tower_shadows));
    }
}

/// The shadow blob bundle for a caster with the given footprint and (static)
/// spawn rotation. The offset is counter-rotated so the light direction stays
/// consistent even for bodies that stand rotated (runner darts, shards).
fn shadow(
    shadows: &ShadowTexture,
    footprint: f32,
    rotation: Quat,
) -> (Shadow, Sprite, Transform) {
    let offset = rotation.inverse() * (LIGHT_OFFSET * footprint).extend(0.0);
    (
        Shadow,
        shadows.sprite(Color::BLACK.with_alpha(SHADOW_ALPHA), footprint * SPREAD),
        // Below the caster's body and detail layers, above the ground.
        Transform::from_translation(offset.with_z(-0.5)),
    )
}

/// Gives every freshly spawned enemy and nexus its shadow child.
fn attach_to_spawns(
    mut commands: Commands,
    shadows: Res<ShadowTexture>,
    enemies: Query<(Entity, &Enemy, &Transform), Added<Enemy>>,
    nexus: Query<Entity, Added<Nexus>>,
) {
    for (entity, enemy, transform) in &enemies {
        let blob = shadow(&shadows, enemy.kind.spec().size, transform.rotation);
        commands.entity(entity).with_child(blob);
    }
    for entity in &nexus {
        let blob = shadow(&shadows, NEXUS_FOOTPRINT, Quat::IDENTITY);
        commands.entity(entity).with_child(blob);
    }
}

/// Keeps every tower shadowed. Towers can't use `Added` alone: each upgrade
/// purchase rebuilds the tower's art by despawning *all* children
/// (`tower::rebuild_art`), shadow included, so this instead re-adds the blob
/// to any tower found without one.
fn restore_tower_shadows(
    mut commands: Commands,
    shadow_texture: Res<ShadowTexture>,
    towers: Query<(Entity, Option<&Children>), With<Tower>>,
    shadows: Query<(), With<Shadow>>,
) {
    for (entity, children) in &towers {
        let has_shadow = children
            .is_some_and(|children| children.iter().any(|child| shadows.contains(child)));
        if !has_shadow {
            let blob = shadow(&shadow_texture, TOWER_FOOTPRINT, Quat::IDENTITY);
            commands.entity(entity).with_child(blob);
        }
    }
}
