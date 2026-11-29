//! 按 CSS Filter Effects 的函数顺序插值，再生成绘制用的 4×5 RGBA 矩阵。

use serde::{Deserialize, Serialize};

const LUMA_R: f32 = 0.2126;
const LUMA_G: f32 = 0.7152;
const LUMA_B: f32 = 0.0722;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Function {
    Grayscale,
    Brightness,
    Contrast,
    Saturate,
    HueRotate,
    Invert,
    Sepia,
}

impl Function {
    fn identity(self) -> f32 {
        match self {
            Self::Brightness | Self::Contrast | Self::Saturate => 1.0,
            _ => 0.0,
        }
    }

    fn matrix(self, value: f32) -> [f32; 20] {
        let mix = |end: [f32; 20]| {
            std::array::from_fn(|i| IDENTITY[i] + value.clamp(0.0, 1.0) * (end[i] - IDENTITY[i]))
        };
        match self {
            Self::Grayscale => mix(grayscale()),
            Self::Brightness => brightness(value.max(0.0)),
            Self::Contrast => contrast(value.max(0.0)),
            Self::Saturate => saturate(value.max(0.0)),
            Self::HueRotate => hue_rotate(value),
            Self::Invert => mix(invert()),
            Self::Sepia => mix(sepia()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FilterList(Vec<(Function, f32)>);

impl FilterList {
    pub fn parse(value: &str) -> Option<Self> {
        let mut rest = value.trim();
        if rest.eq_ignore_ascii_case("none") {
            return Some(Self::default());
        }
        if rest.is_empty() {
            return None;
        }
        let mut ops = Vec::new();
        while !rest.is_empty() {
            let (name, tail) = rest.split_once('(')?;
            let (raw, after) = tail.split_once(')')?;
            let arg = raw.trim();
            let function = match name {
                "grayscale" => Function::Grayscale,
                "brightness" => Function::Brightness,
                "contrast" => Function::Contrast,
                "saturate" => Function::Saturate,
                "hue-rotate" => Function::HueRotate,
                "invert" => Function::Invert,
                "sepia" => Function::Sepia,
                _ => return None,
            };
            let amount = if function == Function::HueRotate {
                if arg.is_empty() || arg == "0" {
                    0.0
                } else {
                    let (number, factor) = [
                        ("deg", 1.0),
                        ("grad", 0.9),
                        ("rad", 180.0 / std::f32::consts::PI),
                        ("turn", 360.0),
                    ]
                    .into_iter()
                    .find_map(|(unit, m)| arg.strip_suffix(unit).map(|n| (n, m)))?;
                    number.parse::<f32>().ok()? * factor
                }
            } else if arg.is_empty() {
                1.0
            } else {
                let (n, factor) = arg.strip_suffix('%').map_or((arg, 1.0), |n| (n, 0.01));
                let n = n.parse::<f32>().ok()? * factor;
                if n < 0.0 {
                    return None;
                }
                n
            };
            if !amount.is_finite() {
                return None;
            }
            ops.push((function, amount));
            rest = after.trim_start();
        }
        Some(Self(ops))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[cfg(test)]
    pub fn matrix(&self) -> [f32; 20] {
        self.matrices()
            .fold(IDENTITY, |matrix, op| concat(&op, &matrix))
    }
    pub fn matrices(&self) -> impl Iterator<Item = [f32; 20]> + '_ {
        self.0
            .iter()
            .map(|(function, amount)| function.matrix(*amount))
    }

    pub fn compatible(&self, other: &Self) -> bool {
        self.0.iter().zip(&other.0).all(|(a, b)| a.0 == b.0)
    }

    pub fn interpolate(&self, other: &Self, t: f32) -> Self {
        let ops = (0..self.0.len().max(other.0.len()))
            .map(|i| {
                let start = self.0.get(i);
                let end = other.0.get(i);
                let function = start.or(end).unwrap().0;
                let a = start.map_or(function.identity(), |op| op.1);
                let b = end.map_or(function.identity(), |op| op.1);
                (function, a + (b - a) * t)
            })
            .collect();
        Self(ops)
    }
}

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
    let o = 0.5 * (1.0 - s);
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
    fn grayscale_uses_srgb_luminance() {
        let m = grayscale();
        assert!((m[0] - 0.2126).abs() < 1e-4, "grayscale[0]=LUMA_R");
        assert!((m[1] - 0.7152).abs() < 1e-4, "grayscale[1]=LUMA_G");
        assert!((m[2] - 0.0722).abs() < 1e-4, "grayscale[2]=LUMA_B");
        assert!((m[5] - 0.2126).abs() < 1e-4);
        assert!((m[10] - 0.2126).abs() < 1e-4);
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
