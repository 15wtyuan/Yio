use godot::prelude::*;
use yio_runtime::render::{ClipEntry, MAX_CLIP_CHAIN, gradient::GradientParams, node::EffectBlock};
use yio_runtime::style::resolved::ClipShape;

use super::color;

pub(super) fn rgb_rows(matrix: &[f32; 20]) -> [Vector4; 3] {
    std::array::from_fn(|i| {
        let k = i * 5;
        Vector4::new(matrix[k], matrix[k + 1], matrix[k + 2], matrix[k + 4])
    })
}

pub(super) fn parameters(
    program: u32,
    effect: &EffectBlock,
    shadow: [f32; 6],
    gradient: &GradientParams,
    matrix: &[f32; 20],
) -> VarDictionary {
    let mut params = VarDictionary::new();
    if program == 1 && *effect != EffectBlock::default() {
        params.set("outline_width", effect.outline_width);
        params.set("outline_color", color(effect.outline_color));
        params.set("blur_width", effect.blur_width);
        params.set("glow_power", effect.glow_power);
        params.set("glow_color", color(effect.glow_color));
        for (i, slot) in effect.underlay.iter().enumerate() {
            params.set(
                format!("underlay_offset{i}"),
                Vector4::new(slot.offset_x, slot.offset_y, 0., 0.),
            );
            params.set(format!("underlay_softness{i}"), slot.softness);
            params.set(format!("underlay_color{i}"), color(slot.color));
        }
    }
    if matches!(program, 3 | 4 | 7) {
        for (i, row) in rgb_rows(matrix).into_iter().enumerate() {
            params.set(format!("cf_m{i}"), row);
        }
    }
    if program == 5 {
        let [w, h, radius, sigma, inset, _] = shadow;
        params.set("shadow_half_size", Vector4::new(w, h, 0., 0.));
        params.set("shadow_radius", radius);
        params.set("shadow_sigma", sigma);
        params.set("shadow_inset", inset);
    }
    if matches!(program, 1 | 6 | 7) && gradient.stop_count > 0 {
        if program == 1 {
            params.set("glyph_background", true);
        }
        params.set("grad_kind", gradient.kind as f32);
        params.set(
            "grad_geom",
            Vector4::new(
                gradient.dir[0],
                gradient.dir[1],
                gradient.t0,
                gradient.inv_span,
            ),
        );
        params.set(
            "grad_geom2",
            Vector4::new(
                gradient.center[0],
                gradient.center[1],
                gradient.radii[0],
                gradient.radii[1],
            ),
        );
        let count = (gradient.stop_count as usize).min(gradient.stops.len());
        for i in 0..gradient.stops.len() {
            let [r, g, b, a, pos] = gradient.stops[i.min(count - 1)];
            params.set(format!("grad_stop{i}"), color([r, g, b, a]));
            params.set(format!("grad_pos{i}"), if i < count { pos } else { 1. });
        }
    }
    params
}

fn corners(a: (f32, f32), b: (f32, f32)) -> Vector4 {
    Vector4::new(a.0, a.1, b.0, b.1)
}

fn clip_chain(entries: &[ClipEntry]) -> VarDictionary {
    let entries = &entries[..entries.len().min(MAX_CLIP_CHAIN)];
    let mut frame0 = [Vector4::ZERO; MAX_CLIP_CHAIN];
    let mut frame1 = frame0;
    let mut rect = frame0;
    let mut radii0 = frame0;
    let mut radii1 = frame0;
    let mut circle = frame0;
    // Each shader slot holds sixteen vertices packed in pairs.
    let mut polygon = [Vector4::ZERO; MAX_CLIP_CHAIN * 8];
    for (i, entry) in entries.iter().enumerate() {
        let rect_kind = match entry.rect {
            None => 0.,
            Some(spec) => {
                rect[i].x = spec.w;
                rect[i].y = spec.h;
                if let Some([tl, tr, br, bl]) = spec.radii {
                    radii0[i] = corners(tl, tr);
                    radii1[i] = corners(br, bl);
                    2.
                } else {
                    1.
                }
            }
        };
        let shape_kind = match &entry.shape {
            ClipShape::None => 0.,
            ClipShape::Circle { cx, cy, r } => {
                circle[i] = Vector4::new(*cx, *cy, *r, 0.);
                1.
            }
            ClipShape::Polygon { points } => {
                let points = &points[..points.len().min(16)];
                rect[i].z = points.len() as f32;
                for (j, pair) in points.chunks(2).enumerate() {
                    polygon[i * 8 + j] = corners(pair[0], *pair.last().unwrap());
                }
                2.
            }
        };
        let [a, b, c, d, x, y] = entry.inv_frame;
        frame0[i] = Vector4::new(a, c, x, shape_kind);
        frame1[i] = Vector4::new(b, d, y, rect_kind);
    }
    vdict! {
        "clip_count" => entries.len() as f32,
        "clip_frame0" => &PackedVector4Array::from(&frame0[..]),
        "clip_frame1" => &PackedVector4Array::from(&frame1[..]),
        "clip_rect" => &PackedVector4Array::from(&rect[..]),
        "clip_radii0" => &PackedVector4Array::from(&radii0[..]),
        "clip_radii1" => &PackedVector4Array::from(&radii1[..]),
        "clip_circle" => &PackedVector4Array::from(&circle[..]),
        "clip_poly" => &PackedVector4Array::from(&polygon[..])
    }
}

pub(super) fn clip_contexts(entries: &[ClipEntry]) -> VarDictionary {
    let mut contexts = VarDictionary::new();
    for chain in entries.chunk_by(|a, b| a.context_id == b.context_id) {
        contexts.set(chain[0].context_id, &clip_chain(chain));
    }
    contexts
}
