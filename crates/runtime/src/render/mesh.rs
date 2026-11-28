//! 生成矩形、圆角与切片网格。坐标原点在左上角。

use crate::scene::node::Rect;

pub(super) type Mesh = (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>);

/// 编辑控件前景只生成轴对齐矩形。直接裁切字形、选区与光标，不占用祖先的裁剪层数。
pub(super) fn clip_editor_quads(
    verts: &mut [[f32; 2]],
    uvs: &mut [[f32; 2]],
    colors: &mut [[f32; 4]],
    bounds: &Rect,
) {
    for ((points, uv), color) in verts
        .chunks_exact_mut(4)
        .zip(uvs.chunks_exact_mut(4))
        .zip(colors.chunks_exact_mut(4))
    {
        for (axis, min, max) in [
            (0, bounds.x, bounds.x + bounds.w),
            (1, bounds.y, bounds.y + bounds.h),
        ] {
            let coordinates = [
                points[0][axis],
                points[1][axis],
                points[2][axis],
                points[3][axis],
            ];
            if coordinates.iter().all(|p| (min..=max).contains(p)) {
                continue;
            }
            let original_uv = [uv[0][axis], uv[1][axis], uv[2][axis], uv[3][axis]];
            let original_color = [color[0], color[1], color[2], color[3]];
            for i in 0..4 {
                let j = if coordinates[(i + 1) % 4] != coordinates[i] {
                    (i + 1) % 4
                } else {
                    (i + 3) % 4
                };
                let clipped = coordinates[i].clamp(min, max);
                points[i][axis] = clipped;
                if clipped == coordinates[i] || coordinates[j] == coordinates[i] {
                    continue;
                }
                let t = ((clipped - coordinates[i]) / (coordinates[j] - coordinates[i]))
                    .clamp(0.0, 1.0);
                uv[i][axis] = original_uv[i] + t * (original_uv[j] - original_uv[i]);
                for k in 0..4 {
                    color[i][k] =
                        original_color[i][k] + t * (original_color[j][k] - original_color[i][k]);
                }
            }
        }
    }
}

pub(super) fn arc_segments(radius: f32) -> u32 {
    // 弦高不超过 r·θ²/8。按 0.08 设计像素选段数，大圆无需按周长逐像素细分。
    (std::f32::consts::FRAC_PI_2 * (radius / (8.0 * 0.08)).sqrt())
        .ceil()
        .max(2.0) as u32
}

/// 每个角用单位圆坐标求覆盖率，中间的平直区沿对应轴保持 UV 为零。
pub(super) fn rounded_fill(rect: &Rect, color: [f32; 4], radius: (f32, f32)) -> Mesh {
    fn axis(start: f32, size: f32, radius: f32) -> ([(f32, f32); 4], usize) {
        let end = start + size;
        let extent = 1.0 + 1.0 / radius;
        let mut points = [
            (start - 1.0, -extent),
            (end + 1.0, extent),
            (0.0, 0.0),
            (0.0, 0.0),
        ];
        if 2.0 * radius >= size {
            (points, 2)
        } else {
            points[3] = points[1];
            points[1] = (start + radius, 0.0);
            points[2] = (end - radius, 0.0);
            (points, 4)
        }
    }
    let scale = radius_scale(&[radius; 4], rect.w, rect.h);
    let (xs, cols) = axis(rect.x, rect.w, radius.0 * scale);
    let (ys, rows) = axis(rect.y, rect.h, radius.1 * scale);
    let mut positions = Vec::with_capacity(cols * rows);
    let mut uv = Vec::with_capacity(cols * rows);
    for &(y, v) in &ys[..rows] {
        for &(x, u) in &xs[..cols] {
            positions.push([x, y]);
            uv.push([u, v]);
        }
    }
    let mut indices = Vec::with_capacity((cols - 1) * (rows - 1) * 6);
    for row in 0..rows - 1 {
        for col in 0..cols - 1 {
            let a = (row * cols + col) as u32;
            let b = a + cols as u32;
            indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
        }
    }
    (positions, uv, vec![color; cols * rows], indices)
}

/// 在已有顺时针轮廓两侧各铺半条过渡带，内孔的方向取反。重合顶点共用接缝法线。
pub(super) fn feather_contour(
    mesh: &mut Mesh,
    contour: std::ops::Range<usize>,
    half_width: impl Fn(usize) -> f32,
) {
    let (points, uvs, colors, indices) = mesh;
    let path = &points[contour.clone()];
    let n = path.len();
    let edges: Vec<_> = (0..n)
        .filter_map(|i| {
            let a = path[i];
            let b = path[(i + 1) % n];
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = (dx * dx + dy * dy).sqrt();
            (len > 1e-4).then(|| (i, [dy / len, -dx / len]))
        })
        .collect();
    if edges.len() < 3 {
        return;
    }

    let base = points.len();
    points.extend_from_within(contour.clone());
    uvs.extend_from_within(contour.clone());
    colors.extend_from_within(contour.clone());
    let (mut previous, mut normal) = *edges.last().unwrap();
    for (end, next_normal) in edges {
        let projection = (1.0 + normal[0] * next_normal[0] + normal[1] * next_normal[1]).max(0.5);
        let nx = (normal[0] + next_normal[0]) / projection;
        let ny = (normal[1] + next_normal[1]) / projection;
        let mut i = (previous + 1) % n;
        loop {
            let inner = contour.start + i;
            let [x, y] = points[inner];
            let offset = half_width(i);
            points[inner] = [x - nx * offset, y - ny * offset];
            points[base + i] = [x + nx * offset, y + ny * offset];
            colors[base + i][3] = 0.0;
            if i == end {
                break;
            }
            i = (i + 1) % n;
        }
        let next = (end + 1) % n;
        let (a, b) = ((contour.start + end) as u32, (contour.start + next) as u32);
        let (c, d) = ((base + end) as u32, (base + next) as u32);
        indices.extend_from_slice(&[a, c, d, a, d, b]);
        (previous, normal) = (end, next_normal);
    }
}

/// 顶点从左上角起顺时针排列。调用方通过两个 UV 端点控制纹理方向。
#[allow(clippy::type_complexity)]
pub fn quad(
    rect: &Rect,
    color: [f32; 4],
    uv_min: [f32; 2],
    uv_max: [f32; 2],
) -> (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>) {
    let verts = vec![
        [rect.x, rect.y],
        [rect.x + rect.w, rect.y],
        [rect.x + rect.w, rect.y + rect.h],
        [rect.x, rect.y + rect.h],
    ];
    let (umin, vmin) = (uv_min[0], uv_min[1]);
    let (umax, vmax) = (uv_max[0], uv_max[1]);
    let uvs = vec![[umin, vmin], [umax, vmin], [umax, vmax], [umin, vmax]];
    let colors = vec![color; 4];
    let indices = vec![0, 1, 2, 0, 2, 3];
    (verts, uvs, colors, indices)
}

/// 按指定方向重复图片。边缘不足一整块时，同时裁剪网格和对应的 UV。
#[allow(clippy::type_complexity)]
pub fn tile_image(
    area: &Rect,
    tile_w: f32,
    tile_h: f32,
    repeat: crate::style::resolved::BackgroundRepeat,
    color: [f32; 4],
    uv_min: [f32; 2],
    uv_max: [f32; 2],
) -> (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>) {
    use crate::style::resolved::BackgroundRepeat as R;
    let tw = tile_w.max(1.0);
    let th = tile_h.max(1.0);
    let (umin, vmin) = (uv_min[0], uv_min[1]);
    let (umax, vmax) = (uv_max[0], uv_max[1]);
    let du = umax - umin;
    let dv = vmax - vmin;
    let x_tiled = matches!(repeat, R::Repeat | R::RepeatX);
    let y_tiled = matches!(repeat, R::Repeat | R::RepeatY);
    let nx = if x_tiled {
        ((area.w / tw).ceil() as i32).max(1)
    } else {
        1
    };
    let ny = if y_tiled {
        ((area.h / th).ceil() as i32).max(1)
    } else {
        1
    };
    let mut verts: Vec<[f32; 2]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for iy in 0..ny {
        for ix in 0..nx {
            let tx0 = area.x + ix as f32 * tw;
            let ty0 = area.y + iy as f32 * th;
            let cx0 = tx0.max(area.x);
            let cx1 = (tx0 + tw).min(area.x + area.w);
            let cy0 = ty0.max(area.y);
            let cy1 = (ty0 + th).min(area.y + area.h);
            if cx1 <= cx0 || cy1 <= cy0 {
                continue;
            }
            let fx0 = (cx0 - tx0) / tw;
            let fx1 = (cx1 - tx0) / tw;
            let fy0 = (cy0 - ty0) / th;
            let fy1 = (cy1 - ty0) / th;
            let u_lo = umin + du * fx0;
            let u_hi = umin + du * fx1;
            let v_lo = vmin + dv * fy0;
            let v_hi = vmin + dv * fy1;
            let q = quad(
                &Rect {
                    x: cx0,
                    y: cy0,
                    w: cx1 - cx0,
                    h: cy1 - cy0,
                },
                color,
                [u_lo, v_hi],
                [u_hi, v_lo],
            );
            let base = verts.len() as u32;
            verts.extend(q.0);
            uvs.extend(q.1);
            colors.extend(q.2);
            indices.extend(q.3.iter().map(|i| i + base));
        }
    }
    (verts, uvs, colors, indices)
}

/// 按 CSS 圆角规则返回所有角共用的缩放系数，防止相邻圆角重叠。
pub fn radius_scale(radii: &[(f32, f32); 4], w: f32, h: f32) -> f32 {
    let (tl, tr, br, bl) = (radii[0], radii[1], radii[2], radii[3]);
    1.0_f32
        .min(w / (tl.0 + tr.0).max(1e-6))
        .min(w / (bl.0 + br.0).max(1e-6))
        .min(h / (tl.1 + bl.1).max(1e-6))
        .min(h / (tr.1 + br.1).max(1e-6))
}

/// 沿四分之一椭圆返回 `seg + 1` 个顶点。直角重复同一个点，供内外边框逐点配对。
pub fn corner_arc_pts(
    corner: [f32; 2],
    rx: f32,
    ry: f32,
    center: [f32; 2],
    start: f32,
    seg: u32,
) -> Vec<[f32; 2]> {
    if rx <= 0.0 || ry <= 0.0 {
        return vec![corner; seg as usize + 1];
    }
    let delta = std::f32::consts::FRAC_PI_2 / seg as f32;
    (0..=seg)
        .map(|j| {
            let a = if j == seg {
                start + std::f32::consts::FRAC_PI_2
            } else {
                start + delta * j as f32
            };
            [center[0] + a.cos() * rx, center[1] + a.sin() * ry]
        })
        .collect()
}

/// 半径从左上角起按顺时针排列，以像素为单位。UV 按顶点在矩形中的相对位置映射。
#[allow(clippy::type_complexity)]
pub fn rounded_rect(
    rect: &Rect,
    color: [f32; 4],
    radii: &[(f32, f32); 4],
    uv_min: [f32; 2],
    uv_max: [f32; 2],
) -> (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>) {
    let (w, h) = (rect.w, rect.h);
    if w <= 0.0 || h <= 0.0 {
        return quad(rect, color, uv_min, uv_max);
    }
    let (tl, tr, br, bl) = (radii[0], radii[1], radii[2], radii[3]);
    let scale = radius_scale(radii, w, h);
    let scale_r =
        |r: (f32, f32)| -> (f32, f32) { ((r.0 * scale).max(0.0), (r.1 * scale).max(0.0)) };
    let tl = scale_r(tl);
    let tr = scale_r(tr);
    let br = scale_r(br);
    let bl = scale_r(bl);

    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let (umin, vmin) = (uv_min[0], uv_min[1]);
    let (umax, vmax) = (uv_max[0], uv_max[1]);

    let mut verts: Vec<[f32; 2]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let cx = rect.x + w / 2.0;
    let cy = rect.y + h / 2.0;
    verts.push([cx, cy]);
    uvs.push([lerp(umin, umax, 0.5), lerp(vmin, vmax, 0.5)]);
    colors.push(color);

    let corners: [(f32, f32, [f32; 2], f32, [f32; 2]); 4] = [
        (
            tl.0,
            tl.1,
            [rect.x + tl.0, rect.y + tl.1],
            std::f32::consts::PI,
            [rect.x, rect.y],
        ),
        (
            tr.0,
            tr.1,
            [rect.x + w - tr.0, rect.y + tr.1],
            -std::f32::consts::FRAC_PI_2,
            [rect.x + w, rect.y],
        ),
        (
            br.0,
            br.1,
            [rect.x + w - br.0, rect.y + h - br.1],
            0.0,
            [rect.x + w, rect.y + h],
        ),
        (
            bl.0,
            bl.1,
            [rect.x + bl.0, rect.y + h - bl.1],
            std::f32::consts::FRAC_PI_2,
            [rect.x, rect.y + h],
        ),
    ];
    for (rx, ry, center, start, corner) in corners {
        if rx <= 0.0 || ry <= 0.0 {
            // 只要一条半轴退化，就直接使用矩形角点。
            verts.push(corner);
            uvs.push([
                lerp(umin, umax, (corner[0] - rect.x) / w),
                lerp(vmin, vmax, (corner[1] - rect.y) / h),
            ]);
            colors.push(color);
            continue;
        }
        let sides = arc_segments(rx.max(ry));
        let delta = std::f32::consts::FRAC_PI_2 / sides as f32;
        for j in 0..=sides {
            let a = if j == sides {
                start + std::f32::consts::FRAC_PI_2 // 末端取精确角度，避免相邻边之间出现缝隙。
            } else {
                start + delta * j as f32
            };
            let px = center[0] + a.cos() * rx;
            let py = center[1] + a.sin() * ry;
            verts.push([px, py]);
            uvs.push([
                lerp(umin, umax, (px - rect.x) / w),
                lerp(vmin, vmax, (py - rect.y) / h),
            ]);
            colors.push(color);
        }
    }
    let n = verts.len() as u32;
    let mut indices: Vec<u32> = Vec::new();
    for i in 1..n {
        let next = if i + 1 < n { i + 1 } else { 1 };
        indices.extend_from_slice(&[0, i, next]);
    }
    (verts, uvs, colors, indices)
}

/// 源图切线决定 UV，显示边宽决定顶点位置。每个方向的中间切片可能为空。
pub(super) fn border_image(
    rect: &Rect,
    widths: [f32; 4],
    slice: &crate::style::resolved::BorderImageSlice,
    src_w: f32,
    src_h: f32,
) -> Mesh {
    let [top, right, bottom, left] = widths;
    let mut scale = 1.0f32;
    if left + right > rect.w {
        scale = scale.min(rect.w / (left + right));
    }
    if top + bottom > rect.h {
        scale = scale.min(rect.h / (top + bottom));
    }
    let xs = [
        rect.x,
        rect.x + left * scale,
        rect.x + rect.w - right * scale,
        rect.x + rect.w,
    ];
    let ys = [
        rect.y,
        rect.y + top * scale,
        rect.y + rect.h - bottom * scale,
        rect.y + rect.h,
    ];
    let [t, r, b, l] = slice.source_pixels(src_w, src_h);
    let us = [0.0, l / src_w, 1.0 - r / src_w, 1.0];
    let vs = [1.0, 1.0 - t / src_h, b / src_h, 0.0];
    let mut vertices = Vec::with_capacity(16);
    let mut uvs = Vec::with_capacity(16);
    for y in 0..4 {
        for x in 0..4 {
            vertices.push([xs[x], ys[y]]);
            uvs.push([us[x], vs[y]]);
        }
    }
    let mut indices = Vec::with_capacity(54);
    for y in 0..3 {
        for x in 0..3 {
            if (!slice.fill && (x, y) == (1, 1))
                || xs[x + 1] <= xs[x]
                || ys[y + 1] <= ys[y]
                || us[x + 1] <= us[x]
                || vs[y + 1] >= vs[y]
            {
                continue;
            }
            let a = (y * 4 + x) as u32;
            indices.extend([a, a + 1, a + 5, a, a + 5, a + 4]);
        }
    }
    (vertices, uvs, vec![[1.0; 4]; 16], indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quad_four_verts_two_tris() {
        let (v, _uvs, _col, i) = quad(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            [1.0; 4],
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert_eq!(v.len(), 4);
        assert_eq!(i.len(), 6);
    }

    #[test]
    fn quad_verts_at_corners() {
        let (v, _, _, _) = quad(
            &Rect {
                x: 1.0,
                y: 2.0,
                w: 3.0,
                h: 4.0,
            },
            [0.0; 4],
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert_eq!(v[0], [1.0, 2.0]);
        assert_eq!(v[1], [4.0, 2.0]);
        assert_eq!(v[2], [4.0, 6.0]);
        assert_eq!(v[3], [1.0, 6.0]);
    }

    #[test]
    fn quad_uv_uses_min_max() {
        let (_, uvs, _, _) = quad(&Rect::default(), [0.0; 4], [0.0, 0.0], [1.0, 1.0]);
        assert_eq!(uvs[0], [0.0, 0.0]);
        assert_eq!(uvs[2], [1.0, 1.0]);
    }

    #[test]
    fn quad_uv_subregion() {
        let (_, uvs, _, _) = quad(&Rect::default(), [0.0; 4], [0.25, 0.5], [0.75, 1.0]);
        assert_eq!(uvs[0], [0.25, 0.5]);
        assert_eq!(uvs[1], [0.75, 0.5]);
        assert_eq!(uvs[2], [0.75, 1.0]);
        assert_eq!(uvs[3], [0.25, 1.0]);
    }

    #[test]
    fn quad_colors_uniform() {
        let (_, _, colors, _) = quad(&Rect::default(), [0.5; 4], [0.0, 0.0], [1.0, 1.0]);
        for c in &colors {
            assert_eq!(*c, [0.5; 4]);
        }
    }

    #[test]
    fn rounded_rect_zero_radius_acts_as_rect() {
        let (v, _uvs, _col, idx) = rounded_rect(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            },
            [1.0; 4],
            &[(0.0, 0.0); 4],
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert_eq!(v.len(), 5, "全 0：中心 + 4 角顶点");
        assert_eq!(idx.len(), 12, "4 三角形 × 3 索引");
    }

    #[test]
    fn rounded_rect_vertex_count_scales_with_radius() {
        let (v, _uvs, _col, _idx) = rounded_rect(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            },
            [1.0; 4],
            &[(8.0, 8.0); 4],
            [0.0, 0.0],
            [1.0, 1.0],
        );
        let segments = (v.len() - 1) / 4 - 1;
        let half_angle = std::f32::consts::FRAC_PI_4 / segments as f32;
        assert!(8.0 * (1.0 - half_angle.cos()) <= 0.08);
        assert!(arc_segments(80.0) > segments as u32);
    }

    #[test]
    fn rounded_rect_clamps_oversized_radius() {
        let (v, _uvs, _col, _idx) = rounded_rect(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 60.0,
                h: 40.0,
            },
            [1.0; 4],
            &[(40.0, 40.0); 4],
            [0.0, 0.0],
            [1.0, 1.0],
        );
        let xs: Vec<f32> = v.iter().map(|p| p[0]).collect();
        let min_x = xs.iter().cloned().fold(f32::INFINITY, f32::min);
        assert!(
            (min_x - 0.0).abs() < 1e-3,
            "钳制后最左顶点贴 rect.x=0，得 {}",
            min_x
        );
        let max_x = xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            (max_x - 60.0).abs() < 1e-3,
            "最右顶点贴 rect.x+w=60，得 {}",
            max_x
        );
    }

    #[test]
    fn rounded_rect_ellipse_radii() {
        let (v, _uvs, _col, _idx) = rounded_rect(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            },
            [1.0; 4],
            &[(20.0, 10.0); 4],
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert!(
            (v[1][0] - 0.0).abs() < 1e-3,
            "TL 首弧点 x=0，得 {}",
            v[1][0]
        );
        assert!(
            (v[1][1] - 10.0).abs() < 1e-3,
            "TL 首弧点 y=10，得 {}",
            v[1][1]
        );
    }

    #[test]
    fn rounded_rect_uv_linear_mapping() {
        let (_v, uvs, _col, _idx) = rounded_rect(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            },
            [1.0; 4],
            &[(8.0, 8.0); 4],
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert!((uvs[0][0] - 0.5).abs() < 1e-3, "中心 UV.x=0.5");
        assert!((uvs[0][1] - 0.5).abs() < 1e-3, "中心 UV.y=0.5");
    }

    #[test]
    fn rounded_rect_degenerate_rect_falls_back_to_quad() {
        let (v, _uvs, _col, idx) = rounded_rect(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 80.0,
            },
            [1.0; 4],
            &[(8.0, 8.0); 4],
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert_eq!(v.len(), 4, "退化走 quad");
        assert_eq!(idx.len(), 6);
    }

    #[test]
    fn rounded_rect_zero_h_radius_corner_at_rect_vertex() {
        let (v, _, _, _) = rounded_rect(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            },
            [1.0; 4],
            &[(0.0, 8.0), (8.0, 8.0), (0.0, 8.0), (8.0, 8.0)],
            [0.0, 0.0],
            [1.0, 1.0],
        );
        let has = |x: f32, y: f32| {
            v.iter()
                .any(|p| (p[0] - x).abs() < 1e-4 && (p[1] - y).abs() < 1e-4)
        };
        assert!(has(0.0, 0.0), "TL 直角顶点须落矩形角 [0,0]，verts={:?}", v);
        assert!(
            has(80.0, 80.0),
            "BR 直角顶点须落矩形角 [80,80]，verts={:?}",
            v
        );
    }

    #[test]
    fn border_image_uses_separate_source_and_destination_cuts() {
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 160.0,
            h: 90.0,
        };
        let mut slice = crate::style::mapping::parse_slice("24 16 32 16").unwrap();
        let widths = [12., 8., 16., 8.];
        let (v, uv, _, ix) = border_image(&rect, widths, &slice, 96., 96.);
        assert_eq!(v[5], [8., 12.]);
        assert_eq!(uv[5], [16. / 96., 0.75]);
        assert_eq!(ix.len(), 48);
        slice.fill = true;
        assert_eq!(border_image(&rect, widths, &slice, 96., 96.).3.len(), 54);
        let small = Rect { w: 8., ..rect };
        let (v, uv_small, _, _) = border_image(&small, widths, &slice, 96., 96.);
        assert_eq!(v[5], [4., 6.]);
        assert_eq!(uv_small, uv);
        let overlap = crate::style::mapping::parse_slice("100% fill").unwrap();
        assert_eq!(border_image(&rect, widths, &overlap, 96., 96.).3.len(), 24);
    }

    #[test]
    fn corner_arc_pts_sharp_returns_repeated_corner() {
        let pts = crate::render::mesh::corner_arc_pts([10.0, 20.0], 0.0, 5.0, [0.0, 0.0], 0.0, 3);
        assert_eq!(pts.len(), 4, "seg+1 个点");
        assert!(pts.iter().all(|&p| p == [10.0, 20.0]), "全落 corner");
    }

    #[test]
    fn corner_arc_pts_round_arc_endpoints() {
        let pts = crate::render::mesh::corner_arc_pts([0.0, 0.0], 10.0, 10.0, [0.0, 0.0], 0.0, 2);
        assert_eq!(pts.len(), 3);
        assert!(
            (pts[0][0] - 10.0).abs() < 1e-4 && pts[0][1].abs() < 1e-4,
            "起点 (rx,0)"
        );
        assert!((pts[2][1] - 10.0).abs() < 1e-4, "末点 y=ry");
    }

    #[test]
    fn radius_scale_clamps_oversized() {
        let s = crate::render::mesh::radius_scale(
            &[(60.0, 60.0), (60.0, 60.0), (0.0, 0.0), (0.0, 0.0)],
            100.0,
            100.0,
        );
        assert!(
            (s - 0.8333).abs() < 1e-3,
            "scale = 100/120 ≈ 0.8333, got {}",
            s
        );
    }
}
