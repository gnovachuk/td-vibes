//! The game's typeface.
//!
//! Bevy ships a monospace default (`FiraMono`), which reads like a code
//! editor. We swap the whole game over to Rubik — a soft, geometric sans that
//! stays clean but feels a touch more game-like — by overwriting the asset
//! Bevy keeps at the default font id. Every `TextFont` that leaves its `font`
//! field at the default (which is all of them) then renders in Rubik, so no
//! call site has to thread a handle through. Rubik is a variable font, so
//! weights are picked per-site via `TextFont::weight` (see [`weighted`]).

use bevy::asset::AssetId;
use bevy::prelude::*;
use bevy::text::{Font, FontWeight};

/// Rubik, embedded so it is guaranteed present when we override the default
/// font at plugin-build time (mirrors how Bevy embeds its own default).
const RUBIK: &[u8] = include_bytes!("../../assets/fonts/Rubik.ttf");

pub struct FontsPlugin;

impl Plugin for FontsPlugin {
    fn build(&self, app: &mut App) {
        // Runs after `DefaultPlugins`' text plugin seeded `AssetId::default()`
        // with FiraMono; replacing that asset repoints every default-font
        // `TextFont` at Rubik.
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        fonts
            .insert(AssetId::<Font>::default(), Font::from_bytes(RUBIK.to_vec()))
            .expect("override default font with Rubik");
    }
}

/// A `TextFont` at `size` px in a specific Rubik weight (400 regular … 700
/// bold). Use for headings and the money counter where a little more weight
/// gives the UI presence; plain `..default()` text stays at regular.
pub fn weighted(size: f32, weight: u16) -> TextFont {
    TextFont {
        font_size: FontSize::Px(size),
        weight: FontWeight(weight),
        ..default()
    }
}
