//! Animated river water, rendered with a custom shader.
//!
//! Each `Scenery::River` becomes one `Mesh2d`: the corner polyline is
//! smoothed (Chaikin corner-cutting), resampled, given a gentle meander and
//! slowly varying width, and extruded into a curved ribbon — so bends are
//! rounded and the banks are never straight tile edges. UV smuggles ribbon
//! coordinates (downstream arc length, across-stream position) instead of
//! texture coordinates; the fragment shader in `assets/shaders/water.wgsl`
//! drifts flat ripple bands along them, so the pattern follows every curve.
//! Three palette tones, crisp edges, no gradients — inside the calm flat
//! look. The material is opaque, which also avoids the Bevy 0.19
//! alpha-blended-mesh despawn bug noted in `textures.rs`.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{Material2d, Material2dPlugin};

use crate::game_state::GameState;
use crate::grid::{self, TILE};
use crate::level::{Level, LevelEntity, Scenery};
use crate::palette;

/// Above the grid lines (z 0), below the grass (0.4), decorations (0.5), and
/// path tiles (1.0) — so the path bridges over any crossing.
const WATER_Z: f32 = 0.35;

/// The three palette tones; packed into one uniform buffer (binding 0).
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(crate) struct WaterMaterial {
    #[uniform(0)]
    pub(crate) base: LinearRgba,
    #[uniform(0)]
    pub(crate) light: LinearRgba,
    #[uniform(0)]
    pub(crate) dark: LinearRgba,
}

impl Material2d for WaterMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/water.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/water.wgsl".into()
    }
}

/// Marks a river mesh of the current level.
#[derive(Component)]
struct RiverMesh;

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<WaterMaterial>::default())
            .add_systems(OnEnter(GameState::Playing), spawn_water);
    }
}

fn spawn_water(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    level: Res<Level>,
    existing: Query<(), With<RiverMesh>>,
) {
    // Re-entering `Playing` from a restart; the water already exists.
    if !existing.is_empty() {
        return;
    }
    for feature in level.def.scenery {
        let Scenery::River(corners) = feature;
        commands.spawn((
            RiverMesh,
            LevelEntity,
            Mesh2d(meshes.add(build_river_mesh(corners))),
            MeshMaterial2d(materials.add(WaterMaterial {
                base: palette::water().into(),
                light: palette::water_light().into(),
                dark: palette::water_dark().into(),
            })),
            Transform::from_xyz(0.0, 0.0, WATER_Z),
        ));
    }
}

// --- Ribbon geometry -------------------------------------------------------------

/// Distance between centerline samples; small enough that curves read as
/// smooth at game zoom.
const SAMPLE_STEP: f32 = 6.0;
/// Base half-width of the ribbon (slightly under half a tile so the banks
/// wobble inside the river's cell corridor).
const HALF_WIDTH: f32 = TILE * 0.46;
/// The meander eases in over this arc length so the river's ends still meet
/// the board edge straight on.
const END_FADE: f32 = TILE * 1.5;

/// A curved ribbon along the smoothed corner polyline. UV carries ribbon
/// coordinates: `u` is downstream arc length in tile units, `v` is the
/// across-stream position in -1..1.
fn build_river_mesh(corners: &[IVec2]) -> Mesh {
    let mut points: Vec<Vec2> = corners.iter().map(|&c| grid::grid_to_world(c)).collect();
    // Extend both ends by half a tile so the water reaches the board edge.
    let head = (points[0] - points[1]).normalize() * (TILE / 2.0);
    let tail = (points[points.len() - 1] - points[points.len() - 2]).normalize() * (TILE / 2.0);
    points.insert(0, points[0] + head);
    points.push(points[points.len() - 1] + tail);
    // Chaikin corner-cutting rounds the 90° bends into smooth curves.
    for _ in 0..3 {
        points = chaikin(&points);
    }
    let center = resample(&points, SAMPLE_STEP);
    let total = (center.len() - 1) as f32 * SAMPLE_STEP;

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for (i, &point) in center.iter().enumerate() {
        let prev = center[i.saturating_sub(1)];
        let next = center[(i + 1).min(center.len() - 1)];
        let tangent = (next - prev).normalize_or(Vec2::NEG_Y);
        let normal = tangent.perp();
        let arc = i as f32 * SAMPLE_STEP;
        // A slow two-wave meander bends the straight runs; it fades out near
        // the ends so the river leaves the board perpendicular to the edge.
        let fade = (arc / END_FADE).min((total - arc) / END_FADE).clamp(0.0, 1.0);
        let meander = (7.0 * (arc * 0.035).sin() + 4.0 * (arc * 0.011 + 2.1).sin()) * fade;
        // Slowly varying width keeps the banks organic instead of parallel.
        let half_width = HALF_WIDTH * (0.88 + 0.12 * (arc * 0.02 + 1.3).sin());
        let mid = point + normal * meander;
        for side in [-1.0f32, 1.0] {
            let bank = mid + normal * (side * half_width);
            positions.push([bank.x, bank.y, 0.0]);
            uvs.push([arc / TILE, side]);
        }
        if i > 0 {
            let b = positions.len() as u32 - 4;
            indices.extend([b, b + 1, b + 2, b + 1, b + 3, b + 2]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// One round of Chaikin corner-cutting: every segment is replaced by its
/// 1/4 and 3/4 points, keeping the endpoints pinned.
fn chaikin(points: &[Vec2]) -> Vec<Vec2> {
    let mut out = vec![points[0]];
    for pair in points.windows(2) {
        out.push(pair[0].lerp(pair[1], 0.25));
        out.push(pair[0].lerp(pair[1], 0.75));
    }
    out.push(points[points.len() - 1]);
    out
}

/// Resamples a polyline at a fixed arc-length step (endpoints included).
fn resample(points: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut out = vec![points[0]];
    let mut to_next = step;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = a.distance(b);
        let mut along = 0.0;
        while along + to_next <= length {
            along += to_next;
            out.push(a.lerp(b, along / length));
            to_next = step;
        }
        to_next -= length - along;
    }
    out.push(points[points.len() - 1]);
    out
}
