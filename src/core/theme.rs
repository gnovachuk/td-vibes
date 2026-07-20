//! Light / dark theme switching, toggled from the pause menu.
//!
//! Spawning always reads colors through `palette::*()` accessors, so new
//! entities pick up the active theme for free. This module handles the
//! entities that already exist when the theme flips: every sprite, UI
//! background, border, and text color is remapped from the old palette to
//! the new one *by value* — the light and dark palettes are structural
//! twins, so "which role is this color?" is answered by matching against
//! the old palette's role table (alpha is preserved, unknown colors are
//! left alone). Shader materials and the clear color are re-tinted in the
//! same pass, so the whole switch lands in a single frame.

use bevy::prelude::*;

use crate::core::game_state::GameState;
use crate::core::palette;
use crate::gameplay::scenery::grass::GrassMaterial;
use crate::gameplay::scenery::ice::IceMaterial;
use crate::gameplay::scenery::trees::CanopyMaterial;
use crate::gameplay::scenery::water::WaterMaterial;

/// The pause-menu button that flips the theme.
#[derive(Component)]
pub struct ThemeButton;

/// The label inside [`ThemeButton`], rewritten on every flip.
#[derive(Component)]
pub struct ThemeButtonLabel;

pub struct ThemePlugin;

impl Plugin for ThemePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            handle_theme_button
                .run_if(in_state(GameState::Paused).or_else(in_state(GameState::MainMenu))),
        );
    }
}

/// The current label for the theme button: shows what a press switches to.
/// (The button itself is spawned by `ui::widgets::spawn_theme_button`.)
pub fn theme_button_label() -> &'static str {
    if palette::is_dark() { "Theme: Dark" } else { "Theme: Light" }
}

/// Multiplier tint for grayscale UI images (the spacebar hint): darkened in
/// dark mode so light text on top of them stays readable.
pub fn image_tint() -> Color {
    if palette::is_dark() {
        Color::srgb(0.42, 0.42, 0.44)
    } else {
        Color::WHITE
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_theme_button(
    buttons: Query<&Interaction, (Changed<Interaction>, With<ThemeButton>)>,
    mut clear_color: ResMut<ClearColor>,
    mut grass: ResMut<Assets<GrassMaterial>>,
    mut water: ResMut<Assets<WaterMaterial>>,
    mut ice: ResMut<Assets<IceMaterial>>,
    mut canopy: ResMut<Assets<CanopyMaterial>>,
    mut colors: ResMut<Assets<ColorMaterial>>,
    mut sprites: Query<&mut Sprite>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut borders: Query<&mut BorderColor>,
    mut texts: Query<&mut TextColor>,
    mut images: Query<&mut ImageNode>,
    mut labels: Query<&mut Text, With<ThemeButtonLabel>>,
) {
    if !buttons.iter().any(|i| *i == Interaction::Pressed) {
        return;
    }
    let old = palette::current();
    palette::set_dark(!palette::is_dark());
    let new = palette::current();
    let from = old.roles();
    let to = new.roles();
    let remap = |color: &mut Color| {
        let srgba = color.to_srgba();
        for (old_color, new_color) in from.iter().zip(&to) {
            let role = old_color.to_srgba();
            if (srgba.red - role.red).abs() < 1e-3
                && (srgba.green - role.green).abs() < 1e-3
                && (srgba.blue - role.blue).abs() < 1e-3
            {
                *color = new_color.with_alpha(srgba.alpha);
                return;
            }
        }
    };

    clear_color.0 = new.background;
    for mut sprite in &mut sprites {
        remap(&mut sprite.color);
    }
    for mut background in &mut backgrounds {
        remap(&mut background.0);
    }
    for mut border in &mut borders {
        remap(&mut border.top);
        remap(&mut border.right);
        remap(&mut border.bottom);
        remap(&mut border.left);
    }
    for mut text in &mut texts {
        remap(&mut text.0);
    }
    // The spacebar hint is a light-gray image; multiply it down in dark mode
    // so the remapped (now light) caption stays readable on top of it.
    for mut image in &mut images {
        image.color = image_tint();
    }
    // Shader materials store linear colors; remap them by value like the
    // sprites, so e.g. winter frost-grass doesn't flip to meadow green.
    let remap_linear = |linear: &mut LinearRgba| {
        let mut color = Color::from(*linear);
        remap(&mut color);
        *linear = color.into();
    };
    for (_, material) in grass.iter_mut() {
        remap_linear(&mut material.color);
    }
    for (_, material) in water.iter_mut() {
        remap_linear(&mut material.base);
        remap_linear(&mut material.light);
        remap_linear(&mut material.dark);
    }
    for (_, material) in ice.iter_mut() {
        remap_linear(&mut material.base);
        remap_linear(&mut material.light);
        remap_linear(&mut material.dark);
    }
    for (_, material) in canopy.iter_mut() {
        remap_linear(&mut material.color);
    }
    // The road ribbons are plain ColorMaterials.
    for (_, material) in colors.iter_mut() {
        remap(&mut material.color);
    }
    for mut label in &mut labels {
        label.0 = theme_button_label().to_string();
    }
}
