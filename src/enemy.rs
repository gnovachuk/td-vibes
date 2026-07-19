//! Enemy catalog (kinds and stats) and behavior: spawning, path following,
//! health bars, and death.
//!
//! New enemy types are added by extending `EnemyKind` and defining an
//! `EnemySpec` for it — waves and combat pick them up automatically.

use bevy::prelude::*;
use serde::Deserialize;

use crate::audio::{PlaySound, SoundKind};
use crate::camera_shake::CameraShake;
use crate::coins;
use crate::game_state::GameState;
use crate::level::Level;
use crate::nexus::Nexus;
use crate::palette;
use crate::textures::CircleTexture;
use crate::waves::WaveState;

const HEALTH_BAR_HEIGHT: f32 = 4.0;

const DEATH_DURATION: f32 = 0.35;

// --- Catalog ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum EnemyKind {
    Basic,
    Runner,
    Brute,
    /// Final-wave titan. HP/speed come from [`crate::level::LevelDef`]; the
    /// catalog values below are only fallbacks for size / nexus / coins.
    Boss,
}

#[derive(Clone, Copy)]
pub struct EnemySpec {
    pub hp: i32,
    pub speed: f32,
    pub size: f32,
    /// Damage dealt to the nexus when this enemy reaches the path end.
    pub nexus_damage: i32,
    /// Coins dropped on death.
    pub coins: usize,
}

const BASIC_ENEMY: EnemySpec = EnemySpec {
    hp: 3,
    speed: 80.0,
    size: 24.0,
    nexus_damage: 2,
    coins: 5,
};

const RUNNER_ENEMY: EnemySpec = EnemySpec {
    hp: 2,
    speed: 150.0,
    size: 18.0,
    nexus_damage: 1,
    coins: 3,
};

const BRUTE_ENEMY: EnemySpec = EnemySpec {
    hp: 12,
    speed: 45.0,
    size: 32.0,
    nexus_damage: 5,
    coins: 12,
};

/// Defaults for size / loot. Per-level HP and speed are applied in
/// [`spawn_enemy`] from the selected [`crate::level::LevelDef`].
const BOSS_ENEMY: EnemySpec = EnemySpec {
    hp: 1,
    speed: 30.0,
    size: 52.0,
    // Unused: a boss reaching the nexus destroys it outright (`follow_path`).
    nexus_damage: 0,
    coins: 40,
};

impl EnemyKind {
    pub fn spec(self) -> &'static EnemySpec {
        match self {
            EnemyKind::Basic => &BASIC_ENEMY,
            EnemyKind::Runner => &RUNNER_ENEMY,
            EnemyKind::Brute => &BRUTE_ENEMY,
            EnemyKind::Boss => &BOSS_ENEMY,
        }
    }
}

// --- Components and systems --------------------------------------------------

#[derive(Component)]
pub struct Enemy {
    pub hp: i32,
    pub kind: EnemyKind,
    max_hp: i32,
    /// World units per second; stored so bosses can use per-level speeds.
    speed: f32,
    /// Index of the next waypoint in `Level::waypoints`.
    next_waypoint: usize,
}

/// The colored fill of an enemy's health bar (child of the enemy).
#[derive(Component)]
struct HealthBarFill {
    full_width: f32,
}

/// Plays the death animation, then despawns.
#[derive(Component)]
pub struct Dying {
    timer: Timer,
}

pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (follow_path, update_health_bars, start_death, animate_death)
                .run_if(in_state(GameState::Playing)),
        );
    }
}

pub fn spawn_enemy(
    commands: &mut Commands,
    circle: &CircleTexture,
    level: &Level,
    kind: EnemyKind,
) {
    let mut spec = *kind.spec();
    // Boss HP/speed are tuned per level for a razor-thin perfect-play clear.
    if kind == EnemyKind::Boss {
        spec.hp = level.def.boss_hp;
        spec.speed = level.def.boss_speed;
    }
    let size = spec.size;
    let bar_width = size + 4.0;
    let bar_offset = size / 2.0 + 8.0;
    let mut transform = Transform::from_translation(level.waypoints[0].extend(4.0));
    // The runner is a rotated square so it reads as a dart; children inherit
    // the rotation, keeping its streak aligned with the diamond's long axis.
    if kind == EnemyKind::Runner {
        transform.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    }
    // Silhouettes differ per role: the basic grunt is a soft circle, the
    // runner a slim dart (speed), the brute and boss chunky octagonal stars
    // (bulk). The parent sprite is the main body; the octagon's second,
    // rotated square is added in `spawn_enemy_detail`.
    let body_sprite = match kind {
        EnemyKind::Basic => circle.sprite(palette::enemy(), size / 2.0),
        EnemyKind::Runner => {
            Sprite::from_color(palette::enemy(), Vec2::new(size * 0.72, size * 1.28))
        }
        EnemyKind::Brute | EnemyKind::Boss => {
            Sprite::from_color(palette::enemy(), Vec2::splat(size))
        }
    };
    commands
        .spawn((
            Enemy {
                hp: spec.hp,
                kind,
                max_hp: spec.hp,
                speed: spec.speed,
                next_waypoint: 1,
            },
            body_sprite,
            transform,
        ))
        .with_children(|parent| {
            spawn_enemy_detail(parent, circle, kind, size);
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

/// Flat two-tone detailing per enemy kind: a dark strip along the bottom
/// suggests form, the rest of the silhouette telegraphs the role (dart =
/// fast, studded armor = tough).
fn spawn_enemy_detail(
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

fn follow_path(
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
            let Some(&target) = level.waypoints.get(enemy.next_waypoint) else {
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

fn update_health_bars(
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

fn start_death(
    mut commands: Commands,
    time: Res<Time>,
    circle: Res<CircleTexture>,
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
        sounds.write(PlaySound(SoundKind::EnemyDeath));
        coins::spawn_coin_burst(
            &mut commands,
            &circle,
            transform.translation.truncate(),
            time.elapsed_secs(),
            enemy.kind.spec().coins,
        );
        // Removing `Enemy` stops movement and targeting; the health bar
        // children are despawned so only the fading body remains.
        commands
            .entity(entity)
            .remove::<Enemy>()
            .insert(Dying {
                timer: Timer::from_seconds(DEATH_DURATION, TimerMode::Once),
            })
            .despawn_related::<Children>();
    }
}

fn animate_death(
    mut commands: Commands,
    time: Res<Time>,
    mut dying: Query<(Entity, &mut Dying, &mut Transform, &mut Sprite)>,
) {
    for (entity, mut dying, mut transform, mut sprite) in &mut dying {
        dying.timer.tick(time.delta());
        if dying.timer.is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        let t = dying.timer.fraction();
        transform.scale = Vec3::splat(1.0 + 0.7 * t);
        sprite.color = palette::enemy().with_alpha(1.0 - t);
    }
}
