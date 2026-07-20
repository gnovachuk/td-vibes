//! Swaying grass, rendered with a custom shader.
//!
//! All blades for a level are merged into a single `Mesh2d` (one draw call;
//! true GPU instancing would be overkill at this scale) and animated on the
//! GPU: the vertex shader in `assets/shaders/grass.wgsl` leans blade tips on
//! a slow sine wave, driven by a per-blade phase and a root-to-tip bend
//! weight smuggled through the mesh's UV channel. The fragment shader is a
//! single flat palette color. The material is opaque, which also avoids the
//! Bevy 0.19 alpha-blended-mesh despawn bug noted in `textures.rs`.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{Material2d, Material2dPlugin};

use crate::core::game_state::GameState;
use crate::core::grid;
use crate::core::palette;
use crate::gameplay::level::{self, Flora, Level, LevelEntity, Rng};

/// Tufts to attempt per free cell; placement is continuous, not per-cell,
/// so this only sets the overall density.
const TUFTS_PER_FREE_CELL: f32 = 2.6;
/// Half the footprint of one tuft (blade offsets plus lean), used to keep
/// whole tufts clear of the path and build spots.
const TUFT_HALF_EXTENT: f32 = 14.0;
/// Between grid lines (z 0) and the bush/rock decorations (z 0.5).
const GRASS_Z: f32 = 0.4;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(crate) struct GrassMaterial {
    #[uniform(0)]
    pub(crate) color: LinearRgba,
}

impl Material2d for GrassMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/grass.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/grass.wgsl".into()
    }
}

/// Marks the merged grass mesh of the current level.
#[derive(Component)]
struct GrassField;

pub struct GrassPlugin;

impl Plugin for GrassPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<GrassMaterial>::default())
            .add_systems(OnEnter(GameState::Playing), spawn_grass);
    }
}

fn spawn_grass(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GrassMaterial>>,
    level: Res<Level>,
    existing: Query<(), With<GrassField>>,
) {
    // Re-entering `Playing` from a restart; the grass already exists.
    if !existing.is_empty() {
        return;
    }
    // Winter boards grow sparse frost-pale tufts instead of green grass;
    // the night city grows dark weeds in the pavement cracks.
    let color = match level.def.flora {
        Flora::Meadow | Flora::Neon => palette::grass(),
        Flora::Winter => palette::ice_dark(),
    };
    commands.spawn((
        GrassField,
        LevelEntity,
        Mesh2d(meshes.add(build_grass_mesh(level.def))),
        MeshMaterial2d(materials.add(GrassMaterial { color: color.into() })),
        Transform::from_xyz(0.0, 0.0, GRASS_Z),
    ));
}

/// One triangle per blade, several blades per tuft. Tufts land at free-form
/// world positions (not snapped to cells) rejection-sampled to stay clear of
/// the path and build spots, so grass flows around the board and between the
/// bushes. Vertices are in world space; UV carries (sway phase, bend weight)
/// for the shader.
fn build_grass_mesh(def: &level::LevelDef) -> Mesh {
    let occupied = level::occupied_cells(def);
    let mut rng = Rng::from_time();
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();

    let dims = grid::dims();
    let free_cells = (dims.x * dims.y) as usize - occupied.len();
    let tufts = (free_cells as f32 * TUFTS_PER_FREE_CELL) as u32;
    for _ in 0..tufts {
        let Some(center) = level::sample_free_position(&mut rng, &occupied, TUFT_HALF_EXTENT)
        else {
            continue;
        };
        let blades = rng.range(3.0, 7.0) as u32;
        for _ in 0..blades {
            let root = center + Vec2::new(rng.range(-11.0, 11.0), rng.range(-7.0, 7.0));
            let half_width = rng.range(1.1, 1.7);
            let height = rng.range(14.0, 28.0);
            let lean = rng.range(-2.5, 2.5);
            let phase = rng.range(0.0, std::f32::consts::TAU);
            positions.extend([
                [root.x - half_width, root.y, 0.0],
                [root.x + half_width, root.y, 0.0],
                [root.x + lean, root.y + height, 0.0],
            ]);
            // Roots have bend weight 0 (pinned), the tip sways at 1.
            uvs.extend([[phase, 0.0], [phase, 0.0], [phase, 1.0]]);
        }
    }

    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}
