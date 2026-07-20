//! The nexus: the structure enemies attack at the path end. Losing all of
//! its health ends the game.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::gameplay::level::{Level, LevelEntity};
use crate::core::palette;
use crate::meta::skills::Skills;
use crate::core::textures::CircleTexture;

pub const NEXUS_HP: i32 = 8;

const NEXUS_SIZE: f32 = 38.0;
const HEALTH_BAR_WIDTH: f32 = 44.0;
const HEALTH_BAR_HEIGHT: f32 = 5.0;
const HEALTH_BAR_OFFSET: f32 = 28.0;

#[derive(Component)]
pub struct Nexus {
    pub hp: i32,
    pub max_hp: i32,
}

/// The colored fill of the nexus health bar (child of the nexus).
#[derive(Component)]
struct NexusBarFill;

pub struct NexusPlugin;

impl Plugin for NexusPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_nexus).add_systems(
            Update,
            (
                update_health_bar,
                check_defeat.run_if(in_state(GameState::Playing)),
            ),
        );
    }
}

fn spawn_nexus(
    mut commands: Commands,
    level: Res<Level>,
    circle: Res<CircleTexture>,
    skills: Res<Skills>,
    existing: Query<(), With<Nexus>>,
) {
    // Re-entering `Playing` from a restart; the nexus already exists.
    if !existing.is_empty() {
        return;
    }
    let hp = NEXUS_HP + skills.nexus_bonus_hp();
    let pos = level.nexus_position();
    commands
        .spawn((
            LevelEntity,
            Nexus { hp, max_hp: hp },
            Sprite::from_color(palette::nexus(), Vec2::splat(NEXUS_SIZE)),
            Transform::from_translation(pos.extend(3.0)),
        ))
        .with_children(|parent| {
            // Flat shrine detailing: shaded base, pale inner diamond
            // (crystal), and a dark core with a light glint.
            parent.spawn((
                Sprite::from_color(
                    palette::nexus_dark(),
                    Vec2::new(NEXUS_SIZE, NEXUS_SIZE * 0.24),
                ),
                Transform::from_xyz(0.0, -NEXUS_SIZE * 0.38, 0.01),
            ));
            parent.spawn((
                Sprite::from_color(palette::nexus_light(), Vec2::splat(NEXUS_SIZE * 0.55)),
                Transform::from_xyz(0.0, 0.0, 0.02)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
            parent.spawn((
                circle.sprite(palette::nexus_dark(), NEXUS_SIZE * 0.16),
                Transform::from_xyz(0.0, 0.0, 0.03),
            ));
            parent.spawn((
                circle.sprite(palette::nexus_light(), NEXUS_SIZE * 0.06),
                Transform::from_xyz(-NEXUS_SIZE * 0.045, NEXUS_SIZE * 0.045, 0.04),
            ));
            parent.spawn((
                Sprite::from_color(
                    palette::grid_line(),
                    Vec2::new(HEALTH_BAR_WIDTH, HEALTH_BAR_HEIGHT),
                ),
                Transform::from_xyz(0.0, HEALTH_BAR_OFFSET, 0.1),
            ));
            parent.spawn((
                NexusBarFill,
                Sprite::from_color(
                    palette::build_spot(),
                    Vec2::new(HEALTH_BAR_WIDTH, HEALTH_BAR_HEIGHT),
                ),
                Transform::from_xyz(0.0, HEALTH_BAR_OFFSET, 0.2),
            ));
        });
}

fn update_health_bar(
    nexus: Query<(&Nexus, &Children), Changed<Nexus>>,
    mut fills: Query<(&mut Sprite, &mut Transform), With<NexusBarFill>>,
) {
    for (nexus, children) in &nexus {
        let ratio = (nexus.hp.max(0) as f32) / nexus.max_hp as f32;
        for child in children.iter() {
            let Ok((mut sprite, mut transform)) = fills.get_mut(child) else {
                continue;
            };
            let width = HEALTH_BAR_WIDTH * ratio;
            sprite.custom_size = Some(Vec2::new(width, HEALTH_BAR_HEIGHT));
            // Keep the fill anchored to the left edge as it shrinks.
            transform.translation.x = -(HEALTH_BAR_WIDTH - width) / 2.0;
        }
    }
}

fn check_defeat(nexus: Query<&Nexus>, mut next_state: ResMut<NextState<GameState>>) {
    if nexus.iter().any(|nexus| nexus.hp <= 0) {
        next_state.set(GameState::GameOver);
    }
}
