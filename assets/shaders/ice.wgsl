// Stylized flat frozen lake (see src/gameplay/scenery/ice.rs).
//
// The mesh is a wobbled ellipse fan; UV holds the radial frame (direction *
// fraction-of-radius, so length(uv) is 0 at the center and 1 on the shore)
// and the vertex shader also passes world position for stable noise. Layers:
//   - a broad pale sheen (light tone) drifting across the ice glacially,
//   - hairline cracks (dark tone): ridges of value noise at two scales,
//   - a dark compression rim where the ice meets the shore.
// Everything is posterized to the three palette tones with antialiased
// thresholds: flat color regions with crisp edges, no gradients.

#import bevy_sprite::mesh2d_functions
#import bevy_sprite::mesh2d_view_bindings::globals

struct IceMaterial {
    base: vec4<f32>,
    light: vec4<f32>,
    dark: vec4<f32>,
}

@group(2) @binding(0) var<uniform> material: IceMaterial;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    // Radial frame: length(uv) = 1 on the shoreline.
    @location(0) uv: vec2<f32>,
    @location(1) world_pos: vec2<f32>,
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh2d_functions::get_world_from_local(vertex.instance_index);
    let world = mesh2d_functions::mesh2d_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    out.clip_position = mesh2d_functions::mesh2d_position_world_to_clip(world);
    out.uv = vertex.uv;
    out.world_pos = world.xy;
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

/// Ridged noise: 1 at the "seams" of the noise field, falling off fast.
/// Thresholding its peak leaves thin connected lines — the cracks.
fn ridge(p: vec2<f32>) -> f32 {
    return 1.0 - abs(vnoise(p) * 2.0 - 1.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let p = in.world_pos * 0.02;
    let r = length(in.uv);

    // A broad sheen band creeping across the ice, warped so it reads as a
    // frozen surface catching the light rather than a moving stripe.
    let wob = vnoise(p * 1.6 + vec2<f32>(3.1, 7.7)) - 0.5;
    let sheen = sin(dot(in.world_pos, vec2<f32>(0.013, 0.021)) + wob * 2.2 + t * 0.07);
    let aa_sheen = fwidth(sheen) * 1.5 + 1e-4;
    var light_mask = smoothstep(0.86 - aa_sheen, 0.86 + aa_sheen, sheen);

    // Hairline cracks at two scales; fainter toward the center where the
    // ice is thickest.
    let crack_a = ridge(p * 2.6);
    let crack_b = ridge(p * 5.3 + vec2<f32>(9.2, 4.4));
    let crack = max(crack_a, crack_b * 0.94);
    let aa_crack = fwidth(crack) * 1.5 + 1e-4;
    var dark_mask = smoothstep(0.965 - aa_crack, 0.965 + aa_crack, crack)
        * smoothstep(0.15, 0.55, r);

    // The compression rim where the ice meets the snowbank.
    let aa_rim = fwidth(r) * 1.5 + 1e-4;
    dark_mask = max(dark_mask, smoothstep(0.9 - aa_rim, 0.9 + aa_rim, r));

    var color = material.base.rgb;
    color = mix(color, material.light.rgb, light_mask * (1.0 - dark_mask));
    color = mix(color, material.dark.rgb, dark_mask);
    return vec4<f32>(color, 1.0);
}
