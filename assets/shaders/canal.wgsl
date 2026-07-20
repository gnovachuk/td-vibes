// Luminous coolant canals for the Neon District (see scenery/canal.rs).
//
// The mesh is a ribbon along the canal's filleted centerline; UV smuggles
// ribbon coordinates: uv.x is the downstream arc length in world units,
// uv.y the across-channel position in -1..1. Layers, posterized flat:
//   - a near-black coolant base,
//   - neon "tube" edge lines hugging both banks, breathing on the beat,
//   - light pulses racing downstream in staggered lanes (the signature
//     drifting-glow look), their tint drifting cyan<->magenta over minutes,
//   - slow dark patches gliding beneath.
// Everything is flat color with antialiased thresholds — no gradients — so
// the canals glow without breaking the game's calm look.

#import bevy_sprite::mesh2d_functions
#import bevy_sprite::mesh2d_view_bindings::globals

struct CanalMaterial {
    base: vec4<f32>,
    light: vec4<f32>,
    dark: vec4<f32>,
    magenta: vec4<f32>,
}

@group(2) @binding(0) var<uniform> material: CanalMaterial;

// One tile in world units (grid::TILE).
const TILE: f32 = 48.0;
// Downstream drift of the light pulses, in tiles per second.
const PULSE_SPEED: f32 = 0.9;
// The soundtrack sits at 98 BPM; the edge tubes breathe on the beat.
const BEAT_HZ: f32 = 1.6333;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    // x: downstream arc in world units, y: across-channel in -1..1.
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
    let t = globals.time;
    let s = in.uv.x / TILE; // downstream, in tiles
    let c = in.uv.y;        // across, -1..1

    // The duotone slowly breathes between the cyan and magenta accents, so
    // the whole waterway shifts color over a couple of minutes.
    let drift = 0.5 + 0.5 * sin(t * 0.05);
    let glow = mix(material.light.rgb, material.magenta.rgb, drift * 0.55);

    // A soft beat pulse (98 BPM): eases the edge tubes wider and brightens
    // the pulse dashes slightly, like the city breathing with the track.
    let beat = 0.5 + 0.5 * sin(t * BEAT_HZ * 6.2831853);

    // Neon tube lines along both banks; width breathes a touch on the beat.
    let edge_at = 0.86 - 0.03 * beat;
    let shore = abs(c);
    let aa_shore = fwidth(shore) * 1.5 + 1e-4;
    let edge = smoothstep(edge_at - aa_shore, edge_at + aa_shore, shore);

    // Light pulses racing downstream in three staggered lanes. Each lane is
    // a train of short dashes; a per-dash hash drops most of them so the
    // pulses read as travelling lights, not a dashed line.
    var pulse = 0.0;
    for (var lane = 0; lane < 3; lane++) {
        let lane_c = (f32(lane) - 1.0) * 0.5; // -0.5, 0, 0.5 across
        let lane_w = 1.0 - smoothstep(0.12, 0.3, abs(c - lane_c));
        let along = s * 0.7 - t * PULSE_SPEED * (0.8 + f32(lane) * 0.25) - f32(lane) * 7.31;
        let cell = floor(along);
        let keep = step(0.78, hash(vec2<f32>(cell, f32(lane) * 13.7)));
        let dash = 1.0 - smoothstep(0.1, 0.16 + 0.05 * beat, abs(fract(along) - 0.5));
        pulse = max(pulse, lane_w * keep * dash);
    }
    let aa_pulse = fwidth(pulse) * 1.5 + 1e-4;
    let pulse_mask = smoothstep(0.5 - aa_pulse, 0.5 + aa_pulse, pulse);

    // Slow dark patches gliding beneath everything.
    let deep = hash(vec2<f32>(floor(s * 0.8 - t * 0.05), floor(c * 2.0 + 2.0)));
    let deep_mask = step(0.72, deep) * (1.0 - pulse_mask) * (1.0 - edge);

    var color = material.base.rgb;
    color = mix(color, material.dark.rgb, deep_mask);
    color = mix(color, glow, max(edge, pulse_mask));
    return vec4<f32>(color, 1.0);
}
