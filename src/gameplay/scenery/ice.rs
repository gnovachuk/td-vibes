//! Frozen lakes, rendered with a custom shader.
//!
//! Each `Scenery::FrozenLake` becomes one `Mesh2d`: a triangle fan over an
//! ellipse whose radius wobbles organically with the angle, so the shoreline
//! never reads as a geometric oval. UV carries the radial frame (length 1 on
//! the shore); the fragment shader in `assets/shaders/ice.wgsl` lays flat
//! pale ice with a glacial drifting sheen, hairline cracks, and a dark
//! compression rim — three palette tones, crisp edges, no gradients.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{Material2d, Material2dPlugin};

use crate::core::game_state::GameState;
use crate::core::grid::{self, TILE};
use crate::core::palette;
use crate::gameplay::level::{Level, LevelEntity, Scenery};

/// Same layer as river water: above grid lines, below grass and the path.
const ICE_Z: f32 = 0.35;

/// The three palette tones; packed into one uniform buffer (binding 0).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(crate) struct IceMaterial {
    #[uniform(0)]
    pub(crate) base: LinearRgba,
    #[uniform(0)]
    pub(crate) light: LinearRgba,
    #[uniform(0)]
    pub(crate) dark: LinearRgba,
}

impl Material2d for IceMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/ice.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/ice.wgsl".into()
    }
}

/// Marks a frozen-lake mesh of the current level.
#[derive(Component)]
struct IceMesh;

pub struct IcePlugin;

impl Plugin for IcePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<IceMaterial>::default())
            .add_systems(OnEnter(GameState::Playing), spawn_ice);
    }
}

fn spawn_ice(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<IceMaterial>>,
    level: Res<Level>,
    existing: Query<(), With<IceMesh>>,
) {
    // Re-entering `Playing` from a restart; the ice already exists.
    if !existing.is_empty() {
        return;
    }
    for feature in level.def.scenery {
        let &Scenery::FrozenLake { center, half_extents } = feature else {
            continue;
        };
        let world_center = grid::grid_to_world(center);
        commands.spawn((
            IceMesh,
            LevelEntity,
            Mesh2d(meshes.add(build_lake_mesh(half_extents * TILE))),
            MeshMaterial2d(materials.add(IceMaterial {
                base: palette::ice().into(),
                light: palette::ice_light().into(),
                dark: palette::ice_dark().into(),
            })),
            Transform::from_translation(world_center.extend(ICE_Z)),
        ));
    }
}

/// Shoreline segments; enough that the wobble reads as smooth at game zoom.
const SEGMENTS: usize = 96;

/// A triangle fan over an organically wobbled ellipse. UV carries the radial
/// frame the shader expects: direction * fraction-of-radius.
fn build_lake_mesh(half_extents: Vec2) -> Mesh {
    let mut positions: Vec<[f32; 3]> = vec![[0.0, 0.0, 0.0]];
    let mut uvs: Vec<[f32; 2]> = vec![[0.0, 0.0]];
    let mut indices: Vec<u32> = Vec::new();

    for i in 0..=SEGMENTS {
        let angle = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        // Two low-frequency waves keep the shore organic but still lake-like.
        let wobble = 1.0 + 0.09 * (angle * 3.0 + 0.7).sin() + 0.05 * (angle * 5.0 + 2.3).sin();
        let (sin, cos) = angle.sin_cos();
        let rim = Vec2::new(cos * half_extents.x, sin * half_extents.y) * wobble;
        positions.push([rim.x, rim.y, 0.0]);
        uvs.push([cos, sin]);
        if i > 0 {
            indices.extend([0, i as u32, i as u32 + 1]);
        }
    }

    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}
