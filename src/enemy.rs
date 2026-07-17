//! Enemy catalog (kinds and stats) and behavior: spawning, path following,
//! health bars, and death.
//!
//! New enemy types are added by extending `EnemyKind` and defining an
//! `EnemySpec` for it — waves and combat pick them up automatically.

use bevy::prelude::*;
use serde::Deserialize;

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
}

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

impl EnemyKind {
    pub fn spec(self) -> &'static EnemySpec {
        match self {
            EnemyKind::Basic => &BASIC_ENEMY,
            EnemyKind::Runner => &RUNNER_ENEMY,
            EnemyKind::Brute => &BRUTE_ENEMY,
        }
    }
}

// --- Components and systems --------------------------------------------------

#[derive(Component)]
pub struct Enemy {
    pub hp: i32,
    pub kind: EnemyKind,
    max_hp: i32,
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

pub fn spawn_enemy(commands: &mut Commands, level: &Level, kind: EnemyKind) {
    let spec = kind.spec();
    let bar_width = spec.size + 4.0;
    let bar_offset = spec.size / 2.0 + 8.0;
    let mut transform = Transform::from_translation(level.waypoints[0].extend(4.0));
    // The runner is a diamond (rotated square) so kinds are distinguishable
    // while sharing the single enemy accent color.
    if kind == EnemyKind::Runner {
        transform.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
    }
    commands
        .spawn((
            Enemy {
                hp: spec.hp,
                kind,
                max_hp: spec.hp,
                next_waypoint: 1,
            },
            Sprite::from_color(palette::ENEMY, Vec2::splat(spec.size)),
            transform,
        ))
        .with_children(|parent| {
            parent.spawn((
                Sprite::from_color(
                    palette::GRID_LINE,
                    Vec2::new(bar_width, HEALTH_BAR_HEIGHT),
                ),
                Transform::from_xyz(0.0, bar_offset, 0.1),
            ));
            parent.spawn((
                HealthBarFill { full_width: bar_width },
                Sprite::from_color(
                    palette::BUILD_SPOT,
                    Vec2::new(bar_width, HEALTH_BAR_HEIGHT),
                ),
                Transform::from_xyz(0.0, bar_offset, 0.2),
            ));
        });
}

fn follow_path(
    mut commands: Commands,
    time: Res<Time>,
    level: Res<Level>,
    wave: Res<WaveState>,
    mut enemies: Query<(Entity, &mut Enemy, &mut Transform)>,
    mut nexus: Query<&mut Nexus>,
) {
    let speed_multiplier = wave.enemy_speed_multiplier();
    for (entity, mut enemy, mut transform) in &mut enemies {
        let mut budget = enemy.kind.spec().speed * speed_multiplier * time.delta_secs();
        while budget > 0.0 {
            let Some(&target) = level.waypoints.get(enemy.next_waypoint) else {
                if let Ok(mut nexus) = nexus.single_mut() {
                    nexus.hp -= enemy.kind.spec().nexus_damage;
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
    enemies: Query<(Entity, &Enemy, &Transform)>,
) {
    for (entity, enemy, transform) in &enemies {
        if enemy.hp > 0 {
            continue;
        }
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
        sprite.color = palette::ENEMY.with_alpha(1.0 - t);
    }
}
