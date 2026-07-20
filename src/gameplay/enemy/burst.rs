//! The death fireball: a shader-driven blast plus a scatter of fire sparks.
//!
//! When an enemy dies, `systems::start_death` writes an [`EnemyDied`] message
//! rather than building the visual itself. [`emit_bursts`] turns each message
//! into (a) a churning, dissipating fireball rendered by
//! `assets/shaders/death_explosion.wgsl`, and (b) a handful of bright ember
//! [`Spark`]s flung outward. Both scale with the enemy's starting health, so a
//! Mote pops with a spark and a Boss goes up in a bonfire.
//!
//! ## Keeping it fast
//!
//! The fireball is the expensive-looking part, so it is built to cost almost
//! nothing:
//!
//! - **No per-death allocation, no despawns.** A fixed [pool](ExplosionPool) of
//!   quads is spawned once at startup and simply shown/hidden. Reuse (not
//!   spawn/despawn) also sidesteps the Bevy 0.19 alpha-blended-mesh despawn bug
//!   (see `core/textures.rs`) — these meshes are never despawned during play.
//! - **One shared mesh, GPU-side animation.** Every fireball is the same unit
//!   quad (one mesh asset), positioned/sized by its transform. The fire is pure
//!   procedural value-noise in the fragment shader — no textures, no CPU
//!   particle sim — and its progress is derived from `globals.time` against a
//!   start time written *once* into the material. So there is zero per-frame
//!   CPU work animating the body; the GPU does it all, and overdraw is capped by
//!   the small quad and an in-shader `discard` outside the disc.
//! - **Bounded work.** At most `POOL_SIZE` fireballs draw at once, and spark
//!   counts are capped, so a Mote flood can't spiral the cost.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

use crate::core::textures::CircleTexture;
use crate::gameplay::level::{LevelEntity, Rng};

use super::art;
use super::catalog::EnemyKind;

/// How many fireballs can be alive at once. Persistent hidden quads are cheap,
/// so this is sized generously for Mote floods; beyond it the oldest is reused.
const POOL_SIZE: usize = 64;
/// A fireball's lifetime — a quick, hot burst.
const DURATION: f32 = 0.55;
/// Above enemies (z 4), projectiles (z 5), and the bolts (z 6).
const EXPLOSION_Z: f32 = 6.2;
/// Sparks live just above enemies, below the fireball body.
const SPARK_Z: f32 = 6.1;

/// A dying enemy's kill, emitted by `systems::start_death` and consumed by
/// [`emit_bursts`]. Carries only what the visual needs.
#[derive(Message)]
pub struct EnemyDied {
    pub pos: Vec2,
    pub kind: EnemyKind,
    /// The enemy's total health at spawn (body + every layer) — drives the
    /// blast size.
    pub health: f32,
}

/// The fireball material. `params` packs (start_time, duration, seed, _); the
/// shader reads `globals.time` against it, so we set it once per reuse.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct DeathExplosionMaterial {
    #[uniform(0)]
    params: Vec4,
}

impl Material2d for DeathExplosionMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/death_explosion.wgsl".into()
    }

    fn vertex_shader() -> ShaderRef {
        "shaders/death_explosion.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// A pooled fireball quad. `end` is the wall-clock time it should hide.
#[derive(Component)]
struct Explosion {
    end: f32,
}

/// Round-robin ring of the persistent fireball quads.
#[derive(Resource)]
struct ExplosionPool {
    entities: Vec<Entity>,
    next: usize,
}

/// A flat ember flung out of a death: flies, decelerates, spins, shrinks, fades.
#[derive(Component)]
struct Spark {
    velocity: Vec2,
    drag: f32,
    spin: f32,
    start_alpha: f32,
    timer: Timer,
}

/// Wires the death-burst material, pool, message, and systems into the enemy
/// plugin (called from `EnemyPlugin::build`).
pub(super) fn register(app: &mut App) {
    app.add_plugins(Material2dPlugin::<DeathExplosionMaterial>::default())
        .add_message::<EnemyDied>()
        .add_systems(Startup, setup_pool)
        .add_systems(Update, (emit_bursts, hide_finished, animate_sparks));
}

/// Builds the persistent pool of hidden fireball quads once, up front.
fn setup_pool(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<DeathExplosionMaterial>>,
) {
    // One unit quad shared by every fireball; each instance sizes it via its
    // transform scale.
    let mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let mut entities = Vec::with_capacity(POOL_SIZE);
    for _ in 0..POOL_SIZE {
        let material = materials.add(DeathExplosionMaterial { params: Vec4::ZERO });
        let entity = commands
            .spawn((
                Explosion { end: 0.0 },
                Mesh2d(mesh.clone()),
                MeshMaterial2d(material),
                Transform::from_scale(Vec3::ZERO),
                Visibility::Hidden,
            ))
            .id();
        entities.push(entity);
    }
    commands.insert_resource(ExplosionPool { entities, next: 0 });
}

/// Turns each [`EnemyDied`] into a fireball (reusing a pooled quad) and a
/// scatter of sparks, both sized by the enemy's starting health.
fn emit_bursts(
    mut died: MessageReader<EnemyDied>,
    time: Res<Time>,
    mut commands: Commands,
    circle: Res<CircleTexture>,
    mut pool: ResMut<ExplosionPool>,
    mut materials: ResMut<Assets<DeathExplosionMaterial>>,
    mut quads: Query<(
        &mut Transform,
        &mut Visibility,
        &mut Explosion,
        &MeshMaterial2d<DeathExplosionMaterial>,
    )>,
) {
    if pool.entities.is_empty() {
        return;
    }
    let now = time.elapsed_secs();
    // One RNG for the whole batch; it advances between events, so bursts in the
    // same frame still differ.
    let mut rng = Rng::from_time();
    for died in died.read() {
        let hp_factor = health_factor(died.health);
        let diameter = died.kind.spec().size * (0.9 + 0.8 * hp_factor);

        // Grab the next pooled quad (round-robin; overruns cut the oldest short).
        let entity = pool.entities[pool.next];
        pool.next = (pool.next + 1) % pool.entities.len();
        if let Ok((mut transform, mut visibility, mut explosion, handle)) = quads.get_mut(entity) {
            transform.translation = died.pos.extend(EXPLOSION_Z);
            transform.scale = Vec3::splat(diameter);
            *visibility = Visibility::Visible;
            explosion.end = now + DURATION;
            if let Some(mut material) = materials.get_mut(&handle.0) {
                material.params = Vec4::new(now, DURATION, rng.range(0.0, 1000.0), 0.0);
            }
        }

        spawn_sparks(&mut commands, &circle, &mut rng, died.pos, died.kind, hp_factor);
    }
}

/// Hides fireballs whose life has run out (they are reused, never despawned).
fn hide_finished(time: Res<Time>, mut quads: Query<(&Explosion, &mut Visibility)>) {
    let now = time.elapsed_secs();
    for (explosion, mut visibility) in &mut quads {
        if *visibility != Visibility::Hidden && now >= explosion.end {
            *visibility = Visibility::Hidden;
        }
    }
}

/// A normalized "how big should this die feel" factor from starting health.
/// `sqrt` keeps a Boss huge without dwarfing the board.
fn health_factor(health: f32) -> f32 {
    (health.max(1.0) / 6.0).sqrt().clamp(0.7, 3.4)
}

/// Scatters bright fire embers outward. Count, speed, and size grow with the
/// enemy's health (capped), so bigger enemies throw a bigger shower.
fn spawn_sparks(
    commands: &mut Commands,
    circle: &CircleTexture,
    rng: &mut Rng,
    pos: Vec2,
    kind: EnemyKind,
    hp_factor: f32,
) {
    // Fire tones (all HDR so the bloom flares them): white-hot, gold, and a
    // deep ember, with a nod to the enemy's own family so the burst still reads
    // as *that* enemy coming apart.
    let white = Color::from(LinearRgba::rgb(4.4, 3.9, 2.6));
    let gold = Color::from(LinearRgba::rgb(4.0, 2.4, 0.5));
    let ember = Color::from(LinearRgba::rgb(3.0, 0.7, 0.15));
    let (family, ..) = art::tones(kind);
    let palette = [white, gold, ember, gold, Color::from(family.to_linear() * 1.6)];

    let count = (6.0 + hp_factor * 4.0).min(22.0) as usize;
    for i in 0..count {
        let dir = Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU));
        let speed = rng.range(80.0, 210.0) * (0.75 + 0.45 * hp_factor);
        let size = rng.range(2.5, 5.5) * (0.85 + 0.35 * hp_factor);
        let color = palette[i % palette.len()];
        commands.spawn((
            Spark {
                velocity: dir * speed,
                drag: rng.range(3.5, 6.5),
                spin: rng.range(-16.0, 16.0),
                start_alpha: 1.0,
                timer: Timer::from_seconds(rng.range(0.3, 0.5), TimerMode::Once),
            },
            LevelEntity,
            circle.sprite(color, size),
            Transform::from_translation(pos.extend(SPARK_Z)),
        ));
    }
}

/// Drives every ember: fly out and decelerate, spin, shrink, and fade, then
/// despawn (sparks are sprites, so despawning them is safe).
fn animate_sparks(
    mut commands: Commands,
    time: Res<Time>,
    mut sparks: Query<(Entity, &mut Spark, &mut Transform, &mut Sprite)>,
) {
    let dt = time.delta_secs();
    for (entity, mut spark, mut transform, mut sprite) in &mut sparks {
        if spark.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        let t = spark.timer.fraction();
        let velocity = spark.velocity;
        transform.translation.x += velocity.x * dt;
        transform.translation.y += velocity.y * dt;
        let damp = (1.0 - spark.drag * dt).max(0.0);
        spark.velocity *= damp;
        transform.rotate_z(spark.spin * dt);
        // Embers shrink as they cool.
        transform.scale = Vec3::splat((1.0 - 0.6 * t).max(0.1));
        sprite.color = sprite.color.with_alpha(spark.start_alpha * (1.0 - t));
    }
}
