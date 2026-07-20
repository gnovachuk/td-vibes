//! Procedurally generated textures shared across the game.
//!
//! Circles are rendered as tinted sprites of one white circle texture instead
//! of `Mesh2d` circles: despawning alpha-blended 2D meshes triggers a Bevy
//! 0.19 retained-render-world bug (bevyengine/bevy#24628) that makes other
//! entities flicker. Sprites use a separate, unaffected render path.

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// A white, antialiased filled circle; tint and size it via `Sprite`.
#[derive(Resource)]
pub struct CircleTexture(pub Handle<Image>);

impl CircleTexture {
    pub fn sprite(&self, color: Color, radius: f32) -> Sprite {
        Sprite {
            image: self.0.clone(),
            color,
            custom_size: Some(Vec2::splat(radius * 2.0)),
            ..default()
        }
    }
}

/// A white disc whose alpha falls off smoothly toward the rim — the soft
/// blob used for drop shadows (see `gameplay::shadows`). Tinting it dark at
/// a low alpha gives a feathered shadow with no hard edge.
#[derive(Resource)]
pub struct ShadowTexture(Handle<Image>);

impl ShadowTexture {
    pub fn sprite(&self, color: Color, diameter: f32) -> Sprite {
        Sprite {
            image: self.0.clone(),
            color,
            custom_size: Some(Vec2::splat(diameter)),
            ..default()
        }
    }
}

/// Which ambient decoration silhouette to use.
#[derive(Clone, Copy)]
pub enum Decoration {
    Bush,
    Rock,
}

/// White silhouette masks for ambient decorations (see
/// `scripts/make_decoration_masks.py`): plain white shape, alpha holds the
/// silhouette, so `Sprite.color` tints them to an exact palette hex with no
/// baked-in shading, just like `CircleTexture`.
#[derive(Resource)]
pub struct DecorationTextures {
    bush: Handle<Image>,
    rock: Handle<Image>,
}

impl DecorationTextures {
    pub fn sprite(&self, decoration: Decoration, color: Color, size: f32) -> Sprite {
        let image = match decoration {
            Decoration::Bush => self.bush.clone(),
            Decoration::Rock => self.rock.clone(),
        };
        Sprite {
            image,
            color,
            custom_size: Some(Vec2::splat(size)),
            ..default()
        }
    }
}

pub struct TexturesPlugin;

impl Plugin for TexturesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, create_textures);
    }
}

fn create_textures(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    assets: Res<AssetServer>,
) {
    commands.insert_resource(CircleTexture(images.add(circle_image())));
    commands.insert_resource(ShadowTexture(images.add(shadow_image())));
    commands.insert_resource(DecorationTextures {
        bush: assets.load("decorations/bush.png"),
        rock: assets.load("decorations/rock.png"),
    });
}

/// A radial alpha falloff: opaque center easing out quadratically to a fully
/// transparent rim, so shadows read as soft light occlusion, not discs.
fn shadow_image() -> Image {
    const SIZE: u32 = 128;
    let center = SIZE as f32 / 2.0;
    let radius = center - 1.0;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 + 0.5 - center;
            let dy = y as f32 + 0.5 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let t = (1.0 - dist / radius).clamp(0.0, 1.0);
            // Ease-out keeps a solid core with feathered edges.
            let alpha = t * (2.0 - t);
            let i = ((y * SIZE + x) * 4) as usize;
            data[i..i + 4].copy_from_slice(&[255, 255, 255, (alpha * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn circle_image() -> Image {
    const SIZE: u32 = 128;
    let center = SIZE as f32 / 2.0;
    let radius = center - 1.0;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 + 0.5 - center;
            let dy = y as f32 + 0.5 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            // One-pixel antialiased edge.
            let alpha = (radius - dist + 0.5).clamp(0.0, 1.0);
            let i = ((y * SIZE + x) * 4) as usize;
            data[i..i + 4].copy_from_slice(&[255, 255, 255, (alpha * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
