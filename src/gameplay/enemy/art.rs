//! Flat two-tone creature detailing per enemy kind: a dark strip along the
//! bottom suggests form, the rest of the silhouette telegraphs the role
//! (dart = fast, studded armor = tough).

use bevy::prelude::*;

use crate::core::palette;
use crate::core::textures::CircleTexture;

use super::catalog::EnemyKind;

/// The (base, light, dark) body tones for one enemy kind. Common enemies
/// wear dusty coral; each level's native kinds carry their own accent —
/// icy frost blue for Frozen Reach's splitters, orchid magenta for the
/// Neon District's drones — so a mixed wave reads at a glance.
pub(super) fn tones(kind: EnemyKind) -> (Color, Color, Color) {
    match kind {
        EnemyKind::Shardling | EnemyKind::Shard => {
            (palette::frost(), palette::frost_light(), palette::frost_dark())
        }
        EnemyKind::Mote | EnemyKind::Phase => {
            (palette::drone(), palette::drone_light(), palette::drone_dark())
        }
        _ => (palette::enemy(), palette::enemy_light(), palette::enemy_dark()),
    }
}

/// One concentric durability ring. `depth` counts outward from the body
/// (1 = innermost layer); a ring is shed when its layer pops (see
/// `systems::shed_layer_rings`).
#[derive(Component)]
pub(super) struct LayerRing {
    pub depth: usize,
}

/// How much wider each successive ring sits beyond the body silhouette.
const RING_STEP: f32 = 0.22;

/// Spawns `count` nested rings behind the body, echoing the kind's
/// silhouette (disc for the round grunt, rotated rect for darts and
/// crystals, square for the heavies). Flat fills in the enemy light/dark
/// tones, alternating per depth so adjacent rings stay distinguishable.
pub(super) fn spawn_layer_rings(
    parent: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    kind: EnemyKind,
    size: f32,
    count: usize,
) {
    let (_, light, dark) = tones(kind);
    for depth in 1..=count {
        let grow = 1.0 + RING_STEP * depth as f32;
        let tone = if depth % 2 == 1 { light } else { dark };
        // Deeper rings sit farther back so each band peeks out beneath the
        // one inside it.
        let transform = Transform::from_xyz(0.0, 0.0, -0.1 - 0.01 * depth as f32);
        let sprite = match kind {
            EnemyKind::Basic | EnemyKind::Mote | EnemyKind::Shardling => {
                circle.sprite(tone, size / 2.0 * grow)
            }
            EnemyKind::Runner => {
                Sprite::from_color(tone, Vec2::new(size * 0.72, size * 1.28) * grow)
            }
            EnemyKind::Brute | EnemyKind::Boss => {
                Sprite::from_color(tone, Vec2::splat(size * grow))
            }
            EnemyKind::Shard | EnemyKind::Phase => {
                Sprite::from_color(tone, Vec2::new(size * 0.72, size) * grow)
            }
        };
        parent.spawn((LayerRing { depth }, sprite, transform));
    }
}

pub(super) fn spawn_enemy_detail(
    parent: &mut ChildSpawnerCommands,
    circle: &CircleTexture,
    kind: EnemyKind,
    size: f32,
) {
    match kind {
        EnemyKind::Basic => {
            // A round critter: ears and feet poke out from behind the body,
            // a pale belly sits low, and two wide-set eyes face forward.
            for x in [-1.0, 1.0] {
                parent.spawn((
                    circle.sprite(palette::enemy(), size * 0.14),
                    Transform::from_xyz(x * size * 0.3, size * 0.46, -0.01),
                ));
                parent.spawn((
                    circle.sprite(palette::enemy_dark(), size * 0.15),
                    Transform::from_xyz(x * size * 0.24, -size * 0.46, -0.01),
                ));
            }
            parent.spawn((
                circle.sprite(palette::enemy_light(), size * 0.24),
                Transform::from_xyz(0.0, -size * 0.18, 0.01),
            ));
            for x in [-1.0, 1.0] {
                parent.spawn((
                    circle.sprite(palette::enemy_light(), size * 0.12),
                    Transform::from_xyz(x * size * 0.19, size * 0.15, 0.02),
                ));
                parent.spawn((
                    circle.sprite(palette::enemy_dark(), size * 0.055),
                    Transform::from_xyz(x * size * 0.19, size * 0.15, 0.03),
                ));
            }
        }
        EnemyKind::Runner => {
            // A darting minnow: swept side fins and a tail point extend the
            // diamond body, with a pale belly streak and forward eyes. Local
            // +Y is the nose (the parent is pre-rotated 45°).
            for x in [-1.0, 1.0] {
                parent.spawn((
                    Sprite::from_color(palette::enemy_dark(), Vec2::splat(size * 0.38)),
                    Transform::from_xyz(x * size * 0.36, -size * 0.24, -0.01)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
                ));
            }
            parent.spawn((
                Sprite::from_color(palette::enemy_dark(), Vec2::splat(size * 0.36)),
                Transform::from_xyz(0.0, -size * 0.68, -0.01)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
            parent.spawn((
                Sprite::from_color(palette::enemy_light(), Vec2::new(size * 0.14, size * 0.5)),
                Transform::from_xyz(0.0, -size * 0.12, 0.01),
            ));
            for x in [-1.0, 1.0] {
                parent.spawn((
                    circle.sprite(palette::enemy_light(), size * 0.1),
                    Transform::from_xyz(x * size * 0.14, size * 0.34, 0.02),
                ));
                parent.spawn((
                    circle.sprite(palette::enemy_dark(), size * 0.05),
                    Transform::from_xyz(x * size * 0.14, size * 0.34, 0.03),
                ));
            }
        }
        EnemyKind::Brute => {
            // Second square rotated 45° turns the body into an octagonal star.
            parent.spawn((
                Sprite::from_color(palette::enemy(), Vec2::splat(size * 0.82)),
                Transform::from_xyz(0.0, 0.0, 0.005)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
            parent.spawn((
                Sprite::from_color(palette::enemy_dark(), Vec2::new(size, size * 0.25)),
                Transform::from_xyz(0.0, -size * 0.375, 0.01),
            ));
            // Armor plate with corner studs and a small pale core.
            parent.spawn((
                Sprite::from_color(palette::enemy_dark(), Vec2::splat(size * 0.62)),
                Transform::from_xyz(0.0, 0.0, 0.02),
            ));
            let stud = size * 0.19;
            let offset = size / 2.0 - stud / 2.0;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                parent.spawn((
                    Sprite::from_color(palette::enemy_dark(), Vec2::splat(stud)),
                    Transform::from_xyz(x * offset, y * offset, 0.03),
                ));
            }
            parent.spawn((
                Sprite::from_color(palette::enemy_light(), Vec2::splat(size * 0.28)),
                Transform::from_xyz(0.0, 0.0, 0.04),
            ));
        }
        EnemyKind::Shardling => {
            // A frost carrier: a round pack-beast hauling its two pups — the
            // very Shards it splits into — as pale ice diamonds riding its
            // back. Stubby feet and a pale belly ground it as a creature;
            // seeing the pups telegraphs the split before it happens.
            let (_, light, dark) = tones(kind);
            for x in [-1.0, 1.0] {
                parent.spawn((
                    circle.sprite(dark, size * 0.14),
                    Transform::from_xyz(x * size * 0.24, -size * 0.46, -0.01),
                ));
            }
            parent.spawn((
                circle.sprite(light, size * 0.22),
                Transform::from_xyz(0.0, -size * 0.17, 0.01),
            ));
            // The two pups ride its back: pale ice diamonds peeking over
            // the top of the body (drawn behind it, like the feet), so the
            // face stays clean and the crystals clearly sit ON the carrier.
            for (x, y, s) in [(-0.24, 0.42, 0.36), (0.27, 0.38, 0.30)] {
                parent.spawn((
                    Sprite::from_color(light, Vec2::splat(size * s)),
                    Transform::from_xyz(x * size, y * size, -0.01)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
                ));
            }
            // Forward eyes, like the basic grunt's.
            for x in [-1.0, 1.0] {
                parent.spawn((
                    circle.sprite(light, size * 0.1),
                    Transform::from_xyz(x * size * 0.18, size * 0.12, 0.02),
                ));
                parent.spawn((
                    circle.sprite(dark, size * 0.05),
                    Transform::from_xyz(x * size * 0.18, size * 0.12, 0.03),
                ));
            }
        }
        EnemyKind::Shard => {
            // A freed pup: the same pale diamond that rode the carrier's
            // back — a light inset facet with one dark eye. The parent is
            // pre-rotated 45°, so an axis-aligned child inset keeps the
            // diamond orientation; the eye offset is rotated back so it
            // sits "up" in world space.
            let (_, light, dark) = tones(kind);
            parent.spawn((
                Sprite::from_color(light, Vec2::new(size * 0.44, size * 0.6)),
                Transform::from_xyz(0.0, 0.0, 0.01),
            ));
            // World-up offset expressed in the rotated local frame.
            let eye = size * 0.09;
            parent.spawn((
                circle.sprite(dark, size * 0.07),
                Transform::from_xyz(eye, eye, 0.02),
            ));
        }
        EnemyKind::Mote => {
            // The smallest thing in the game: a single pale sensor dot. Any
            // more detail would smear at this size and swarm density.
            let (_, light, _) = tones(kind);
            parent.spawn((
                circle.sprite(light, size * 0.16),
                Transform::from_xyz(0.0, size * 0.1, 0.01),
            ));
        }
        EnemyKind::Phase => {
            // A hovering interceptor: pale seam down the long axis, dark
            // base, and one wide cyclops eye. Local axes pre-rotated 45°.
            let (_, light, dark) = tones(kind);
            parent.spawn((
                Sprite::from_color(light, Vec2::new(size * 0.16, size * 0.8)),
                Transform::from_xyz(0.0, 0.0, 0.01),
            ));
            parent.spawn((
                Sprite::from_color(dark, Vec2::new(size * 0.38, size * 0.2)),
                Transform::from_xyz(0.0, -size * 0.34, 0.02),
            ));
            parent.spawn((
                circle.sprite(light, size * 0.14),
                Transform::from_xyz(0.0, size * 0.28, 0.03),
            ));
            parent.spawn((
                circle.sprite(dark, size * 0.07),
                Transform::from_xyz(0.0, size * 0.28, 0.04),
            ));
        }
        EnemyKind::Boss => {
            // Octagonal-star body, then concentric armor: dark plate, light
            // diamond, dark eye, corner studs.
            parent.spawn((
                Sprite::from_color(palette::enemy(), Vec2::splat(size * 0.86)),
                Transform::from_xyz(0.0, 0.0, 0.005)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
            parent.spawn((
                Sprite::from_color(palette::enemy_dark(), Vec2::new(size, size * 0.23)),
                Transform::from_xyz(0.0, -size * 0.385, 0.01),
            ));
            parent.spawn((
                Sprite::from_color(palette::enemy_dark(), Vec2::splat(size * 0.68)),
                Transform::from_xyz(0.0, 0.0, 0.02),
            ));
            parent.spawn((
                Sprite::from_color(palette::enemy_light(), Vec2::splat(size * 0.4)),
                Transform::from_xyz(0.0, 0.0, 0.03)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
            parent.spawn((
                circle.sprite(palette::enemy_dark(), size * 0.13),
                Transform::from_xyz(0.0, 0.0, 0.04),
            ));
            let stud = size * 0.17;
            let offset = size / 2.0 - stud / 2.0;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                parent.spawn((
                    Sprite::from_color(palette::enemy_dark(), Vec2::splat(stud)),
                    Transform::from_xyz(x * offset, y * offset, 0.03),
                ));
            }
        }
    }
}
