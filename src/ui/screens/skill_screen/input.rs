//! Interaction with the skill screen: snap-scrolling between constellations,
//! node hovering and buying, and leaving the screen.

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use crate::core::audio::{PlaySound, SoundKind};
use crate::core::cursor::CursorWorldPos;
use crate::core::game_state::GameState;
use crate::core::textures::CircleTexture;
use crate::meta::skills::{Skills, CONSTELLATIONS};

use super::overlay::{ArrowButton, PlayButton};
use super::tree::{self, NodeView, TreeRoot};
use super::{Page, NODE_RADIUS, PAGE_SPACING};

const HOVER_SCALE: f32 = 1.2;
/// Exponential smoothing rates.
const SCROLL_ANIM_SPEED: f32 = 9.0;
const HOVER_ANIM_SPEED: f32 = 14.0;

pub(super) fn scroll_input(
    mut wheel: MessageReader<MouseWheel>,
    keys: Res<ButtonInput<KeyCode>>,
    arrows: Query<(&Interaction, &ArrowButton), Changed<Interaction>>,
    mut page: ResMut<Page>,
    mut accumulated: Local<f32>,
) {
    let mut delta = 0i32;
    for event in wheel.read() {
        *accumulated += match event.unit {
            MouseScrollUnit::Line => event.y + event.x,
            MouseScrollUnit::Pixel => (event.y + event.x) / 80.0,
        };
    }
    // Scrolling down/right advances, up/left goes back.
    while *accumulated >= 1.0 {
        delta -= 1;
        *accumulated -= 1.0;
    }
    while *accumulated <= -1.0 {
        delta += 1;
        *accumulated += 1.0;
    }
    if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD) {
        delta += 1;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA) {
        delta -= 1;
    }
    for (interaction, arrow) in &arrows {
        if *interaction == Interaction::Pressed {
            delta += arrow.0;
        }
    }
    if delta != 0 {
        page.0 = (page.0 as i32 + delta).clamp(0, CONSTELLATIONS.len() as i32 - 1) as usize;
    }
}

pub(super) fn animate_scroll(
    time: Res<Time>,
    page: Res<Page>,
    mut roots: Query<&mut Transform, With<TreeRoot>>,
) {
    let target = -(page.0 as f32) * PAGE_SPACING;
    let blend = 1.0 - (-SCROLL_ANIM_SPEED * time.delta_secs()).exp();
    for mut transform in &mut roots {
        transform.translation.x += (target - transform.translation.x) * blend;
    }
}

pub(super) fn hover_nodes(
    time: Res<Time>,
    cursor: Res<CursorWorldPos>,
    mut nodes: Query<(&mut NodeView, &GlobalTransform, &mut Transform)>,
) {
    let blend = 1.0 - (-HOVER_ANIM_SPEED * time.delta_secs()).exp();
    for (mut view, global_transform, mut transform) in &mut nodes {
        view.hovered = cursor.0.is_some_and(|cursor| {
            cursor.distance(global_transform.translation().truncate()) <= NODE_RADIUS + 5.0
        });
        let target = if view.hovered { HOVER_SCALE } else { 1.0 };
        let scale = transform.scale.x + (target - transform.scale.x) * blend;
        transform.scale = Vec3::splat(scale);
    }
}

pub(super) fn buy_nodes(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    circle: Res<CircleTexture>,
    mut skills: ResMut<Skills>,
    mut sounds: MessageWriter<PlaySound>,
    roots: Query<(Entity, &Transform), With<TreeRoot>>,
    nodes: Query<&NodeView>,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(view) = nodes.iter().find(|view| view.hovered) else {
        return;
    };
    let node = &CONSTELLATIONS[view.constellation].nodes[view.node];
    if !skills.node_available(node) || skills.points < node.cost {
        return;
    }
    skills.points -= node.cost;
    skills.unlocked.insert(node.id.to_string());
    sounds.write(PlaySound(SoundKind::Upgrade));

    // Rebuild the strip in place so every node, edge, and price restyles.
    for (entity, transform) in &roots {
        commands.entity(entity).despawn();
        tree::spawn_tree(&mut commands, &circle, &skills, transform.translation.x);
    }
}

pub(super) fn handle_play(
    buttons: Query<&Interaction, (Changed<Interaction>, With<PlayButton>)>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::Space)
        || buttons.iter().any(|i| *i == Interaction::Pressed)
    {
        next_state.set(GameState::LevelSelect);
    }
}

pub(super) fn handle_escape(
    keys: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next_state.set(GameState::MainMenu);
    }
}
