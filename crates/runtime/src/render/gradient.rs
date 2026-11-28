//! 将 CSS 渐变的百分比和方向换算为当前盒子的像素坐标。
//! 分段插值由背景着色器和文字的 CPU 字形角采样共用，两端的公式须一致。

use crate::style::resolved::{GradCoord, Gradient, RadialExtent};

/// 背景着色器和文字顶点采样共享的渐变参数。
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize)]
pub struct GradientParams {
    /// 0 表示线性渐变，1 表示径向渐变。
    pub kind: u32,
    /// CSS 原始角度，供调试输出使用。
    pub angle_deg: f32,
    /// 屏幕坐标中的单位方向。CSS 的 0° 指向负 Y 轴。
    pub dir: [f32; 2],
    /// 盒角沿渐变轴的最小投影。`inv_span` 是投影跨度的倒数。
    pub t0: f32,
    pub inv_span: f32,
    /// 相对盒左上角的圆心，单位为像素。
    pub center: [f32; 2],
    /// 径向渐变的两个半径，单位为像素。
    pub radii: [f32; 2],
    pub stop_count: u32,
    /// 每个色标依次保存未经预乘的 RGBA 和归一化位置。
    pub stops: [[f32; 5]; 8],
}

impl GradientParams {
    /// 宿主按 52 个小端 f32 读取，其中最后 40 个存放色标。
    pub const SIZE: usize = 208;

    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut buf = [0u8; Self::SIZE];
        let mut o = 0usize;
        macro_rules! wf {
            ($v:expr) => {
                buf[o..o + 4].copy_from_slice(&($v).to_le_bytes());
                o += 4;
            };
        }
        // 宿主以浮点数读取类型和色标数，因此这里也按数值转换成 f32。
        wf!(self.kind as f32);
        wf!(self.angle_deg);
        wf!(self.dir[0]);
        wf!(self.dir[1]);
        wf!(self.t0);
        wf!(self.inv_span);
        wf!(self.center[0]);
        wf!(self.center[1]);
        wf!(self.radii[0]);
        wf!(self.radii[1]);
        wf!(self.stop_count as f32);
        wf!(0f32); // 保留字段
        for s in &self.stops {
            for &v in s {
                wf!(v);
            }
        }
        debug_assert_eq!(o, Self::SIZE, "GradientParams 字段顺序/数量与 SIZE 不符");
        buf
    }

    pub fn from_bytes(buf: &[u8]) -> Self {
        assert_eq!(buf.len(), Self::SIZE, "grad_params 列定长 208B");
        let rf = |o: usize| f32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
        let mut stops = [[0f32; 5]; 8];
        for (i, s) in stops.iter_mut().enumerate() {
            let base = 48 + i * 20;
            *s = [
                rf(base),
                rf(base + 4),
                rf(base + 8),
                rf(base + 12),
                rf(base + 16),
            ];
        }
        Self {
            kind: rf(0) as u32,
            angle_deg: rf(4),
            dir: [rf(8), rf(12)],
            t0: rf(16),
            inv_span: rf(20),
            center: [rf(24), rf(28)],
            radii: [rf(32), rf(36)],
            stop_count: rf(40) as u32,
            stops,
        }
    }
}

/// 将渐变的位置和半径换算为相对于当前盒子的像素。
pub fn resolve_gradient(g: &Gradient, w: f32, h: f32) -> GradientParams {
    let mut p = GradientParams::default();
    let stops_src = g.stops();
    p.stop_count = stops_src.len() as u32;
    for (i, s) in stops_src.iter().enumerate().take(8) {
        p.stops[i] = [s.color[0], s.color[1], s.color[2], s.color[3], s.pos];
    }
    match g {
        Gradient::Linear { angle_deg, .. } => {
            p.kind = 0;
            p.angle_deg = *angle_deg;
            let rad = angle_deg.to_radians();
            p.dir = [rad.sin(), -rad.cos()];
            let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
            let mut tmin = f32::MAX;
            let mut tmax = f32::MIN;
            for c in &corners {
                let t = c[0] * p.dir[0] + c[1] * p.dir[1];
                tmin = tmin.min(t);
                tmax = tmax.max(t);
            }
            p.t0 = tmin;
            p.inv_span = 1.0 / (tmax - tmin).max(1e-6);
        }
        Gradient::Radial {
            extent,
            shape,
            center,
            ..
        } => {
            p.kind = 1;
            let resolve_c = |c: &GradCoord, side: f32| match *c {
                GradCoord::Pct(v) => v * side,
                GradCoord::Px(v) => v,
            };
            let (cx, cy) = (resolve_c(&center[0], w), resolve_c(&center[1], h));
            p.center = [cx, cy];
            let side = |far: bool, side: f32, c: f32| {
                let d1 = c.abs();
                let d2 = (side - c).abs();
                if far {
                    d1.max(d2)
                } else {
                    d1.min(d2)
                }
            };
            let is_circle = *shape == crate::style::resolved::RadialShape::Circle;
            let (mut rx, mut ry) = match *extent {
                RadialExtent::ClosestSide => {
                    let (sx, sy) = (side(false, w, cx), side(false, h, cy));
                    if is_circle {
                        let r = sx.min(sy);
                        (r, r)
                    } else {
                        (sx, sy)
                    }
                }
                RadialExtent::FarthestSide => {
                    let (sx, sy) = (side(true, w, cx), side(true, h, cy));
                    if is_circle {
                        let r = sx.max(sy);
                        (r, r)
                    } else {
                        (sx, sy)
                    }
                }
                RadialExtent::ClosestCorner | RadialExtent::FarthestCorner => {
                    let far = matches!(*extent, RadialExtent::FarthestCorner);
                    let (sx, sy) = (side(far, w, cx), side(far, h, cy));
                    let mut best_d = if far { f32::MIN } else { f32::MAX };
                    for corner in [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]] {
                        let d = ((corner[0] - cx).powi(2) + (corner[1] - cy).powi(2)).sqrt();
                        if (far && d > best_d) || (!far && d < best_d) {
                            best_d = d;
                        }
                    }
                    if is_circle {
                        (best_d, best_d)
                    } else {
                        // 将两条半轴同时放大 √2，选定的角点恰好落在椭圆上。
                        (sx * std::f32::consts::SQRT_2, sy * std::f32::consts::SQRT_2)
                    }
                }
                RadialExtent::Explicit(a, b) => {
                    let r1 = a.unwrap_or(0.0);
                    match b {
                        Some(r2) => (r1, r2),
                        None => (r1, r1),
                    }
                }
            };
            rx = rx.max(1e-4);
            ry = ry.max(1e-4);
            p.radii = [rx, ry];
        }
    }
    p
}

/// 在盒内的像素坐标上取样，返回未经预乘的 RGBA。
pub fn sample_gradient(p: &GradientParams, x: f32, y: f32) -> [f32; 4] {
    let t = match p.kind {
        1 => {
            let (dx, dy) = (x - p.center[0], y - p.center[1]);
            ((dx / p.radii[0]).powi(2) + (dy / p.radii[1]).powi(2)).sqrt()
        }
        _ => ((x * p.dir[0] + y * p.dir[1]) - p.t0) * p.inv_span,
    }
    .clamp(0.0, 1.0);
    let n = (p.stop_count.clamp(1, 8)) as usize;
    let stops = &p.stops[..n];
    if t <= stops[0][4] || n == 1 {
        return [stops[0][0], stops[0][1], stops[0][2], stops[0][3]];
    }
    if t >= stops[n - 1][4] {
        let s = stops[n - 1];
        return [s[0], s[1], s[2], s[3]];
    }
    for w in stops.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t >= a[4] && t <= b[4] {
            let span = (b[4] - a[4]).max(1e-6);
            let f = ((t - a[4]) / span).clamp(0.0, 1.0);
            // 透明色需要在预乘空间中插值，避免过渡到透明时串色。
            let pa = [a[0] * a[3], a[1] * a[3], a[2] * a[3], a[3]];
            let pb = [b[0] * b[3], b[1] * b[3], b[2] * b[3], b[3]];
            let m = [
                pa[0] + (pb[0] - pa[0]) * f,
                pa[1] + (pb[1] - pa[1]) * f,
                pa[2] + (pb[2] - pa[2]) * f,
                pa[3] + (pb[3] - pa[3]) * f,
            ];
            if m[3] <= 1e-6 {
                return [0.0, 0.0, 0.0, 0.0];
            }
            return [m[0] / m[3], m[1] / m[3], m[2] / m[3], m[3]];
        }
    }
    [0.0, 0.0, 0.0, 0.0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::resolved::{Gradient, GradientStop, RadialExtent};

    fn lin(angle: f32, stops: Vec<(f32, [f32; 4])>) -> Gradient {
        Gradient::Linear {
            angle_deg: angle,
            stops: stops
                .into_iter()
                .map(|(pos, color)| GradientStop { color, pos })
                .collect(),
        }
    }

    #[test]
    fn linear_to_right_span_is_box_width() {
        let p = resolve_gradient(
            &lin(
                90.0,
                vec![(0.0, [1.0, 0.0, 0.0, 1.0]), (1.0, [0.0, 0.0, 1.0, 1.0])],
            ),
            200.0,
            100.0,
        );
        assert_eq!(p.kind, 0);
        assert!((p.dir[0] - 1.0).abs() < 1e-6 && p.dir[1].abs() < 1e-6);
        assert!(p.t0.abs() < 1e-4);
        assert!((p.inv_span - 1.0 / 200.0).abs() < 1e-6);
    }

    #[test]
    fn linear_45deg_diagonal_span_matches_css() {
        let p = resolve_gradient(
            &lin(45.0, vec![(0.0, [1.0; 4]), (1.0, [0.0; 4])]),
            100.0,
            100.0,
        );
        let half = 100.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert!((p.t0 + half).abs() < 1e-3, "t0 = -对角半投影, got {}", p.t0);
        assert!((p.inv_span - 1.0 / (2.0 * half)).abs() < 1e-5);
        assert_eq!(sample_gradient(&p, 0.0, 100.0), [1.0; 4], "BL = 起点");
        assert_eq!(sample_gradient(&p, 100.0, 0.0), [0.0; 4], "TR = 终点");
        let mid = sample_gradient(&p, 0.0, 0.0);
        assert!((mid[3] - 0.5).abs() < 1e-4, "TL = 对角中点 α=0.5");
    }

    #[test]
    fn radial_farthest_corner_default() {
        let g = Gradient::Radial {
            extent: RadialExtent::FarthestCorner,
            shape: crate::style::resolved::RadialShape::Ellipse,
            center: [GradCoord::Pct(0.5), GradCoord::Pct(0.5)],
            stops: vec![GradientStop {
                color: [1.0, 0.0, 0.0, 1.0],
                pos: 0.0,
            }],
        };
        let p = resolve_gradient(&g, 100.0, 80.0);
        assert_eq!(p.kind, 1);
        assert!((p.center[0] - 50.0).abs() < 1e-4 && (p.center[1] - 40.0).abs() < 1e-4);
        assert!(
            (p.radii[0] - 50.0 * std::f32::consts::SQRT_2).abs() < 1e-3,
            "rx≈70.71, got {}",
            p.radii[0]
        );
        assert!(
            (p.radii[1] - 40.0 * std::f32::consts::SQRT_2).abs() < 1e-3,
            "ry≈56.57, got {}",
            p.radii[1]
        );
    }

    #[test]
    fn radial_closest_side_offset_center() {
        let g = Gradient::Radial {
            extent: RadialExtent::ClosestSide,
            shape: crate::style::resolved::RadialShape::Ellipse,
            center: [GradCoord::Px(30.0), GradCoord::Px(40.0)],
            stops: vec![GradientStop {
                color: [1.0; 4],
                pos: 0.0,
            }],
        };
        let p = resolve_gradient(&g, 100.0, 100.0);
        assert!((p.radii[0] - 30.0).abs() < 1e-4);
        assert!((p.radii[1] - 40.0).abs() < 1e-4);
    }

    #[test]
    fn radial_circle_keyword_single_radius() {
        let mk = |extent| Gradient::Radial {
            extent,
            shape: crate::style::resolved::RadialShape::Circle,
            center: [GradCoord::Pct(0.5), GradCoord::Pct(0.5)],
            stops: vec![GradientStop {
                color: [1.0; 4],
                pos: 0.0,
            }],
        };
        let p = resolve_gradient(&mk(RadialExtent::ClosestSide), 120.0, 80.0);
        assert!((p.radii[0] - 40.0).abs() < 1e-3 && (p.radii[1] - 40.0).abs() < 1e-3);
        let p = resolve_gradient(&mk(RadialExtent::FarthestSide), 120.0, 80.0);
        assert!((p.radii[0] - 60.0).abs() < 1e-3 && (p.radii[1] - 60.0).abs() < 1e-3);
        let p = resolve_gradient(&mk(RadialExtent::FarthestCorner), 120.0, 80.0);
        assert!((p.radii[0] - 72.111).abs() < 1e-2, "got {}", p.radii[0]);
    }

    #[test]
    fn radial_home_halo_params() {
        let g = Gradient::Radial {
            extent: RadialExtent::Explicit(Some(1100.0), Some(560.0)),
            shape: crate::style::resolved::RadialShape::Ellipse,
            center: [GradCoord::Pct(0.82), GradCoord::Pct(-0.12)],
            stops: vec![
                GradientStop {
                    color: [0.373, 0.706, 0.831, 0.1],
                    pos: 0.0,
                },
                GradientStop {
                    color: [0.0; 4],
                    pos: 0.6,
                },
            ],
        };
        let p = resolve_gradient(&g, 1920.0, 1080.0);
        assert!((p.center[0] - 1574.4).abs() < 0.1);
        assert!((p.center[1] + 129.6).abs() < 0.1);
        assert!((p.radii[0] - 1100.0).abs() < 1e-4 && (p.radii[1] - 560.0).abs() < 1e-4);
        let c = sample_gradient(&p, 1574.4, -129.6);
        assert!((c[3] - 0.1).abs() < 1e-4, "中心 alpha=0.1");
        let far = sample_gradient(&p, 0.0, 1080.0);
        assert_eq!(far, [0.0; 4], "远处 clamp 到 transparent");
    }

    #[test]
    fn sample_premultiplied_no_gray_fringe() {
        let p = resolve_gradient(
            &lin(
                90.0,
                vec![(0.0, [1.0, 0.0, 0.0, 1.0]), (1.0, [0.0, 0.0, 0.0, 0.0])],
            ),
            200.0,
            100.0,
        );
        let mid = sample_gradient(&p, 100.0, 50.0);
        assert!((mid[0] - 1.0).abs() < 1e-4, "rgb 保持纯红, got {mid:?}");
        assert!((mid[3] - 0.5).abs() < 1e-4, "alpha 中点 0.5");
    }

    #[test]
    fn sample_multi_stop_segments() {
        let p = resolve_gradient(
            &lin(
                90.0,
                vec![
                    (0.0, [1.0, 0.0, 0.0, 1.0]),
                    (0.5, [0.0, 1.0, 0.0, 1.0]),
                    (1.0, [0.0, 0.0, 1.0, 1.0]),
                ],
            ),
            100.0,
            100.0,
        );
        let a = sample_gradient(&p, 25.0, 0.0);
        assert!(
            (a[0] - 0.5).abs() < 1e-4 && (a[1] - 0.5).abs() < 1e-4,
            "{a:?}"
        );
        let b = sample_gradient(&p, 75.0, 0.0);
        assert!(
            (b[1] - 0.5).abs() < 1e-4 && (b[2] - 0.5).abs() < 1e-4,
            "{b:?}"
        );
    }

    #[test]
    fn params_bytes_roundtrip() {
        let mut p = resolve_gradient(
            &lin(
                137.0,
                vec![(0.0, [0.1, 0.2, 0.3, 0.4]), (0.7, [0.5, 0.6, 0.7, 0.8])],
            ),
            333.0,
            222.0,
        );
        p.stops[7] = [9.0, 8.0, 7.0, 6.0, 0.99];
        let back = GradientParams::from_bytes(&p.to_bytes());
        assert_eq!(back, p);
        assert_eq!(GradientParams::SIZE, 208);
    }

    #[test]
    fn default_params_zero() {
        assert_eq!(GradientParams::default().to_bytes(), [0u8; 208]);
    }
}
