//! Tower behavior each frame: aiming, firing, and the harvester's coin drops.

use std::time::Duration;

use bevy::prelude::*;

use crate::core::audio::{PlaySound, SoundKind};
use crate::core::textures::CircleTexture;
use crate::gameplay::coins;
use crate::gameplay::enemy::Enemy;
use crate::gameplay::level::{Level, LevelEntity};
use crate::gameplay::projectile::spawn_projectile;

use super::bolt;
use super::catalog::{Targeting, TowerKind};
use super::upgrades::Tower;

/// A sortable priority key for one candidate enemy under a targeting mode:
/// lower sorts first (= preferred), with distance to the tower breaking ties
/// so aim stays stable. `to_goal` is remaining route distance to the nexus,
/// `hp` the enemy's total remaining health, `to_tower` its distance from the
/// firing tower.
pub(super) fn priority_key(mode: Targeting, to_goal: f32, hp: i32, to_tower: f32) -> (f32, f32) {
    let primary = match mode {
        Targeting::First => to_goal,
        Targeting::Last => -to_goal,
        Targeting::Weakest => hp as f32,
        Targeting::Strongest => -(hp as f32),
    };
    (primary, to_tower)
}

/// The rotating head of a tower (barrel and hub). Child of the tower body;
/// [`aim_and_fire`] turns it toward the current target.
#[derive(Component)]
pub struct Turret;

/// Radians per second of exponential smoothing for turret aim.
const TURRET_TURN_SPEED: f32 = 12.0;

/// Real seconds between successive strikes as a bolt walks its chain, so the
/// lightning visibly arcs from enemy to enemy instead of landing all at once.
const JUMP_DELAY: f32 = 0.05;

/// One scheduled strike in a chain: the enemy to hit, its position when the
/// chain was cast (for the bolt visual), and the damage this hop lands.
#[derive(Clone, Copy)]
struct ChainLink {
    enemy: Entity,
    pos: Vec2,
    damage: i32,
}

/// A Tesla chain in flight: it strikes one enemy per [`JUMP_DELAY`], drawing
/// each hop as it lands. Cast by [`zap`], stepped by [`advance_chains`]. The
/// whole chain (targets and damage) is decided up front; only the timing is
/// spread out, so enemies dying mid-chain simply skip their hop.
#[derive(Component)]
pub struct PendingChain {
    /// Where the previous strike landed (starts at the tower); the next hop's
    /// bolt is drawn from here.
    from: Vec2,
    links: Vec<ChainLink>,
    next: usize,
    timer: Timer,
    /// Jitter seed shared by every hop of this chain.
    seed: f32,
}

/// Harvesters drop a burst of `1 + damage` coins every cooldown, reusing the
/// tower's generic stat plumbing (so in-match upgrades and meta perks apply).
pub(super) fn harvest(
    mut commands: Commands,
    time: Res<Time>,
    circle: Res<CircleTexture>,
    mut towers: Query<(&mut Tower, &Transform)>,
) {
    for (mut tower, transform) in &mut towers {
        if tower.kind != TowerKind::Harvester {
            continue;
        }
        tower.cooldown.tick(time.delta());
        if !tower.cooldown.just_finished() {
            continue;
        }
        let pos = transform.translation.truncate();
        let count = (1 + tower.damage).max(1) as usize;
        coins::spawn_coin_burst(&mut commands, &circle, pos, time.elapsed_secs() * 7.3, count);
    }
}

/// The Tesla Coil's volley. Unlike the projectile towers it hunts the
/// *densest clump*: the primary target is the in-range enemy with the most
/// neighbors within chain distance. The whole chain is chosen at once — each
/// jump goes to the nearest not-yet-struck enemy within the tower's
/// `chain_radius` of the last one struck (jumps may leave tower range),
/// keeping `retention` of the previous hit's damage — but the strikes then
/// *land one at a time* over the following frames (see [`advance_chains`]),
/// so the bolt visibly walks the chain. Overcharge (`double_shot`) fires a
/// second, independent chain from the next-best primary.
pub(super) fn zap(
    mut commands: Commands,
    time: Res<Time>,
    level: Res<Level>,
    mut sounds: MessageWriter<PlaySound>,
    mut towers: Query<(&mut Tower, &Transform)>,
    enemies: Query<(Entity, &Enemy, &Transform), Without<Tower>>,
) {
    for (mut tower, tower_transform) in &mut towers {
        if tower.kind != TowerKind::Tesla {
            continue;
        }
        tower.cooldown.tick(time.delta());
        if !tower.cooldown.just_finished() {
            continue;
        }
        let tower_pos = tower_transform.translation.truncate();
        let reach = tower.chain_radius;
        let positions: Vec<(Entity, Vec2)> = enemies
            .iter()
            .map(|(entity, _, t)| (entity, t.translation.truncate()))
            .collect();

        // How many neighbors a chain from here could reach — still what makes
        // the coil shine, but now only the tie-break within the tower's
        // chosen targeting priority.
        let neighbor_count = |center: Vec2| {
            positions
                .iter()
                .filter(|(_, pos)| pos.distance(center) <= reach)
                .count()
        };
        // Rank in-range enemies by the tower's targeting mode; among equals,
        // prefer the one sitting in the densest clump.
        let mut candidates: Vec<(Entity, Vec2, (f32, f32), usize)> = enemies
            .iter()
            .filter_map(|(entity, enemy, t)| {
                let pos = t.translation.truncate();
                let dist = tower_pos.distance(pos);
                (dist <= tower.range).then(|| {
                    let to_goal = enemy.distance_to_goal(pos, &level.paths);
                    let key = priority_key(tower.targeting, to_goal, enemy.remaining_hp(), dist);
                    (entity, pos, key, neighbor_count(pos))
                })
            })
            .collect();
        candidates.sort_by(|a, b| {
            a.2.0
                .total_cmp(&b.2.0)
                .then(b.3.cmp(&a.3))
                .then(a.2.1.total_cmp(&b.2.1))
        });
        if candidates.is_empty() {
            continue;
        }

        let volleys = if tower.double_shot { 2 } else { 1 };
        let mut struck: Vec<Entity> = Vec::new();
        for volley in 0..volleys {
            // The second bolt opens on the best primary the first one
            // skipped, or re-strikes the same target when it is alone.
            let Some(&(first, first_pos, ..)) = candidates
                .iter()
                .find(|(entity, ..)| !struck.contains(entity))
                .or(candidates.first())
            else {
                break;
            };
            let mut chain = vec![(first, first_pos)];
            struck.push(first);
            let mut last_pos = first_pos;
            for _ in 0..tower.jumps {
                let next = positions
                    .iter()
                    .filter(|(entity, pos)| {
                        !struck.contains(entity)
                            && !chain.iter().any(|(e, _)| e == entity)
                            && pos.distance(last_pos) <= reach
                    })
                    .min_by(|a, b| a.1.distance(last_pos).total_cmp(&b.1.distance(last_pos)));
                let Some(&(entity, pos)) = next else { break };
                chain.push((entity, pos));
                struck.push(entity);
                last_pos = pos;
            }

            // Bake in the per-hop damage falloff now; `advance_chains` just
            // plays it out over time. Lightning never pierces (plates soak it
            // per hit).
            let mut damage = tower.damage as f32;
            let links: Vec<ChainLink> = chain
                .iter()
                .map(|&(enemy, pos)| {
                    let link = ChainLink {
                        enemy,
                        pos,
                        damage: (damage.round() as i32).max(1),
                    };
                    damage *= tower.retention;
                    link
                })
                .collect();

            // Fire the first strike immediately by starting the timer full.
            let mut timer = Timer::from_seconds(JUMP_DELAY, TimerMode::Repeating);
            timer.set_elapsed(Duration::from_secs_f32(JUMP_DELAY));
            commands.spawn((
                PendingChain {
                    from: tower_pos,
                    links,
                    next: 0,
                    timer,
                    seed: time.elapsed_secs() * 13.7 + volley as f32,
                },
                LevelEntity,
            ));
        }
        sounds.write(PlaySound(SoundKind::TeslaZap));
    }
}

/// Walks each in-flight [`PendingChain`] one hop at a time: when its timer
/// elapses it deals the next hop's damage (skipping enemies that already
/// died) and draws that single arc, then despawns once the chain is spent.
pub(super) fn advance_chains(
    mut commands: Commands,
    time: Res<Time>,
    circle: Res<CircleTexture>,
    mut chains: Query<(Entity, &mut PendingChain)>,
    mut enemies: Query<&mut Enemy>,
) {
    for (entity, mut chain) in &mut chains {
        chain.timer.tick(time.delta());
        if !chain.timer.just_finished() {
            continue;
        }
        let index = chain.next;
        let Some(&link) = chain.links.get(index) else {
            commands.entity(entity).despawn();
            continue;
        };
        if let Ok(mut enemy) = enemies.get_mut(link.enemy) {
            enemy.apply_damage(link.damage, false);
        }
        bolt::spawn_bolt_hop(&mut commands, &circle, chain.from, link.pos, index, chain.seed);
        chain.from = link.pos;
        chain.next += 1;
        if chain.next >= chain.links.len() {
            commands.entity(entity).despawn();
        }
    }
}

/// Every frame: pick the in-range enemy that best matches the tower's
/// targeting mode, swing the turret toward it, and fire when the cooldown
/// elapses. Double Shot towers also hit the next-best enemy (or the same
/// target twice if it is alone).
/// Roughly where a barrel mouth sits, out from the tower center along the aim —
/// where the muzzle flash spawns. Exact per-upgrade barrel length varies; these
/// read right for the common cases.
fn muzzle_distance(kind: TowerKind) -> f32 {
    match kind {
        TowerKind::Sniper => 30.0,
        _ => 20.0,
    }
}

pub(super) fn aim_and_fire(
    mut commands: Commands,
    time: Res<Time>,
    level: Res<Level>,
    circle: Res<CircleTexture>,
    mut sounds: MessageWriter<PlaySound>,
    mut towers: Query<(&mut Tower, &Transform, &Children), Without<Turret>>,
    mut turrets: Query<&mut Transform, With<Turret>>,
    enemies: Query<(Entity, &Transform, &Enemy), (Without<Turret>, Without<Tower>)>,
) {
    let blend = 1.0 - (-TURRET_TURN_SPEED * time.delta_secs()).exp();
    for (mut tower, tower_transform, children) in &mut towers {
        // Harvesters don't shoot (`harvest` owns their cooldown); Tesla
        // coils zap instead of firing projectiles (`zap` owns theirs); the
        // Frost Spire blows wind instead of shooting (`frost::blow_wind`).
        if matches!(
            tower.kind,
            TowerKind::Harvester | TowerKind::Tesla | TowerKind::Frost
        ) {
            continue;
        }
        tower.cooldown.tick(time.delta());
        let tower_pos = tower_transform.translation.truncate();
        // (entity, position, priority key) for every enemy in range, ranked
        // by the tower's chosen targeting mode.
        let mut in_range: Vec<(Entity, Vec2, (f32, f32))> = enemies
            .iter()
            // Phase drones out of phase are untargetable by projectile towers
            // (Tesla's `zap` ignores the cycle — lightning always connects).
            .filter(|(_, _, enemy)| !enemy.phased)
            .filter_map(|(entity, t, enemy)| {
                let pos = t.translation.truncate();
                let dist = tower_pos.distance(pos);
                (dist <= tower.range).then(|| {
                    let to_goal = enemy.distance_to_goal(pos, &level.paths);
                    let key = priority_key(tower.targeting, to_goal, enemy.remaining_hp(), dist);
                    (entity, pos, key)
                })
            })
            .collect();
        in_range.sort_by(|a, b| a.2.0.total_cmp(&b.2.0).then(a.2.1.total_cmp(&b.2.1)));
        let Some(&(target, target_pos, _)) = in_range.first() else {
            continue;
        };

        // Turret art points up (+Y), so aim is the angle to the target
        // minus a quarter turn.
        let dir = target_pos - tower_pos;
        let aim = Quat::from_rotation_z(dir.y.atan2(dir.x) - std::f32::consts::FRAC_PI_2);
        for child in children.iter() {
            if let Ok(mut turret_transform) = turrets.get_mut(child) {
                turret_transform.rotation = turret_transform.rotation.slerp(aim, blend);
            }
        }

        if tower.cooldown.just_finished() {
            let pierce = tower.kind.spec().pierce;
            let speed = tower.projectile_speed;
            spawn_projectile(&mut commands, tower_pos, target, tower.damage, pierce, speed);
            if tower.double_shot {
                let second = in_range.get(1).map(|&(entity, ..)| entity).unwrap_or(target);
                spawn_projectile(&mut commands, tower_pos, second, tower.damage, pierce, speed);
            }
            let aim_dir = dir.normalize_or(Vec2::Y);
            let muzzle = tower_pos + aim_dir * muzzle_distance(tower.kind);
            bolt::spawn_muzzle_flash(&mut commands, &circle, muzzle, aim_dir);
            sounds.write(PlaySound(SoundKind::TowerFire));
        }
    }
}
