// Stylized flat river water (see src/water.rs).
//
// The mesh is a curved ribbon along the river's smoothed centerline; UV
// smuggles ribbon coordinates instead of texture coordinates: uv.x is the
// downstream arc length in tile units, uv.y the across-stream position in
// -1..1. Working in these coordinates makes the pattern follow every bend
// automatically and keeps it seamless along the whole river. Layers:
//   - drifting crest dashes (light tone) — two layers at different speeds
//     and frequencies, wobbled by value noise so they never tile,
//   - slow deep patches (dark tone) gliding underneath,
//   - a thin pale rim along both banks, easing the water into the pale
//     background without an outline.
// Everything is posterized to the three palette tones with antialiased
// thresholds: flat color regions with crisp edges, no gradients, to match
// the game's calm look.

#import bevy_sprite::mesh2d_functions
#import bevy_sprite::mesh2d_view_bindings::globals

struct WaterMaterial {
    base: vec4<f32>,
    light: vec4<f32>,
    dark: vec4<f32>,
}

@group(2) @binding(0) var<uniform> material: WaterMaterial;

// Downstream drift speed, in tiles per second. Keep it lazy.
const FLOW_SPEED: f32 = 0.22;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    // x: downstream arc in tiles, y: across-stream in -1..1.
    @location(0) uv: vec2<f32>,
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh2d_functions::get_world_from_local(vertex.instance_index);
    out.clip_position = mesh2d_functions::mesh2d_position_local_to_clip(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    out.uv = vertex.uv;
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

/// Smooth value noise in [0, 1].
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

/// A layer of crest dashes: bands travelling downstream (along `s`), broken
/// into short dashes across the stream (along `c`) and warped by noise.
fn crests(s: f32, c: f32, wob: f32, band_freq: f32, dash_freq: f32) -> f32 {
    let band = sin(s * band_freq + wob * 4.5 + sin(c * 2.6 + s * 1.3) * 0.7);
    let dash = sin(c * dash_freq + s * 1.7 + wob * 6.0);
    return (band * 0.5 + 0.5) * (0.25 + 0.75 * (dash * 0.5 + 0.5));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    // Downstream / cross-stream frame, both in tile units; ripples drift
    // toward increasing arc, i.e. downstream.
    let s = in.uv.x - t * FLOW_SPEED;
    let c = in.uv.y * 0.5;

    // Slow-breathing warp so nothing ever repeats visibly.
    let wob = vnoise(vec2<f32>(s * 0.8, c * 1.3 + 7.0) + vec2<f32>(0.0, t * 0.1)) - 0.5;

    // Two crest layers: broad lazy ripples plus finer, slightly faster ones.
    let crest_a = crests(s, c, wob, 5.0, 7.0);
    let crest_b = crests(s * 1.6 + 3.7, c + 1.9, wob, 7.0, 11.0);
    var light_field = max(crest_a, crest_b * 0.92);

    // Deep patches sliding slowly under the surface (slower than the crests).
    let deep = vnoise(vec2<f32>((in.uv.x - t * 0.08) * 1.15, c * 2.3 + 4.2) + wob * 0.5);

    // Posterize to the three palette tones with antialiased edges.
    let aa_light = fwidth(light_field) * 1.5 + 1e-4;
    var light_mask = smoothstep(0.8 - aa_light, 0.8 + aa_light, light_field);
    let aa_deep = fwidth(deep) * 1.5 + 1e-4;
    let dark_mask = smoothstep(0.36 + aa_deep, 0.36 - aa_deep, deep) * (1.0 - light_mask);

    // Thin pale rim along both banks, following every curve of the shore.
    let shore = abs(in.uv.y);
    let aa_shore = fwidth(shore) * 1.5 + 1e-4;
    light_mask = max(light_mask, smoothstep(0.82 - aa_shore, 0.82 + aa_shore, shore));

    var color = material.base.rgb;
    color = mix(color, material.dark.rgb, dark_mask);
    color = mix(color, material.light.rgb, light_mask);
    return vec4<f32>(color, 1.0);
}
