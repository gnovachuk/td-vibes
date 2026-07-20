//! Coins that burst out of dying enemies, gravitate toward a nearby cursor,
//! and grant money when collected.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::core::audio::{PlaySound, SoundKind};
use crate::core::cursor::CursorWorldPos;
use crate::gameplay::economy::Money;
use crate::core::game_state::GameState;
use crate::core::palette;
use crate::meta::skills::Skills;
use crate::core::textures::CircleTexture;

const COIN_VALUE: u32 = 1;
const COIN_RADIUS: f32 = 4.0;
const GLOW_RADIUS: f32 = 3.0;
const GLOW_ALPHA: f32 = 0.9;
const SCATTER_SPEED: f32 = 340.0;
/// Exponential velocity damping per second.
const FRICTION: f32 = 4.0;
const ATTRACT_RADIUS: f32 = 130.0;
const ATTRACT_ACCEL: f32 = 2600.0;
const COLLECT_RADIUS: f32 = 16.0;

#[derive(Component)]
pub struct Coin {
    value: u32,
    velocity: Vec2,
}

/// The soft halo child that makes a coin look like it glows.
#[derive(Component)]
struct CoinGlow;

pub struct CoinsPlugin;

impl Plugin for CoinsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (move_and_collect_coins, pulse_glow).run_if(in_state(GameState::Playing)),
        );
    }
}

/// Burst a ring of `count` coins outward from `pos`. `seed` varies the
/// scatter angles.
pub fn spawn_coin_burst(
    commands: &mut Commands,
    circle: &CircleTexture,
    pos: Vec2,
    seed: f32,
    count: usize,
) {
    for i in 0..count {
        let angle = seed + i as f32 * TAU / count as f32;
        let speed = SCATTER_SPEED * (0.8 + 0.4 * ((seed * 13.7 + i as f32 * 5.3).sin() * 0.5 + 0.5));
        commands
            .spawn((
                Coin {
                    value: COIN_VALUE,
                    velocity: Vec2::from_angle(angle) * speed,
                },
                circle.sprite(palette::money(), COIN_RADIUS),
                Transform::from_translation(pos.extend(6.0)),
            ))
            .with_children(|parent| {
                parent.spawn((
                    CoinGlow,
                    circle.sprite(palette::money().with_alpha(GLOW_ALPHA), GLOW_RADIUS),
                    Transform::from_xyz(0.0, 0.0, -0.1),
                ));
            });
    }
}

fn move_and_collect_coins(
    mut commands: Commands,
    time: Res<Time>,
    cursor: Res<CursorWorldPos>,
    skills: Res<Skills>,
    mut money: ResMut<Money>,
    mut sounds: MessageWriter<PlaySound>,
    mut coins: Query<(Entity, &mut Coin, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let cursor_world = cursor.0;
    // Magnet perks widen the pull; the Collector perk removes the limit so
    // coins home in from anywhere on the field.
    let attract_radius = ATTRACT_RADIUS * skills.magnet_mult();
    let auto_collect = skills.auto_collect();

    for (entity, mut coin, mut transform) in &mut coins {
        let pos = transform.translation.truncate();

        if let Some(cursor) = cursor_world {
            let to_cursor = cursor - pos;
            let dist = to_cursor.length();
            if dist < COLLECT_RADIUS {
                money.0 += coin.value;
                sounds.write(PlaySound(SoundKind::CoinPickup));
                commands.entity(entity).despawn();
                continue;
            }
            if auto_collect || dist < attract_radius {
                // Pull harder the closer the cursor gets; distant coins under
                // auto-collect still get a steady baseline tug.
                let strength = (1.0 - dist / attract_radius).max(0.0);
                coin.velocity += to_cursor / dist * ATTRACT_ACCEL * (0.3 + strength) * dt;
            }
        }

        coin.velocity *= (-FRICTION * dt).exp();
        let new_pos = pos + coin.velocity * dt;
        transform.translation = new_pos.extend(transform.translation.z);
    }
}

fn pulse_glow(time: Res<Time>, mut glows: Query<&mut Transform, With<CoinGlow>>) {
    for (i, mut transform) in glows.iter_mut().enumerate() {
        let phase = time.elapsed_secs() * 5.0 + i as f32 * 0.9;
        transform.scale = Vec3::splat(1.0 + 0.15 * phase.sin());
    }
}
