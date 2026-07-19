//! The Coin Strike: a skill-unlocked right-click blast that trades match
//! money for burst damage in an area around the cursor. Costly and on a long
//! cooldown, so it reads as a panic button rather than a weapon.

use bevy::prelude::*;

use crate::audio::{PlaySound, SoundKind};
use crate::camera_shake::CameraShake;
use crate::cursor::CursorWorldPos;
use crate::economy::Money;
use crate::enemy::Enemy;
use crate::game_state::GameState;
use crate::level::LevelEntity;
use crate::palette;
use crate::skills::Skills;
use crate::textures::CircleTexture;

pub const STRIKE_COST: u32 = 100;
const BASE_DAMAGE: i32 = 25;
const BASE_COOLDOWN: f32 = 6.0;
const BLAST_RADIUS: f32 = 90.0;
const BLAST_DURATION: f32 = 0.45;
/// Above enemies and towers, below UI overlays.
const BLAST_Z: f32 = 7.0;

/// Ticks between strikes. Re-armed (ready) on every level entry.
#[derive(Resource)]
struct StrikeCooldown(Timer);

/// The expanding, fading blast ring left by a strike.
#[derive(Component)]
pub struct Blast {
    timer: Timer,
}

#[derive(Component)]
struct StrikeHud;

#[derive(Component)]
struct StrikeHudStatus;

pub struct CannonPlugin;

impl Plugin for CannonPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), (arm, spawn_hud))
            .add_systems(
                Update,
                (fire, animate_blasts, update_hud).run_if(in_state(GameState::Playing)),
            );
    }
}

/// Fresh, already-charged cooldown each time a level starts.
fn arm(mut commands: Commands, skills: Res<Skills>) {
    let mut timer = Timer::from_seconds(
        BASE_COOLDOWN * skills.cannon_cooldown_mult(),
        TimerMode::Once,
    );
    let duration = timer.duration();
    timer.set_elapsed(duration);
    commands.insert_resource(StrikeCooldown(timer));
}

fn spawn_hud(
    mut commands: Commands,
    skills: Res<Skills>,
    existing: Query<(), With<StrikeHud>>,
) {
    if !skills.cannon_unlocked() || !existing.is_empty() {
        return;
    }
    commands
        .spawn((
            StrikeHud,
            LevelEntity,
            Text::new(format!("Right Click — Strike  $ {STRIKE_COST}   ")),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(palette::ui_text().with_alpha(0.6)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(20.0),
                bottom: Val::Px(12.0),
                ..default()
            },
        ))
        .with_children(|text| {
            text.spawn((
                StrikeHudStatus,
                TextSpan::new("READY"),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(palette::money()),
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn fire(
    mut commands: Commands,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Res<CursorWorldPos>,
    skills: Res<Skills>,
    circle: Res<CircleTexture>,
    mut cooldown: ResMut<StrikeCooldown>,
    mut money: ResMut<Money>,
    mut shake: ResMut<CameraShake>,
    mut sounds: MessageWriter<PlaySound>,
    mut enemies: Query<(&mut Enemy, &Transform)>,
) {
    if !skills.cannon_unlocked() {
        return;
    }
    cooldown.0.tick(time.delta());
    if !mouse.just_pressed(MouseButton::Right)
        || !cooldown.0.is_finished()
        || money.0 < STRIKE_COST
    {
        return;
    }
    let Some(target) = cursor.0 else {
        return;
    };
    money.0 -= STRIKE_COST;
    cooldown.0.reset();

    let damage = BASE_DAMAGE + skills.cannon_damage_bonus();
    for (mut enemy, transform) in &mut enemies {
        if transform.translation.truncate().distance(target) <= BLAST_RADIUS {
            // Death (and coins) are handled by the enemy module.
            enemy.hp -= damage;
        }
    }
    commands.spawn((
        Blast {
            timer: Timer::from_seconds(BLAST_DURATION, TimerMode::Once),
        },
        LevelEntity,
        circle.sprite(palette::projectile().with_alpha(0.35), BLAST_RADIUS),
        Transform::from_translation(target.extend(BLAST_Z)).with_scale(Vec3::splat(0.3)),
    ));
    shake.add(0.6);
    sounds.write(PlaySound(SoundKind::ProjectileImpact));
}

/// The ring grows to full size while fading out, then despawns.
fn animate_blasts(
    mut commands: Commands,
    time: Res<Time>,
    mut blasts: Query<(Entity, &mut Blast, &mut Transform, &mut Sprite)>,
) {
    for (entity, mut blast, mut transform, mut sprite) in &mut blasts {
        if blast.timer.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        let t = blast.timer.fraction();
        transform.scale = Vec3::splat(0.3 + 0.7 * t);
        sprite.color = sprite.color.with_alpha(0.35 * (1.0 - t));
    }
}

fn update_hud(
    cooldown: Res<StrikeCooldown>,
    money: Res<Money>,
    mut status: Query<(&mut TextSpan, &mut TextColor), With<StrikeHudStatus>>,
) {
    let (value, color) = if !cooldown.0.is_finished() {
        (
            format!("{}s", cooldown.0.remaining_secs().ceil() as u32),
            palette::ui_text().with_alpha(0.45),
        )
    } else if money.0 < STRIKE_COST {
        ("NEED FUNDS".to_string(), palette::ui_text().with_alpha(0.45))
    } else {
        ("READY".to_string(), palette::money())
    };
    for (mut span, mut text_color) in &mut status {
        if span.0 != value {
            span.0 = value.clone();
        }
        text_color.0 = color;
    }
}
