// The Frost Spire's freezing gale (tower/frost.rs).
//
// The mesh is one unit quad per wind cone, scaled so local +X runs from the
// wizard's staff (u = 0) to the cone's far end (u = 1) and Y spans the cone's
// widest extent. Everything is procedural in the fragment shader:
//   - a cone mask that narrows toward the staff and feathers at the edges,
//   - two layers of value-noise streaks racing *outward* along the wind
//     (different speeds and scales, so the gust shimmers instead of tiling),
//   - a sparse scatter of bright snow flecks tumbling in the stream,
//   - a soft pulse so the gale breathes.
// `strength` fades the whole effect in and out as the tower picks up and
// drops targets. Progress comes from `globals.time`, so the CPU only writes
// the uniform when the cone moves or its strength changes.

#import bevy_sprite::mesh2d_functions
#import bevy_sprite::mesh2d_view_bindings::globals

struct WindMaterial {
    color: vec4<f32>,
    // x: seed (per tower), y: strength 0..1, z: cone start width fraction.
    params: vec4<f32>,
}

@group(2) @binding(0) var<uniform> material: WindMaterial;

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

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let seed = material.params.x;
    let strength = material.params.y;
    if (strength <= 0.005) {
        discard;
    }
    let t = globals.time;

    // u runs 0 (staff) -> 1 (far end); v is -1..1 across the cone.
    let u = in.uv.x;
    let v = in.uv.y * 2.0 - 1.0;

    // Cone mask: half-width grows from the start fraction to 1 along u, with
    // a feathered edge. `vv` renormalizes v against the local half-width so
    // the noise coordinates follow the spread.
    let half_width = mix(material.params.z, 1.0, u);
    let vv = v / max(half_width, 0.001);
    if (abs(vv) > 1.0) {
        discard;
    }
    let edge = 1.0 - smoothstep(0.55, 1.0, abs(vv));

    // Streaks racing outward: two noise layers at different scales/speeds,
    // stretched along the wind so they read as gusts, not blobs. Curving the
    // sample by a slow sine makes the streams waver like real wind.
    let sway = sin(u * 6.0 + t * 1.7 + seed) * 0.18;
    let s1 = value_noise(vec2<f32>(u * 6.0 - t * 3.4 + seed, vv * 3.0 + sway));
    let s2 = value_noise(vec2<f32>(u * 11.0 - t * 5.6 + seed * 2.3, vv * 5.0 - sway * 1.5));
    var streaks = s1 * 0.62 + s2 * 0.38;
    streaks = smoothstep(0.32, 0.85, streaks);

    // Bright snow flecks tumbling in the stream: sparse high-frequency noise
    // clipped hard so only a few sharp motes survive.
    let f = value_noise(vec2<f32>(u * 26.0 - t * 7.5 + seed * 5.1, vv * 9.0));
    let flecks = smoothstep(0.88, 0.97, f);

    // Fade in from the staff, out toward the far end; a slow pulse breathes.
    let along = smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.55, 1.0, u));
    let pulse = 0.85 + 0.15 * sin(t * 2.2 + seed);

    // One flat wind color; streaks and flecks only modulate alpha, keeping
    // the calm, unshaded look.
    let body = streaks * 0.34 + 0.10;
    let alpha = (body + flecks * 0.5) * edge * along * pulse * strength;
    return vec4<f32>(material.color.rgb, alpha * material.color.a);
}
