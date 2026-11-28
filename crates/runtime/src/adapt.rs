//! 屏幕坐标以左上角为原点。宿主将同一组缩放和偏移用于根变换和输入坐标换算。
//! Letterbox 在安全区内居中。FitWidth 和 FitHeight 铺满屏幕，由 CSS 安全区变量处理避让。

/// 适配模式。数值即 FFI 侧 u32（ABI 稳定：只增不改）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum AdaptMode {
    /// contain：完整可见，safe 区内居中，留 letterbox 黑边
    Letterbox = 0,
    /// 宽锚：宽 = 设计宽，高重排（竖屏异形高常用）
    FitWidth = 1,
    /// 高锚：高 = 设计高，宽重排（横屏带鱼屏常用）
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
            // rendered span（dw*scale × dh*scale）在 safe 矩形内居中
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
        // 设计 1080×1920 → 屏 1440×2560（等比 4:3×2）：整体放大，无黑边偏移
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
        // 设计 1920×1080 → 屏 2560×1080：高受限 scale=1，左右各 320 黑边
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
        // 设计 1080×1920 → 屏 1080×2340：宽锚 scale=1，root 高变 2340（重排），无偏移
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
        // 设计 1080×1920 → 屏 1080×1600（更矮）：root 高 1600 < 设计 1920——
        // 写死 px 的页面可能溢出，flex/vh 声明收缩。这是 Fit 语义（重排非裁切）。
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
        // 设计 1920×1080 → 带鱼屏 2560×1080：高锚 scale=1，root 宽 2560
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
        // 设计 1080×1920 → 屏 1170×2532（iPhone 逻辑分辨率）：FitWidth scale=1170/1080，
        // root 高 = 2532/scale ≈ 2337.8（>1920，多出空间交给重排）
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
        // 刘海屏：safe=(0,132,1080,2208)（顶部 132px 状态栏）→ Fit 模式贴物理边：
        // root 高按整屏 2340 算、offset=(0,0)，132px 带被 root 覆盖，避让交给
        // CSS env(safe-area-inset-*)（Stage viewport inset 通道）。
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
        // letterbox 的 contain 框 = safe 矩形：span 在 safe 内居中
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
        // Fit 模式已不吃 safe，回退门只有 Letterbox 消费——挂 Letterbox 验。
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
