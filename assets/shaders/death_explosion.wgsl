// A short-lived fireball for a dying enemy (enemy/burst.rs).
//
// The mesh is one unit quad, scaled by the enemy's starting health. UV is the
// plain 0..1 frame. Everything is procedural — no textures, no CPU particle
// sim for the body: the fragment shader builds fbm value-noise, masks it into a
// disc, and raises a threshold over the burst's life so the fireball burns away
// from a churning blob into scattered embers before vanishing. Colors are hot
// HDR fire tones (well past 1.0) so the camera bloom flares them.
//
// Progress is derived from `globals.time` and a per-instance start time in the
// uniform, so there is zero per-frame CPU work driving it: set the uniform once
// when the burst is triggered and the GPU animates the rest.

#import bevy_sprite::mesh2d_functions
#import bevy_sprite::mesh2d_view_bindings::globals

struct ExplosionMaterial {
    // x: start time (seconds), y: duration (seconds), z: seed, w: unused.
    params: vec4<f32>,
}

@group(2) @binding(0) var<uniform> material: ExplosionMaterial;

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

// Smooth value noise: bilerp of four cell-corner hashes.
fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i + vec2<f32>(0.0, 0.0));
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Four octaves of value noise — cheap turbulence for the fire body.
fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i = i + 1) {
        v = v + amp * value_noise(q);
        q = q * 2.0;
        amp = amp * 0.5;
    }
    return v;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let progress = clamp((globals.time - material.params.x) / material.params.y, 0.0, 1.0);
    let seed = material.params.z;

    // Centered coords; discard outside the disc so the quad's corners cost
    // nothing.
    let c = in.uv * 2.0 - 1.0;
    let r = length(c);
    if (r > 1.0) {
        discard;
    }

    // Churning fire body: turbulence plus a radial falloff so the center burns
    // hottest and the rim is thin.
    let n = fbm(c * 3.2 + vec2<f32>(seed, seed * 1.7) + globals.time * 2.4);
    let radial = 1.0 - r;
    let field = n * 0.6 + radial * 0.8;

    // The threshold climbs across the life, eating the fireball from the edges
    // inward until only sparse embers remain, then nothing.
    let threshold = mix(0.12, 1.3, progress);
    let edge = 0.14;
    let mask = smoothstep(threshold - edge, threshold + edge, field);
    if (mask <= 0.001) {
        discard;
    }

    // Heat ramp: deep red rim -> orange -> white-hot core, brightest where the
    // field sits well above the threshold.
    let heat = clamp(field - threshold + 0.55, 0.0, 1.0);
    let ember = vec3<f32>(1.8, 0.28, 0.05);
    let flame = vec3<f32>(3.6, 1.3, 0.15);
    let core = vec3<f32>(4.4, 3.8, 1.8);
    var color = mix(ember, flame, smoothstep(0.2, 0.55, heat));
    color = mix(color, core, smoothstep(0.55, 0.9, heat));

    // Hold bright early, fall away late so it doesn't pop out.
    let fade = 1.0 - smoothstep(0.65, 1.0, progress);
    return vec4<f32>(color * fade, mask * fade);
}
