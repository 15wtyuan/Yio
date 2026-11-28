//! 2D 仿射矩阵由布局、绘制和命中测试共用。

use serde::{Deserialize, Serialize};

/// 参数顺序为 a、b、c、d、tx、ty。点变换为 (a·x + c·y + tx, b·x + d·y + ty)。
pub type Affine2 = [f32; 6];

pub const IDENTITY: Affine2 = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub fn from_translate(tx: f32, ty: f32) -> Affine2 {
    [1.0, 0.0, 0.0, 1.0, tx, ty]
}

pub fn from_scale(sx: f32, sy: f32) -> Affine2 {
    [sx, 0.0, 0.0, sy, 0.0, 0.0]
}

pub fn from_rotate(rad: f32) -> Affine2 {
    let (s, c) = rad.sin_cos();
    [c, s, -s, c, 0.0, 0.0]
}

pub fn from_trs(tx: f32, ty: f32, sx: f32, sy: f32, rot: f32) -> Affine2 {
    let (s, c) = rot.sin_cos();
    [c * sx, s * sx, -s * sy, c * sy, tx, ty]
}

/// 返回 tx、ty、sx、sy 和弧度旋转角。镜像用负 sy 表示。x 轴退化时保留平移，缩放与旋转归零。
pub fn decompose_trs(m: &Affine2) -> [f32; 5] {
    let sx = m[0].hypot(m[1]);
    if sx < 1e-9 {
        return [m[4], m[5], 0.0, 0.0, 0.0];
    }
    let rot = m[1].atan2(m[0]);
    let det = m[0] * m[3] - m[1] * m[2];
    [m[4], m[5], sx, det / sx, rot]
}

/// 组合矩阵先作用右侧变换，再作用左侧变换。
pub fn mul(self_m: &Affine2, other: &Affine2) -> Affine2 {
    let (a1, b1, c1, d1, tx1, ty1) = (
        self_m[0], self_m[1], self_m[2], self_m[3], self_m[4], self_m[5],
    );
    let (a2, b2, c2, d2, tx2, ty2) = (other[0], other[1], other[2], other[3], other[4], other[5]);
    [
        a1 * a2 + c1 * b2,
        b1 * a2 + d1 * b2,
        a1 * c2 + c1 * d2,
        b1 * c2 + d1 * d2,
        a1 * tx2 + c1 * ty2 + tx1,
        b1 * tx2 + d1 * ty2 + ty1,
    ]
}

pub fn apply_point(m: &Affine2, x: f32, y: f32) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

/// 无法求逆时返回单位矩阵。需要区分奇异矩阵时用 try_inverse。
pub fn inverse(m: &Affine2) -> Affine2 {
    try_inverse(m).unwrap_or(IDENTITY)
}

pub(crate) fn try_inverse(m: &Affine2) -> Option<Affine2> {
    let (a, b, c, d, tx, ty) = (m[0], m[1], m[2], m[3], m[4], m[5]);
    let det = a * d - b * c;
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let inv_det = 1.0 / det;
    let inv_a = d * inv_det;
    let inv_b = -b * inv_det;
    let inv_c = -c * inv_det;
    let inv_d = a * inv_det;
    let inv_tx = -(inv_a * tx + inv_c * ty);
    let inv_ty = -(inv_b * tx + inv_d * ty);
    Some([inv_a, inv_b, inv_c, inv_d, inv_tx, inv_ty])
}

pub fn is_identity(m: &Affine2) -> bool {
    m[0] == 1.0 && m[1] == 0.0 && m[2] == 0.0 && m[3] == 1.0 && m[4] == 0.0 && m[5] == 0.0
}

pub fn is_pure_translation(m: &Affine2) -> bool {
    const EPS: f32 = 1e-6;
    (m[0] - 1.0).abs() < EPS && m[1].abs() < EPS && m[2].abs() < EPS && (m[3] - 1.0).abs() < EPS
}

/// 像素与百分比独立插值，到使用处才按节点尺寸换算成像素。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct LenPct {
    pub px: f32,
    pub pct: f32,
}

impl LenPct {
    pub const ZERO: LenPct = LenPct { px: 0.0, pct: 0.0 };

    pub fn resolve(self, base: f32) -> f32 {
        self.px + self.pct / 100.0 * base
    }
}

/// 游戏设置的变换作用于绘制和命中，布局沿用未变换的几何。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeTransform {
    pub translate: [f32; 2],
    pub scale: [f32; 2],
    /// 旋转角以弧度表示。
    pub rotation: f32,
    /// 局部缩放和旋转的支点，单位为设计像素。
    pub origin: [f32; 2],
}

impl Default for NodeTransform {
    fn default() -> Self {
        NodeTransform {
            translate: [0.0, 0.0],
            scale: [1.0, 1.0],
            rotation: 0.0,
            origin: [0.0, 0.0],
        }
    }
}

impl NodeTransform {
    pub fn to_matrix(self) -> Affine2 {
        let t = from_translate(self.translate[0], self.translate[1]);
        let r = from_rotate(self.rotation);
        let s = from_scale(self.scale[0], self.scale[1]);
        let pivot = from_translate(self.origin[0], self.origin[1]);
        let unpin = from_translate(-self.origin[0], -self.origin[1]);
        mul(&t, &mul(&pivot, &mul(&r, &mul(&s, &unpin))))
    }
}

pub trait Affine2Ext {
    fn mul(self, other: Affine2) -> Affine2;
    fn apply_point(self, x: f32, y: f32) -> (f32, f32);
    fn inverse(self) -> Affine2;
    fn is_identity(self) -> bool;
    fn is_pure_translation(self) -> bool;
}
impl Affine2Ext for Affine2 {
    fn mul(self, other: Affine2) -> Affine2 {
        mul(&self, &other)
    }
    fn apply_point(self, x: f32, y: f32) -> (f32, f32) {
        apply_point(&self, x, y)
    }
    fn inverse(self) -> Affine2 {
        inverse(&self)
    }
    fn is_identity(self) -> bool {
        is_identity(&self)
    }
    fn is_pure_translation(self) -> bool {
        is_pure_translation(&self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FRAC_45: f32 = std::f32::consts::FRAC_PI_4;

    #[test]
    fn identity_is_pure_translation_and_identity() {
        assert!(IDENTITY.is_identity());
        assert!(IDENTITY.is_pure_translation());
    }

    #[test]
    fn translate_apply_point() {
        let t = from_translate(10.0, 20.0);
        let (x, y) = t.apply_point(1.0, 2.0);
        assert_eq!((x, y), (11.0, 22.0));
        assert!(t.is_pure_translation());
    }

    #[test]
    fn rotate_45_applies_correctly() {
        let r = from_rotate(FRAC_45);
        let (x, y) = r.apply_point(1.0, 0.0);
        assert!((x - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert!((y - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert!(!r.is_pure_translation(), "rotate 非纯平移");
    }

    #[test]
    fn scale_non_uniform_is_not_pure_translation() {
        let s = from_scale(2.0, 1.0);
        assert!(!s.is_pure_translation());
    }

    #[test]
    fn mul_compose_translate_then_rotate() {
        let m = from_translate(10.0, 0.0).mul(from_rotate(FRAC_45));
        let (x, y) = m.apply_point(1.0, 0.0);
        assert!((x - (10.0 + std::f32::consts::FRAC_1_SQRT_2)).abs() < 1e-5);
        assert!((y - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
    }

    #[test]
    fn inverse_roundtrip() {
        let m = from_translate(10.0, 20.0)
            .mul(from_rotate(0.3))
            .mul(from_scale(2.0, 0.5));
        let inv = m.inverse();
        let (x, y) = m.apply_point(3.0, 4.0);
        let (bx, by) = inv.apply_point(x, y);
        assert!((bx - 3.0).abs() < 1e-4);
        assert!((by - 4.0).abs() < 1e-4);
    }

    #[test]
    fn inverse_of_skew_composite_exists() {
        let skew = from_scale(2.0, 1.0).mul(from_rotate(FRAC_45));
        let (x, y) = skew.apply_point(1.0, 1.0);
        let inv = skew.inverse();
        let (bx, by) = inv.apply_point(x, y);
        assert!(
            (bx - 1.0).abs() < 1e-4 && (by - 1.0).abs() < 1e-4,
            "剪切矩阵可逆"
        );
    }

    #[test]
    fn inverse_of_singular_matrix_is_finite() {
        let m = from_scale(0.0, 0.0);
        let inv = inverse(&m);
        assert!(
            inv.iter().all(|&v| v.is_finite()),
            "奇异矩阵逆须有限（降级 IDENTITY），got {inv:?}"
        );
        assert_eq!(inv, IDENTITY, "奇异矩阵逆降级为 IDENTITY");
    }

    #[test]
    fn trs_decompose_roundtrip() {
        let m = from_trs(30.0, -5.0, 2.0, 0.5, 0.7);
        let [tx, ty, sx, sy, rot] = decompose_trs(&m);
        assert!((tx - 30.0).abs() < 1e-5, "tx {tx}");
        assert!((ty + 5.0).abs() < 1e-5, "ty {ty}");
        assert!((sx - 2.0).abs() < 1e-5, "sx {sx}");
        assert!((sy - 0.5).abs() < 1e-5, "sy {sy}");
        assert!((rot - 0.7).abs() < 1e-5, "rot {rot}");
    }

    #[test]
    fn trs_from_equals_matrix_mul_compose() {
        let direct = from_trs(3.0, 4.0, 2.0, 0.5, 0.9);
        let via_mul = from_translate(3.0, 4.0)
            .mul(from_rotate(0.9))
            .mul(from_scale(2.0, 0.5));
        assert_eq!(direct, via_mul);
    }

    #[test]
    fn trs_decompose_reflection_via_negative_sy() {
        let m = from_scale(-1.0, 1.0);
        let [tx, ty, sx, sy, rot] = decompose_trs(&m);
        assert!(tx.abs() < 1e-6 && ty.abs() < 1e-6);
        assert!(
            (sx - 1.0).abs() < 1e-5 && (sy + 1.0).abs() < 1e-5,
            "sx {sx} sy {sy}"
        );
        assert!((rot - std::f32::consts::PI).abs() < 1e-5, "rot {rot}");
        // f32 sin/cos(π) 残差 ~1e-7：逐分量 epsilon 比较而非整矩阵 ==。
        let back = from_trs(tx, ty, sx, sy, rot);
        assert!(
            m.iter().zip(back.iter()).all(|(x, y)| (x - y).abs() < 1e-5),
            "往返复原镜像矩阵: {m:?} vs {back:?}"
        );
    }

    #[test]
    fn trs_decompose_collapsed_x_axis_is_finite() {
        let m = from_scale(0.0, 2.0);
        let t = decompose_trs(&m);
        assert!(t.iter().all(|v| v.is_finite()), "全有限，got {t:?}");
        assert_eq!(t[2], 0.0, "sx 归零");
    }

    #[test]
    fn node_transform_default_is_identity() {
        let t = super::NodeTransform::default();
        assert_eq!(
            t.to_matrix(),
            IDENTITY,
            "default NodeTransform == identity matrix"
        );
        assert_eq!(t.scale, [1.0, 1.0]);
    }

    #[test]
    fn node_transform_translate_to_matrix() {
        let t = super::NodeTransform {
            translate: [50.0, 0.0],
            ..Default::default()
        };
        assert!(t.to_matrix().is_pure_translation());
        let (x, y) = t.to_matrix().apply_point(0.0, 0.0);
        assert!((x - 50.0).abs() < 1e-5 && y.abs() < 1e-5);
    }

    #[test]
    fn node_transform_trs_compose() {
        let t = super::NodeTransform {
            translate: [10.0, 0.0],
            scale: [2.0, 1.0],
            rotation: std::f32::consts::FRAC_PI_4,
            origin: [0.0, 0.0],
        };
        let (x, y) = t.to_matrix().apply_point(1.0, 0.0);
        let r2 = std::f32::consts::FRAC_1_SQRT_2 * 2.0;
        assert!((x - (10.0 + r2)).abs() < 1e-5 && (y - r2).abs() < 1e-5);
    }

    #[test]
    fn node_transform_origin_is_rotation_pivot() {
        let t = super::NodeTransform {
            scale: [2.0, 2.0],
            origin: [5.0, 0.0],
            ..Default::default()
        };
        let m = t.to_matrix();
        let (x, y) = m.apply_point(5.0, 0.0);
        assert!((x - 5.0).abs() < 1e-5 && y.abs() < 1e-5, "origin 点不动");
        let (x2, y2) = m.apply_point(6.0, 0.0);
        assert!(
            (x2 - 7.0).abs() < 1e-5 && y2.abs() < 1e-5,
            "origin 右侧点被 origin-relative scale"
        );
    }

    #[test]
    fn node_transform_origin_zero_is_noop_vs_no_origin() {
        let with_origin = super::NodeTransform {
            translate: [10.0, 0.0],
            scale: [2.0, 1.0],
            rotation: std::f32::consts::FRAC_PI_4,
            origin: [0.0, 0.0],
        };
        let pure = from_translate(10.0, 0.0)
            .mul(from_rotate(std::f32::consts::FRAC_PI_4))
            .mul(from_scale(2.0, 1.0));
        assert_eq!(with_origin.to_matrix(), pure, "origin=[0,0] == 纯 TRS");
    }
}
