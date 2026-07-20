//! Enemy behavior: spawning, path following, health bars, and death.

use bevy::prelude::*;

use crate::core::audio::{PlaySound, SoundKind};
use crate::core::camera_shake::CameraShake;
use crate::core::palette;
use crate::core::textures::CircleTexture;
use crate::gameplay::coins;
use crate::gameplay::level::{Level, LevelEntity, Rng};
use crate::gameplay::nexus::Nexus;
use crate::gameplay::waves::WaveState;

use super::art;
use super::catalog::{self, EnemyKind, Layer};

const HEALTH_BAR_HEIGHT: f32 = 4.0;

const DEATH_DURATION: f32 = 0.35;

/// Speed multiplier when a shell layer pops: the revealed core is faster,
/// so every pop puts fresh pressure on the back of the defense.
const SHELL_POP_SURGE: f32 = 1.3;

#[derive(Component)]
pub struct Enemy {
    /// HP of the pool currently absorbing damage (layer or bare body).
    /// Damage it only through [`Enemy::apply_damage`].
    pub hp: i32,
    pub kind: EnemyKind,
    /// Max of the current pool, for the health bar (refills on layer pops).
    max_hp: i32,
    /// HP of the bare body once every layer is gone.
    body_hp: i32,
    /// The layer currently absorbing damage; `None` once the body is bare.
    current: Option<Layer>,
    /// Layers beneath `current`, innermost first (popped from the end).
    beneath: Vec<Layer>,
    /// World units per second; stored so bosses can use per-level speeds
    /// and shell pops can surge it.
    speed: f32,
    /// Which route in `Level::paths` this enemy walks (its spawn entrance).
    path: usize,
    /// Index of the next waypoint along that path.
    next_waypoint: usize,
    /// True while a Phase drone is out of phase: projectile towers won't
    /// target it and shots in flight whiff. Lightning (Tesla, and the coin
    /// strike's energy blast) connects regardless. Always false for other
    /// kinds. Driven by [`phase_cycle`].
    pub phased: bool,
}

impl Enemy {
    /// Applies a hit to the current pool. Plates soak `mitigation` from
    /// every non-piercing hit; piercing shots ignore plates and pop shells
    /// outright. When a layer breaks the next pool is revealed intact —
    /// overflow damage never carries through — and shells surge the speed.
    /// Body death (`hp <= 0` with no layers left) is handled by
    /// [`start_death`].
    pub fn apply_damage(&mut self, damage: i32, pierce: bool) {
        let dealt = match self.current {
            Some(Layer::Shell { .. }) if pierce => self.hp.max(damage),
            Some(Layer::Plate { mitigation, .. }) if !pierce => (damage - mitigation).max(1),
            _ => damage,
        };
        self.hp -= dealt;
        if self.hp > 0 || self.current.is_none() {
            return;
        }
        if matches!(self.current, Some(Layer::Shell { .. })) {
            self.speed *= SHELL_POP_SURGE;
        }
        self.current = self.beneath.pop();
        self.max_hp = self.current.map_or(self.body_hp, Layer::hp);
        self.hp = self.max_hp;
    }

    /// Layers still wrapped around the body (counting the current one).
    pub(super) fn layers_remaining(&self) -> usize {
        self.beneath.len() + usize::from(self.current.is_some())
    }

    /// Total remaining health across the current pool and every layer still
    /// beneath it — the basis for weakest/strongest targeting. Once the body
    /// is bare, this is simply its HP.
    pub fn remaining_hp(&self) -> i32 {
        let beneath: i32 = self.beneath.iter().map(|layer| layer.hp()).sum();
        let body = if self.current.is_some() { self.body_hp } else { 0 };
        self.hp + beneath + body
    }

    /// Remaining travel distance to the nexus along this enemy's route, from
    /// its current position `pos`. Comparable across routes since every path
    /// ends at the nexus — so closest/furthest-to-goal targeting stays
    /// meaningful on two-sided levels like Frozen Reach.
    pub fn distance_to_goal(&self, pos: Vec2, paths: &[Vec<Vec2>]) -> f32 {
        let route = &paths[self.path];
        let mut total = 0.0;
        let mut from = pos;
        for &point in route.iter().skip(self.next_waypoint) {
            total += from.distance(point);
            from = point;
        }
        total
    }
}

/// The colored fill of an enemy's health bar (child of the enemy).
#[derive(Component)]
pub(super) struct HealthBarFill {
    full_width: f32,
}

/// Plays the death animation, then despawns.
#[derive(Component)]
pub struct Dying {
    timer: Timer,
}

/// Above enemies (z 4) and projectiles (z 5), alongside the bolts.
const DEATH_Z: f32 = 6.2;

/// One flat piece of a death burst: either an expanding flash or a shard flung
/// outward. Moves, decelerates, spins, scales, and fades over its life.
#[derive(Component)]
pub(super) struct DeathBit {
    velocity: Vec2,
    /// Per-second velocity damping (shards decelerate; flashes sit still).
    drag: f32,
    spin: f32,
    /// Scale change across the life: positive expands (flashes), negative
    /// shrinks (shards).
    grow: f32,
    start_alpha: f32,
    timer: Timer,
}

/// Spawns a fresh enemy at the entrance of the given path. `extra_layers`
/// wraps non-boss kinds in that many durability layers (shells on light
/// enemies, armor plates on the Brute) — the per-wave difficulty ramp (see
/// `waves::wave_extra_layers`).
pub fn spawn_enemy(
    commands: &mut Commands,
    circle: &CircleTexture,
    level: &Level,
    kind: EnemyKind,
    path: usize,
    extra_layers: u32,
) {
    // Wave files may name a side the level doesn't have; fall back to path 0.
    let path = path.min(level.paths.len() - 1);
    spawn_enemy_at(commands, circle, level, kind, level.paths[path][0], path, 1, extra_layers);
}

/// Spawns an enemy mid-route — used for fresh spawns (at waypoint 0) and for
/// the shards a Shardling releases where it died.
#[allow(clippy::too_many_arguments)]
fn spawn_enemy_at(
    commands: &mut Commands,
    circle: &CircleTexture,
    level: &Level,
    kind: EnemyKind,
    position: Vec2,
    path: usize,
    next_waypoint: usize,
    extra_layers: u32,
) {
    let mut spec = *kind.spec();
    // The boss carries a fixed multi-phase stack cut from its per-level HP:
    // armor plates, then shells, then the body. Everyone else wears
    // `extra_layers` copies of their kind's wave layer.
    let (body_hp, layers) = if kind == EnemyKind::Boss {
        spec.speed = level.def.boss_speed;
        catalog::boss_layers(level.def.boss_hp, level.def.boss_plates)
    } else {
        let layers = kind
            .wave_layer()
            .map(|layer| vec![layer; extra_layers as usize])
            .unwrap_or_default();
        (spec.hp, layers)
    };
    let size = spec.size;
    let bar_width = size + 4.0;
    let bar_offset = size / 2.0 + 8.0;
    let mut transform = Transform::from_translation(position.extend(4.0));
    // The runner is a rotated square so it reads as a dart; children inherit
    // the rotation, keeping its streak aligned with the diamond's long axis.
    if kind == EnemyKind::Runner {
        transform.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    }
    // Silhouettes differ per role: the basic grunt and the frost carrier
    // are soft circles, the runner a slim dart (speed), the brute and boss
    // chunky octagonal stars (bulk), the shard and phase drone rotated
    // lozenges (crystal / craft), the mote a tiny disc. Body tone comes
    // from the kind's family (`art::tones`): coral for common enemies,
    // frost blue for the splitters, orchid for the drones. The parent
    // sprite is the main body; further layers come from
    // `art::spawn_enemy_detail`.
    let (base_tone, ..) = art::tones(kind);
    let body_sprite = match kind {
        EnemyKind::Basic | EnemyKind::Mote | EnemyKind::Shardling => {
            circle.sprite(base_tone, size / 2.0)
        }
        EnemyKind::Runner => {
            Sprite::from_color(base_tone, Vec2::new(size * 0.72, size * 1.28))
        }
        EnemyKind::Brute | EnemyKind::Boss => {
            Sprite::from_color(base_tone, Vec2::splat(size))
        }
        EnemyKind::Shard | EnemyKind::Phase => {
            Sprite::from_color(base_tone, Vec2::new(size * 0.72, size))
        }
    };
    if matches!(kind, EnemyKind::Shard | EnemyKind::Phase) {
        // Lozenges stand on a corner.
        transform.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    }
    let mut beneath = layers;
    let current = beneath.pop();
    let start_hp = current.map_or(body_hp, Layer::hp);
    let ring_count = beneath.len() + usize::from(current.is_some());
    commands
        .spawn((
            Enemy {
                hp: start_hp,
                kind,
                max_hp: start_hp,
                body_hp,
                current,
                beneath,
                speed: spec.speed,
                path,
                next_waypoint,
                phased: false,
            },
            body_sprite,
            transform,
        ))
        .with_children(|parent| {
            art::spawn_layer_rings(parent, circle, kind, size, ring_count);
            art::spawn_enemy_detail(parent, circle, kind, size);
            parent.spawn((
                Sprite::from_color(
                    palette::grid_line(),
                    Vec2::new(bar_width, HEALTH_BAR_HEIGHT),
                ),
                Transform::from_xyz(0.0, bar_offset, 0.1),
            ));
            parent.spawn((
                HealthBarFill { full_width: bar_width },
                Sprite::from_color(
                    palette::build_spot(),
                    Vec2::new(bar_width, HEALTH_BAR_HEIGHT),
                ),
                Transform::from_xyz(0.0, bar_offset, 0.2),
            ));
        });
}

pub(super) fn follow_path(
    mut commands: Commands,
    time: Res<Time>,
    level: Res<Level>,
    wave: Res<WaveState>,
    mut shake: ResMut<CameraShake>,
    mut enemies: Query<(Entity, &mut Enemy, &mut Transform)>,
    mut nexus: Query<&mut Nexus>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let speed_multiplier = wave.enemy_speed_multiplier();
    for (entity, mut enemy, mut transform) in &mut enemies {
        let mut budget = enemy.speed * speed_multiplier * time.delta_secs();
        while budget > 0.0 {
            let Some(&target) = level.paths[enemy.path].get(enemy.next_waypoint) else {
                if let Ok(mut nexus) = nexus.single_mut() {
                    // A boss reaching the nexus destroys it outright, no
                    // matter how much health it has left.
                    if enemy.kind == EnemyKind::Boss {
                        nexus.hp = 0;
                        shake.add(1.0);
                    } else {
                        nexus.hp -= enemy.kind.spec().nexus_damage;
                        shake.add(0.4);
                    }
                    sounds.write(PlaySound(SoundKind::NexusHit));
                }
                commands.entity(entity).despawn();
                break;
            };
            let pos = transform.translation.truncate();
            let to_target = target - pos;
            let dist = to_target.length();
            if dist <= budget {
                transform.translation = target.extend(transform.translation.z);
                enemy.next_waypoint += 1;
                budget -= dist;
            } else {
                let new_pos = pos + to_target / dist * budget;
                transform.translation = new_pos.extend(transform.translation.z);
                budget = 0.0;
            }
        }
    }
}

pub(super) fn update_health_bars(
    enemies: Query<(&Enemy, &Children), Changed<Enemy>>,
    mut fills: Query<(&HealthBarFill, &mut Sprite, &mut Transform)>,
) {
    for (enemy, children) in &enemies {
        let ratio = (enemy.hp.max(0) as f32) / enemy.max_hp as f32;
        for child in children.iter() {
            let Ok((fill, mut sprite, mut transform)) = fills.get_mut(child) else {
                continue;
            };
            let width = fill.full_width * ratio;
            sprite.custom_size = Some(Vec2::new(width, HEALTH_BAR_HEIGHT));
            // Keep the fill anchored to the left edge as it shrinks.
            transform.translation.x = -(fill.full_width - width) / 2.0;
        }
    }
}

/// Sheds ring sprites as their layer pops so remaining toughness stays
/// readable at a glance.
pub(super) fn shed_layer_rings(
    mut commands: Commands,
    enemies: Query<(&Enemy, &Children), Changed<Enemy>>,
    rings: Query<&art::LayerRing>,
) {
    for (enemy, children) in &enemies {
        for child in children.iter() {
            if let Ok(ring) = rings.get(child)
                && ring.depth > enemy.layers_remaining()
            {
                commands.entity(child).despawn();
            }
        }
    }
}

pub(super) fn start_death(
    mut commands: Commands,
    time: Res<Time>,
    circle: Res<CircleTexture>,
    level: Res<Level>,
    mut shake: ResMut<CameraShake>,
    mut sounds: MessageWriter<PlaySound>,
    enemies: Query<(Entity, &Enemy, &Transform)>,
) {
    for (entity, enemy, transform) in &enemies {
        if enemy.hp > 0 {
            continue;
        }
        // A boss going down is the level's climax; rattle the camera.
        if enemy.kind == EnemyKind::Boss {
            shake.add(0.7);
        }
        // A Shardling shatters: two fast shards burst out where it fell and
        // keep marching down the same route. Shards never wear layers —
        // they are already the "inside" of the Shardling.
        if enemy.kind == EnemyKind::Shardling {
            let pos = transform.translation.truncate();
            for offset in [Vec2::new(-9.0, 5.0), Vec2::new(9.0, -5.0)] {
                spawn_enemy_at(
                    &mut commands,
                    &circle,
                    &level,
                    EnemyKind::Shard,
                    pos + offset,
                    enemy.path,
                    enemy.next_waypoint,
                    0,
                );
            }
        }
        sounds.write(PlaySound(SoundKind::EnemyDeath));
        let pos = transform.translation.truncate();
        coins::spawn_coin_burst(
            &mut commands,
            &circle,
            pos,
            time.elapsed_secs(),
            enemy.kind.spec().coins,
        );
        // The kill's visual: a bright, short-lived explosion of shards where
        // the enemy fell (see `spawn_death_burst`).
        let mut rng = Rng::new(entity.to_bits() ^ (time.elapsed_secs() * 1009.0) as u64);
        spawn_death_burst(&mut commands, &circle, &mut rng, pos, enemy.kind);
        // Removing `Enemy` stops movement and targeting; the body and its
        // health-bar children vanish (the burst has taken over the visual),
        // leaving an invisible `Dying` token so the wave isn't counted clear
        // for a beat while the explosion plays.
        commands
            .entity(entity)
            .remove::<Enemy>()
            .insert((
                Dying {
                    timer: Timer::from_seconds(DEATH_DURATION, TimerMode::Once),
                },
                Visibility::Hidden,
            ))
            .despawn_related::<Children>();
    }
}

/// A short-lived explosion where an enemy died: a white-hot core and a colored
/// halo that expand and flare the bloom, plus a scatter of flat shards in the
/// enemy's own family tones flung outward, spinning and shrinking as they fade.
fn spawn_death_burst(
    commands: &mut Commands,
    circle: &CircleTexture,
    rng: &mut Rng,
    pos: Vec2,
    kind: EnemyKind,
) {
    let (base, light, dark) = art::tones(kind);
    let size = kind.spec().size;

    // White-hot core: swells and fades in a blink.
    commands.spawn((
        DeathBit {
            velocity: Vec2::ZERO,
            drag: 0.0,
            spin: 0.0,
            grow: 1.6,
            start_alpha: 1.0,
            timer: Timer::from_seconds(0.13, TimerMode::Once),
        },
        LevelEntity,
        circle.sprite(Color::from(LinearRgba::rgb(3.4, 3.2, 2.4)), size * 0.42),
        Transform::from_translation(pos.extend(DEATH_Z + 0.02)),
    ));
    // Colored halo in the family light tone, boosted so it glows as it grows.
    commands.spawn((
        DeathBit {
            velocity: Vec2::ZERO,
            drag: 0.0,
            spin: 0.0,
            grow: 3.0,
            start_alpha: 0.55,
            timer: Timer::from_seconds(0.24, TimerMode::Once),
        },
        LevelEntity,
        circle.sprite(Color::from(light.to_linear() * 2.0), size * 0.5),
        Transform::from_translation(pos.extend(DEATH_Z + 0.01)),
    ));

    // Shards: flat bits flung outward. Every fourth is a bright gold-white
    // spark (HDR, so the bloom catches it); the rest carry the enemy's family
    // tones so the burst still reads as *that* enemy coming apart.
    let gold = Color::from(LinearRgba::rgb(3.6, 3.0, 1.0));
    for i in 0..9 {
        let dir = Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU));
        let velocity = dir * rng.range(70.0, 195.0);
        let bright = i % 4 == 0;
        let s = rng.range(2.5, 5.5);
        let sprite = if bright {
            circle.sprite(gold, s * 0.6)
        } else {
            Sprite::from_color([base, light, dark][i % 3], Vec2::splat(s))
        };
        commands.spawn((
            DeathBit {
                velocity,
                drag: rng.range(3.5, 6.0),
                spin: rng.range(-14.0, 14.0),
                grow: -0.85,
                start_alpha: 0.95,
                timer: Timer::from_seconds(rng.range(0.28, 0.46), TimerMode::Once),
            },
            LevelEntity,
            sprite,
            Transform::from_translation(pos.extend(DEATH_Z)),
        ));
    }
}

/// Drives every death-burst bit: fly out and decelerate, spin, scale, and fade,
/// then despawn when spent.
pub(super) fn animate_death_bits(
    mut commands: Commands,
    time: Res<Time>,
    mut bits: Query<(Entity, &mut DeathBit, &mut Transform, &mut Sprite)>,
) {
    let dt = time.delta_secs();
    for (entity, mut bit, mut transform, mut sprite) in &mut bits {
        if bit.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        let t = bit.timer.fraction();
        let velocity = bit.velocity;
        transform.translation.x += velocity.x * dt;
        transform.translation.y += velocity.y * dt;
        let damp = (1.0 - bit.drag * dt).max(0.0);
        bit.velocity *= damp;
        transform.rotate_z(bit.spin * dt);
        transform.scale = Vec3::splat((1.0 + bit.grow * t).max(0.0));
        sprite.color = sprite.color.with_alpha(bit.start_alpha * (1.0 - t));
    }
}

/// Seconds a Phase drone stays solid, then gone, each cycle.
const PHASE_SOLID: f32 = 1.2;
const PHASE_GONE: f32 = 0.8;

/// Drives the Phase drone's blink: a fixed solid/gone cycle, desynced per
/// entity so a pack never blinks in unison. While gone the drone turns
/// ghostly (body and detail fade to a trace) and `Enemy::phased` is set,
/// which projectile towers and in-flight shots both respect. Bevy queries
/// hand out children too, so the fade covers every detail sprite — except
/// the drop shadow, whose whole look lives in its low alpha.
pub(super) fn phase_cycle(
    time: Res<Time>,
    mut enemies: Query<(Entity, &mut Enemy, &Children)>,
    mut sprites: Query<&mut Sprite, Without<crate::gameplay::shadows::Shadow>>,
) {
    for (entity, mut enemy, children) in &mut enemies {
        if enemy.kind != EnemyKind::Phase {
            continue;
        }
        let offset = (entity.index().index() % 97) as f32 * 0.37;
        let cycle = (time.elapsed_secs() + offset) % (PHASE_SOLID + PHASE_GONE);
        let phased = cycle >= PHASE_SOLID;
        if phased != enemy.phased {
            enemy.phased = phased;
        }
        let alpha = if phased { 0.22 } else { 1.0 };
        if let Ok(mut sprite) = sprites.get_mut(entity) {
            sprite.color = sprite.color.with_alpha(alpha);
        }
        for child in children.iter() {
            if let Ok(mut sprite) = sprites.get_mut(child) {
                sprite.color = sprite.color.with_alpha(alpha);
            }
        }
    }
}

/// The `Dying` token is invisible (the death burst carries the visual); it just
/// holds a wave's "cleared" check off for a beat, then despawns.
pub(super) fn animate_death(
    mut commands: Commands,
    time: Res<Time>,
    mut dying: Query<(Entity, &mut Dying)>,
) {
    for (entity, mut dying) in &mut dying {
        if dying.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
        }
    }
}
