//! 文字效果作为材质参数传给着色器，同一字形可继续共用图集。

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FontEffect {
    Shadow {
        ox: f32,
        oy: f32,
        blur: f32,
        color: [f32; 4],
    },
    /// `w` 是以字形轮廓为中心的描边总宽度。
    Stroke { w: f32, color: [f32; 4] },
    /// `w` 是辉光在轮廓外的衰减范围。
    Glow { w: f32, color: [f32; 4] },
    /// `w` 控制字形边缘的过渡宽度。
    Blur { w: f32 },
}

impl FontEffect {
    pub(crate) fn property(&self) -> &'static str {
        match self {
            Self::Shadow { .. } => "text-shadow",
            Self::Stroke { .. } => "-webkit-text-stroke",
            Self::Glow { .. } | Self::Blur { .. } => "font-effect",
        }
    }
}

fn hash_color<H: std::hash::Hasher>(h: &mut H, color: &[f32; 4]) {
    use std::hash::Hash;
    for c in color {
        c.to_bits().hash(h);
    }
}

/// 按声明顺序、效果类型和参数生成缓存键。
pub fn effect_sig(effects: &[FontEffect]) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    for e in effects {
        std::mem::discriminant(e).hash(&mut h);
        match e {
            FontEffect::Shadow {
                ox,
                oy,
                blur,
                color,
            } => {
                ox.to_bits().hash(&mut h);
                oy.to_bits().hash(&mut h);
                blur.to_bits().hash(&mut h);
                hash_color(&mut h, color);
            }
            FontEffect::Stroke { w, color } => {
                w.to_bits().hash(&mut h);
                hash_color(&mut h, color);
            }
            FontEffect::Glow { w, color } => {
                w.to_bits().hash(&mut h);
                hash_color(&mut h, color);
            }
            FontEffect::Blur { w } => {
                w.to_bits().hash(&mut h);
            }
        }
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_sig_distinguishes_variants() {
        let s = effect_sig(&[FontEffect::Shadow {
            ox: 1.0,
            oy: 2.0,
            blur: 3.0,
            color: [0.; 4],
        }]);
        let st = effect_sig(&[FontEffect::Stroke {
            w: 1.0,
            color: [0.; 4],
        }]);
        let g = effect_sig(&[FontEffect::Glow {
            w: 1.0,
            color: [0.; 4],
        }]);
        let b = effect_sig(&[FontEffect::Blur { w: 1.0 }]);
        assert_ne!(s, st);
        assert_ne!(s, g);
        assert_ne!(s, b);
        assert_ne!(st, g);
        assert_ne!(st, b);
        assert_ne!(g, b);
    }

    #[test]
    fn effect_sig_same_params_same_hash() {
        let e1 = vec![FontEffect::Blur { w: 2.5 }];
        let e2 = vec![FontEffect::Blur { w: 2.5 }];
        assert_eq!(effect_sig(&e1), effect_sig(&e2), "同参数同 sig");
        let e3 = vec![FontEffect::Blur { w: 3.0 }];
        assert_ne!(effect_sig(&e1), effect_sig(&e3), "不同参数不同 sig");
    }

    #[test]
    fn effect_sig_distinguishes_color() {
        let r = effect_sig(&[FontEffect::Shadow {
            ox: 0.0,
            oy: 0.0,
            blur: 2.0,
            color: [1.0, 0.0, 0.0, 1.0],
        }]);
        let b = effect_sig(&[FontEffect::Shadow {
            ox: 0.0,
            oy: 0.0,
            blur: 2.0,
            color: [0.0, 0.0, 1.0, 1.0],
        }]);
        assert_ne!(r, b, "不同 color 不同 sig");
    }

    #[test]
    fn effect_sig_empty_is_deterministic() {
        assert_eq!(effect_sig(&[]), effect_sig(&[]), "空切片确定性");
    }
}
