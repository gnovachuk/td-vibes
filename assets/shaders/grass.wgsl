// Swaying flat-colored grass (see src/grass.rs).
//
// Each blade is a triangle; UV smuggles per-vertex animation data instead of
// texture coordinates: uv.x is the blade's sway phase, uv.y is the bend
// weight (0 at the root so it stays pinned, 1 at the tip). The vertex shader
// leans tips sideways on a slow sine wave; the fragment shader is one flat
// palette color, keeping the calm, unshaded look.

#import bevy_sprite::mesh2d_functions
#import bevy_sprite::mesh2d_view_bindings::globals

struct GrassMaterial {
    color: vec4<f32>,
}

@group(2) @binding(0) var<uniform> material: GrassMaterial;

// Keep the sway gentle: a couple of pixels, slow, or it fights the calm feel.
const SWAY_AMPLITUDE: f32 = 5.4;
const SWAY_SPEED: f32 = 1.3;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let phase = vertex.uv.x;
    let bend = vertex.uv.y;
    var position = vertex.position;
    position.x += sin(globals.time * SWAY_SPEED + phase) * bend * SWAY_AMPLITUDE;
    let world_from_local = mesh2d_functions::get_world_from_local(vertex.instance_index);
    out.clip_position =
        mesh2d_functions::mesh2d_position_local_to_clip(world_from_local, vec4<f32>(position, 1.0));
    return out;
}

@fragment
fn fragment() -> @location(0) vec4<f32> {
    return material.color;
}
