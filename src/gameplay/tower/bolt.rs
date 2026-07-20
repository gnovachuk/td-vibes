//! The Tesla Coil's lightning and the towers' muzzle flashes.
//!
//! Lightning is drawn one hop at a time as the chain walks from enemy to enemy
//! (see `combat::advance_chains`): each hop is subdivided into short jittered
//! segments so the line crackles, with a spark at every struck enemy. The whole
//! flash flares hot for most of a second, then cools and fades to purple so the
//! camera bloom keeps haloing it as it dies. Muzzle flashes are a spikey gold
//! cartoon starburst at the barrel mouth. All of it is flat sprites driven by
//! [`BoltFlash`], which lerps each piece from a bright start color to an end
//! color while fading its alpha.

use bevy::color::Mix;
use bevy::prelude::*;

use crate::core::textures::CircleTexture;
use crate::gameplay::level::LevelEntity;

/// Segment length the jitter subdivision aims for.
const SEGMENT_LENGTH: f32 = 13.0;
/// Above enemies (z 4) and projectiles (z 5), below the coin-strike blast.
const BOLT_Z: f32 = 6.0;
/// Lightning lingers for most of a second: it flares hot, then cools to purple.
const BOLT_DURATION: f32 = 0.85;
const BOLT_START_ALPHA: f32 = 1.0;
/// Hot, near-white violet at the strike — well past 1.0 so the bloom blows it
/// out into a glow.
const BOLT_HOT: LinearRgba = LinearRgba {
    red: 3.2,
    green: 2.4,
    blue: 4.8,
    alpha: 1.0,
};
/// The cooled purple it fades away as (still HDR, so the fading tail glows).
const BOLT_COOL: LinearRgba = LinearRgba {
    red: 1.4,
    green: 0.18,
    blue: 2.6,
    alpha: 1.0,
};

/// How long a muzzle flash lingers — a quick spark, snappier than a bolt.
const MUZZLE_DURATION: f32 = 0.10;
/// Above enemies and projectiles, alongside the bolts.
const MUZZLE_Z: f32 = 6.0;
/// Saturated gold muzzle spikes and white-hot core (both HDR for the bloom).
const MUZZLE_GOLD: LinearRgba = LinearRgba {
    red: 4.8,
    green: 3.0,
    blue: 0.5,
    alpha: 1.0,
};
const MUZZLE_WHITE: LinearRgba = LinearRgba {
    red: 4.6,
    green: 4.1,
    blue: 2.6,
    alpha: 1.0,
};

/// One flat piece of a lightning flash or muzzle burst. Each frame it lerps
/// from `start` to `end` in HDR linear space while fading its alpha to zero,
/// then despawns (see [`animate_bolts`]).
#[derive(Component)]
pub struct BoltFlash {
    timer: Timer,
    start: LinearRgba,
    end: LinearRgba,
    start_alpha: f32,
}

impl BoltFlash {
    fn new(duration: f32, start: LinearRgba, end: LinearRgba, start_alpha: f32) -> Self {
        Self {
            timer: Timer::from_seconds(duration, TimerMode::Once),
            start,
            end,
            start_alpha,
        }
    }
}

/// A spikey gold starburst at a firing tower's barrel mouth: alternating long
/// and short gold spikes radiating out (biased forward along the shot), a gold
/// diamond, and a white-hot core. Cartoon-flash shaped and rendered well past
/// 1.0 so the bloom flares it — deliberately gold and big so it never reads as
/// one of the tower's own bullets. `at` is the muzzle, `dir` the (unit) firing
/// direction.
pub fn spawn_muzzle_flash(commands: &mut Commands, circle: &CircleTexture, at: Vec2, dir: Vec2) {
    let gold = Color::from(MUZZLE_GOLD);
    let base = dir.y.atan2(dir.x);
    const SPIKES: usize = 8;
    for i in 0..SPIKES {
        let angle = base + i as f32 / SPIKES as f32 * std::f32::consts::TAU;
        // Forward-facing spikes reach further, so the burst leans down the shot.
        let forward = (angle - base).cos().max(0.0);
        let long = i % 2 == 0;
        let len = if long { 22.0 } else { 12.0 } * (0.65 + 0.7 * forward);
        let width = if long { 4.5 } else { 2.6 };
        let mid = at + Vec2::from_angle(angle) * (len * 0.5);
        commands.spawn((
            BoltFlash::new(MUZZLE_DURATION, MUZZLE_GOLD, MUZZLE_GOLD, 0.95),
            LevelEntity,
            Sprite::from_color(gold, Vec2::new(len, width)),
            Transform::from_translation(mid.extend(MUZZLE_Z))
                .with_rotation(Quat::from_rotation_z(angle)),
        ));
    }
    // Gold diamond seat.
    commands.spawn((
        BoltFlash::new(MUZZLE_DURATION, MUZZLE_GOLD, MUZZLE_GOLD, 0.95),
        LevelEntity,
        Sprite::from_color(gold, Vec2::splat(9.0)),
        Transform::from_translation(at.extend(MUZZLE_Z + 0.01))
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
    ));
    // White-hot core.
    commands.spawn((
        BoltFlash::new(MUZZLE_DURATION, MUZZLE_WHITE, MUZZLE_WHITE, 1.0),
        LevelEntity,
        circle.sprite(Color::from(MUZZLE_WHITE), 6.0),
        Transform::from_translation(at.extend(MUZZLE_Z + 0.02)),
    ));
}

/// Tiny deterministic hash for jitter, so bolts need no RNG state.
fn jitter(seed: f32, i: usize) -> f32 {
    let x = (seed * 12.9898 + i as f32 * 78.233).sin() * 43758.545;
    x.fract() * 2.0 - 1.0
}

/// Spawns one hop of the chain: a jagged bolt from `from` to `to` plus a spark
/// at the struck enemy. `hop` is the hop's index down the chain (0 = tower to
/// first target); later hops draw thinner and a touch dimmer so the falloff is
/// readable at a glance.
pub fn spawn_bolt_hop(
    commands: &mut Commands,
    circle: &CircleTexture,
    from: Vec2,
    to: Vec2,
    hop: usize,
    seed: f32,
) {
    // Later hops start a little dimmer, keeping the same hot→purple journey.
    let dim = (1.0 - hop as f32 * 0.12).max(0.5);
    let hot = BOLT_HOT * dim;
    let start_color = Color::from(hot).with_alpha(BOLT_START_ALPHA);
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
            BoltFlash::new(BOLT_DURATION, hot, BOLT_COOL, BOLT_START_ALPHA),
            LevelEntity,
            Sprite::from_color(start_color, Vec2::new(delta.length() + 1.0, thickness)),
            Transform::from_translation(mid.extend(BOLT_Z))
                .with_rotation(Quat::from_rotation_z(delta.y.atan2(delta.x))),
        ));
        previous = point;
    }
    // Spark at the struck enemy.
    commands.spawn((
        BoltFlash::new(BOLT_DURATION, hot, BOLT_COOL, BOLT_START_ALPHA),
        LevelEntity,
        circle.sprite(start_color, 3.5 - hop as f32 * 0.4),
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
        // Ease the fade so the flash holds bright, then drops off late — it
        // "glows harder for a second" before cooling to purple and vanishing.
        let t = flash.timer.fraction();
        let cooled = flash.start.mix(&flash.end, t);
        let alpha = flash.start_alpha * (1.0 - t * t);
        sprite.color = Color::from(cooled.with_alpha(alpha));
    }
}
