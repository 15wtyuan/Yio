use super::resolved::LocalTransform;
use crate::transform::{self, LenPct};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum TransformFunction {
    Translate([LenPct; 2]),
    Rotate(f32),
    Scale([f32; 2]),
    Matrix(LocalTransform),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TransformList(pub Vec<TransformFunction>);

impl From<LocalTransform> for TransformList {
    fn from(value: LocalTransform) -> Self {
        Self(vec![TransformFunction::Matrix(value)])
    }
}

impl From<transform::Affine2> for TransformList {
    fn from(value: transform::Affine2) -> Self {
        Self::from(LocalTransform::from(value))
    }
}

impl TransformList {
    pub fn parse(value: &str) -> Option<Self> {
        let mut rest = value.trim();
        if rest == "none" {
            return Some(Self::default());
        }
        let mut functions = Vec::new();
        while !rest.is_empty() {
            let (name, args) = rest.split_once('(')?;
            let (args, tail) = args.split_once(')')?;
            functions.push(TransformFunction::parse(name, args)?);
            rest = tail.trim_start();
        }
        (!functions.is_empty()).then_some(Self(functions))
    }

    pub fn compose(&self) -> LocalTransform {
        compose(&self.0)
    }

    pub fn is_identity(&self) -> bool {
        self.compose().is_identity()
    }

    pub fn interpolate(&self, other: &Self, progress: f32) -> Self {
        let count = self.0.len().max(other.0.len());
        let mut out = Vec::with_capacity(count);
        for index in 0..count {
            let a = self.0.get(index).copied();
            let b = other.0.get(index).copied();
            let (a, b) = match (a, b) {
                (Some(a), Some(b)) => (a, b),
                (Some(a), None) => (a, a.identity()),
                (None, Some(b)) => (b.identity(), b),
                (None, None) => break,
            };
            if let Some(function) = a.interpolate(b, progress) {
                out.push(function);
            } else {
                // 不同种类的函数从首次不匹配处起，合成剩余列表再插值。
                let a = compose(&self.0[index..]);
                let b = compose(&other.0[index..]);
                out.push(TransformFunction::Matrix(interpolate_matrix(
                    a, b, progress,
                )));
                break;
            }
        }
        Self(out)
    }
}

fn number(s: &str) -> Option<f32> {
    s.parse::<f32>().ok().filter(|n| n.is_finite())
}

fn length(s: &str) -> Option<LenPct> {
    if let Some(value) = s.strip_suffix('%') {
        Some(LenPct {
            px: 0.0,
            pct: number(value)?,
        })
    } else if let Some(value) = s.strip_suffix("px") {
        Some(LenPct {
            px: number(value)?,
            pct: 0.0,
        })
    } else {
        (number(s)? == 0.0).then_some(LenPct::ZERO)
    }
}

impl TransformFunction {
    fn parse(name: &str, args: &str) -> Option<Self> {
        let mut parts = args.split(',').map(str::trim);
        let first = parts.next()?;
        let second = parts.next();
        if parts.next().is_some() {
            return None;
        }
        Some(match (name, second) {
            ("translate", Some(y)) => Self::Translate([length(first)?, length(y)?]),
            ("translate" | "translateX", None) => Self::Translate([length(first)?, LenPct::ZERO]),
            ("translateY", None) => Self::Translate([LenPct::ZERO, length(first)?]),
            ("rotate", None) => {
                let deg = if let Some(v) = first.strip_suffix("deg") {
                    number(v)?
                } else if number(first)? == 0.0 {
                    0.0
                } else {
                    return None;
                };
                Self::Rotate(deg.to_radians())
            }
            ("scale", Some(y)) => Self::Scale([number(first)?, number(y)?]),
            ("scale", None) => Self::Scale([number(first)?; 2]),
            ("scaleX", None) => Self::Scale([number(first)?, 1.0]),
            ("scaleY", None) => Self::Scale([1.0, number(first)?]),
            _ => return None,
        })
    }

    fn identity(self) -> Self {
        match self {
            Self::Translate(_) => Self::Translate([LenPct::ZERO; 2]),
            Self::Rotate(_) => Self::Rotate(0.0),
            Self::Scale(_) => Self::Scale([1.0; 2]),
            Self::Matrix(_) => Self::Matrix(LocalTransform::default()),
        }
    }

    fn interpolate(self, other: Self, t: f32) -> Option<Self> {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Some(match (self, other) {
            (Self::Translate(a), Self::Translate(b)) => {
                Self::Translate(std::array::from_fn(|i| LenPct {
                    px: mix(a[i].px, b[i].px),
                    pct: mix(a[i].pct, b[i].pct),
                }))
            }
            (Self::Scale(a), Self::Scale(b)) => {
                Self::Scale(std::array::from_fn(|i| mix(a[i], b[i])))
            }
            (Self::Rotate(a), Self::Rotate(b)) => Self::Rotate(mix(a, b)),
            (Self::Matrix(a), Self::Matrix(b)) => Self::Matrix(interpolate_matrix(a, b, t)),
            _ => return None,
        })
    }
}

fn compose(functions: &[TransformFunction]) -> LocalTransform {
    let mut out = LocalTransform::default();
    for function in functions {
        match *function {
            TransformFunction::Translate(xy) => out.then_translate(xy),
            TransformFunction::Rotate(rad) => {
                out.matrix = transform::mul(&out.matrix, &transform::from_rotate(rad))
            }
            TransformFunction::Scale([x, y]) => {
                out.matrix = transform::mul(&out.matrix, &transform::from_scale(x, y))
            }
            TransformFunction::Matrix(m) => {
                let [a, b, c, d, _, _] = out.matrix;
                for (out, [x, y]) in out.relative.iter_mut().zip(m.relative) {
                    out[0] += a * x + c * y;
                    out[1] += b * x + d * y;
                }
                out.matrix = transform::mul(&out.matrix, &m.matrix);
            }
        }
    }
    out
}

pub(crate) fn interpolate_matrix(a: LocalTransform, b: LocalTransform, t: f32) -> LocalTransform {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    let [ax, ay, asx, asy, ar] = transform::decompose_trs(&a.matrix);
    let [bx, by, bsx, bsy, br] = transform::decompose_trs(&b.matrix);
    if asx * asy == 0.0 || bsx * bsy == 0.0 {
        return if t < 0.5 { a } else { b };
    }
    let turn = std::f32::consts::TAU;
    let mut angle = br - ar;
    if angle > turn * 0.5 {
        angle -= turn;
    }
    if angle < -turn * 0.5 {
        angle += turn;
    }
    let rotation = ar + angle * t;
    let mut matrix = transform::from_trs(
        mix(ax, bx),
        mix(ay, by),
        mix(asx, bsx),
        mix(asy, bsy),
        rotation,
    );
    let skew = mix(
        a.matrix[2] * ar.cos() + a.matrix[3] * ar.sin(),
        b.matrix[2] * br.cos() + b.matrix[3] * br.sin(),
    );
    matrix[2] += rotation.cos() * skew;
    matrix[3] += rotation.sin() * skew;
    LocalTransform {
        matrix,
        relative: std::array::from_fn(|axis| {
            std::array::from_fn(|i| mix(a.relative[axis][i], b.relative[axis][i]))
        }),
    }
}
