use super::mesh::{self, Mesh};
use crate::scene::node::Rect;
use crate::style::resolved::{ObjectFit, ResolvedStyle};

pub(super) fn content_box(rect: &Rect, style: &ResolvedStyle) -> Rect {
    let border = style.taffy_style.border;
    let padding = style.taffy_style.padding;
    let left = super::resolve_lp(border.left) + super::resolve_lp(padding.left);
    let right = super::resolve_lp(border.right) + super::resolve_lp(padding.right);
    let top = super::resolve_lp(border.top) + super::resolve_lp(padding.top);
    let bottom = super::resolve_lp(border.bottom) + super::resolve_lp(padding.bottom);
    Rect {
        x: rect.x + left,
        y: rect.y + top,
        w: (rect.w - left - right).max(0.0),
        h: (rect.h - top - bottom).max(0.0),
    }
}

pub(super) fn fit(area: &Rect, source: (f32, f32), mode: ObjectFit, color: [f32; 4]) -> Mesh {
    let (sw, sh) = source;
    let mut draw = *area;
    let mut uv_start = [0., 1.];
    let mut uv_end = [1., 0.];
    if area.w > 0. && area.h > 0. {
        match mode {
            ObjectFit::Fill => {}
            ObjectFit::Contain => {
                let scale = (area.w / sw).min(area.h / sh);
                draw.w = sw * scale;
                draw.h = sh * scale;
                draw.x += (area.w - draw.w) / 2.;
                draw.y += (area.h - draw.h) / 2.;
            }
            ObjectFit::Cover => {
                let scale = (area.w / sw).max(area.h / sh);
                let x = (1. - area.w / (sw * scale)) / 2.;
                let y = (1. - area.h / (sh * scale)) / 2.;
                uv_start = [x, 1. - y];
                uv_end = [1. - x, y];
            }
        }
    }
    mesh::quad(&draw, color, uv_start, uv_end)
}
