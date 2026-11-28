//! CSS 滤镜使用行主序 4×5 RGBA 矩阵，末列为颜色偏移。算法源自 FairyGUI ColorFilter。

const LUMA_R: f32 = 0.299;
const LUMA_G: f32 = 0.587;
const LUMA_B: f32 = 0.114;

/// 不改变输入颜色的矩阵。
pub const IDENTITY: [f32; 20] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    0.0,
];

pub fn grayscale() -> [f32; 20] {
    let mut m = IDENTITY;
    m[0] = LUMA_R;
    m[1] = LUMA_G;
    m[2] = LUMA_B;
    m[5] = LUMA_R;
    m[6] = LUMA_G;
    m[7] = LUMA_B;
    m[10] = LUMA_R;
    m[11] = LUMA_G;
    m[12] = LUMA_B;
    m
}

/// W3C sepia 滤镜的全强度矩阵。
pub fn sepia() -> [f32; 20] {
    let mut m = IDENTITY;
    m[0] = 0.393;
    m[1] = 0.769;
    m[2] = 0.189;
    m[5] = 0.349;
    m[6] = 0.686;
    m[7] = 0.168;
    m[10] = 0.272;
    m[11] = 0.534;
    m[12] = 0.131;
    m
}

pub fn brightness(n: f32) -> [f32; 20] {
    let mut m = IDENTITY;
    m[0] = n;
    m[6] = n;
    m[12] = n;
    m
}

pub fn contrast(n: f32) -> [f32; 20] {
    let s = n;
    let o = 128.0 / 255.0 * (1.0 - s);
    let mut m = IDENTITY;
    m[0] = s;
    m[6] = s;
    m[12] = s;
    m[4] = o;
    m[9] = o;
    m[14] = o;
    m
}

pub fn saturate(n: f32) -> [f32; 20] {
    let sat = n;
    let inv = 1.0 - sat;
    let mut m = IDENTITY;
    m[0] = inv * LUMA_R + sat;
    m[1] = inv * LUMA_G;
    m[2] = inv * LUMA_B;
    m[5] = inv * LUMA_R;
    m[6] = inv * LUMA_G + sat;
    m[7] = inv * LUMA_B;
    m[10] = inv * LUMA_R;
    m[11] = inv * LUMA_G;
    m[12] = inv * LUMA_B + sat;
    m
}

pub fn hue_rotate(deg: f32) -> [f32; 20] {
    let v = deg.to_radians();
    let (cos, sin) = (v.cos(), v.sin());
    let mut m = IDENTITY;
    m[0] = LUMA_R + cos * (1.0 - LUMA_R) + sin * (-LUMA_R);
    m[1] = LUMA_G + cos * (-LUMA_G) + sin * (-LUMA_G);
    m[2] = LUMA_B + cos * (-LUMA_B) + sin * (1.0 - LUMA_B);
    m[5] = LUMA_R + cos * (-LUMA_R) + sin * 0.143;
    m[6] = LUMA_G + cos * (1.0 - LUMA_G) + sin * 0.14;
    m[7] = LUMA_B + cos * (-LUMA_B) + sin * (-0.283);
    m[10] = LUMA_R + cos * (-LUMA_R) + sin * (-(1.0 - LUMA_R));
    m[11] = LUMA_G + cos * (-LUMA_G) + sin * LUMA_G;
    m[12] = LUMA_B + cos * (1.0 - LUMA_B) + sin * LUMA_B;
    m
}

pub fn invert() -> [f32; 20] {
    let mut m = IDENTITY;
    m[0] = -1.0;
    m[6] = -1.0;
    m[12] = -1.0;
    m[4] = 1.0;
    m[9] = 1.0;
    m[14] = 1.0;
    m
}

/// 先应用 b，再应用 a。最后一列保存仿射偏移。
pub fn concat(a: &[f32; 20], b: &[f32; 20]) -> [f32; 20] {
    let mut out = [0.0; 20];
    for r in 0..4 {
        for c in 0..5 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[r * 5 + k] * b[k * 5 + c];
            }
            if c == 4 {
                sum += a[r * 5 + 4];
            }
            out[r * 5 + c] = sum;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_unit() {
        let m = IDENTITY;
        assert_eq!(m[0], 1.0);
        assert_eq!(m[6], 1.0);
        assert_eq!(m[12], 1.0);
        assert_eq!(m[18], 1.0);
        assert_eq!(m[1], 0.0);
        assert_eq!(m[4], 0.0);
    }

    #[test]
    fn grayscale_matches_fgui_saturation_neg1() {
        let m = grayscale();
        assert!((m[0] - 0.299).abs() < 1e-4, "grayscale[0]=LUMA_R");
        assert!((m[1] - 0.587).abs() < 1e-4, "grayscale[1]=LUMA_G");
        assert!((m[2] - 0.114).abs() < 1e-4, "grayscale[2]=LUMA_B");
        assert!((m[5] - 0.299).abs() < 1e-4);
        assert!((m[10] - 0.299).abs() < 1e-4);
        assert_eq!(m[18], 1.0);
    }

    #[test]
    fn invert_negates_rgb() {
        let m = invert();
        assert_eq!(m[0], -1.0);
        assert_eq!(m[6], -1.0);
        assert_eq!(m[12], -1.0);
        assert_eq!(m[4], 1.0);
        assert_eq!(m[9], 1.0);
        assert_eq!(m[14], 1.0);
        assert_eq!(m[18], 1.0);
    }

    #[test]
    fn concat_identity_is_noop() {
        let m = grayscale();
        let id = concat(&m, &IDENTITY);
        assert_eq!(id, m, "concat 任意矩阵 × IDENTITY = 原矩阵");
    }

    #[test]
    fn concat_grayscale_twice_equals_once() {
        let once = grayscale();
        let twice = concat(&once, &once);
        for i in 0..20 {
            assert!((twice[i] - once[i]).abs() < 1e-4, "grayscale 幂等 [{}]", i);
        }
    }

    #[test]
    fn brightness_multiplies() {
        let m = brightness(1.2);
        assert!((m[0] - 1.2).abs() < 1e-4, "brightness 对角=1.2");
        assert!((m[6] - 1.2).abs() < 1e-4);
        assert!((m[12] - 1.2).abs() < 1e-4);
        assert!(m[4].abs() < 1e-4, "brightness offset=0");
    }

    #[test]
    fn sepia_matrix_is_not_grayscale() {
        let s = sepia();
        let g = grayscale();
        assert_ne!(s, g, "sepia 不能再退化成 grayscale");
        assert!((s[0] - 0.393).abs() < 1e-3, "sepia R 行 c0 ≈ 0.393");
        assert!((s[1] - 0.769).abs() < 1e-3);
        assert!((s[2] - 0.189).abs() < 1e-3);
    }
}
