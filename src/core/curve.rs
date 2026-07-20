//! Small polyline geometry helpers shared by the road and scenery meshes.

use bevy::prelude::*;

/// Replaces every interior corner of `points` with a circular arc of (at
/// most) `radius`, tangent to both adjacent segments, so 90° grid corners
/// become smooth quarter-circles. Endpoints stay pinned.
pub fn round_corners(points: &[Vec2], radius: f32, arc_samples: usize) -> Vec<Vec2> {
    let mut out = vec![points[0]];
    for i in 1..points.len() - 1 {
        let corner = points[i];
        let dir_in = (corner - points[i - 1]).normalize_or(Vec2::X);
        let dir_out = (points[i + 1] - corner).normalize_or(Vec2::X);
        // Straight-through points contribute nothing to round.
        if dir_in.dot(dir_out) > 0.999 {
            out.push(corner);
            continue;
        }
        // Keep the arc inside both segments.
        let r = radius
            .min(corner.distance(points[i - 1]) * 0.5)
            .min(corner.distance(points[i + 1]) * 0.5);
        let start = corner - dir_in * r;
        let end = corner + dir_out * r;
        let center = corner - dir_in * r + dir_out * r;
        let a0 = (start - center).to_angle();
        let mut sweep = (end - center).to_angle() - a0;
        if sweep > std::f32::consts::PI {
            sweep -= std::f32::consts::TAU;
        } else if sweep < -std::f32::consts::PI {
            sweep += std::f32::consts::TAU;
        }
        for k in 0..=arc_samples {
            let angle = a0 + sweep * k as f32 / arc_samples as f32;
            out.push(center + Vec2::from_angle(angle) * r);
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// Resamples a polyline at a fixed arc-length step (endpoints included).
pub fn resample(points: &[Vec2], step: f32) -> Vec<Vec2> {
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

/// Extrudes a centerline into a constant-width ribbon mesh (triangle list,
/// UVs carry arc length / side like the water ribbon).
pub fn ribbon_mesh(center: &[Vec2], half_width: f32) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut arc = 0.0;
    for (i, &point) in center.iter().enumerate() {
        let prev = center[i.saturating_sub(1)];
        let next = center[(i + 1).min(center.len() - 1)];
        let tangent = (next - prev).normalize_or(Vec2::X);
        let normal = tangent.perp();
        if i > 0 {
            arc += point.distance(prev);
        }
        for side in [-1.0f32, 1.0] {
            let edge = point + normal * (side * half_width);
            positions.push([edge.x, edge.y, 0.0]);
            uvs.push([arc, side]);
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
