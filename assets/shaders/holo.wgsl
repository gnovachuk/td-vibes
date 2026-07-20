// Floating holographic billboards for the Neon District (scenery/holo.rs).
//
// The mesh is one quad per panel; UV is the plain 0..1 panel frame. The
// panel fakes translucency by blending its accent against the level's flat
// background color *in the shader* (the material stays opaque, dodging the
// Bevy 0.19 alpha-blended-mesh despawn bug). Layers:
//   - a faint glass fill and a thin bright frame,
//   - rows of scrolling glyph blocks (randomly lit rectangles, like text
//     ticking past on a distant sign),
//   - a slow scanline rolling down the panel,
//   - occasional flicker: the whole panel dims for a frame or two, and a
//     rare horizontal band tears sideways (glitch).

#import bevy_sprite::mesh2d_functions
#import bevy_sprite::mesh2d_view_bindings::globals

struct HoloMaterial {
    accent: vec4<f32>,
    background: vec4<f32>,
    // x: per-panel phase so panels never flicker in sync; y unused.
    params: vec4<f32>,
}

@group(2) @binding(0) var<uniform> material: HoloMaterial;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time + material.params.x;
    var uv = in.uv;

    // Rare glitch: for a moment, one horizontal band tears sideways.
    let glitch_window = step(0.94, hash(vec2<f32>(floor(t * 1.7), 3.0)));
    let band = step(abs(uv.y - fract(hash(vec2<f32>(floor(t * 1.7), 7.0)))), 0.08);
    uv.x += glitch_window * band * 0.06;

    // Glyph blocks: a coarse grid of cells, each randomly lit, columns
    // ticking upward at different speeds like scrolling adverts.
    let grid = vec2<f32>(10.0, 5.0);
    let col = floor(uv.x * grid.x);
    let scroll = t * (0.35 + 0.2 * fract(col * 0.37));
    let cell = vec2<f32>(col, floor((uv.y + scroll) * grid.y));
    let lit = step(0.55, hash(cell));
    // Inset each glyph so blocks read as characters, not a checkerboard.
    let f = fract(vec2<f32>(uv.x * grid.x, (uv.y + scroll) * grid.y));
    let inset = step(0.18, f.x) * step(f.x, 0.86) * step(0.22, f.y) * step(f.y, 0.82);
    let glyph = lit * inset;

    // A slow scanline rolling down, brightening whatever row it crosses.
    let scan = 1.0 - smoothstep(0.0, 0.05, abs(fract(uv.y + t * 0.11) - 0.5) - 0.02);

    // Thin bright frame just inside the panel edge.
    let d = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    let frame = step(0.02, d) - step(0.05, d);

    // Panel-wide flicker: brief dims, desynced per panel.
    let flicker = 1.0 - 0.35 * step(0.9, hash(vec2<f32>(floor(t * 9.0), 11.0)));

    // Fake translucency: glass at 18%, glyphs at 55%, frame/scanline above.
    var strength = 0.18;
    strength = max(strength, glyph * 0.55);
    strength = max(strength, frame * 0.8);
    strength = max(strength, glyph * scan * 0.9);
    strength *= flicker;

    let color = mix(material.background.rgb, material.accent.rgb, strength);
    return vec4<f32>(color, 1.0);
}
