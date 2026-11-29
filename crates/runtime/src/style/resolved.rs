use serde::{Deserialize, Serialize};

/// 显式声明的可继承属性。重新级联时，只有未声明的属性才取父值。位定义见 `dynamic::inherited_bit`。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InheritedSet(pub u64);

use taffy::style::LengthPercentage;
use taffy::style::Style as TaffyStyle;

/// 控制空白折叠、源换行的保留和自动换行。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WhiteSpace {
    #[default]
    Normal,
    Nowrap,
    Pre,
    PreWrap,
    PreLine,
}

/// `BreakWord` 仅在一个词单独占一行仍溢出时拆词。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OverflowWrap {
    #[default]
    Normal,
    BreakWord,
}

/// `BreakAll` 允许在字符间断行。`KeepAll` 保留相邻 CJK 字符。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WordBreak {
    #[default]
    Normal,
    BreakAll,
    KeepAll,
}

/// `Nowrap` 关闭自动换行，同时保留 `white-space` 的空白处理规则。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextWrap {
    #[default]
    Normal,
    Nowrap,
}

/// 下划线按行内节点自身样式生成。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum TextDecoration {
    #[default]
    None = 0,
    Underline = 1,
}

/// `Auto` 由命中节点的类型决定，显式声明优先。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CursorStyle {
    #[default]
    Auto = 0,
    Pointer = 1,
    /// `cursor: default` 显式要求系统箭头。
    System = 2,
    Hidden = 3,
}

/// 文本控件的显示掩码。编辑状态仍保存原值。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextSecurity {
    Disc,
    Circle,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransitionSpec {
    /// `None` 对应 CSS 的 `all`。
    pub prop: Option<crate::tween::TweenProp>,
    /// 秒。
    pub duration: f32,
    pub ease: crate::tween::Ease,
    /// 秒。
    pub delay: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum AnimationDirection {
    #[default]
    Normal = 0,
    Reverse = 1,
    Alternate = 2,
    AlternateReverse = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum AnimationFillMode {
    #[default]
    None = 0,
    Forwards = 1,
    Backwards = 2,
    Both = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum AnimationPlayState {
    #[default]
    Running = 0,
    Paused = 1,
}

/// 单个 CSS 动画声明，名称引用场景的关键帧表。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimationSpec {
    pub name: String,
    /// 秒。
    pub duration: f32,
    /// 秒。
    pub delay: f32,
    /// `None` 对应无限循环。
    pub iteration_count: Option<u32>,
    pub direction: AnimationDirection,
    pub fill_mode: AnimationFillMode,
    pub timing_function: crate::tween::Ease,
    pub play_state: AnimationPlayState,
}

/// 数值由宿主的计算样式接口读取。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum OverflowMode {
    #[default]
    Visible = 0,
    Hidden = 1,
    Scroll = 2,
    Auto = 3,
}

/// 容器的强制吸附轴。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum SnapTypeMode {
    #[default]
    None = 0,
    XMandatory = 1,
    YMandatory = 2,
}

/// 子项相对容器视口的吸附位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum SnapAlign {
    #[default]
    None = 0,
    Start = 1,
    Center = 2,
    End = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum BackgroundSize {
    Stretch = 0,
    Cover = 1,
    Contain = 2,
    #[default]
    Auto = 3,
    Width = 4,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectFit {
    #[default]
    Fill,
    Contain,
    Cover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum BackgroundRepeat {
    #[default]
    Repeat = 0,
    NoRepeat = 1,
    RepeatX = 2,
    RepeatY = 3,
}

/// 色标的位置在解析时补齐，1.0 表示 100%。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    pub color: [f32; 4],
    pub pos: f32,
}

/// 渲染时按盒尺寸换算。一个长度指定圆，两个长度指定椭圆。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum RadialExtent {
    ClosestSide,
    FarthestSide,
    ClosestCorner,
    FarthestCorner,
    Explicit(Option<f32>, Option<f32>),
}

/// 百分比以对应轴的盒尺寸为基准。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum GradCoord {
    Pct(f32),
    Px(f32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Gradient {
    Linear {
        angle_deg: f32,
        stops: Vec<GradientStop>,
    },
    Radial {
        extent: RadialExtent,
        #[serde(default)]
        shape: RadialShape,
        center: [GradCoord; 2],
        stops: Vec<GradientStop>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RadialShape {
    #[default]
    Ellipse,
    Circle,
}

/// 宿主渐变参数预留八个色标。
pub const GRADIENT_MAX_STOPS: usize = 8;

impl Gradient {
    pub fn stops(&self) -> &[GradientStop] {
        match self {
            Gradient::Linear { stops, .. } | Gradient::Radial { stops, .. } => stops,
        }
    }
}

/// 保留 Yio 的显示模式。布局计算同时使用对应的 Taffy 显示值。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum DisplayMode {
    #[default]
    Flex = 0,
    Block = 1,
    None = 2,
}

/// 保留作者声明，用于区分 CSS 的 static 与 relative。两者在 Taffy 中均为流内定位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum PositionDeclared {
    #[default]
    Static = 0,
    Relative = 1,
    Absolute = 2,
}

/// 视口单位以舞台画布的设计尺寸为基准。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewportUnit {
    Vw,
    Vh,
    Vmin,
    Vmax,
}

/// `2.5vh` 的数值保存为 2.5。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewportLen {
    pub value: f32,
    pub unit: ViewportUnit,
}

impl ViewportLen {
    pub fn resolve(&self, root: (f32, f32)) -> f32 {
        let v = self.value / 100.0;
        match self.unit {
            ViewportUnit::Vw => v * root.0,
            ViewportUnit::Vh => v * root.1,
            ViewportUnit::Vmin => v * root.0.min(root.1),
            ViewportUnit::Vmax => v * root.0.max(root.1),
        }
    }
}

/// 安全区边距使用设计像素。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafeSide {
    Top = 0,
    Right = 1,
    Bottom = 2,
    Left = 3,
}

/// 依赖当前画布或安全区的长度，在布局阶段换算。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum DeferredLength {
    Viewport(ViewportLen),
    SafeInset(SafeSide),
}

impl DeferredLength {
    pub fn resolve(&self, root: (f32, f32), safe: [f32; 4]) -> f32 {
        match self {
            Self::Viewport(v) => v.resolve(root),
            Self::SafeInset(side) => safe[*side as usize],
        }
    }
}

/// 这些声明保留原单位，视口尺寸变化时可以重新换算。四边数组按上、右、下、左排列。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct ViewportStyle {
    pub width: Option<DeferredLength>,
    pub height: Option<DeferredLength>,
    pub min_width: Option<DeferredLength>,
    pub min_height: Option<DeferredLength>,
    pub max_width: Option<DeferredLength>,
    pub max_height: Option<DeferredLength>,
    pub flex_basis: Option<DeferredLength>,
    pub inset: [Option<DeferredLength>; 4],
    pub margin: [Option<DeferredLength>; 4],
    pub padding: [Option<DeferredLength>; 4],
    pub row_gap: Option<DeferredLength>,
    pub column_gap: Option<DeferredLength>,
    pub font_size: Option<DeferredLength>,
    pub letter_spacing: Option<DeferredLength>,
    /// 第一维是水平和垂直半径，第二维从左上角起顺时针排列。
    pub border_radius: [[Option<DeferredLength>; 4]; 2],
}

impl ViewportStyle {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// 将依赖视口的长度写入本次布局使用的 Taffy 样式副本。
    pub fn apply(&self, style: &mut TaffyStyle, root: (f32, f32), safe: [f32; 4]) {
        let dim = |v: &Option<DeferredLength>| {
            v.map(|v| taffy::style::Dimension::length(v.resolve(root, safe)))
        };
        let lpa = |v: &Option<DeferredLength>| {
            v.map(|v| taffy::style::LengthPercentageAuto::length(v.resolve(root, safe)))
        };
        let lp = |v: &Option<DeferredLength>| {
            v.map(|v| taffy::style::LengthPercentage::length(v.resolve(root, safe)))
        };
        if let Some(v) = dim(&self.width) {
            style.size.width = v;
        }
        if let Some(v) = dim(&self.height) {
            style.size.height = v;
        }
        if let Some(v) = lpa(&self.min_width) {
            style.min_size.width = v;
        }
        if let Some(v) = lpa(&self.min_height) {
            style.min_size.height = v;
        }
        if let Some(v) = lpa(&self.max_width) {
            style.max_size.width = v;
        }
        if let Some(v) = lpa(&self.max_height) {
            style.max_size.height = v;
        }
        if let Some(v) = dim(&self.flex_basis) {
            style.flex_basis = v;
        }
        if let Some(v) = lpa(&self.inset[0]) {
            style.inset.top = v;
        }
        if let Some(v) = lpa(&self.inset[1]) {
            style.inset.right = v;
        }
        if let Some(v) = lpa(&self.inset[2]) {
            style.inset.bottom = v;
        }
        if let Some(v) = lpa(&self.inset[3]) {
            style.inset.left = v;
        }
        if let Some(v) = lpa(&self.margin[0]) {
            style.margin.top = v;
        }
        if let Some(v) = lpa(&self.margin[1]) {
            style.margin.right = v;
        }
        if let Some(v) = lpa(&self.margin[2]) {
            style.margin.bottom = v;
        }
        if let Some(v) = lpa(&self.margin[3]) {
            style.margin.left = v;
        }
        if let Some(v) = lp(&self.padding[0]) {
            style.padding.top = v;
        }
        if let Some(v) = lp(&self.padding[1]) {
            style.padding.right = v;
        }
        if let Some(v) = lp(&self.padding[2]) {
            style.padding.bottom = v;
        }
        if let Some(v) = lp(&self.padding[3]) {
            style.padding.left = v;
        }
        if let Some(v) = lp(&self.row_gap) {
            style.gap.height = v;
        }
        if let Some(v) = lp(&self.column_gap) {
            style.gap.width = v;
        }
    }

    /// 在继承之前解析字号和字距，同时更新当前盒子的圆角。
    pub fn apply_visual(&self, style: &mut ResolvedStyle, root: (f32, f32), safe: [f32; 4]) {
        if let Some(v) = self.font_size {
            style.font_size = v.resolve(root, safe);
        }
        if let Some(v) = self.letter_spacing {
            style.letter_spacing = v.resolve(root, safe);
        }
        for (ci, corner) in style.border_radius.corners.iter_mut().enumerate() {
            if let Some(v) = self.border_radius[0][ci] {
                corner.h = LengthPercentage::length(v.resolve(root, safe));
            }
            if let Some(v) = self.border_radius[1][ci] {
                corner.v = LengthPercentage::length(v.resolve(root, safe));
            }
        }
    }
}

/// 水平和垂直半径的百分比分别相对于宽和高。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CornerRadius {
    pub h: LengthPercentage,
    pub v: LengthPercentage,
}
impl Default for CornerRadius {
    fn default() -> Self {
        Self {
            h: LengthPercentage::length(0.0),
            v: LengthPercentage::length(0.0),
        }
    }
}

/// 从左上角起顺时针排列。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct BorderRadius {
    pub corners: [CornerRadius; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClipPathDecl {
    /// 圆半径的百分比以参考盒对角线长度除以 √2 为基准。
    Circle {
        radius: LengthPercentage,
        cx: LengthPercentage,
        cy: LengthPercentage,
    },
    /// 横、纵坐标的百分比分别相对宽和高。
    Polygon {
        points: Vec<(LengthPercentage, LengthPercentage)>,
    },
}

/// 已换算成像素的裁剪形状，以边框盒左上角为原点。
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ClipShape {
    #[default]
    None,
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
    },
    Polygon {
        points: Vec<(f32, f32)>,
    },
}

fn lp_px(lp: LengthPercentage, base: f32) -> f32 {
    let cl = lp.into_raw();
    match cl.tag() {
        taffy::style::CompactLength::LENGTH_TAG => cl.value(),
        taffy::style::CompactLength::PERCENT_TAG => base * cl.value(),
        _ => 0.0,
    }
}

impl ClipPathDecl {
    /// 将声明中的百分比换算为边框盒局部坐标。
    pub fn resolve(&self, w: f32, h: f32) -> ClipShape {
        match self {
            ClipPathDecl::Circle { radius, cx, cy } => ClipShape::Circle {
                cx: lp_px(*cx, w),
                cy: lp_px(*cy, h),
                r: lp_px(*radius, (w * w + h * h).sqrt() / std::f32::consts::SQRT_2),
            },
            ClipPathDecl::Polygon { points } => ClipShape::Polygon {
                points: points
                    .iter()
                    .map(|&(x, y)| (lp_px(x, w), lp_px(y, h)))
                    .collect(),
            },
        }
    }
}

impl ClipShape {
    /// 裁剪测试使用盒内的像素坐标，供命中检测与绘制共用。
    pub fn contains(&self, px: f32, py: f32) -> bool {
        match self {
            ClipShape::None => true,
            ClipShape::Circle { cx, cy, r } => {
                let dx = px - cx;
                let dy = py - cy;
                dx * dx + dy * dy <= r * r
            }
            ClipShape::Polygon { points } => {
                let n = points.len();
                if n < 3 {
                    return true;
                }
                let mut inside = false;
                let mut j = n - 1;
                for i in 0..n {
                    let (xi, yi) = points[i];
                    let (xj, yj) = points[j];
                    let crosses = (yi > py) != (yj > py);
                    if crosses {
                        let t = (py - yi) / (yj - yi);
                        let x_cross = xi + t * (xj - xi);
                        if px < x_cross {
                            inside = !inside;
                        }
                    }
                    j = i;
                }
                inside
            }
        }
    }
}

/// 将四个圆角等比缩小，直到每条边上的两个半径之和都能放下。
pub fn clamp_corner_radii(w: f32, h: f32, corners: &[(f32, f32); 4]) -> [(f32, f32); 4] {
    let mut f = 1.0f32;
    let pairs = [
        (corners[0].0 + corners[1].0, w),
        (corners[3].0 + corners[2].0, w),
        (corners[0].1 + corners[3].1, h),
        (corners[1].1 + corners[2].1, h),
    ];
    for (sum, side) in pairs {
        if sum > side && sum > 1e-6 {
            f = f.min(side / sum);
        }
    }
    [
        (corners[0].0 * f, corners[0].1 * f),
        (corners[1].0 * f, corners[1].1 * f),
        (corners[2].0 * f, corners[2].1 * f),
        (corners[3].0 * f, corners[3].1 * f),
    ]
}

/// 在边框盒局部坐标中测试可见范围。圆角半径应已按盒尺寸缩放。
pub fn point_in_rounded_rect(px: f32, py: f32, w: f32, h: f32, radii: &[(f32, f32); 4]) -> bool {
    if !(0.0..=w).contains(&px) || !(0.0..=h).contains(&py) {
        return false;
    }
    let outside_ellipse = |px: f32, py: f32, cx: f32, cy: f32, rx: f32, ry: f32| -> bool {
        let (dx, dy) = (px - cx, py - cy);
        dx * dx / rx.max(1e-6).powi(2) + dy * dy / ry.max(1e-6).powi(2) > 1.0
    };
    {
        let (rx, ry) = radii[0];
        if rx > 0.0 && ry > 0.0 && px < rx && py < ry && outside_ellipse(px, py, rx, ry, rx, ry) {
            return false;
        }
    }
    {
        let (rx, ry) = radii[1];
        if rx > 0.0
            && ry > 0.0
            && px > w - rx
            && py < ry
            && outside_ellipse(px, py, w - rx, ry, rx, ry)
        {
            return false;
        }
    }
    {
        let (rx, ry) = radii[2];
        if rx > 0.0
            && ry > 0.0
            && px > w - rx
            && py > h - ry
            && outside_ellipse(px, py, w - rx, h - ry, rx, ry)
        {
            return false;
        }
    }
    {
        let (rx, ry) = radii[3];
        if rx > 0.0
            && ry > 0.0
            && px < rx
            && py > h - ry
            && outside_ellipse(px, py, rx, h - ry, rx, ry)
        {
            return false;
        }
    }
    true
}

impl BorderRadius {
    /// 返回从左上角起顺时针排列的像素半径，分别按宽和高换算百分比。
    pub fn as_corners(&self, w: f32, h: f32) -> [(f32, f32); 4] {
        let r = |lp: LengthPercentage, side: f32| {
            let cl = lp.into_raw();
            match cl.tag() {
                taffy::style::CompactLength::LENGTH_TAG => cl.value(),
                taffy::style::CompactLength::PERCENT_TAG => side * cl.value(),
                _ => 0.0,
            }
        };
        [
            (r(self.corners[0].h, w), r(self.corners[0].v, h)),
            (r(self.corners[1].h, w), r(self.corners[1].v, h)),
            (r(self.corners[2].h, w), r(self.corners[2].v, h)),
            (r(self.corners[3].h, w), r(self.corners[3].v, h)),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BorderImageSlice {
    pub offsets: [LengthPercentage; 4],
    pub fill: bool,
}

impl Default for BorderImageSlice {
    fn default() -> Self {
        Self {
            offsets: [LengthPercentage::percent(1.0); 4],
            fill: false,
        }
    }
}

impl BorderImageSlice {
    pub fn source_pixels(&self, width: f32, height: f32) -> [f32; 4] {
        std::array::from_fn(|i| {
            let limit = if i % 2 == 0 { height } else { width };
            let raw = self.offsets[i].into_raw();
            let value = if raw.tag() == taffy::style::CompactLength::PERCENT_TAG {
                raw.value() * limit
            } else {
                raw.value()
            };
            value.min(limit)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LocalTransform {
    pub matrix: crate::transform::Affine2,
    /// 前置旋转或缩放可使自身宽、高分别影响最终平移的两个轴。
    pub relative: [[f32; 2]; 2],
}
impl Default for LocalTransform {
    fn default() -> Self {
        crate::transform::IDENTITY.into()
    }
}
impl From<crate::transform::Affine2> for LocalTransform {
    fn from(matrix: crate::transform::Affine2) -> Self {
        Self {
            matrix,
            relative: [[0.0; 2]; 2],
        }
    }
}
impl LocalTransform {
    pub fn resolve(self, width: f32, height: f32) -> crate::transform::Affine2 {
        let mut m = self.matrix;
        for (axis, value) in m[4..].iter_mut().enumerate() {
            *value += self.relative[0][axis] * width + self.relative[1][axis] * height;
        }
        m
    }

    pub fn then_translate(&mut self, [x, y]: [crate::transform::LenPct; 2]) {
        let [a, b, c, d, _, _] = self.matrix;
        self.matrix[4] += a * x.px + c * y.px;
        self.matrix[5] += b * x.px + d * y.px;
        self.relative[0][0] += a * (x.pct / 100.0);
        self.relative[0][1] += b * (x.pct / 100.0);
        self.relative[1][0] += c * (y.pct / 100.0);
        self.relative[1][1] += d * (y.pct / 100.0);
    }

    pub fn is_identity(&self) -> bool {
        crate::transform::is_identity(&self.matrix) && self.relative == [[0.0; 2]; 2]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum BorderStyle {
    #[default]
    None,
    Solid,
    Dashed,
}

/// 百分比变换原点保留到布局后，按节点的实际尺寸换算。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransformOrigin {
    pub x: crate::transform::LenPct,
    pub y: crate::transform::LenPct,
}

impl Default for TransformOrigin {
    fn default() -> Self {
        TransformOrigin {
            x: crate::transform::LenPct { px: 0.0, pct: 50.0 },
            y: crate::transform::LenPct { px: 0.0, pct: 50.0 },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedStyle {
    pub taffy_style: TaffyStyle,
    pub position_declared: PositionDeclared,
    pub viewport: ViewportStyle,
    pub display_mode: DisplayMode,
    pub background_color: Option<[f32; 4]>, // RGBA，分量范围 0 到 1。
    pub background_image: Option<String>,
    pub background_size: BackgroundSize,
    pub object_fit: ObjectFit,
    pub background_repeat: BackgroundRepeat,
    pub background_gradient: Option<Gradient>,
    /// 启用时由字形承载背景渐变。
    pub background_clip_text: bool,
    pub border_radius: BorderRadius,
    pub border_color: [Option<[f32; 4]>; 4],
    pub border_style: [BorderStyle; 4],
    pub opacity: f32,
    pub overflow_x: OverflowMode,
    pub overflow_y: OverflowMode,
    pub scroll_snap_type: SnapTypeMode,
    pub scroll_snap_align: SnapAlign,
    pub clip_path: Option<ClipPathDecl>,
    pub color: [f32; 4],
    /// 省略时使用文字颜色。
    pub caret_color: Option<[f32; 4]>,
    pub selection_background: Option<[f32; 4]>,
    pub selection_color: Option<[f32; 4]>,
    pub placeholder_color: Option<[f32; 4]>,
    pub text_security: Option<TextSecurity>,
    pub font_size: f32,
    pub font_family: Option<String>,
    pub font_weight: u16,
    pub text_align: TextAlign,
    /// 相对字号的倍数。0 对应 normal。
    pub line_height: f32,
    /// 显式像素行高以绝对长度继承，子节点改变字号时仍使用这个长度。
    pub line_height_px: Option<f32>,
    pub letter_spacing: f32,
    pub white_space: WhiteSpace,
    pub overflow_wrap: OverflowWrap,
    pub word_break: WordBreak,
    pub text_wrap: TextWrap,
    pub text_overflow_ellipsis: bool,
    pub text_decoration: TextDecoration,
    pub cursor: CursorStyle,
    /// 布局按此值排列子项。场景子节点仍使用原顺序。
    pub order: i32,
    pub z_index: i32,
    /// 显式 `z-index: 0` 也会创建层叠上下文，需要与默认值区分。
    pub z_declared: bool,
    pub touchable: bool,
    pub transform: crate::style::transform_list::TransformList,
    pub transform_origin: TransformOrigin,
    pub color_filter: Option<crate::style::color_filter::FilterList>,
    pub border_image_source: Option<String>,
    pub border_image_slice: BorderImageSlice,
    /// 按 CSS 声明顺序保存，首项最靠近观察者。
    pub box_shadow: Vec<BoxShadow>,
    pub transition: Vec<TransitionSpec>,
    pub animation: Vec<AnimationSpec>,
    pub text_effects: Vec<crate::text::font_effect::FontEffect>,
    pub inherited_set: InheritedSet,

    /// 旧页面包只为部分预计算行内值保存了属性位。
    pub inline_declared: u64,

    /// 按源码顺序在样式表之后应用，保留简写、长写和变量之间的覆盖关系。
    #[serde(default)]
    pub deferred_inline: Vec<crate::style::dynamic::Declaration>,
}

/// 绘制行 ID 的高字节为每个主节点预留固定数量的内、外阴影层。
pub const MAX_INSET_SHADOW_LAYERS: usize = 8;
pub const MAX_OUTER_SHADOW_LAYERS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BoxShadow {
    pub ox: f32,
    pub oy: f32,
    pub spread: f32,
    pub blur: f32,
    pub color: [f32; 4],
    pub inset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// 未指定占位文字色时，取正文颜色并将 alpha 减半。
pub fn placeholder_render_color(declared: Option<[f32; 4]>, text_color: [f32; 4]) -> [f32; 4] {
    declared.unwrap_or_else(|| {
        [
            text_color[0],
            text_color[1],
            text_color[2],
            text_color[3] * 0.5,
        ]
    })
}

impl Default for ResolvedStyle {
    fn default() -> Self {
        Self {
            // Taffy 默认为 BorderBox，CSS 声明的宽高默认只包含内容区。
            taffy_style: {
                let mut ts = TaffyStyle::DEFAULT;
                ts.box_sizing = taffy::style::BoxSizing::ContentBox;
                ts
            },
            position_declared: PositionDeclared::Static,
            viewport: ViewportStyle::default(),
            // 实际节点由标签或控件类型设置初始显示模式。
            display_mode: DisplayMode::Flex,
            background_color: None,
            background_image: None,
            background_size: BackgroundSize::Auto,
            object_fit: ObjectFit::Fill,
            background_repeat: BackgroundRepeat::Repeat,
            background_gradient: None,
            background_clip_text: false,
            border_radius: BorderRadius::default(),
            border_color: [None; 4],
            border_style: [BorderStyle::None; 4],
            opacity: 1.0,
            overflow_x: OverflowMode::Visible,
            overflow_y: OverflowMode::Visible,
            scroll_snap_type: SnapTypeMode::None,
            scroll_snap_align: SnapAlign::None,
            clip_path: None,
            color: [0.0, 0.0, 0.0, 1.0],
            caret_color: None,
            selection_background: None,
            selection_color: None,
            placeholder_color: None,
            text_security: None,
            font_size: 16.0,
            font_family: None,
            font_weight: 400,
            text_align: TextAlign::Left,
            line_height: 0.0,
            line_height_px: None,
            letter_spacing: 0.0,
            white_space: WhiteSpace::Normal,
            overflow_wrap: OverflowWrap::Normal,
            word_break: WordBreak::Normal,
            text_wrap: TextWrap::Normal,
            text_overflow_ellipsis: false,
            text_decoration: TextDecoration::None,
            cursor: CursorStyle::Auto,
            order: 0,
            z_index: 0,
            z_declared: false,
            touchable: true,
            transform: Default::default(),
            transform_origin: TransformOrigin::default(),
            color_filter: None,
            border_image_source: None,
            border_image_slice: BorderImageSlice::default(),
            box_shadow: Vec::new(),
            transition: Vec::new(),
            animation: Vec::new(),
            text_effects: Vec::new(),
            inherited_set: InheritedSet::default(),
            inline_declared: 0,
            deferred_inline: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    Normal,
    Multiple(f32),
    Pixels(f32),
}

impl From<f32> for LineHeight {
    fn from(multiplier: f32) -> Self {
        if multiplier > 0.0 {
            Self::Multiple(multiplier)
        } else {
            Self::Normal
        }
    }
}

impl ResolvedStyle {
    pub fn text_line_height(&self) -> LineHeight {
        self.line_height_px
            .map_or_else(|| self.line_height.into(), LineHeight::Pixels)
    }

    /// 把像素行高换算为相对当前字号的倍数。
    pub fn effective_line_height(&self) -> f32 {
        match self.line_height_px {
            Some(px) if px > 0.0 && self.font_size > 0.0 => px / self.font_size,
            _ => self.line_height,
        }
    }

    pub fn wrap_control(&self) -> crate::text::layout::WrapControl {
        crate::text::layout::WrapControl {
            white_space: self.white_space,
            overflow_wrap: self.overflow_wrap,
            word_break: self.word_break,
            text_wrap: self.text_wrap,
        }
    }
}

/// 编辑控件保留每个空格和换行，以便从光标字节偏移定位到排版结果。
pub fn control_wrap_control(s: &ResolvedStyle) -> crate::text::layout::WrapControl {
    let mut wc = s.wrap_control();
    let wrap_off = matches!(s.white_space, WhiteSpace::Nowrap | WhiteSpace::Pre);
    wc.white_space = if wrap_off {
        WhiteSpace::Pre
    } else {
        WhiteSpace::PreWrap
    };
    wc
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn as_corners_resolves_length_and_percent() {
        let mut br = BorderRadius::default();
        br.corners[0] = CornerRadius {
            h: LengthPercentage::length(10.0),
            v: LengthPercentage::length(10.0),
        };
        br.corners[1] = CornerRadius {
            h: LengthPercentage::percent(0.5),
            v: LengthPercentage::percent(0.5),
        };
        let c = br.as_corners(200.0, 100.0);
        assert_eq!(c[0], (10.0, 10.0), "TL px 不变");
        assert_eq!(c[1], (100.0, 50.0), "TR 50% → h=200×0.5=100, v=100×0.5=50");
        assert_eq!(c[2], (0.0, 0.0), "BR 默认 0");
    }

    #[test]
    fn border_style_defaults_to_none() {
        let s = ResolvedStyle::default();
        assert_eq!(s.border_style, [BorderStyle::None; 4]);
    }

    #[test]
    fn border_style_bincode_roundtrip() {
        for style in [BorderStyle::None, BorderStyle::Solid, BorderStyle::Dashed] {
            let mut s = ResolvedStyle::default();
            s.border_style = [style; 4];
            let bytes = bincode::serialize(&s).expect("serialize");
            let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
            assert_eq!(back.border_style, [style; 4], "{style:?} round-trip");
            assert_eq!(back, s, "全字段 round-trip 仍相等 ({style:?})");
        }
    }

    #[test]
    fn border_style_is_one_byte() {
        assert_eq!(std::mem::size_of::<BorderStyle>(), 1);
    }

    #[test]
    fn default_is_sane() {
        let s = ResolvedStyle::default();
        assert_eq!(s.opacity, 1.0);
        assert_eq!(s.font_size, 16.0);
        assert_eq!(
            s.overflow_x,
            OverflowMode::Visible,
            "overflow_x 默认 Visible"
        );
        assert_eq!(
            s.overflow_y,
            OverflowMode::Visible,
            "overflow_y 默认 Visible"
        );
        assert_eq!(s.taffy_style.flex_direction, taffy::FlexDirection::Row);
    }

    #[test]
    fn resolved_style_bincode_roundtrip_preserves_all_fields() {
        let mut s = ResolvedStyle::default();
        s.taffy_style.flex_direction = taffy::FlexDirection::Row;
        s.taffy_style.padding = taffy::geometry::Rect::length(7.0_f32);
        s.background_color = Some([0.1, 0.2, 0.3, 0.4]);
        s.border_color = [Some([0.5, 0.6, 0.7, 0.8]); 4];
        s.opacity = 0.5;
        s.overflow_x = OverflowMode::Hidden;
        s.overflow_y = OverflowMode::Hidden;
        s.color = [1.0, 0.0, 0.0, 1.0];
        s.font_size = 48.0;
        s.font_family = Some("DejaVuSans".to_string());
        s.font_weight = 700;
        s.text_align = TextAlign::Center;
        s.line_height = 1.5;
        s.letter_spacing = 2.0;
        s.white_space = WhiteSpace::Nowrap;
        s.order = 5;
        s.background_image = Some("icons/home.png".to_string());
        s.background_size = BackgroundSize::Cover;
        s.border_radius = BorderRadius {
            corners: [
                CornerRadius {
                    h: LengthPercentage::length(12.0),
                    v: LengthPercentage::length(12.0),
                },
                CornerRadius {
                    h: LengthPercentage::length(0.0),
                    v: LengthPercentage::length(0.0),
                },
                CornerRadius {
                    h: LengthPercentage::percent(0.25),
                    v: LengthPercentage::percent(0.25),
                },
                CornerRadius {
                    h: LengthPercentage::length(4.0),
                    v: LengthPercentage::length(2.0),
                },
            ],
        };
        s.transition = vec![TransitionSpec {
            prop: Some(crate::tween::TweenProp::Opacity),
            duration: 0.3,
            ease: crate::tween::Ease::Linear,
            delay: 0.0,
        }];
        s.animation = vec![AnimationSpec {
            name: "fadeIn".into(),
            duration: 0.5,
            delay: 0.1,
            iteration_count: None,
            direction: AnimationDirection::AlternateReverse,
            fill_mode: AnimationFillMode::Both,
            timing_function: crate::tween::Ease::Step { start: true },
            play_state: AnimationPlayState::Paused,
        }];
        s.text_effects = vec![crate::text::font_effect::FontEffect::Shadow {
            ox: 2.0,
            oy: 2.0,
            blur: 4.0,
            color: [0.0, 0.0, 0.0, 1.0],
        }];

        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");

        assert_eq!(back, s, "全字段经 bincode round-trip 应相等");
    }

    #[test]
    fn animation_enums_are_one_byte() {
        assert_eq!(std::mem::size_of::<AnimationDirection>(), 1);
        assert_eq!(std::mem::size_of::<AnimationFillMode>(), 1);
        assert_eq!(std::mem::size_of::<AnimationPlayState>(), 1);
    }

    #[test]
    fn animation_enums_defaults_are_semantic() {
        assert_eq!(AnimationDirection::default(), AnimationDirection::Normal);
        assert_eq!(AnimationFillMode::default(), AnimationFillMode::None);
        assert_eq!(AnimationPlayState::default(), AnimationPlayState::Running);
    }

    #[test]
    fn background_image_size_default() {
        let s = ResolvedStyle::default();
        assert_eq!(s.background_image, None, "默认无背景图");
        assert_eq!(s.background_size, BackgroundSize::Auto, "使用图像原始尺寸");
    }

    #[test]
    fn background_size_bincode_roundtrip() {
        let mut s = ResolvedStyle::default();
        s.background_size = BackgroundSize::Contain;
        s.background_image = Some("a.png".into());
        let bytes = bincode::serialize(&s).unwrap();
        let back: ResolvedStyle = bincode::deserialize(&bytes).unwrap();
        assert_eq!(back.background_size, BackgroundSize::Contain);
        assert_eq!(back.background_image.as_deref(), Some("a.png"));
        assert_eq!(back, s, "新字段 round-trip 全等");
    }

    #[test]
    fn border_radius_default_is_zero() {
        let s = ResolvedStyle::default();
        for c in &s.border_radius.corners {
            assert_eq!(c.h, LengthPercentage::length(0.0), "默认水平半径 0");
            assert_eq!(c.v, LengthPercentage::length(0.0), "默认垂直半径 0");
        }
    }

    #[test]
    fn border_radius_bincode_roundtrip() {
        let mut s = ResolvedStyle::default();
        s.border_radius = BorderRadius {
            corners: [
                CornerRadius {
                    h: LengthPercentage::length(8.0),
                    v: LengthPercentage::length(8.0),
                },
                CornerRadius {
                    h: LengthPercentage::length(10.0),
                    v: LengthPercentage::length(5.0),
                },
                CornerRadius {
                    h: LengthPercentage::percent(0.5),
                    v: LengthPercentage::percent(0.5),
                },
                CornerRadius {
                    h: LengthPercentage::length(0.0),
                    v: LengthPercentage::length(0.0),
                },
            ],
        };
        let bytes = bincode::serialize(&s).unwrap();
        let back: ResolvedStyle = bincode::deserialize(&bytes).unwrap();
        assert_eq!(
            back.border_radius, s.border_radius,
            "border_radius 经 bincode round-trip 应相等"
        );
    }

    #[test]
    fn default_touchable_is_true() {
        assert!(
            ResolvedStyle::default().touchable,
            "touchable 默认 true（pointer-events:auto）"
        );
    }

    #[test]
    fn touchable_bincode_roundtrip() {
        let mut s = ResolvedStyle::default();
        s.touchable = false;
        let bytes = bincode::serialize(&s).unwrap();
        let back: ResolvedStyle = bincode::deserialize(&bytes).unwrap();
        assert!(!back.touchable);
        assert_eq!(back, s, "加字段后全字段 round-trip 仍相等");
    }

    #[test]
    fn local_transform_default_is_identity_matrix() {
        let t = LocalTransform::default();
        assert!(t.is_identity(), "默认 transform = identity 矩阵");
    }

    #[test]
    fn resolved_style_transform_bincode_roundtrip() {
        let mut s = ResolvedStyle::default();
        s.transform = crate::transform::from_rotate(0.5).into();
        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(
            back.transform, s.transform,
            "transform 经 bincode round-trip"
        );
    }

    #[test]
    fn overflow_default_is_visible_both_axes() {
        let s = ResolvedStyle::default();
        assert_eq!(s.overflow_x, OverflowMode::Visible);
        assert_eq!(s.overflow_y, OverflowMode::Visible);
    }

    #[test]
    fn overflow_mode_is_one_byte() {
        assert_eq!(std::mem::size_of::<OverflowMode>(), 1);
    }

    #[test]
    fn overflow_hidden_bincode_roundtrip() {
        let mut s = ResolvedStyle::default();
        s.overflow_x = OverflowMode::Hidden;
        s.overflow_y = OverflowMode::Scroll;
        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(back.overflow_x, OverflowMode::Hidden);
        assert_eq!(back.overflow_y, OverflowMode::Scroll);
        assert_eq!(back, s, "overflow 字段 round-trip 全等");
    }

    #[test]
    fn color_filter_default_is_none() {
        let s = ResolvedStyle::default();
        assert!(s.color_filter.is_none(), "默认无 color_filter");
        assert!(s.border_image_source.is_none());
    }

    #[test]
    fn color_filter_bincode_roundtrip() {
        let mut s = ResolvedStyle::default();
        s.color_filter = crate::style::color_filter::FilterList::parse("grayscale(.7) invert(.3)");
        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(back.color_filter, s.color_filter, "color_filter round-trip");
        assert_eq!(back, s, "加字段后全字段 round-trip 仍相等");
    }

    #[test]
    fn border_image_slice_bincode_roundtrip() {
        let mut s = ResolvedStyle::default();
        s.border_image_slice = crate::style::mapping::parse_slice("2 4 6 8 fill").unwrap();
        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(
            back.border_image_slice, s.border_image_slice,
            "slice round-trip"
        );
        assert_eq!(back, s, "加字段后全字段 round-trip 仍相等");
    }

    #[test]
    fn background_gradient_default_is_none() {
        assert!(
            ResolvedStyle::default().background_gradient.is_none(),
            "默认无渐变"
        );
    }

    #[test]
    fn background_gradient_bincode_roundtrip() {
        let cases = vec![
            Gradient::Linear {
                angle_deg: 137.0,
                stops: vec![
                    GradientStop {
                        color: [0.1, 0.2, 0.3, 0.4],
                        pos: 0.0,
                    },
                    GradientStop {
                        color: [0.5, 0.6, 0.7, 0.8],
                        pos: 1.0,
                    },
                ],
            },
            Gradient::Linear {
                angle_deg: 0.0,
                stops: vec![
                    GradientStop {
                        color: [1.0, 0.0, 0.0, 1.0],
                        pos: 0.0,
                    },
                    GradientStop {
                        color: [0.0, 1.0, 0.0, 0.5],
                        pos: 0.25,
                    },
                    GradientStop {
                        color: [0.0, 0.0, 1.0, 1.0],
                        pos: 1.0,
                    },
                ],
            },
            Gradient::Radial {
                extent: RadialExtent::Explicit(Some(1100.0), Some(560.0)),
                shape: RadialShape::Ellipse,
                center: [GradCoord::Pct(0.82), GradCoord::Pct(-0.12)],
                stops: vec![
                    GradientStop {
                        color: [0.37, 0.71, 0.83, 0.1],
                        pos: 0.0,
                    },
                    GradientStop {
                        color: [0.0; 4],
                        pos: 0.6,
                    },
                ],
            },
            Gradient::Radial {
                extent: RadialExtent::ClosestSide,
                shape: RadialShape::Circle,
                center: [GradCoord::Pct(0.5), GradCoord::Px(40.0)],
                stops: vec![GradientStop {
                    color: [0.9, 0.9, 0.1, 1.0],
                    pos: 0.5,
                }],
            },
        ];
        for g in cases {
            let mut s = ResolvedStyle::default();
            s.background_gradient = Some(g);
            let bytes = bincode::serialize(&s).expect("serialize");
            let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
            assert_eq!(
                back.background_gradient, s.background_gradient,
                "gradient round-trip"
            );
            assert_eq!(back, s, "全字段 round-trip 仍相等");
        }
    }

    #[test]
    fn background_clip_text_default_is_false() {
        assert!(
            !ResolvedStyle::default().background_clip_text,
            "默认 background_clip_text = false"
        );
    }

    #[test]
    fn background_clip_text_bincode_roundtrip() {
        for v in [false, true] {
            let mut s = ResolvedStyle::default();
            s.background_clip_text = v;
            let bytes = bincode::serialize(&s).expect("serialize");
            let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
            assert_eq!(
                back.background_clip_text, v,
                "background_clip_text round-trip {v}"
            );
            assert_eq!(back, s, "全字段 round-trip 仍相等 ({v})");
        }
    }

    #[test]
    fn inherited_set_bincode_roundtrip() {
        let mut s = ResolvedStyle::default();
        s.inherited_set = InheritedSet(0b0000_0011);
        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(back.inherited_set, s.inherited_set);
        assert_eq!(back, s, "full round-trip equal");
    }

    #[test]
    fn caret_selection_colors_default_none() {
        let s = ResolvedStyle::default();
        assert!(
            s.caret_color.is_none(),
            "caret_color 默认 None（回退 color）"
        );
        assert!(
            s.selection_background.is_none(),
            "selection_background 默认 None（回退蓝半透）"
        );
        assert!(
            s.selection_color.is_none(),
            "selection_color 默认 None（回退白）"
        );
    }

    #[test]
    fn caret_selection_colors_bincode_roundtrip() {
        let mut s = ResolvedStyle::default();
        s.caret_color = Some([0.1, 0.2, 0.3, 1.0]);
        s.selection_background = Some([0.0, 0.5, 0.0, 0.7]);
        s.selection_color = Some([1.0, 1.0, 0.0, 1.0]);
        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(back.caret_color, s.caret_color);
        assert_eq!(back.selection_background, s.selection_background);
        assert_eq!(back.selection_color, s.selection_color);
        assert_eq!(back, s, "加字段后全字段 round-trip 仍相等");
    }

    #[test]
    fn text_decoration_default_none_and_bincode_roundtrip() {
        assert_eq!(
            ResolvedStyle::default().text_decoration,
            TextDecoration::None
        );
        let mut s = ResolvedStyle::default();
        s.text_decoration = TextDecoration::Underline;
        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(back.text_decoration, TextDecoration::Underline);
        assert_eq!(back, s, "加字段后全字段 round-trip 仍相等");
        assert_eq!(std::mem::size_of::<TextDecoration>(), 1);
    }

    #[test]
    fn cursor_default_auto_and_bincode_roundtrip() {
        assert_eq!(ResolvedStyle::default().cursor, CursorStyle::Auto);
        let mut s = ResolvedStyle::default();
        s.cursor = CursorStyle::Pointer;
        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(back.cursor, CursorStyle::Pointer);
        assert_eq!(back, s, "加字段后全字段 round-trip 仍相等");
        s.cursor = CursorStyle::Hidden;
        let bytes = bincode::serialize(&s).expect("serialize");
        let back: ResolvedStyle = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(back.cursor, CursorStyle::Hidden);
        assert_eq!(std::mem::size_of::<CursorStyle>(), 1);
    }
}

#[test]
fn clip_path_circle_percent_resolves_diagonal() {
    let d = ClipPathDecl::Circle {
        radius: LengthPercentage::percent(0.5),
        cx: LengthPercentage::percent(0.5),
        cy: LengthPercentage::percent(0.5),
    };
    match d.resolve(100.0, 100.0) {
        ClipShape::Circle { cx, cy, r } => {
            assert!((r - 50.0).abs() < 1e-4, "正方形 circle(50%) 内切，得 {r}");
            assert!((cx - 50.0).abs() < 1e-4 && (cy - 50.0).abs() < 1e-4);
        }
        _ => panic!("resolve 形错"),
    }
    match d.resolve(200.0, 100.0) {
        ClipShape::Circle { r, .. } => {
            let expect = (50000.0f32.sqrt() / std::f32::consts::SQRT_2) * 0.5;
            assert!((r - expect).abs() < 1e-3, "得 {r} 期望 {expect}");
        }
        _ => panic!(),
    }
}

#[test]
fn clip_path_polygon_resolve_and_contains() {
    let lp = |p: f32| taffy::style::LengthPercentage::percent(p);
    let d = ClipPathDecl::Polygon {
        points: vec![
            (lp(0.5), lp(0.0)),
            (lp(1.0), lp(0.5)),
            (lp(0.5), lp(1.0)),
            (lp(0.0), lp(0.5)),
        ],
    };
    let shape = d.resolve(200.0, 100.0);
    match &shape {
        ClipShape::Polygon { points } => {
            assert!((points[0].0 - 100.0).abs() < 1e-4, "x % 按宽");
            assert!((points[1].1 - 50.0).abs() < 1e-4, "y % 按高");
        }
        _ => panic!(),
    }
    assert!(shape.contains(100.0, 50.0), "菱形心在内");
    assert!(
        shape.contains(100.0, 49.0) && shape.contains(99.0, 50.0),
        "心邻域在内"
    );
    assert!(!shape.contains(10.0, 10.0), "左上角在菱形外");
    assert!(!shape.contains(190.0, 90.0), "右下角在菱形外");
    let c = ClipShape::Circle {
        cx: 50.0,
        cy: 50.0,
        r: 50.0,
    };
    assert!(c.contains(50.0, 50.0) && c.contains(99.9, 50.0));
    assert!(!c.contains(100.1, 50.0) && !c.contains(10.0, 10.0));
}

#[test]
fn point_in_rounded_rect_and_clamp() {
    let zero = [(0.0f32, 0.0f32); 4];
    assert!(point_in_rounded_rect(5.0, 5.0, 100.0, 100.0, &zero));
    assert!(!point_in_rounded_rect(-0.1, 5.0, 100.0, 100.0, &zero));
    let radii = [(20.0f32, 20.0f32); 4];
    assert!(
        point_in_rounded_rect(50.0, 0.5, 100.0, 100.0, &radii),
        "顶边中含"
    );
    assert!(
        !point_in_rounded_rect(2.0, 2.0, 100.0, 100.0, &radii),
        "TL 角带椭圆外不含（(2,2) 距圆心 (20,20) 为 25.5 > 20）"
    );
    assert!(
        point_in_rounded_rect(20.0, 20.0, 100.0, 100.0, &radii),
        "角圆心上含"
    );
    let clamped = clamp_corner_radii(100.0, 100.0, &[(100.0, 100.0); 4]);
    assert!((clamped[0].0 - 50.0).abs() < 1e-4, "100% 钳成 50");
    assert!(
        !point_in_rounded_rect(1.0, 1.0, 100.0, 100.0, &clamped),
        "钳后角外不含"
    );
    assert!(
        point_in_rounded_rect(50.0, 0.5, 100.0, 100.0, &clamped),
        "边中含"
    );
}
