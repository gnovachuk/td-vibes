//! The Tesla Coil's lightning: a jagged flash drawn one hop at a time as the
//! chain walks from enemy to enemy (see `combat::advance_chains`). Each hop is
//! subdivided into short segments with perpendicular jitter so the line
//! crackles; a small spark circle marks every struck enemy. Flat bolt-colored
//! sprites only — no glow, no gradients — fading out over a tenth of a second.

use bevy::prelude::*;

use crate::core::palette;
use crate::core::textures::CircleTexture;
use crate::gameplay::level::LevelEntity;

const FLASH_DURATION: f32 = 0.16;
const START_ALPHA: f32 = 0.9;
/// Bolts render brighter than 1.0 so the camera's bloom halos them — the
/// one element that genuinely *glows*. The core clips toward white, reading
/// as a real flash.
const HDR_BOOST: f32 = 2.2;
/// Segment length the jitter subdivision aims for.
const SEGMENT_LENGTH: f32 = 13.0;
/// Above enemies (z 4) and projectiles (z 5), below the coin-strike blast.
const BOLT_Z: f32 = 6.0;

/// How long a muzzle flash lingers — a quick spark, snappier than a bolt.
const MUZZLE_DURATION: f32 = 0.10;
/// Above enemies and projectiles, alongside the bolts.
const MUZZLE_Z: f32 = 6.0;

/// One flat piece of a lightning flash (segment or spark); fades and dies.
/// Also reused by the muzzle flash below — both just fade their alpha out.
#[derive(Component)]
pub struct BoltFlash {
    timer: Timer,
}

/// A big, bright-yellow burst at a firing tower's barrel mouth: a wide gold
/// glow, a gold flare cone punching along the shot, and a white-hot core.
/// Rendered well past 1.0 so the camera's bloom flares it, then fades in a snap
/// via [`animate_bolts`]. Deliberately larger and gold — not white — so it
/// never reads as one of the tower's own bullets. `at` is the muzzle position
/// and `dir` the (unit) firing direction.
pub fn spawn_muzzle_flash(commands: &mut Commands, circle: &CircleTexture, at: Vec2, dir: Vec2) {
    // Saturated gold for the flare, white-hot for the core (both HDR).
    let gold = Color::from(LinearRgba::rgb(4.2, 2.7, 0.5));
    let white = Color::from(LinearRgba::rgb(4.0, 3.8, 3.0));
    let angle = dir.y.atan2(dir.x);
    let flash = || BoltFlash {
        timer: Timer::from_seconds(MUZZLE_DURATION, TimerMode::Once),
    };

    // Wide gold glow blooming at the mouth.
    commands.spawn((
        flash(),
        LevelEntity,
        circle.sprite(gold, 10.0),
        Transform::from_translation(at.extend(MUZZLE_Z)),
    ));
    // Gold flare cone driving forward along the shot.
    commands.spawn((
        flash(),
        LevelEntity,
        Sprite::from_color(gold, Vec2::new(28.0, 11.0)),
        Transform::from_translation((at + dir * 10.0).extend(MUZZLE_Z + 0.01))
            .with_rotation(Quat::from_rotation_z(angle)),
    ));
    // White-hot core at the mouth.
    commands.spawn((
        flash(),
        LevelEntity,
        circle.sprite(white, 5.5),
        Transform::from_translation(at.extend(MUZZLE_Z + 0.02)),
    ));
}

fn flash() -> BoltFlash {
    BoltFlash {
        timer: Timer::from_seconds(FLASH_DURATION, TimerMode::Once),
    }
}

/// Tiny deterministic hash for jitter, so bolts need no RNG state.
fn jitter(seed: f32, i: usize) -> f32 {
    let x = (seed * 12.9898 + i as f32 * 78.233).sin() * 43758.545;
    x.fract() * 2.0 - 1.0
}

/// Spawns one hop of the chain: a jagged bolt from `from` to `to` plus a
/// spark at the struck enemy. `hop` is the hop's index down the chain (0 =
/// tower to first target); later hops draw thinner and dimmer so the falloff
/// is readable at a glance.
pub fn spawn_bolt_hop(
    commands: &mut Commands,
    circle: &CircleTexture,
    from: Vec2,
    to: Vec2,
    hop: usize,
    seed: f32,
) {
    let color = Color::from(palette::bolt().to_linear() * HDR_BOOST).with_alpha(START_ALPHA);
    let length = from.distance(to);
    let segments = ((length / SEGMENT_LENGTH).ceil() as usize).max(3);
    let normal = (to - from).normalize_or(Vec2::X).perp();
    let thickness = (2.6 - hop as f32 * 0.35).max(1.2);

    // Jittered points along the hop; endpoints stay pinned.
    let mut previous = from;
    for i in 1..=segments {
        let t = i as f32 / segments as f32;
        let pinned = i == segments;
        let offset = if pinned {
            0.0
        } else {
            jitter(seed + hop as f32 * 3.7, i) * 5.5
        };
        let point = from.lerp(to, t) + normal * offset;
        let mid = (previous + point) / 2.0;
        let delta = point - previous;
        commands.spawn((
            flash(),
            LevelEntity,
            Sprite::from_color(color, Vec2::new(delta.length() + 1.0, thickness)),
            Transform::from_translation(mid.extend(BOLT_Z))
                .with_rotation(Quat::from_rotation_z(delta.y.atan2(delta.x))),
        ));
        previous = point;
    }
    // Spark at the struck enemy.
    commands.spawn((
        flash(),
        LevelEntity,
        circle.sprite(color, 3.5 - hop as f32 * 0.4),
        Transform::from_translation(to.extend(BOLT_Z + 0.01)),
    ));
}

pub(super) fn animate_bolts(
    mut commands: Commands,
    time: Res<Time>,
    mut flashes: Query<(Entity, &mut BoltFlash, &mut Sprite)>,
) {
    for (entity, mut flash, mut sprite) in &mut flashes {
        if flash.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        let t = flash.timer.fraction();
        sprite.color = sprite.color.with_alpha(START_ALPHA * (1.0 - t));
    }
}
