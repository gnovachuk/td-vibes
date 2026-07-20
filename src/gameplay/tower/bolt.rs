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

/// One flat piece of a lightning flash (segment or spark); fades and dies.
#[derive(Component)]
pub struct BoltFlash {
    timer: Timer,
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
