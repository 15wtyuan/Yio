//! 屏幕坐标以左上角为原点。宿主将同一组缩放和偏移用于根变换和输入坐标换算。
//! Letterbox 在安全区内居中。FitWidth 和 FitHeight 铺满屏幕，由 CSS 安全区变量处理避让。

/// 适配模式。数值即 FFI 侧 u32（ABI 稳定：只增不改）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum AdaptMode {
    /// 在安全区内居中，保持设计宽高比。
    Letterbox = 0,
    /// 固定设计宽度，高度随屏幕变化。
    FitWidth = 1,
    /// 固定设计高度，宽度随屏幕变化。
    FitHeight = 2,
}

impl AdaptMode {
    pub fn from_u32(v: u32) -> Option<Self> {
        Some(match v {
            0 => Self::Letterbox,
            1 => Self::FitWidth,
            2 => Self::FitHeight,
            _ => return None,
        })
    }
}

/// 根尺寸以设计单位表示，偏移以屏幕像素表示。
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct AdaptResult {
    pub scale: f32,
    pub root_w: f32,
    pub root_h: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

impl AdaptResult {
    /// Convert the top, right, bottom and left safe margins to CSS design units.
    pub fn safe_insets(&self, (x, y, w, h): (f32, f32, f32, f32)) -> [f32; 4] {
        [
            y - self.offset_y,
            self.offset_x + self.root_w * self.scale - (x + w),
            self.offset_y + self.root_h * self.scale - (y + h),
            x - self.offset_x,
        ]
        .map(|margin| margin.max(0.0) / self.scale)
    }
}

/// 安全区无效时使用全屏。设计尺寸无效时使用 1080×1920。
pub fn compute(
    design: (f32, f32),
    screen: (f32, f32),
    safe: (f32, f32, f32, f32),
    mode: AdaptMode,
) -> AdaptResult {
    let (dw, dh) =
        if design.0.is_finite() && design.1.is_finite() && design.0 > 0.0 && design.1 > 0.0 {
            design
        } else {
            (1080.0, 1920.0)
        };
    let (sw, sh) = screen;
    let (mut sx, mut sy, mut saw, mut sah) = safe;
    if !(saw.is_finite() && sah.is_finite()) || saw <= 0.0 || sah <= 0.0 {
        sx = 0.0;
        sy = 0.0;
        saw = sw;
        sah = sh;
    }
    match mode {
        AdaptMode::Letterbox => {
            let scale = (saw / dw).min(sah / dh);
            let off_x = sx + (saw - dw * scale) * 0.5;
            let off_y = sy + (sah - dh * scale) * 0.5;
            AdaptResult {
                scale,
                root_w: dw,
                root_h: dh,
                offset_x: off_x,
                offset_y: off_y,
            }
        }
        AdaptMode::FitWidth => {
            let scale = sw / dw;
            AdaptResult {
                scale,
                root_w: dw,
                root_h: sh / scale,
                offset_x: 0.0,
                offset_y: 0.0,
            }
        }
        AdaptMode::FitHeight => {
            let scale = sh / dh;
            AdaptResult {
                scale,
                root_w: sw / scale,
                root_h: dh,
                offset_x: 0.0,
                offset_y: 0.0,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: (f32, f32, f32, f32) = (0.0, 0.0, 0.0, 0.0);

    #[test]
    fn letterbox_equal_aspect_scales_uniformly() {
        let r = compute(
            (1080.0, 1920.0),
            (1440.0, 2560.0),
            FULL,
            AdaptMode::Letterbox,
        );
        assert_eq!(r.scale, 1440.0 / 1080.0);
        assert_eq!((r.root_w, r.root_h), (1080.0, 1920.0));
        assert_eq!((r.offset_x, r.offset_y), (0.0, 0.0));
    }

    #[test]
    fn letterbox_wider_screen_pillars() {
        let r = compute(
            (1920.0, 1080.0),
            (2560.0, 1080.0),
            FULL,
            AdaptMode::Letterbox,
        );
        assert_eq!(r.scale, 1.0);
        assert_eq!(r.offset_x, 320.0);
        assert_eq!(r.offset_y, 0.0);
    }

    #[test]
    fn fit_width_taller_root_no_bars() {
        let r = compute(
            (1080.0, 1920.0),
            (1080.0, 2340.0),
            FULL,
            AdaptMode::FitWidth,
        );
        assert_eq!(r.scale, 1.0);
        assert_eq!((r.root_w, r.root_h), (1080.0, 2340.0));
        assert_eq!((r.offset_x, r.offset_y), (0.0, 0.0));
    }

    #[test]
    fn fit_width_shorter_root_squeezes() {
        let r = compute(
            (1080.0, 1920.0),
            (1080.0, 1600.0),
            FULL,
            AdaptMode::FitWidth,
        );
        assert_eq!(r.scale, 1.0);
        assert_eq!(r.root_h, 1600.0);
    }

    #[test]
    fn fit_height_wider_root() {
        let r = compute(
            (1920.0, 1080.0),
            (2560.0, 1080.0),
            FULL,
            AdaptMode::FitHeight,
        );
        assert_eq!(r.scale, 1.0);
        assert_eq!((r.root_w, r.root_h), (2560.0, 1080.0));
    }

    #[test]
    fn fit_modes_scale_with_nonunit_ratio() {
        let r = compute(
            (1080.0, 1920.0),
            (1170.0, 2532.0),
            FULL,
            AdaptMode::FitWidth,
        );
        assert!((r.scale - 1170.0 / 1080.0).abs() < 1e-6);
        assert!((r.root_h - 2532.0 / r.scale).abs() < 1e-3);
        assert!(r.root_h > 1920.0);
    }

    #[test]
    fn fit_modes_ignore_safe_area() {
        let r = compute(
            (1080.0, 1920.0),
            (1080.0, 2340.0),
            (0.0, 132.0, 1080.0, 2208.0),
            AdaptMode::FitWidth,
        );
        assert_eq!(r.scale, 1.0);
        assert_eq!(r.root_h, 2340.0);
        assert_eq!((r.offset_x, r.offset_y), (0.0, 0.0));
        let r = compute(
            (1080.0, 1920.0),
            (1080.0, 2340.0),
            (12.0, 132.0, 1056.0, 2208.0),
            AdaptMode::FitHeight,
        );
        assert_eq!(r.root_h, 1920.0);
        assert!((r.root_w - 1080.0 * 1920.0 / 2340.0).abs() < 1e-3);
        assert_eq!((r.offset_x, r.offset_y), (0.0, 0.0));
    }

    #[test]
    fn letterbox_centers_inside_safe_area() {
        let r = compute(
            (1920.0, 1080.0),
            (2560.0, 1200.0),
            (0.0, 60.0, 2560.0, 1080.0),
            AdaptMode::Letterbox,
        );
        assert_eq!(r.scale, 1.0);
        assert_eq!(r.offset_x, 320.0);
        assert_eq!(r.offset_y, 60.0);
    }

    #[test]
    fn zero_safe_area_falls_back_to_full_screen() {
        let r = compute(
            (1080.0, 1920.0),
            (1080.0, 2340.0),
            (0.0, 0.0, 0.0, 0.0),
            AdaptMode::Letterbox,
        );
        let full = compute(
            (1080.0, 1920.0),
            (1080.0, 2340.0),
            FULL,
            AdaptMode::Letterbox,
        );
        assert_eq!(r, full);
    }

    #[test]
    fn invalid_design_falls_back() {
        let r = compute((0.0, 0.0), (1440.0, 2560.0), FULL, AdaptMode::Letterbox);
        assert_eq!((r.root_w, r.root_h), (1080.0, 1920.0));
    }

    #[test]
    fn mode_roundtrip_u32() {
        for m in [
            AdaptMode::Letterbox,
            AdaptMode::FitWidth,
            AdaptMode::FitHeight,
        ] {
            assert_eq!(AdaptMode::from_u32(m as u32), Some(m));
        }
        assert_eq!(AdaptMode::from_u32(3), None);
    }
}
