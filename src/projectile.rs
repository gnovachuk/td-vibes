//! Projectiles: home in on their target enemy and apply damage on hit.

use bevy::prelude::*;

use crate::audio::{PlaySound, SoundKind};
use crate::enemy::Enemy;
use crate::game_state::GameState;
use crate::palette;

const PROJECTILE_SPEED: f32 = 400.0;
const PROJECTILE_SIZE: f32 = 8.0;
const HIT_RADIUS: f32 = 10.0;

#[derive(Component)]
pub struct Projectile {
    target: Entity,
    damage: i32,
}

pub fn spawn_projectile(commands: &mut Commands, from: Vec2, target: Entity, damage: i32) {
    commands.spawn((
        Projectile { target, damage },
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

fn move_projectiles(
    mut commands: Commands,
    time: Res<Time>,
    mut sounds: MessageWriter<PlaySound>,
    mut projectiles: Query<(Entity, &Projectile, &mut Transform)>,
    mut enemies: Query<(&mut Enemy, &Transform), Without<Projectile>>,
) {
    for (entity, projectile, mut transform) in &mut projectiles {
        let Ok((mut enemy, enemy_transform)) = enemies.get_mut(projectile.target) else {
            // Target already died or finished the path.
            commands.entity(entity).despawn();
            continue;
        };
        let pos = transform.translation.truncate();
        let target_pos = enemy_transform.translation.truncate();
        let to_target = target_pos - pos;
        let step = PROJECTILE_SPEED * time.delta_secs();

        if to_target.length() <= step + HIT_RADIUS {
            // Death (and the coin reward) is handled by the enemy module.
            enemy.hp -= projectile.damage;
            sounds.write(PlaySound(SoundKind::ProjectileImpact));
            commands.entity(entity).despawn();
        } else {
            let new_pos = pos + to_target.normalize() * step;
            transform.translation = new_pos.extend(transform.translation.z);
        }
    }
}
