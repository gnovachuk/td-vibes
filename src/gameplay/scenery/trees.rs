//! Wind-swayed pine trees for winter boards.
//!
//! Each pine is a proper little tree now: a tapered two-piece trunk (static
//! sprites, bark-colored) with three triangular canopy tiers and a snow cap
//! above it. All canopy triangles for a level are merged into two `Mesh2d`s
//! (one pine-colored, one snow-colored, so the caps ride the same wind) and
//! animated on the GPU by `assets/shaders/canopy.wgsl`, exactly like the
//! grass: UV.x smuggles a per-tree sway phase, UV.y a bend weight that is 0
//! at the trunk line and grows toward the crown, so trees lean from the top
//! while staying rooted.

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

/// Pines per board cell (random within range); matches the old fixed count
/// on the default board and scales up with bigger ones.
const PINES_PER_CELL: (f32, f32) = (0.065, 0.09);
/// Trees sit with the bush/rock decorations, above grass.
const TREE_Z: f32 = 0.5;

/// The three canopy tiers, in local units before per-tree scale:
/// (base y, half width, apex y). The trunk line is at y ≈ 10.
const TIERS: [(f32, f32, f32); 3] = [(8.0, 16.0, 27.0), (17.0, 12.5, 35.0), (25.0, 9.0, 44.0)];
/// The snow cap triangle perched on the top tier.
const CAP: (f32, f32, f32) = (33.0, 5.0, 45.0);
/// Bend weight ramp: pinned below the trunk line, full sway at the crown.
const BEND_FROM: f32 = 8.0;
const BEND_TO: f32 = 45.0;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(crate) struct CanopyMaterial {
    #[uniform(0)]
    pub(crate) color: LinearRgba,
}

impl Material2d for CanopyMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/canopy.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/canopy.wgsl".into()
    }
}

/// Marks the merged canopy meshes of the current level.
#[derive(Component)]
struct Canopy;

pub struct TreesPlugin;

impl Plugin for TreesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<CanopyMaterial>::default())
            .add_systems(OnEnter(GameState::Playing), spawn_trees);
    }
}

fn spawn_trees(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CanopyMaterial>>,
    level: Res<Level>,
    existing: Query<(), With<Canopy>>,
) {
    // Re-entering `Playing` from a restart; the forest already exists.
    if !existing.is_empty() {
        return;
    }
    if level.def.flora != Flora::Winter {
        return;
    }

    let occupied = level::occupied_cells(level.def);
    let mut rng = Rng::from_time();
    let dims = grid::dims();
    let count =
        ((dims.x * dims.y) as f32 * rng.range(PINES_PER_CELL.0, PINES_PER_CELL.1)) as u32;

    let mut canopy = MeshBuilder::default();
    let mut caps = MeshBuilder::default();
    for _ in 0..count {
        let Some(base) = level::sample_free_position(&mut rng, &occupied, 18.0) else {
            continue;
        };
        let scale = rng.range(0.7, 1.3);
        let phase = rng.range(0.0, std::f32::consts::TAU);
        spawn_trunk(&mut commands, base, scale);
        for (bottom, half_width, apex) in TIERS {
            canopy.triangle(base, scale, phase, bottom, half_width, apex);
        }
        caps.triangle(base, scale, phase, CAP.0, CAP.1, CAP.2);
    }

    for (builder, color, z) in [
        (canopy, palette::pine(), TREE_Z + 0.01),
        (caps, palette::snow(), TREE_Z + 0.02),
    ] {
        commands.spawn((
            Canopy,
            LevelEntity,
            Mesh2d(meshes.add(builder.build())),
            MeshMaterial2d(materials.add(CanopyMaterial { color: color.into() })),
            Transform::from_xyz(0.0, 0.0, z),
        ));
    }
}

/// A tapered bark trunk: a wider base block with a narrower upper piece
/// reaching into the canopy. Static — the sway weight is zero down here.
fn spawn_trunk(commands: &mut Commands, base: Vec2, scale: f32) {
    for (width, height, y) in [(6.0, 10.0, -18.0), (3.6, 12.0, -8.0)] {
        commands.spawn((
            LevelEntity,
            Sprite::from_color(
                palette::trunk(),
                Vec2::new(width * scale, height * scale),
            ),
            Transform::from_translation((base + Vec2::new(0.0, y * scale)).extend(TREE_Z)),
        ));
    }
}

/// Accumulates world-space triangles with (phase, bend) UVs.
#[derive(Default)]
struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
}

impl MeshBuilder {
    /// One canopy tier: an isoceles triangle in tree-local coordinates
    /// (y up from the trunk base at -24), scaled and placed at `base`.
    fn triangle(
        &mut self,
        base: Vec2,
        scale: f32,
        phase: f32,
        bottom: f32,
        half_width: f32,
        apex: f32,
    ) {
        // Local y 0 is the sprite anchor mid-trunk; shift so tiers stack up.
        let place = |x: f32, y: f32| {
            let p = base + Vec2::new(x, y - 24.0) * scale;
            [p.x, p.y, 0.0]
        };
        let bend = |y: f32| ((y - BEND_FROM) / (BEND_TO - BEND_FROM)).clamp(0.0, 1.0);
        self.positions.extend([
            place(-half_width, bottom),
            place(half_width, bottom),
            place(0.0, apex),
        ]);
        self.uvs.extend([
            [phase, bend(bottom)],
            [phase, bend(bottom)],
            [phase, bend(apex)],
        ]);
    }

    fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
    }
}
