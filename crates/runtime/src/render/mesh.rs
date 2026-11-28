//! 生成矩形、圆角与切片网格。坐标原点在左上角。

use crate::scene::node::Rect;

pub(super) type Mesh = (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>);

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

/// 切片宽度以源图像素表示。空间不足时按两侧比例压缩角区，并同步调整 UV。
#[allow(clippy::type_complexity)]
pub fn nine_slice(
    rect: &Rect,
    color: [f32; 4],
    slice: &crate::style::resolved::SliceInsets,
    src_w: f32,
    src_h: f32,
    uv_min: [f32; 2],
    uv_max: [f32; 2],
) -> (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>) {
    let (w, h) = (rect.w, rect.h);
    if w <= 0.0 || h <= 0.0 {
        return quad(rect, color, uv_min, uv_max);
    }
    let proposed_left = slice.left;
    let proposed_right = w - slice.right;
    let (grid_x, clamp_x) = if proposed_left <= proposed_right {
        // 切片线对齐像素以免产生接缝。
        let left_line = (rect.x + slice.left).round();
        let right_line = (rect.x + w - slice.right).round();
        let gx = [rect.x, left_line, right_line, rect.x + w];
        let cx = (slice.left, slice.right);
        (gx, cx)
    } else {
        let total_x = (slice.left + slice.right).max(1e-6);
        let split_left = slice.left / total_x * w;
        let split_x = rect.x + split_left;
        let gx = [rect.x, split_x.round(), split_x.round(), rect.x + w];
        let cleft = split_left;
        let cright = w - split_left;
        (gx, (cleft, cright))
    };
    let proposed_top = slice.top;
    let proposed_bottom = h - slice.bottom;
    let (grid_y, clamp_y) = if proposed_top <= proposed_bottom {
        let top_line = (rect.y + slice.top).round();
        let bottom_line = (rect.y + h - slice.bottom).round();
        let gy = [rect.y, top_line, bottom_line, rect.y + h];
        let cy = (slice.top, slice.bottom);
        (gy, cy)
    } else {
        let total_y = (slice.top + slice.bottom).max(1e-6);
        let split_top = slice.top / total_y * h;
        let split_y = rect.y + split_top;
        let gy = [rect.y, split_y.round(), split_y.round(), rect.y + h];
        let ctop = split_top;
        let cbottom = h - split_top;
        (gy, (ctop, cbottom))
    };
    let (umin, vmin) = (uv_min[0], uv_min[1]);
    let (umax, vmax) = (uv_max[0], uv_max[1]);
    let (clamped_left, clamped_right) = clamp_x;
    let (clamped_top, clamped_bottom) = clamp_y;
    let sx = (umax - umin) / src_w.max(1e-6);
    let sy = (vmax - vmin) / src_h.max(1e-6);
    let tex_x = [
        umin,
        umin + clamped_left * sx,
        umin + (src_w - clamped_right) * sx,
        umax,
    ];
    let tex_y = [
        vmin,
        vmin + clamped_top * sy,
        vmin + (src_h - clamped_bottom) * sy,
        vmax,
    ];

    let mut verts: Vec<[f32; 2]> = Vec::with_capacity(16);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(16);
    for r in 0..4 {
        for c in 0..4 {
            verts.push([grid_x[c], grid_y[r]]);
            uvs.push([tex_x[c], tex_y[r]]);
        }
    }
    let colors = vec![color; 16];
    // 九宫格索引布局源于 FairyGUI 的 Image.SliceFill。
    let indices: Vec<u32> = vec![
        4, 0, 1, 1, 5, 4, // 左上角
        5, 1, 2, 2, 6, 5, // 上边
        6, 2, 3, 3, 7, 6, // 右上角
        8, 4, 5, 5, 9, 8, // 左边
        9, 5, 6, 6, 10, 9, 10, 6, 7, 7, 11, 10, 12, 8, 9, 9, 13, 12, // 中/右/左下
        13, 9, 10, 10, 14, 13, 14, 10, 11, 11, 15, 14, // 下边、右下角
    ];
    (verts, uvs, colors, indices)
}

/// 以四分之一椭圆裁出九宫格的四个角。角区保持源图比例，边与中心按切片线拉伸。
#[allow(clippy::type_complexity)]
pub fn nine_slice_rounded(
    rect: &Rect,
    color: [f32; 4],
    slice: &crate::style::resolved::SliceInsets,
    radii: &[(f32, f32); 4],
    src_w: f32,
    src_h: f32,
    uv_min: [f32; 2],
    uv_max: [f32; 2],
) -> (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<u32>) {
    let (w, h) = (rect.w, rect.h);
    if w <= 0.0 || h <= 0.0 {
        return quad(rect, color, uv_min, uv_max);
    }
    let all_zero = radii.iter().all(|&(rx, ry)| rx <= 0.0 || ry <= 0.0);
    if all_zero {
        return nine_slice(rect, color, slice, src_w, src_h, uv_min, uv_max);
    }

    let sl_l = slice.left.min(w * 0.5);
    let sl_r = slice.right.min(w * 0.5);
    let sl_t = slice.top.min(h * 0.5);
    let sl_b = slice.bottom.min(h * 0.5);
    let cx_l = rect.x + sl_l;
    let cx_r = (rect.x + w - sl_r).max(cx_l);
    let cy_t = rect.y + sl_t;
    let cy_b = (rect.y + h - sl_b).max(cy_t);

    let (umin, vmin) = (uv_min[0], uv_min[1]);
    let (umax, vmax) = (uv_max[0], uv_max[1]);
    let sxf = (umax - umin) / src_w.max(1e-6);
    let syf = (vmax - vmin) / src_h.max(1e-6);
    let tx_l = umin + slice.left * sxf;
    let tx_r = umin + (src_w - slice.right) * sxf;
    let ty_t = vmin + slice.top * syf;
    let ty_b = vmin + (src_h - slice.bottom) * syf;

    // 弧必须落在各自的角区内。
    let tl_r = (radii[0].0.min(sl_l).max(0.0), radii[0].1.min(sl_t).max(0.0));
    let tr_r = (radii[1].0.min(sl_r).max(0.0), radii[1].1.min(sl_t).max(0.0));
    let br_r = (radii[2].0.min(sl_r).max(0.0), radii[2].1.min(sl_b).max(0.0));
    let bl_r = (radii[3].0.min(sl_l).max(0.0), radii[3].1.min(sl_b).max(0.0));

    let mut verts: Vec<[f32; 2]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    // 按三段分别映射 UV，角区保持源图的像素比例。
    let mid_span_x = (w - sl_l - sl_r).max(1e-6);
    let mid_span_y = (h - sl_t - sl_b).max(1e-6);
    let u_of = |px: f32| -> f32 {
        let lx = px - rect.x;
        if lx <= sl_l {
            umin + lx * sxf
        } else if lx >= w - sl_r {
            umax - (w - lx) * sxf
        } else {
            tx_l + (lx - sl_l) / mid_span_x * (tx_r - tx_l)
        }
    };
    let v_of = |py: f32| -> f32 {
        let ly = py - rect.y;
        if ly <= sl_t {
            vmin + ly * syf
        } else if ly >= h - sl_b {
            vmax - (h - ly) * syf
        } else {
            ty_t + (ly - sl_t) / mid_span_y * (ty_b - ty_t)
        }
    };
    let push_rect_uv = |vs: &mut Vec<[f32; 2]>,
                        us: &mut Vec<[f32; 2]>,
                        cs: &mut Vec<[f32; 4]>,
                        px: f32,
                        py: f32| {
        vs.push([px, py]);
        us.push([u_of(px), v_of(py)]);
        cs.push(color);
    };
    let push_quad_uv = |vs: &mut Vec<[f32; 2]>,
                        us: &mut Vec<[f32; 2]>,
                        cs: &mut Vec<[f32; 4]>,
                        ix: &mut Vec<u32>,
                        x0: f32,
                        x1: f32,
                        y0: f32,
                        y1: f32,
                        u0: f32,
                        u1: f32,
                        v0: f32,
                        v1: f32| {
        let base = vs.len() as u32;
        vs.push([x0, y0]);
        us.push([u0, v0]);
        cs.push(color);
        vs.push([x1, y0]);
        us.push([u1, v0]);
        cs.push(color);
        vs.push([x1, y1]);
        us.push([u1, v1]);
        cs.push(color);
        vs.push([x0, y1]);
        us.push([u0, v1]);
        cs.push(color);
        ix.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };

    let corner_quad = |vs: &mut Vec<[f32; 2]>,
                       us: &mut Vec<[f32; 2]>,
                       cs: &mut Vec<[f32; 4]>,
                       ix: &mut Vec<u32>,
                       x0: f32,
                       x1: f32,
                       y0: f32,
                       y1: f32| {
        push_quad_uv(
            vs,
            us,
            cs,
            ix,
            x0,
            x1,
            y0,
            y1,
            u_of(x0),
            u_of(x1),
            v_of(y0),
            v_of(y1),
        );
    };

    let arc_corners: [(f32, f32, [f32; 2], f32); 4] = [
        (
            tl_r.0,
            tl_r.1,
            [rect.x + tl_r.0, rect.y + tl_r.1],
            std::f32::consts::PI,
        ),
        (
            tr_r.0,
            tr_r.1,
            [rect.x + w - tr_r.0, rect.y + tr_r.1],
            -std::f32::consts::FRAC_PI_2,
        ),
        (
            br_r.0,
            br_r.1,
            [rect.x + w - br_r.0, rect.y + h - br_r.1],
            0.0,
        ),
        (
            bl_r.0,
            bl_r.1,
            [rect.x + bl_r.0, rect.y + h - bl_r.1],
            std::f32::consts::FRAC_PI_2,
        ),
    ];
    for (rx, ry, center, start) in arc_corners {
        if rx <= 0.0 || ry <= 0.0 {
            continue;
        }
        let fan_base = verts.len() as u32;
        push_rect_uv(&mut verts, &mut uvs, &mut colors, center[0], center[1]);
        let sides = arc_segments(rx.max(ry));
        let delta = std::f32::consts::FRAC_PI_2 / sides as f32;
        for j in 0..=sides {
            let a = if j == sides {
                start + std::f32::consts::FRAC_PI_2
            } else {
                start + delta * j as f32
            };
            let px = center[0] + a.cos() * rx;
            let py = center[1] + a.sin() * ry;
            push_rect_uv(&mut verts, &mut uvs, &mut colors, px, py);
        }
        for j in 0..sides {
            indices.extend_from_slice(&[fan_base, fan_base + 1 + j, fan_base + 1 + j + 1]);
        }
    }

    // 弧扇只覆盖圆角内侧。用两个矩形填满圆角和切片线之间的 L 形区域。
    let tl_x0 = rect.x;
    let tl_y0 = rect.y;
    let tl_x1 = cx_l;
    let tl_y1 = cy_t;
    let tr_x0 = cx_r;
    let tr_y0 = rect.y;
    let tr_x1 = rect.x + w;
    let tr_y1 = cy_t;
    let br_x0 = cx_r;
    let br_y0 = cy_b;
    let br_x1 = rect.x + w;
    let br_y1 = rect.y + h;
    let bl_x0 = rect.x;
    let bl_y0 = cy_b;
    let bl_x1 = cx_l;
    let bl_y1 = rect.y + h;

    let emit_corner_l = |vs: &mut Vec<[f32; 2]>,
                         us: &mut Vec<[f32; 2]>,
                         cs: &mut Vec<[f32; 4]>,
                         ix: &mut Vec<u32>,
                         ax0: f32,
                         ay0: f32,
                         ax1: f32,
                         ay1: f32,
                         rx: f32,
                         ry: f32,
                         corner: usize| {
        if ax1 - ax0 <= 1e-6 || ay1 - ay0 <= 1e-6 {
            return;
        }
        let (hx0, hx1, hy0, hy1) = match corner {
            0 => (ax0, ax0 + rx, ay0, ay0 + ry),
            1 => (ax1 - rx, ax1, ay0, ay0 + ry),
            2 => (ax1 - rx, ax1, ay1 - ry, ay1),
            3 => (ax0, ax0 + rx, ay1 - ry, ay1),
            _ => unreachable!(),
        };
        match corner {
            0 => {
                if ax1 - hx1 > 1e-6 {
                    corner_quad(vs, us, cs, ix, hx1, ax1, ay0, ay1);
                }
                if hx1 - ax0 > 1e-6 && ay1 - hy1 > 1e-6 {
                    corner_quad(vs, us, cs, ix, ax0, hx1, hy1, ay1);
                }
            }
            1 => {
                if hx0 - ax0 > 1e-6 {
                    corner_quad(vs, us, cs, ix, ax0, hx0, ay0, ay1);
                }
                if ax1 - hx0 > 1e-6 && ay1 - hy1 > 1e-6 {
                    corner_quad(vs, us, cs, ix, hx0, ax1, hy1, ay1);
                }
            }
            2 => {
                if hx0 - ax0 > 1e-6 {
                    corner_quad(vs, us, cs, ix, ax0, hx0, ay0, ay1);
                }
                if ax1 - hx0 > 1e-6 && hy0 - ay0 > 1e-6 {
                    corner_quad(vs, us, cs, ix, hx0, ax1, ay0, hy0);
                }
            }
            3 => {
                if ax1 - hx1 > 1e-6 {
                    corner_quad(vs, us, cs, ix, hx1, ax1, ay0, ay1);
                }
                if hx1 - ax0 > 1e-6 && hy0 - ay0 > 1e-6 {
                    corner_quad(vs, us, cs, ix, ax0, hx1, ay0, hy0);
                }
            }
            _ => unreachable!(),
        }
    };

    emit_corner_l(
        &mut verts,
        &mut uvs,
        &mut colors,
        &mut indices,
        tl_x0,
        tl_y0,
        tl_x1,
        tl_y1,
        tl_r.0,
        tl_r.1,
        0,
    );
    emit_corner_l(
        &mut verts,
        &mut uvs,
        &mut colors,
        &mut indices,
        tr_x0,
        tr_y0,
        tr_x1,
        tr_y1,
        tr_r.0,
        tr_r.1,
        1,
    );
    emit_corner_l(
        &mut verts,
        &mut uvs,
        &mut colors,
        &mut indices,
        br_x0,
        br_y0,
        br_x1,
        br_y1,
        br_r.0,
        br_r.1,
        2,
    );
    emit_corner_l(
        &mut verts,
        &mut uvs,
        &mut colors,
        &mut indices,
        bl_x0,
        bl_y0,
        bl_x1,
        bl_y1,
        bl_r.0,
        bl_r.1,
        3,
    );

    if cx_r - cx_l > 1e-6 {
        if cy_t - rect.y > 1e-6 {
            push_quad_uv(
                &mut verts,
                &mut uvs,
                &mut colors,
                &mut indices,
                cx_l,
                cx_r,
                rect.y,
                cy_t,
                tx_l,
                tx_r,
                vmin,
                ty_t,
            );
        }
        if (rect.y + h) - cy_b > 1e-6 {
            push_quad_uv(
                &mut verts,
                &mut uvs,
                &mut colors,
                &mut indices,
                cx_l,
                cx_r,
                cy_b,
                rect.y + h,
                tx_l,
                tx_r,
                ty_b,
                vmax,
            );
        }
        if cy_b - cy_t > 1e-6 {
            push_quad_uv(
                &mut verts,
                &mut uvs,
                &mut colors,
                &mut indices,
                cx_l,
                cx_r,
                cy_t,
                cy_b,
                tx_l,
                tx_r,
                ty_t,
                ty_b,
            );
        }
    }
    if cy_b - cy_t > 1e-6 {
        if cx_l - rect.x > 1e-6 {
            push_quad_uv(
                &mut verts,
                &mut uvs,
                &mut colors,
                &mut indices,
                rect.x,
                cx_l,
                cy_t,
                cy_b,
                umin,
                tx_l,
                ty_t,
                ty_b,
            );
        }
        if (rect.x + w) - cx_r > 1e-6 {
            push_quad_uv(
                &mut verts,
                &mut uvs,
                &mut colors,
                &mut indices,
                cx_r,
                rect.x + w,
                cy_t,
                cy_b,
                tx_r,
                umax,
                ty_t,
                ty_b,
            );
        }
    }

    (verts, uvs, colors, indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::resolved::SliceInsets;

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
    fn nine_slice_16_verts_9_quads() {
        let (v, _uvs, _col, idx) = nine_slice(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 10.0,
                right: 10.0,
                bottom: 10.0,
                left: 10.0,
            },
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert_eq!(v.len(), 16, "4×4 顶点");
        assert_eq!(idx.len(), 9 * 6, "9 quad × 6 索引 = 54");
    }

    #[test]
    fn nine_slice_corner_verts_at_slice_lines() {
        let (v, _, _, _) = nine_slice(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 10.0,
                right: 10.0,
                bottom: 10.0,
                left: 10.0,
            },
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert_eq!(v[0], [0.0, 0.0]);
        assert_eq!(v[1], [10.0, 0.0]);
        assert_eq!(v[2], [90.0, 0.0]);
        assert_eq!(v[3], [100.0, 0.0]);
        assert_eq!(v[4], [0.0, 10.0]);
    }

    #[test]
    fn nine_slice_clamps_when_rect_smaller_than_source() {
        let (v, _, _, _) = nine_slice(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 10.0,
                right: 10.0,
                bottom: 10.0,
                left: 10.0,
            },
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        let xs: Vec<f32> = (0..4).map(|c| v[c][0]).collect();
        assert!(
            xs[1] <= xs[2] + 1e-3,
            "左切片线 <= 右切片线（clamp 防越界），xs={:?}",
            xs
        );
    }

    #[test]
    fn nine_slice_uv_proportional_to_slice() {
        let (_, uvs, _, _) = nine_slice(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 10.0,
                right: 10.0,
                bottom: 10.0,
                left: 10.0,
            },
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert!((uvs[1][0] - 0.1).abs() < 1e-4, "左切片 UV=0.1");
        assert!((uvs[2][0] - 0.9).abs() < 1e-4, "右切片 UV=0.9");
    }

    #[test]
    fn nine_slice_rounded_produces_mesh() {
        let (v, _uvs, _col, idx) = nine_slice_rounded(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 20.0,
                right: 20.0,
                bottom: 20.0,
                left: 20.0,
            },
            &[(10.0, 10.0); 4],
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert!(v.len() > 16, "圆角四角扇形顶点数 > 16 方角，得 {}", v.len());
        assert!(idx.len() > 54, "圆角共存索引数 > 54，得 {}", idx.len());
    }

    #[test]
    fn nine_slice_rounded_corner_uv_in_source_corner_region() {
        let (_v, uvs, _col, _idx) = nine_slice_rounded(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 20.0,
                right: 20.0,
                bottom: 20.0,
                left: 20.0,
            },
            &[(10.0, 10.0); 4],
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        let tl_uvs: Vec<[f32; 2]> = uvs
            .iter()
            .cloned()
            .filter(|uv| uv[0] <= 0.21 && uv[1] <= 0.21)
            .collect();
        assert!(!tl_uvs.is_empty(), "左上角区有顶点");
        let has_origin = tl_uvs
            .iter()
            .any(|uv| uv[0].abs() < 1e-3 && uv[1].abs() < 1e-3);
        assert!(!has_origin, "左上角不应有 (0,0) UV 外角顶点");
        let has_arc_center = tl_uvs
            .iter()
            .any(|uv| (uv[0] - 0.1).abs() < 1e-3 && (uv[1] - 0.1).abs() < 1e-3);
        assert!(has_arc_center, "左上角弧扇中心 UV=(0.1,0.1) 存在");
    }

    #[test]
    fn nine_slice_rounded_arc_cutout_geometric() {
        let (verts, _uvs, _col, idx) = nine_slice_rounded(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 20.0,
                right: 20.0,
                bottom: 20.0,
                left: 20.0,
            },
            &[(10.0, 10.0); 4],
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        let tris: Vec<([f32; 2], [f32; 2], [f32; 2])> = idx
            .chunks(3)
            .filter_map(|c| {
                if c.len() == 3 {
                    Some((
                        verts[c[0] as usize],
                        verts[c[1] as usize],
                        verts[c[2] as usize],
                    ))
                } else {
                    None
                }
            })
            .collect();
        assert!(!tris.is_empty(), "mesh 有三角形");

        let point_in_tri = |p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]| -> bool {
            let d1 = (p[0] - b[0]) * (a[1] - b[1]) - (a[0] - b[0]) * (p[1] - b[1]);
            let d2 = (p[0] - c[0]) * (b[1] - c[1]) - (b[0] - c[0]) * (p[1] - c[1]);
            let d3 = (p[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (p[1] - a[1]);
            let neg = (d1 < -1e-4) || (d2 < -1e-4) || (d3 < -1e-4);
            let pos = (d1 > 1e-4) || (d2 > 1e-4) || (d3 > 1e-4);
            !(neg && pos)
        };
        let covered = |px: f32, py: f32| -> bool {
            tris.iter()
                .any(|&(a, b, c)| point_in_tri([px, py], a, b, c))
        };

        assert!(covered(50.0, 50.0), "中心 (50,50) 被覆盖");
        assert!(covered(50.0, 5.0), "上边中点 (50,5) 被覆盖");
        assert!(covered(15.0, 5.0), "角区 L 形点 (15,5) 被覆盖");
        assert!(
            !covered(2.0, 2.0),
            "圆弧外角点 (2,2) 不被覆盖（几何圆角镂空）"
        );
        assert!(covered(5.0, 5.0), "圆弧内点 (5,5) 被覆盖（弧扇内）");
    }

    #[test]
    fn nine_slice_rounded_zero_radius_falls_back_to_nine_slice() {
        let (v, _, _, idx) = nine_slice_rounded(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 20.0,
                right: 20.0,
                bottom: 20.0,
                left: 20.0,
            },
            &[(0.0, 0.0); 4],
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert_eq!(v.len(), 16, "radius 0 退化为 nine_slice 16 顶点");
        assert_eq!(idx.len(), 54, "9 quad 索引");
    }

    #[test]
    fn nine_slice_proportional_split_not_50_50() {
        let (v, _, _, _) = nine_slice(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 10.0,
                right: 30.0,
                bottom: 10.0,
                left: 10.0,
            },
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        let xs: Vec<f32> = (0..4).map(|c| v[c][0]).collect();
        assert!(
            (xs[1] - 2.5).abs() <= 0.5,
            "左切片线≈2.5（10:30 比例分，非旧 5），实 xs={:?}",
            xs
        );
        assert!(
            xs[1] <= xs[2] + 1e-3,
            "左切片线 <= 右切片线（clamp 防越界），xs={:?}",
            xs
        );
    }

    #[test]
    fn nine_slice_proportional_split_unequal() {
        let (v, _uvs, _, _) = nine_slice(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 80.0,
                h: 80.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 20.0,
                right: 80.0,
                bottom: 20.0,
                left: 20.0,
            },
            200.0,
            200.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert!(
            (v[1][0] - 16.0).abs() < 0.5,
            "左切片线≈16（非旧 20.min(40)=20），实 {}",
            v[1][0]
        );
        assert!(
            (v[1][0] - v[2][0]).abs() < 0.5,
            "左右切片线约等（重叠比例分致中心折叠）"
        );
    }

    #[test]
    fn nine_slice_uv_syncs_with_clamped_geometry() {
        let (_v, uvs, _, _) = nine_slice(
            &Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 10.0,
                right: 10.0,
                bottom: 10.0,
                left: 10.0,
            },
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert!(
            (uvs[1][0] - 0.05).abs() < 1e-3,
            "clamped UV 左切片 = 0.05（非旧 0.1），实 {}",
            uvs[1][0]
        );
    }

    #[test]
    fn nine_slice_seam_rounded_to_integer() {
        let (v, _, _, _) = nine_slice(
            &Rect {
                x: 10.3,
                y: 10.7,
                w: 50.0,
                h: 50.0,
            },
            [1.0; 4],
            &SliceInsets {
                top: 13.0,
                right: 13.0,
                bottom: 13.0,
                left: 13.0,
            },
            100.0,
            100.0,
            [0.0, 0.0],
            [1.0, 1.0],
        );
        assert!(
            (v[1][0] - 23.0).abs() < 1e-3,
            "左切片线 `round` 后为整数 23（非 23.3），实 {}",
            v[1][0]
        );
        assert!(
            (v[4][1] - 24.0).abs() < 1e-3,
            "顶切片线 `round` 后为整数 24（非 23.7），实 {}",
            v[4][1]
        );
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
