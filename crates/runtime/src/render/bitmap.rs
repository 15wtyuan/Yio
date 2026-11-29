use super::mesh::{self, Mesh};
use crate::scene::node::Rect;
use crate::style::resolved::{BackgroundRepeat, BackgroundSize, ObjectFit, ResolvedStyle};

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

pub(super) struct Background {
    box_rect: Rect,
    origin: [f32; 2],
    tile: [f32; 2],
    repeat: [bool; 2],
}

impl Background {
    pub(super) fn new(area: Rect, style: &ResolvedStyle, source: (f32, f32)) -> Self {
        let edges = style.taffy_style.border;
        let [top, right, bottom, left] =
            [edges.top, edges.right, edges.bottom, edges.left].map(super::resolve_lp);
        let w = (area.w - left - right).max(0.);
        let h = (area.h - top - bottom).max(0.);
        let (iw, ih) = source;
        let tile = match style.background_size {
            BackgroundSize::Auto => [iw, ih],
            BackgroundSize::Stretch => [w, h],
            BackgroundSize::Width => [w, w * ih / iw],
            size => {
                let scale = if size == BackgroundSize::Cover {
                    (w / iw).max(h / ih)
                } else {
                    (w / iw).min(h / ih)
                };
                [iw * scale, ih * scale]
            }
        };
        let repeat = [
            matches!(
                style.background_repeat,
                BackgroundRepeat::Repeat | BackgroundRepeat::RepeatX
            ),
            matches!(
                style.background_repeat,
                BackgroundRepeat::Repeat | BackgroundRepeat::RepeatY
            ),
        ];
        Self {
            box_rect: area,
            origin: [area.x + left, area.y + top],
            tile,
            repeat,
        }
    }

    fn extent(&self) -> Rect {
        let b = self.box_rect;
        let [w, h] = self.tile;
        let (x, w) = if self.repeat[0] {
            (b.x, b.w)
        } else {
            (self.origin[0], w)
        };
        let (y, h) = if self.repeat[1] {
            (b.y, b.h)
        } else {
            (self.origin[1], h)
        };
        super::batch::rect_intersect(b, Rect { x, y, w, h })
    }

    pub(super) fn gaps(&self, radii: &[(f32, f32); 4], color: [f32; 4]) -> Mesh {
        let b = self.box_rect;
        let img = self.extent();
        let mut result = Mesh::default();
        if img == b {
            return result;
        }
        let outline = rounded_outline(b, radii);
        if img.w <= 0. || img.h <= 0. {
            append_region(&mut result, b, &outline, None, color);
            return result;
        }
        for area in [
            Rect {
                x: b.x,
                y: b.y,
                w: b.w,
                h: img.y - b.y,
            },
            Rect {
                x: b.x,
                y: img.y + img.h,
                w: b.w,
                h: (b.y + b.h) - (img.y + img.h),
            },
            Rect {
                x: b.x,
                y: img.y,
                w: img.x - b.x,
                h: img.h,
            },
            Rect {
                x: img.x + img.w,
                y: img.y,
                w: (b.x + b.w) - (img.x + img.w),
                h: img.h,
            },
        ] {
            append_region(&mut result, area, &outline, None, color);
        }
        result
    }

    pub(super) fn image(&self, radii: &[(f32, f32); 4], color: [f32; 4]) -> Mesh {
        let b = self.box_rect;
        let [w, h] = self.tile;
        let mut result = Mesh::default();
        if w <= 0. || h <= 0. || b.w <= 0. || b.h <= 0. {
            return result;
        }
        let cells = |start: f32, length: f32, origin: f32, tile: f32, repeat: bool| {
            if repeat {
                ((start - origin) / tile).floor() as i32
                    ..((start + length - origin) / tile).ceil() as i32
            } else {
                0..1
            }
        };
        let outline = rounded_outline(b, radii);
        let cols = cells(b.x, b.w, self.origin[0], w, self.repeat[0]);
        for iy in cells(b.y, b.h, self.origin[1], h, self.repeat[1]) {
            for ix in cols.clone() {
                let tile = Rect {
                    x: self.origin[0] + ix as f32 * w,
                    y: self.origin[1] + iy as f32 * h,
                    w,
                    h,
                };
                let area = super::batch::rect_intersect(b, tile);
                append_region(&mut result, area, &outline, Some(tile), color);
            }
        }
        result
    }
}

fn rounded_outline(bounds: Rect, radii: &[(f32, f32); 4]) -> Vec<[f32; 2]> {
    if radii.iter().all(|&(x, y)| x <= 0. || y <= 0.) {
        return Vec::new();
    }
    mesh::rounded_rect(&bounds, [1.; 4], radii, [0.; 2], [1.; 2])
        .0
        .into_iter()
        .skip(1)
        .collect()
}

fn append_region(
    out: &mut Mesh,
    region: Rect,
    outline: &[[f32; 2]],
    tile: Option<Rect>,
    color: [f32; 4],
) {
    if region.w <= 0. || region.h <= 0. {
        return;
    }
    let mut points = vec![
        [region.x, region.y],
        [region.x + region.w, region.y],
        [region.x + region.w, region.y + region.h],
        [region.x, region.y + region.h],
    ];
    if !outline.is_empty() {
        points = outline.to_vec();
        for (axis, edge, sign) in [
            (0, region.x, 1.),
            (0, region.x + region.w, -1.),
            (1, region.y, 1.),
            (1, region.y + region.h, -1.),
        ] {
            let Some(mut prev) = points.last().copied() else {
                return;
            };
            let mut clipped = Vec::with_capacity(points.len() + 1);
            for curr in points {
                let from = (prev[axis] - edge) * sign;
                let to = (curr[axis] - edge) * sign;
                if (from < 0.) != (to < 0.) {
                    let t = from / (from - to);
                    clipped.push([
                        prev[0] + t * (curr[0] - prev[0]),
                        prev[1] + t * (curr[1] - prev[1]),
                    ]);
                }
                if to >= 0. {
                    clipped.push(curr);
                }
                prev = curr;
            }
            points = clipped;
        }
    }
    let base = out.0.len() as u32;
    for i in 2..points.len() as u32 {
        out.3.extend([base, base + i - 1, base + i]);
    }
    for pt in points {
        let uv = tile.map_or([0., 0.], |t| {
            [(pt[0] - t.x) / t.w, 1. - (pt[1] - t.y) / t.h]
        });
        out.0.push(pt);
        out.1.push(uv);
        out.2.push(color);
    }
}
