//! Floating holographic billboards for the Neon District.
//!
//! Each `Scenery::Billboard` becomes a quad `Mesh2d` driven by
//! `assets/shaders/holo.wgsl` — scrolling glyph blocks, a rolling scanline,
//! flicker, and the occasional glitch tear — plus a slim mast sprite
//! grounding it to the street. Translucency is faked in the shader by
//! blending against the flat background color, so the material stays opaque
//! (see the Bevy 0.19 note in `textures.rs`).

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{Material2d, Material2dPlugin};

use crate::core::game_state::GameState;
use crate::core::grid::{self, TILE};
use crate::core::palette;
use crate::gameplay::level::{Level, LevelEntity, Scenery};

/// Panels float above every ground feature but below enemies (z 4).
const HOLO_Z: f32 = 2.2;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(crate) struct HoloMaterial {
    #[uniform(0)]
    pub(crate) accent: LinearRgba,
    #[uniform(0)]
    pub(crate) background: LinearRgba,
    /// x: per-panel time offset so flicker/glitch never sync up.
    #[uniform(0)]
    pub(crate) params: Vec4,
}

impl Material2d for HoloMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/holo.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/holo.wgsl".into()
    }
}

/// Marks a billboard panel of the current level.
#[derive(Component)]
struct HoloPanel;

pub struct HoloPlugin;

impl Plugin for HoloPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<HoloMaterial>::default())
            .add_systems(OnEnter(GameState::Playing), spawn_billboards);
    }
}

fn spawn_billboards(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<HoloMaterial>>,
    level: Res<Level>,
    existing: Query<(), With<HoloPanel>>,
) {
    // Re-entering `Playing` from a restart; the billboards already exist.
    if !existing.is_empty() {
        return;
    }
    for (index, feature) in level.def.scenery.iter().enumerate() {
        let &Scenery::Billboard { cell, size, magenta } = feature else {
            continue;
        };
        let center = grid::grid_to_world(cell);
        let half = size * TILE / 2.0;
        let accent = if magenta { palette::neon_magenta() } else { palette::neon_cyan() };

        // The mast: a thin dark post from the street up to the panel.
        commands.spawn((
            LevelEntity,
            Sprite::from_color(palette::rock(), Vec2::new(3.0, half.y + 14.0)),
            Transform::from_translation(
                (center - Vec2::new(0.0, half.y / 2.0 + 7.0)).extend(HOLO_Z - 0.01),
            ),
        ));
        commands.spawn((
            HoloPanel,
            LevelEntity,
            Mesh2d(meshes.add(Rectangle::new(half.x * 2.0, half.y * 2.0))),
            MeshMaterial2d(materials.add(HoloMaterial {
                accent: accent.into(),
                background: palette::background().into(),
                params: Vec4::new(index as f32 * 17.3, 0.0, 0.0, 0.0),
            })),
            Transform::from_translation(center.extend(HOLO_Z)),
        ));
    }
}
