//! The Neon District's coolant canals, rendered with a custom shader.
//!
//! Each `Scenery::Canal` becomes one `Mesh2d`: unlike the meandering river,
//! a canal is an *engineered* channel — dead straight runs with tight
//! rounded fillets at the corners and parallel banks. The ribbon's UV
//! smuggles (downstream arc, across-channel) coordinates for the fragment
//! shader in `assets/shaders/canal.wgsl`, which lays a near-black coolant
//! base with neon tube edges, drifting light pulses, and a slow cyan<->
//! magenta hue drift. Opaque material — inside the flat look, and clear of
//! the Bevy 0.19 alpha-blended-mesh despawn bug noted in `textures.rs`.

use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{Material2d, Material2dPlugin};

use crate::core::curve;
use crate::core::game_state::GameState;
use crate::core::grid::{self, TILE};
use crate::core::palette;
use crate::gameplay::level::{Level, LevelEntity, Scenery};

/// Same layer as river water: above grid lines, below grass and the road,
/// so every road crossing reads as a bridge.
const CANAL_Z: f32 = 0.35;

/// Slightly under half a tile: a channel, with a hint of quay on each side.
const HALF_WIDTH: f32 = TILE * 0.42;
/// Corner fillet radius — tight, engineered turns (the river sprawls).
const CORNER_RADIUS: f32 = TILE * 0.75;

/// Palette tones packed into one uniform buffer (binding 0).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(crate) struct CanalMaterial {
    #[uniform(0)]
    pub(crate) base: LinearRgba,
    #[uniform(0)]
    pub(crate) light: LinearRgba,
    #[uniform(0)]
    pub(crate) dark: LinearRgba,
    #[uniform(0)]
    pub(crate) magenta: LinearRgba,
}

impl Material2d for CanalMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/canal.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/canal.wgsl".into()
    }
}

/// Marks a canal mesh of the current level.
#[derive(Component)]
struct CanalMesh;

pub struct CanalPlugin;

impl Plugin for CanalPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<CanalMaterial>::default())
            .add_systems(OnEnter(GameState::Playing), spawn_canals);
    }
}

fn spawn_canals(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CanalMaterial>>,
    level: Res<Level>,
    existing: Query<(), With<CanalMesh>>,
) {
    // Re-entering `Playing` from a restart; the canals already exist.
    if !existing.is_empty() {
        return;
    }
    for feature in level.def.scenery {
        let Scenery::Canal(corners) = feature else {
            continue;
        };
        let mut points: Vec<Vec2> = corners.iter().map(|&c| grid::grid_to_world(c)).collect();
        // Run both ends half a tile past their cells so edge-to-edge canals
        // actually reach the board rim.
        let head = (points[0] - points[1]).normalize() * (TILE / 2.0);
        let tail =
            (points[points.len() - 1] - points[points.len() - 2]).normalize() * (TILE / 2.0);
        points[0] += head;
        let last = points.len() - 1;
        points[last] += tail;
        let center = curve::resample(&curve::round_corners(&points, CORNER_RADIUS, 8), 6.0);
        commands.spawn((
            CanalMesh,
            LevelEntity,
            Mesh2d(meshes.add(curve::ribbon_mesh(&center, HALF_WIDTH))),
            MeshMaterial2d(materials.add(CanalMaterial {
                base: palette::water().into(),
                light: palette::neon_cyan().into(),
                dark: palette::water_dark().into(),
                magenta: palette::neon_magenta().into(),
            })),
            Transform::from_xyz(0.0, 0.0, CANAL_Z),
        ));
    }
}
