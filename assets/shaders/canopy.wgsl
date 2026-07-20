// Wind-swayed pine canopies (see src/gameplay/scenery/trees.rs).
//
// Same trick as the grass: UV.x is a per-tree sway phase, UV.y a bend weight
// (0 at the trunk line, 1 at the crown). The whole crown leans on a slow
// primary gust with a faster small shiver on top, so the forest breathes
// rather than metronomes. Fragment is one flat palette color.

#import bevy_sprite::mesh2d_functions
#import bevy_sprite::mesh2d_view_bindings::globals

struct CanopyMaterial {
    color: vec4<f32>,
}

@group(2) @binding(0) var<uniform> material: CanopyMaterial;

// Trees are heavier than grass: slower, wider gusts, tiny shiver.
const GUST_AMPLITUDE: f32 = 3.4;
const GUST_SPEED: f32 = 0.55;
const SHIVER_AMPLITUDE: f32 = 0.8;
const SHIVER_SPEED: f32 = 2.3;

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
    let lean = sin(globals.time * GUST_SPEED + phase) * GUST_AMPLITUDE
        + sin(globals.time * SHIVER_SPEED + phase * 1.7) * SHIVER_AMPLITUDE;
    position.x += lean * bend * bend;
    let world_from_local = mesh2d_functions::get_world_from_local(vertex.instance_index);
    out.clip_position =
        mesh2d_functions::mesh2d_position_local_to_clip(world_from_local, vec4<f32>(position, 1.0));
    return out;
}

@fragment
fn fragment() -> @location(0) vec4<f32> {
    return material.color;
}
