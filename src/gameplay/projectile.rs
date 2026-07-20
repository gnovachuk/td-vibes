//! Projectiles: home in on their target enemy and apply damage on hit. When
//! the target dies mid-flight the shot re-acquires the nearest enemy nearby;
//! with nobody in reach it coasts on along its heading and fades out.

use bevy::prelude::*;

use crate::core::audio::{PlaySound, SoundKind};
use crate::core::game_state::GameState;
use crate::core::palette;
use crate::gameplay::enemy::Enemy;

const PROJECTILE_SIZE: f32 = 8.0;
const HIT_RADIUS: f32 = 10.0;
/// When a projectile's target dies mid-flight it re-acquires the nearest live
/// enemy within this radius; past it, the shot is a clean miss.
const RETARGET_RADIUS: f32 = 70.0;
/// A missed shot keeps coasting along its heading, fading out over this long.
const STRAY_FADE_SECONDS: f32 = 0.45;

#[derive(Component)]
pub struct Projectile {
    /// The enemy this shot homes on, or `None` once it has missed and is
    /// coasting out.
    target: Option<Entity>,
    damage: i32,
    /// Piercing shots ignore armor plates and pop shell layers whole.
    pierce: bool,
    /// Travel speed in world units/sec (set by the firing tower; upgradeable).
    speed: f32,
    /// Last travel direction, so a missed shot keeps flying straight.
    heading: Vec2,
    /// Set once the shot misses: counts down its fade-out.
    fade: Option<Timer>,
}

pub fn spawn_projectile(
    commands: &mut Commands,
    from: Vec2,
    target: Entity,
    damage: i32,
    pierce: bool,
    speed: f32,
) {
    commands.spawn((
        Projectile {
            target: Some(target),
            damage,
            pierce,
            speed,
            heading: Vec2::Y,
            fade: None,
        },
        Sprite::from_color(palette::projectile(), Vec2::splat(PROJECTILE_SIZE)),
        Transform::from_translation(from.extend(5.0)),
    ));
}

pub struct ProjectilePlugin;

impl Plugin for ProjectilePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            move_projectiles.run_if(in_state(GameState::Playing)),
        );
    }
}

/// The nearest non-phased enemy within [`RETARGET_RADIUS`] of `pos`, if any.
fn nearest_enemy(pos: Vec2, enemies: &[(Entity, Vec2, bool)]) -> Option<Entity> {
    enemies
        .iter()
        .filter(|(_, p, phased)| !phased && pos.distance(*p) <= RETARGET_RADIUS)
        .min_by(|a, b| pos.distance(a.1).total_cmp(&pos.distance(b.1)))
        .map(|&(entity, ..)| entity)
}

/// Turns a projectile into a coasting miss: drops its target and starts its
/// fade-out (idempotent, so re-entry keeps the running timer).
fn begin_miss(projectile: &mut Projectile) {
    projectile.target = None;
    if projectile.fade.is_none() {
        projectile.fade = Some(Timer::from_seconds(STRAY_FADE_SECONDS, TimerMode::Once));
    }
}

fn move_projectiles(
    mut commands: Commands,
    time: Res<Time>,
    mut sounds: MessageWriter<PlaySound>,
    mut projectiles: Query<(Entity, &mut Projectile, &mut Sprite, &mut Transform)>,
    mut enemies: Query<(Entity, &mut Enemy, &Transform), Without<Projectile>>,
) {
    // Snapshot enemy positions once, for target lookup and re-acquisition.
    let positions: Vec<(Entity, Vec2, bool)> = enemies
        .iter()
        .map(|(entity, enemy, t)| (entity, t.translation.truncate(), enemy.phased))
        .collect();
    for (entity, mut projectile, mut sprite, mut transform) in &mut projectiles {
        let pos = transform.translation.truncate();
        let step = projectile.speed * time.delta_secs();

        // Homing but the target is gone? Re-acquire the nearest enemy, or
        // convert into a coasting miss when none is close enough.
        if let Some(target) = projectile.target
            && !positions.iter().any(|(e, ..)| *e == target)
        {
            match nearest_enemy(pos, &positions) {
                Some(new_target) => projectile.target = Some(new_target),
                None => begin_miss(&mut projectile),
            }
        }

        // Homing toward a live target.
        if let Some(target) = projectile.target {
            let Some(&(_, target_pos, phased)) = positions.iter().find(|(e, ..)| *e == target)
            else {
                // Vanished the same frame we re-acquired it; coast out.
                begin_miss(&mut projectile);
                continue;
            };
            let to_target = target_pos - pos;
            if to_target.length() <= step + HIT_RADIUS {
                // A Phase drone that blinked out mid-flight: the shot sails
                // straight through and is wasted (the whole point of the enemy).
                if phased {
                    commands.entity(entity).despawn();
                    continue;
                }
                if let Ok((_, mut enemy, _)) = enemies.get_mut(target) {
                    // Death (and the coin reward) is handled by the enemy module.
                    enemy.apply_damage(projectile.damage, projectile.pierce);
                }
                sounds.write(PlaySound(SoundKind::ProjectileImpact));
                commands.entity(entity).despawn();
                continue;
            }
            let dir = to_target.normalize_or(projectile.heading);
            projectile.heading = dir;
            transform.translation = (pos + dir * step).extend(transform.translation.z);
            continue;
        }

        // A missed shot: keep coasting along its heading, fading out, then die.
        let heading = projectile.heading;
        let Some(fade) = projectile.fade.as_mut() else {
            commands.entity(entity).despawn();
            continue;
        };
        if fade.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        sprite.color = sprite.color.with_alpha(1.0 - fade.fraction());
        transform.translation = (pos + heading * step).extend(transform.translation.z);
    }
}
