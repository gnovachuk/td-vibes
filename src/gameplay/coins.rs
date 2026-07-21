//! Coins that burst out of dying enemies, gravitate toward a nearby cursor,
//! and grant money when collected.

use std::f32::consts::{FRAC_PI_4, TAU};

use bevy::prelude::*;

use crate::core::audio::{PlaySound, SoundKind};
use crate::core::cursor::CursorWorldPos;
use crate::gameplay::economy::Money;
use crate::core::game_state::GameState;
use crate::meta::skills::Skills;
use crate::core::textures::CircleTexture;

const COIN_VALUE: u32 = 1;
/// The bright rim's point-to-point radius (the whole gem's half-height).
const GEM_RADIUS: f32 = 4.8;
/// The gold face, a touch smaller so the rim shows as a thin ring around it.
const BODY_RADIUS: f32 = 4.1;
const SCATTER_SPEED: f32 = 340.0;

// The gem's faces are fixed golds (off the palette, like the muzzle-flash
// colors in `tower::bolt`) and deliberately kept under 1.0 so the body itself
// never blooms — it stays a solid, shaded gem. Only `GEM_RIM` is pushed past
// 1.0, so the camera bloom catches just the thin outline as a glint.
/// The main gold face.
const GEM_GOLD: Color = Color::srgb(0.90, 0.72, 0.32);
/// The lit crown facet up top (light source above).
const GEM_LIGHT: Color = Color::srgb(0.99, 0.90, 0.60);
/// The shaded pavilion facet below.
const GEM_DARK: Color = Color::srgb(0.62, 0.46, 0.20);
/// A tiny specular highlight riding the crown.
const GEM_GLINT: Color = Color::srgb(0.99, 0.97, 0.86);
/// The one HDR element: a thin, bright outline for the bloom to halo.
const GEM_RIM: LinearRgba = LinearRgba { red: 5.4, green: 4.1, blue: 1.5, alpha: 1.0 };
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

/// The gem's thin outline — the only part that blooms; it shimmers in scale.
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
                Transform::from_translation(pos.extend(6.0)),
                Visibility::Visible,
            ))
            .with_children(|parent| spawn_gem(parent, circle));
    }
}

/// One flat diamond (a rotated square) of point-to-point `radius`, centered at
/// local `(0, y)` and stacked at depth `z`.
fn diamond(color: Color, radius: f32, y: f32, z: f32) -> impl Bundle {
    // A square's diagonal is `side * sqrt(2)`; we want the diagonal to be the
    // gem's height, so back out the side from the requested radius.
    let side = radius * std::f32::consts::SQRT_2;
    (
        Sprite::from_color(color, Vec2::splat(side)),
        Transform::from_xyz(0.0, y, z).with_rotation(Quat::from_rotation_z(FRAC_PI_4)),
    )
}

/// The gem: a thin bright rim (the only part that blooms), a solid gold face,
/// and light/dark cut facets that shade it like a real stone. Shared by the
/// world coins and (redrawn in UI nodes) the money counter.
fn spawn_gem(parent: &mut ChildSpawnerCommands, circle: &CircleTexture) {
    // The bright outline sits behind and pokes out a hair past the face; it is
    // the only HDR piece, so the bloom rings just this thin edge. It shimmers.
    parent.spawn((CoinGlow, diamond(Color::from(GEM_RIM), GEM_RADIUS, 0.0, 0.0)));
    // The solid gold face.
    parent.spawn(diamond(GEM_GOLD, BODY_RADIUS, 0.0, 0.1));
    // A shaded pavilion below and a lit crown above read as a cut gem.
    parent.spawn(diamond(GEM_DARK, BODY_RADIUS * 0.62, -BODY_RADIUS * 0.34, 0.2));
    parent.spawn(diamond(GEM_LIGHT, BODY_RADIUS * 0.56, BODY_RADIUS * 0.30, 0.2));
    // A small round specular glint offset onto the crown.
    parent.spawn((
        circle.sprite(GEM_GLINT, BODY_RADIUS * 0.32),
        Transform::from_xyz(-BODY_RADIUS * 0.14, BODY_RADIUS * 0.40, 0.3),
    ));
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
        // Small amplitude: the rim must never shrink inside the gold face, so
        // the thin bright ring is always there for the bloom to catch.
        transform.scale = Vec3::splat(1.0 + 0.10 * phase.sin());
    }
}
