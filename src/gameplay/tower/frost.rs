//! The Frost Spire's freezing gale.
//!
//! The spire deals no damage. Instead it aims a cone of cold wind at its
//! target ([`blow_wind`]): every enemy inside the cone is [`Chilled`] — slowed
//! by the tower's `slow` fraction, with the chill lingering `chill_linger`
//! seconds after leaving the wind. Continuous exposure rolls a critical every
//! [`FREEZE_TICK`] seconds: on success the enemy is [`Frozen`] solid for a
//! moment, then gains [`FreezeImmune`] for [`REFREEZE_IMMUNITY`] seconds so
//! the spire can never chain-stun one enemy.
//!
//! Visuals and audio:
//! - The wind itself is a shader cone (`assets/shaders/frost_wind.wgsl`)
//!   drawn on a fixed pool of persistent quads — assigned to blowing towers
//!   each frame and hidden otherwise. Reuse (never despawning) keeps it
//!   allocation-free and sidesteps the Bevy 0.19 alpha-blended-mesh despawn
//!   bug (see `core/textures.rs`).
//! - Enemies in the wind grow a translucent ice overlay whose opacity tracks
//!   how slowed they are; a full freeze snaps it near-opaque and pops a ring
//!   of ice sparkles.
//! - A wind loop (`sounds/ice_wind.wav`) plays while any spire is blowing,
//!   faded in with a short attack and out with a longer release so it never
//!   clicks on or off.

use bevy::audio::Volume;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

use crate::core::audio::{PlaySound, SoundKind};
use crate::core::game_state::GameState;
use crate::core::palette;
use crate::core::textures::CircleTexture;
use crate::gameplay::enemy::Enemy;
use crate::gameplay::level::{Level, LevelEntity, Rng};

use super::catalog::TowerKind;
use super::combat::{priority_key, Turret};
use super::upgrades::Tower;

/// Seconds of continuous wind between critical-freeze rolls — the "every x
/// seconds" cadence.
const FREEZE_TICK: f32 = 1.5;
/// How long a critical freeze holds the enemy solid.
const FREEZE_DURATION: f32 = 1.1;
/// A thawed enemy cannot be refrozen for this long.
const REFREEZE_IMMUNITY: f32 = 5.0;

/// How many wind cones can render at once (extra spires still chill, their
/// cones just aren't drawn). Persistent hidden quads are cheap.
const WIND_POOL_SIZE: usize = 12;
/// Above ground features and build spots, below enemies (z 4) so the gale
/// reads as blowing *across* the board without burying its targets.
const WIND_Z: f32 = 3.6;
/// Radians per second of exponential smoothing for the wind's aim (matches
/// the shared turret feel).
const AIM_TURN_SPEED: f32 = 9.0;
/// Wind strength fade in/out per second (visual cone only).
const WIND_FADE: f32 = 5.0;

/// The wind loop's target volume while blowing ("fairly quiet").
const WIND_VOLUME: f32 = 0.13;
/// Volume-per-second rates: a short attack, a longer, softer release.
const WIND_ATTACK: f32 = 4.0;
const WIND_RELEASE: f32 = 1.4;

// --- Enemy state -----------------------------------------------------------------

/// An enemy caught in (or recently out of) freezing wind. `follow_path`
/// multiplies movement by `1 - slow`.
#[derive(Component)]
pub struct Chilled {
    /// Strongest slow currently applied (0..1; 1 = stopped).
    pub slow: f32,
    /// Seconds of chill left once out of every cone.
    linger: f32,
    /// Continuous seconds spent in wind; drives the freeze-roll cadence.
    wind_time: f32,
    /// `wind_time` threshold of the next critical-freeze roll.
    next_roll: f32,
}

/// A critically frozen enemy: solid ice, zero movement, until the timer
/// thaws it (then [`FreezeImmune`] blocks an immediate refreeze).
#[derive(Component)]
pub struct Frozen {
    timer: Timer,
}

/// Blocks critical freezes until `time.elapsed_secs()` passes `until`.
#[derive(Component)]
pub struct FreezeImmune {
    until: f32,
}

/// The translucent ice coat child sprite on a chilled enemy. Excluded from
/// `phase_cycle`'s alpha sweep so the frost look survives on Phase drones.
#[derive(Component)]
pub struct FrostOverlay;

/// A short-lived ice sparkle from a critical freeze: drifts out and fades.
#[derive(Component)]
struct FreezeSparkle {
    velocity: Vec2,
    timer: Timer,
}

// --- Wind cone rendering -----------------------------------------------------------

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct WindMaterial {
    #[uniform(0)]
    color: LinearRgba,
    /// x: per-tower seed, y: strength 0..1, z: cone start width fraction.
    #[uniform(0)]
    params: Vec4,
}

impl Material2d for WindMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/frost_wind.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/frost_wind.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// One persistent pooled wind quad.
#[derive(Component)]
struct WindQuad;

/// Round-robin-free pool: quads are handed to blowing spires in query order
/// every frame, so no allocation and no spawn/despawn ever happens for wind.
#[derive(Resource)]
struct WindPool {
    entities: Vec<Entity>,
}

/// Per-spire wind state: the smoothed aim the cone (and turret) points
/// along, and the visual fade strength.
#[derive(Component)]
pub struct WindState {
    aim: Vec2,
    strength: f32,
}

/// Marks the looping wind audio entity.
#[derive(Component)]
struct WindLoop;

pub(super) fn register(app: &mut App) {
    app.add_plugins(Material2dPlugin::<WindMaterial>::default())
        .add_systems(Startup, (setup_wind_pool, setup_wind_loop))
        .add_systems(
            Update,
            (blow_wind, decay_chill, tick_frozen, update_frost_overlays, animate_sparkles)
                .chain()
                .run_if(in_state(GameState::Playing)),
        )
        // Outside the Playing gate so the cones hide and the loop fades out
        // when a run ends or the game pauses mid-gust.
        .add_systems(Update, (sync_wind_quads, fade_wind_loop));
}

fn setup_wind_pool(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WindMaterial>>,
) {
    let mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let mut entities = Vec::with_capacity(WIND_POOL_SIZE);
    for i in 0..WIND_POOL_SIZE {
        let material = materials.add(WindMaterial {
            color: LinearRgba::NONE,
            params: Vec4::new(i as f32 * 37.7, 0.0, 0.12, 0.0),
        });
        entities.push(
            commands
                .spawn((
                    WindQuad,
                    Mesh2d(mesh.clone()),
                    MeshMaterial2d(material),
                    Transform::from_scale(Vec3::ZERO),
                    Visibility::Hidden,
                ))
                .id(),
        );
    }
    commands.insert_resource(WindPool { entities });
}

fn setup_wind_loop(mut commands: Commands, server: Res<AssetServer>) {
    commands.spawn((
        WindLoop,
        AudioPlayer::new(server.load("sounds/ice_wind.wav")),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
}

/// The spire's whole tick: pick a target by the tower's targeting mode, lean
/// the aim toward it, turn the turret, and chill (and maybe crit-freeze)
/// every enemy inside the cone.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn blow_wind(
    mut commands: Commands,
    time: Res<Time>,
    level: Res<Level>,
    circle: Res<CircleTexture>,
    mut sounds: MessageWriter<PlaySound>,
    mut towers: Query<(Entity, &mut Tower, &Transform, &Children), Without<Turret>>,
    mut turrets: Query<&mut Transform, With<Turret>>,
    mut wind_states: Query<&mut WindState>,
    mut enemies: Query<
        (
            Entity,
            &Enemy,
            &Transform,
            Option<&mut Chilled>,
            Option<&FreezeImmune>,
            Option<&Frozen>,
        ),
        (Without<Tower>, Without<Turret>),
    >,
) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    let blend = 1.0 - (-AIM_TURN_SPEED * dt).exp();
    let mut rng = Rng::new((now * 977.0) as u64 ^ 0x1CE);

    for (tower_entity, tower, tower_transform, children) in &mut towers {
        if tower.kind != TowerKind::Frost {
            continue;
        }
        let tower_pos = tower_transform.translation.truncate();

        // Best target under this spire's targeting mode.
        let target = enemies
            .iter()
            .filter_map(|(_, enemy, t, ..)| {
                let pos = t.translation.truncate();
                let dist = tower_pos.distance(pos);
                (dist <= tower.range).then(|| {
                    let to_goal = enemy.distance_to_goal(pos, &level.paths);
                    (pos, priority_key(tower.targeting, to_goal, enemy.remaining_hp(), dist))
                })
            })
            .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)))
            .map(|(pos, _)| pos);

        // Smooth the aim toward the target and fade the gale in/out. The
        // state component is added lazily so freshly built spires just work.
        let Ok(mut wind) = wind_states.get_mut(tower_entity) else {
            commands.entity(tower_entity).insert(WindState {
                aim: Vec2::Y,
                strength: 0.0,
            });
            continue;
        };
        if let Some(target_pos) = target {
            let desired = (target_pos - tower_pos).normalize_or(wind.aim);
            wind.aim = wind.aim.lerp(desired, blend).normalize_or(desired);
            wind.strength = (wind.strength + WIND_FADE * dt).min(1.0);
        } else {
            wind.strength = (wind.strength - WIND_FADE * dt).max(0.0);
        }

        // Turret art points up (+Y); rotate it along the smoothed aim.
        let aim_angle =
            Quat::from_rotation_z(wind.aim.y.atan2(wind.aim.x) - std::f32::consts::FRAC_PI_2);
        for child in children.iter() {
            if let Ok(mut turret_transform) = turrets.get_mut(child) {
                turret_transform.rotation = aim_angle;
            }
        }

        if target.is_none() {
            continue;
        }
        // Chill everything inside the cone around the smoothed aim.
        let cone_half = tower.cone / 2.0;
        for (enemy_entity, enemy, enemy_transform, chilled, immune, frozen) in &mut enemies {
            let pos = enemy_transform.translation.truncate();
            let to_enemy = pos - tower_pos;
            if to_enemy.length() > tower.range || wind.aim.angle_to(to_enemy).abs() > cone_half {
                continue;
            }
            let mut roll_freeze = false;
            match chilled {
                Some(mut chilled) => {
                    // The strongest wind on the enemy wins.
                    chilled.slow = chilled.slow.max(tower.slow);
                    chilled.linger = chilled.linger.max(tower.chill_linger);
                    chilled.wind_time += dt;
                    if chilled.wind_time >= chilled.next_roll {
                        chilled.next_roll += FREEZE_TICK;
                        roll_freeze = true;
                    }
                }
                None => {
                    commands.entity(enemy_entity).try_insert(Chilled {
                        slow: tower.slow,
                        linger: tower.chill_linger,
                        wind_time: 0.0,
                        next_roll: FREEZE_TICK,
                    });
                }
            }

            // The critical: blown on long enough, the enemy may freeze solid.
            let immune = immune.is_some_and(|immune| now < immune.until);
            if roll_freeze
                && frozen.is_none()
                && !immune
                && rng.range(0.0, 1.0) < tower.freeze_chance
            {
                commands.entity(enemy_entity).try_insert(Frozen {
                    timer: Timer::from_seconds(FREEZE_DURATION, TimerMode::Once),
                });
                sounds.write(PlaySound(SoundKind::Freeze));
                spawn_freeze_burst(&mut commands, &circle, &mut rng, pos, enemy.kind.spec().size);
            }
        }
    }
}

/// Runs the chill down once an enemy is out of every cone (the wind refresh
/// in [`blow_wind`] tops `linger` back up each frame it's inside), and clears
/// expired freeze immunity so the components don't pile up.
fn decay_chill(
    mut commands: Commands,
    time: Res<Time>,
    mut chilled: Query<(Entity, &mut Chilled)>,
    immune: Query<(Entity, &FreezeImmune)>,
) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    for (entity, mut chill) in &mut chilled {
        chill.linger -= dt;
        if chill.linger > 0.0 {
            continue;
        }
        // Out of the wind long enough: the coat melts and the exposure clock
        // resets (the freeze cadence requires *continuous* wind).
        commands.entity(entity).remove::<Chilled>();
    }
    for (entity, immunity) in &immune {
        if now >= immunity.until {
            commands.entity(entity).remove::<FreezeImmune>();
        }
    }
}

/// Thaws critical freezes and stamps the refreeze immunity.
fn tick_frozen(
    mut commands: Commands,
    time: Res<Time>,
    mut frozen: Query<(Entity, &mut Frozen)>,
) {
    let now = time.elapsed_secs();
    for (entity, mut frozen) in &mut frozen {
        if frozen.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).remove::<Frozen>().try_insert(FreezeImmune {
                until: now + REFREEZE_IMMUNITY,
            });
        }
    }
}

/// Keeps every chilled enemy wearing a translucent ice coat: spawned on the
/// first chill, opacity tracking the slow (a full freeze snaps it near
/// opaque), melted away once the chill ends.
#[allow(clippy::type_complexity)]
fn update_frost_overlays(
    mut commands: Commands,
    circle: Res<CircleTexture>,
    enemies: Query<(Entity, &Enemy, Option<&Chilled>, Option<&Frozen>, &Children)>,
    mut overlays: Query<&mut Sprite, With<FrostOverlay>>,
) {
    for (entity, enemy, chilled, frozen, children) in &enemies {
        let alpha = if frozen.is_some() {
            0.85
        } else {
            chilled.map_or(0.0, |chill| 0.2 + chill.slow * 0.4)
        };
        let overlay = children.iter().find(|&child| overlays.contains(child));
        match overlay {
            Some(child) => {
                if alpha <= 0.0 {
                    commands.entity(child).despawn();
                } else if let Ok(mut sprite) = overlays.get_mut(child) {
                    sprite.color = palette::ice().with_alpha(alpha);
                }
            }
            None if alpha > 0.0 => {
                let size = enemy.kind.spec().size;
                commands.entity(entity).with_children(|parent| {
                    parent.spawn((
                        FrostOverlay,
                        // Slightly proud of the body so the coat reads as a
                        // shell of ice, tucked under the health bar (z 0.1).
                        circle.sprite(palette::ice().with_alpha(alpha), size * 0.58),
                        Transform::from_xyz(0.0, 0.0, 0.08),
                    ));
                });
            }
            None => {}
        }
    }
}

/// A ring of ice sparkles marking a critical freeze: pale shards flung
/// outward that drift, slow, and fade. Plain sprites, safe to despawn.
fn spawn_freeze_burst(
    commands: &mut Commands,
    circle: &CircleTexture,
    rng: &mut Rng,
    pos: Vec2,
    size: f32,
) {
    // A bright flash ring first so the crit lands visually even mid-swarm.
    commands.spawn((
        FreezeSparkle {
            velocity: Vec2::ZERO,
            timer: Timer::from_seconds(0.22, TimerMode::Once),
        },
        LevelEntity,
        // Pushed past 1.0 in linear space so bloom catches the crit flash.
        circle.sprite(
            Color::from((palette::ice_light().to_linear() * 2.2).with_alpha(1.0)),
            size * 0.55,
        ),
        Transform::from_translation(pos.extend(6.3)),
    ));
    for _ in 0..7 {
        let dir = Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU));
        commands.spawn((
            FreezeSparkle {
                velocity: dir * rng.range(40.0, 110.0),
                timer: Timer::from_seconds(rng.range(0.3, 0.5), TimerMode::Once),
            },
            LevelEntity,
            circle.sprite(palette::ice_light(), rng.range(1.6, 3.2)),
            Transform::from_translation((pos + dir * size * 0.3).extend(6.25)),
        ));
    }
}

fn animate_sparkles(
    mut commands: Commands,
    time: Res<Time>,
    mut sparkles: Query<(Entity, &mut FreezeSparkle, &mut Transform, &mut Sprite)>,
) {
    let dt = time.delta_secs();
    for (entity, mut sparkle, mut transform, mut sprite) in &mut sparkles {
        if sparkle.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        let t = sparkle.timer.fraction();
        let velocity = sparkle.velocity;
        transform.translation.x += velocity.x * dt;
        transform.translation.y += velocity.y * dt;
        sparkle.velocity *= (1.0 - 4.0 * dt).max(0.0);
        sprite.color = sprite.color.with_alpha(1.0 - t);
    }
}

/// Hands the pooled cone quads to blowing spires each frame: position along
/// the smoothed aim, scale to (range, widest cone extent), refresh the
/// palette color (theme-aware) and shader params. Unused quads hide.
#[allow(clippy::type_complexity)]
fn sync_wind_quads(
    pool: Option<Res<WindPool>>,
    towers: Query<(&Tower, &Transform, &WindState)>,
    mut materials: ResMut<Assets<WindMaterial>>,
    mut quads: Query<
        (&mut Transform, &mut Visibility, &MeshMaterial2d<WindMaterial>),
        (With<WindQuad>, Without<Tower>),
    >,
) {
    let Some(pool) = pool else { return };
    let mut next = 0;
    for (tower, tower_transform, wind) in &towers {
        if tower.kind != TowerKind::Frost || wind.strength <= 0.01 || next >= pool.entities.len() {
            continue;
        }
        let Ok((mut transform, mut visibility, handle)) = quads.get_mut(pool.entities[next]) else {
            continue;
        };
        next += 1;

        let tower_pos = tower_transform.translation.truncate();
        let width = 2.0 * tower.range * (tower.cone / 2.0).tan();
        // The unit quad's local +X (uv.x: 0 -> 1) runs from the staff outward.
        let center = tower_pos + wind.aim * tower.range / 2.0;
        *transform = Transform::from_translation(center.extend(WIND_Z))
            .with_rotation(Quat::from_rotation_z(wind.aim.y.atan2(wind.aim.x)))
            .with_scale(Vec3::new(tower.range, width, 1.0));
        *visibility = Visibility::Visible;
        if let Some(mut material) = materials.get_mut(&handle.0) {
            material.color = palette::icetower_light().with_alpha(0.75).into();
            material.params.y = wind.strength;
        }
    }
    for &entity in &pool.entities[next..] {
        if let Ok((_, mut visibility, _)) = quads.get_mut(entity) {
            *visibility = Visibility::Hidden;
        }
    }
}

/// Eases the wind loop's volume toward its target: [`WIND_VOLUME`] while any
/// spire is blowing during play, silence otherwise. The attack is short and
/// the release long, so gusts swell in and sigh out instead of clicking.
fn fade_wind_loop(
    time: Res<Time>,
    state: Res<State<GameState>>,
    winds: Query<&WindState>,
    mut sinks: Query<&mut AudioSink, With<WindLoop>>,
) {
    let Ok(mut sink) = sinks.single_mut() else { return };
    let blowing = *state.get() == GameState::Playing
        && winds.iter().any(|wind| wind.strength > 0.05);
    let target = if blowing { WIND_VOLUME } else { 0.0 };
    let current = sink.volume().to_linear();
    let rate = if target > current { WIND_ATTACK } else { WIND_RELEASE };
    let step = rate * WIND_VOLUME * time.delta_secs();
    let next = if target > current {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    };
    if (next - current).abs() > f32::EPSILON {
        sink.set_volume(Volume::Linear(next));
    }
}
