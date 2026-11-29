//! 圆角边框和阴影使用与背景相同的盒坐标。

use crate::scene::node::Rect;

/// 已换算成像素的四边宽度。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BorderWidths {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl BorderWidths {
    pub const fn all(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }
}

/// 以两条一一对应的轮廓生成边框。对边过宽时按比例缩小，避免内轮廓交叉。
pub fn border_ring(
    rect: &Rect,
    radii: &[(f32, f32); 4],
    widths: BorderWidths,
    color: [f32; 4],
) -> (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>) {
    let (x, y, rw, rh) = (rect.x, rect.y, rect.w, rect.h);
    if rw <= 0.0
        || rh <= 0.0
        || (widths.top <= 0.0 && widths.right <= 0.0 && widths.bottom <= 0.0 && widths.left <= 0.0)
    {
        return (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    }
    let (mut t, mut r, mut b, mut l) = (widths.top, widths.right, widths.bottom, widths.left);
    let xsum = l + r;
    if xsum > rw && xsum > 0.0 {
        let s = rw / xsum;
        l *= s;
        r *= s;
    }
    let ysum = t + b;
    if ysum > rh && ysum > 0.0 {
        let s = rh / ysum;
        t *= s;
        b *= s;
    }
    let scale = crate::render::mesh::radius_scale(radii, rw, rh);
    let sr = |rad: (f32, f32)| ((rad.0 * scale).max(0.0), (rad.1 * scale).max(0.0));
    let (tl, tr, br, bl) = (sr(radii[0]), sr(radii[1]), sr(radii[2]), sr(radii[3]));

    let all_sharp = [tl, tr, br, bl]
        .iter()
        .all(|&(rx, ry)| rx <= 0.0 || ry <= 0.0);
    if all_sharp {
        let outer = [[x, y], [x + rw, y], [x + rw, y + rh], [x, y + rh]];
        let inner = [
            [x + l, y + t],
            [x + rw - r, y + t],
            [x + rw - r, y + rh - b],
            [x + l, y + rh - b],
        ];
        let mut verts = Vec::with_capacity(8);
        verts.extend_from_slice(&outer);
        verts.extend_from_slice(&inner);
        let uvs = vec![[0.0, 0.0]; 8];
        let colors = vec![color; 8];
        let widths_arr = [t, r, b, l];
        let mut indices = Vec::with_capacity(24);
        for (i, &w) in widths_arr.iter().enumerate() {
            if w <= 0.0 {
                continue;
            }
            let ni = (i + 1) % 4;
            let (oi, oni) = (i as u32, ni as u32);
            let (ii, ini) = ((i + 4) as u32, (ni + 4) as u32);
            indices.extend_from_slice(&[oi, oni, ini, oi, ini, ii]);
        }
        return (verts, uvs, colors, indices);
    }

    let itl = ((tl.0 - l).max(0.0), (tl.1 - t).max(0.0));
    let itr = ((tr.0 - r).max(0.0), (tr.1 - t).max(0.0));
    let ibr = ((br.0 - r).max(0.0), (br.1 - b).max(0.0));
    let ibl = ((bl.0 - l).max(0.0), (bl.1 - b).max(0.0));

    use std::f32::consts::{FRAC_PI_2, PI};
    let outer_cfg: [(f32, f32, [f32; 2], f32, [f32; 2]); 4] = [
        (tl.0, tl.1, [x + tl.0, y + tl.1], PI, [x, y]),
        (
            tr.0,
            tr.1,
            [x + rw - tr.0, y + tr.1],
            -FRAC_PI_2,
            [x + rw, y],
        ),
        (
            br.0,
            br.1,
            [x + rw - br.0, y + rh - br.1],
            0.0,
            [x + rw, y + rh],
        ),
        (
            bl.0,
            bl.1,
            [x + bl.0, y + rh - bl.1],
            FRAC_PI_2,
            [x, y + rh],
        ),
    ];
    let inner_corner = [
        [x + l, y + t],
        [x + rw - r, y + t],
        [x + rw - r, y + rh - b],
        [x + l, y + rh - b],
    ];
    let inner_radii = [itl, itr, ibr, ibl];

    let seg_of = |rx: f32, ry: f32| {
        if rx <= 0.0 || ry <= 0.0 {
            1u32
        } else {
            crate::render::mesh::arc_segments(rx.max(ry))
        }
    };
    let mut outer_pts: Vec<[f32; 2]> = Vec::new();
    let mut inner_pts: Vec<[f32; 2]> = Vec::new();
    for i in 0..4 {
        let (orx, ory, oc, os, ocorner) = outer_cfg[i];
        let (irx, iry) = inner_radii[i];
        // 内外轮廓必须有相同数量的顶点。方形内角用重复角点与外弧配对。
        let seg = seg_of(orx, ory).max(seg_of(irx, iry)).max(2);
        outer_pts.extend(crate::render::mesh::corner_arc_pts(
            ocorner, orx, ory, oc, os, seg,
        ));
        inner_pts.extend(crate::render::mesh::corner_arc_pts(
            inner_corner[i],
            irx,
            iry,
            oc,
            os,
            seg,
        ));
    }
    let n = outer_pts.len();
    debug_assert_eq!(n, inner_pts.len(), "内外轮廓等长(同分段)");
    let n_u32 = n as u32;
    let mut verts = Vec::with_capacity(2 * n);
    verts.extend_from_slice(&outer_pts);
    verts.extend_from_slice(&inner_pts);
    let uvs = vec![[0.0, 0.0]; 2 * n];
    let colors = vec![color; 2 * n];
    let mut indices: Vec<u32> = Vec::with_capacity(6 * n);
    for i in 0..n_u32 {
        let ni = if i + 1 < n_u32 { i + 1 } else { 0 };
        indices.extend_from_slice(&[i, ni, n_u32 + ni, i, n_u32 + ni, n_u32 + i]);
    }
    (verts, uvs, colors, indices)
}

pub(super) fn paint_border(
    rect: &Rect,
    style: &crate::style::resolved::ResolvedStyle,
) -> super::mesh::Mesh {
    use crate::style::resolved::BorderStyle;
    let raw = style.taffy_style.border;
    let mut widths = [raw.top, raw.right, raw.bottom, raw.left].map(super::resolve_lp);
    for (width, kind) in widths.iter_mut().zip(style.border_style) {
        if kind == BorderStyle::None {
            *width = 0.;
        }
    }
    let radii = style.border_radius.as_corners(rect.w, rect.h);
    let colors = style.border_color.map(|c| c.unwrap_or(style.color));
    let all = BorderWidths {
        top: widths[0],
        right: widths[1],
        bottom: widths[2],
        left: widths[3],
    };
    let ring = border_ring(rect, &radii, all, colors[0]);
    if ring.3.is_empty() {
        return ring;
    }
    if style.border_style.iter().all(|&s| s != BorderStyle::Dashed)
        && colors.iter().all(|&c| c == colors[0])
    {
        let mut ring = ring;
        if radii.iter().any(|&(rx, ry)| rx > 0. && ry > 0.) {
            soften_rounded_border(&mut ring);
        }
        return ring;
    }

    let (outer, inner) = ring.0.split_at(ring.0.len() / 2);
    let mut sides = Vec::with_capacity(outer.len());
    let mut lengths = Vec::with_capacity(outer.len());
    let mut totals = [0f32; 4];
    for i in 0..outer.len() {
        let j = (i + 1) % outer.len();
        let x = (outer[i][0] + outer[j][0]) * 0.5;
        let y = (outer[i][1] + outer[j][1]) * 0.5;
        let distances = [
            y - rect.y,
            rect.x + rect.w - x,
            rect.y + rect.h - y,
            x - rect.x,
        ];
        let side = (0..4)
            .min_by(|&a, &b| distances[a].total_cmp(&distances[b]))
            .unwrap();
        let length = ((outer[j][0] - outer[i][0] + inner[j][0] - inner[i][0]) * 0.5)
            .hypot((outer[j][1] - outer[i][1] + inner[j][1] - inner[i][1]) * 0.5);
        sides.push(side);
        lengths.push(length);
        totals[side] += length;
    }
    let continuous =
        style.border_style == [BorderStyle::Dashed; 4] && widths.iter().all(|&w| w == widths[0]);
    let perimeter: f32 = totals.iter().sum();
    // 等宽虚线沿整圈延续；上边与左上圆角相切的位置是图案的起点。
    let start = (0..sides.len())
        .find(|&i| {
            let j = (i + 1) % sides.len();
            (outer[i][1] - rect.y).abs() < 0.01
                && (outer[j][1] - rect.y).abs() < 0.01
                && outer[j][0] > outer[i][0]
        })
        .unwrap_or(0);
    let mut walked = [0f32; 4];
    let mut out = super::mesh::Mesh::default();
    for index in start..start + sides.len() {
        let i = index % sides.len();
        let j = (i + 1) % sides.len();
        let side = sides[i];
        let length = lengths[i];
        if widths[side] <= 0. || length <= 0. {
            continue;
        }
        let path = if continuous { 0 } else { side };
        let begin = walked[path];
        let end = begin + length;
        walked[path] = end;
        let mut draw = |a: f32, b: f32| {
            if a >= b {
                return;
            }
            let at = |p: &[[f32; 2]], d: f32| {
                let t = (d - begin) / length;
                [
                    p[i][0] + (p[j][0] - p[i][0]) * t,
                    p[i][1] + (p[j][1] - p[i][1]) * t,
                ]
            };
            let base = out.0.len() as u32;
            out.0
                .extend([at(outer, a), at(outer, b), at(inner, b), at(inner, a)]);
            out.1.extend([[0.; 2]; 4]);
            out.2.extend([colors[side]; 4]);
            out.3
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        };
        if style.border_style[side] == BorderStyle::Dashed {
            let distance = if continuous { perimeter } else { totals[side] };
            let cycles = (distance / (3. * widths[side])).round().max(1.);
            let period = distance / cycles;
            for k in (begin / period).floor() as usize..=(end / period).floor() as usize {
                let phase = k as f32 * period;
                draw(begin.max(phase), end.min(phase + period * 2. / 3.));
            }
        } else {
            draw(begin, end);
        }
    }
    out
}

pub(super) fn soften_rounded_border(mesh: &mut crate::render::mesh::Mesh) {
    let n = mesh.0.len() / 2;
    let half_width: Vec<_> = mesh.0[..n]
        .iter()
        .zip(&mesh.0[n..])
        .map(|(a, b)| ((a[0] - b[0]).hypot(a[1] - b[1]) * 0.5).min(0.5))
        .collect();
    crate::render::mesh::feather_contour(mesh, 0..n, |i| half_width[i]);
    crate::render::mesh::feather_contour(mesh, n..2 * n, |i| -half_width[i]);
}

/// 为一层阴影生成网格和着色器参数。UV 是相对于阴影中心的像素偏移。
#[allow(clippy::type_complexity)]
pub fn shadow_quad(
    rect: &Rect,
    radii: &[(f32, f32); 4],
    sh: &crate::style::resolved::BoxShadow,
    sigma: f32,
) -> (
    Vec<[f32; 2]>,
    Vec<[f32; 2]>,
    Vec<[f32; 4]>,
    Vec<u32>,
    [f32; 6],
) {
    let (shape_rect, shape_radii) = if sh.inset {
        let r = Rect {
            x: rect.x + sh.ox + sh.spread,
            y: rect.y + sh.oy + sh.spread,
            w: rect.w - 2.0 * sh.spread,
            h: rect.h - 2.0 * sh.spread,
        };
        let sr = [
            (
                (radii[0].0 - sh.spread).max(0.0),
                (radii[0].1 - sh.spread).max(0.0),
            ),
            (
                (radii[1].0 - sh.spread).max(0.0),
                (radii[1].1 - sh.spread).max(0.0),
            ),
            (
                (radii[2].0 - sh.spread).max(0.0),
                (radii[2].1 - sh.spread).max(0.0),
            ),
            (
                (radii[3].0 - sh.spread).max(0.0),
                (radii[3].1 - sh.spread).max(0.0),
            ),
        ];
        (r, sr)
    } else {
        let r = Rect {
            x: rect.x + sh.ox - sh.spread,
            y: rect.y + sh.oy - sh.spread,
            w: rect.w + 2.0 * sh.spread,
            h: rect.h + 2.0 * sh.spread,
        };
        let sr = [
            (radii[0].0 + sh.spread, radii[0].1 + sh.spread),
            (radii[1].0 + sh.spread, radii[1].1 + sh.spread),
            (radii[2].0 + sh.spread, radii[2].1 + sh.spread),
            (radii[3].0 + sh.spread, radii[3].1 + sh.spread),
        ];
        (r, sr)
    };
    if shape_rect.w <= 0.0 || shape_rect.h <= 0.0 {
        return (Vec::new(), Vec::new(), Vec::new(), Vec::new(), [0.0; 6]);
    }
    let center = [
        shape_rect.x + shape_rect.w * 0.5,
        shape_rect.y + shape_rect.h * 0.5,
    ];
    let half = [shape_rect.w * 0.5, shape_rect.h * 0.5];
    let radius = shape_radii.iter().map(|&(rx, _)| rx).fold(0.0f32, f32::max);
    let params = [
        half[0],
        half[1],
        radius,
        sigma,
        if sh.inset { 1.0 } else { 0.0 },
        0.0,
    ];
    let to_uv = |p: &[f32; 2]| [p[0] - center[0], p[1] - center[1]];

    if sh.inset {
        // 内阴影由元素的圆角网格裁剪。
        let (verts, _tex_uv, colors, indices) =
            crate::render::mesh::rounded_rect(rect, sh.color, radii, [0.0, 0.0], [0.0, 0.0]);
        let uvs: Vec<[f32; 2]> = verts.iter().map(to_uv).collect();
        (verts, uvs, colors, indices, params)
    } else {
        // 外阴影留出三个标准差，覆盖可见的模糊区域。
        let pad = 3.0 * sigma;
        let padded = Rect {
            x: shape_rect.x - pad,
            y: shape_rect.y - pad,
            w: shape_rect.w + 2.0 * pad,
            h: shape_rect.h + 2.0 * pad,
        };
        let verts = vec![
            [padded.x, padded.y],
            [padded.x + padded.w, padded.y],
            [padded.x + padded.w, padded.y + padded.h],
            [padded.x, padded.y + padded.h],
        ];
        let uvs: Vec<[f32; 2]> = verts.iter().map(to_uv).collect();
        let colors = vec![sh.color; 4];
        let indices = vec![0, 1, 2, 0, 2, 3];
        (verts, uvs, colors, indices, params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn border_ring_zero_width_empty() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let (v, _u, _c, i) = border_ring(&r, &radii, BorderWidths::default(), [1.0; 4]);
        assert!(v.is_empty() && i.is_empty(), "width=0 不生成边框");
    }

    #[test]
    fn border_ring_rect_has_outer_and_inner_loops() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let (verts, _uvs, colors, indices) =
            border_ring(&r, &radii, BorderWidths::all(5.0), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(verts.len(), 8, "直角矩形 4 外 + 4 内角 = 8 顶点");
        assert_eq!(indices.len(), 24, "4 边 × 2 三角 × 3 索引 = 24");
        assert!(
            colors.iter().all(|c| *c == [1.0, 0.0, 0.0, 1.0]),
            "全顶点边框色"
        );
    }

    #[test]
    fn border_ring_inner_loop_inset_by_width() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let (verts, _u, _c, _i) = border_ring(&r, &radii, BorderWidths::all(5.0), [1.0; 4]);
        let xs: Vec<f32> = verts.iter().map(|v| v[0]).collect();
        assert!(xs.contains(&5.0) && xs.contains(&95.0), "内轮廓 x 缩进 5");
    }

    #[test]
    fn border_ring_degenerate_rect_empty() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let (v, _u, _c, i) = border_ring(&r, &radii, BorderWidths::all(5.0), [1.0; 4]);
        assert!(v.is_empty() && i.is_empty(), "退化 rect 不生成边框");
    }

    #[test]
    fn border_ring_width_clamped_per_axis() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let (verts, _u, _c, _i) = border_ring(&r, &radii, BorderWidths::all(200.0), [1.0; 4]);
        let xs: Vec<f32> = verts.iter().map(|v| v[0]).collect();
        let ys: Vec<f32> = verts.iter().map(|v| v[1]).collect();
        assert!(xs.contains(&50.0), "x 钳后 left=right=50 → inner x=50");
        assert!(ys.contains(&25.0), "y 钳后 top=bottom=25 → inner y=25");
        assert!(verts
            .iter()
            .all(|v| { (0.0..=100.0).contains(&v[0]) && (0.0..=50.0).contains(&v[1]) }));
    }

    #[test]
    fn border_ring_uvs_all_zero() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let (_v, uvs, _c, _i) = border_ring(&r, &radii, BorderWidths::all(5.0), [1.0; 4]);
        assert!(uvs.iter().all(|uv| *uv == [0.0, 0.0]), "UV 全 0");
    }

    #[test]
    fn shadow_quad_outer_pads_3sigma_and_uv_is_center_offset() {
        use crate::style::resolved::BoxShadow;
        let r = Rect {
            x: 10.0,
            y: 20.0,
            w: 80.0,
            h: 40.0,
        };
        let sh = BoxShadow {
            ox: 2.0,
            oy: 3.0,
            spread: 5.0,
            blur: 0.0,
            color: [0.0, 0.0, 0.0, 0.5],
            inset: false,
        };
        let sigma = 0.5;
        let (v, uv, colors, idx, params) = shadow_quad(&r, &[(0.0, 0.0); 4], &sh, sigma);
        assert_eq!(v.len(), 4, "outer padded quad = 4 顶点");
        assert_eq!(idx, vec![0, 1, 2, 0, 2, 3]);
        let x_min = v.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
        assert!((x_min - 5.5).abs() < 1e-3, "outer x_min = shape.x - 3σ");
        assert!(
            (uv[0][0] - (-46.5)).abs() < 1e-3,
            "uv = vert - shape_center"
        );
        assert!((params[0] - 45.0).abs() < 1e-3, "half.x = shape.w/2 = 45");
        assert!((params[3] - sigma).abs() < 1e-3, "params.sigma = σ");
        assert!(params[4].abs() < 1e-6, "outer → inset_flag=0");
        assert!(colors.iter().all(|c| *c == [0.0, 0.0, 0.0, 0.5]));
    }

    #[test]
    fn shadow_quad_inset_uses_element_mesh_and_uv_is_center_offset() {
        use crate::style::resolved::BoxShadow;
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        let sigma = 4.0;
        let sh = BoxShadow {
            ox: 0.0,
            oy: 0.0,
            spread: 10.0,
            blur: sigma * 2.0,
            color: [1.0; 4],
            inset: true,
        };
        let (v, uv, colors, idx, params) = shadow_quad(&r, &[(0.0, 0.0); 4], &sh, sigma);
        let x_min = v.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
        assert!(
            (x_min - 0.0).abs() < 1e-3,
            "inset padded = 元素 rect，x_min=0"
        );
        let uv_has_tl = uv
            .iter()
            .any(|p| (p[0] - (-50.0)).abs() < 1e-3 && (p[1] - (-50.0)).abs() < 1e-3);
        assert!(uv_has_tl, "uv 集合含 TL = vert - shape_center");
        assert!((params[0] - 40.0).abs() < 1e-3, "half.x=40");
        assert!((params[3] - sigma).abs() < 1e-3, "params.sigma=σ");
        assert!((params[4] - 1.0).abs() < 1e-3, "inset_flag=1");
        assert!(colors.iter().all(|c| *c == [1.0; 4]));
        assert!(!idx.is_empty());
    }

    #[test]
    fn shadow_quad_inset_negative_size_empty() {
        use crate::style::resolved::BoxShadow;
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let sh = BoxShadow {
            ox: 0.0,
            oy: 0.0,
            spread: 20.0,
            blur: 0.0,
            color: [1.0; 4],
            inset: true,
        };
        let (v, _uv, _c, idx, _params) = shadow_quad(&r, &[(0.0, 0.0); 4], &sh, 0.0);
        assert!(v.is_empty() && idx.is_empty(), "内缩到负尺寸 → 空输出");
    }

    #[test]
    fn border_ring_single_side_bottom_only() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let widths = BorderWidths {
            top: 0.0,
            right: 0.0,
            bottom: 1.0,
            left: 0.0,
        };
        let (verts, _u, _c, idx) = border_ring(&r, &radii, widths, [1.0; 4]);
        assert_eq!(verts.len(), 8, "顶点固定 8");
        assert_eq!(idx.len(), 6, "只底边 2 三角 = 6 索引，得 {}", idx.len());
    }

    #[test]
    fn border_ring_asymmetric_four_sides() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let widths = BorderWidths {
            top: 2.0,
            right: 3.0,
            bottom: 4.0,
            left: 5.0,
        };
        let (verts, _u, _c, idx) = border_ring(&r, &radii, widths, [1.0; 4]);
        let xs: Vec<f32> = verts.iter().map(|v| v[0]).collect();
        let ys: Vec<f32> = verts.iter().map(|v| v[1]).collect();
        assert!(
            xs.contains(&5.0) && xs.contains(&97.0),
            "内轮廓 x = left/right 缩进"
        );
        assert!(
            ys.contains(&2.0) && ys.contains(&46.0),
            "内轮廓 y = top/bottom 缩进"
        );
        assert_eq!(idx.len(), 24, "四边全 >0 → 24 索引");
    }

    #[test]
    fn border_ring_asymmetric_winding_consistent_ccw() {
        fn signed_area(verts: &[[f32; 2]], a: u32, b: u32, c: u32) -> f32 {
            let pa = verts[a as usize];
            let pb = verts[b as usize];
            let pc = verts[c as usize];
            0.5 * ((pb[0] - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (pb[1] - pa[1]))
        }
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let widths = BorderWidths {
            top: 2.0,
            right: 3.0,
            bottom: 4.0,
            left: 5.0,
        };
        let (verts, _u, _c, idx) = border_ring(&r, &radii, widths, [1.0; 4]);
        assert_eq!(idx.len() % 3, 0, "索引数是 3 的倍数");
        let mut signs = Vec::new();
        for tri in (0..idx.len()).step_by(3) {
            let area = signed_area(&verts, idx[tri], idx[tri + 1], idx[tri + 2]);
            if area.abs() > 1e-6 {
                signs.push(area.signum());
            }
        }
        assert!(!signs.is_empty(), "非对称宽度应有非退化三角形");
        let first = signs[0];
        assert!(
            signs.iter().all(|&s| s == first),
            "所有非退化三角形有符号面积同号（一致 winding），got signs={:?}",
            signs
        );
    }

    #[test]
    fn border_ring_opposite_sides_exceed_width_clamped() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 50.0,
        };
        let radii = [(0.0, 0.0); 4];
        let widths = BorderWidths {
            top: 0.0,
            right: 40.0,
            bottom: 0.0,
            left: 80.0,
        };
        let (verts, _u, _c, _idx) = border_ring(&r, &radii, widths, [1.0; 4]);
        let xs: Vec<f32> = verts.iter().map(|v| v[0]).collect();
        assert!(
            xs.iter().all(|&x| (0.0..=100.0).contains(&x)),
            "钳制后坐标不越界"
        );
        assert!(
            (xs.iter().cloned().fold(f32::MAX, f32::min) - 0.0).abs() < 1e-3,
            "外轮廓 x=0 仍在"
        );
    }
}
