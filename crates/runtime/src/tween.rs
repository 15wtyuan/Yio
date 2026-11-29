//! 时间驱动的样式补间，与关键帧共用缓动函数和插值规则。

use crate::event::Signal;
use serde::{Deserialize, Serialize};

/// 属性编号属于宿主 ABI。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum TweenProp {
    Opacity = 0,
    Translate = 1,
    Scale = 2,
    Rotation = 3,
    BgColor = 4,
    TextColor = 5,
    /// 整个变换用一个补间插值，以免多个通道分别写入同一矩阵。
    Transform = 6,
    /// 宽、高的端点保存值及 CSS 单位编号。两端的单位必须一致。
    Width = 7,
    Height = 8,
    FlexGrow = 9,
    /// 阴影列表独立保存，可变长度的载荷不占用定长数值缓冲区。
    BoxShadow = 10,
    Filter = 11,
}

impl TweenProp {
    pub fn try_from(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::Opacity),
            1 => Some(Self::Translate),
            2 => Some(Self::Scale),
            3 => Some(Self::Rotation),
            4 => Some(Self::BgColor),
            5 => Some(Self::TextColor),
            6 => Some(Self::Transform),
            7 => Some(Self::Width),
            8 => Some(Self::Height),
            9 => Some(Self::FlexGrow),
            10 => Some(Self::BoxShadow),
            11 => Some(Self::Filter),
            _ => None,
        }
    }
}

pub fn prop_value_size(prop: TweenProp) -> u8 {
    match prop {
        TweenProp::Opacity | TweenProp::Rotation | TweenProp::FlexGrow => 1,
        TweenProp::Translate | TweenProp::Scale | TweenProp::Width | TweenProp::Height => 2,
        TweenProp::BgColor | TweenProp::TextColor => 4,
        TweenProp::Transform => 5,
        TweenProp::BoxShadow | TweenProp::Filter => 0,
    }
}

/// CSS 缓动关键字对应的三次贝塞尔控制点。
pub const EASE_BEZIER: [f32; 4] = [0.25, 0.1, 0.25, 1.0];
pub const EASE_IN_BEZIER: [f32; 4] = [0.42, 0.0, 1.0, 1.0];
pub const EASE_OUT_BEZIER: [f32; 4] = [0.0, 0.0, 0.58, 1.0];
pub const EASE_IN_OUT_BEZIER: [f32; 4] = [0.42, 0.0, 0.58, 1.0];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Ease {
    Linear = 0,
    QuadIn = 1,
    QuadOut = 2,
    QuadInOut = 3,
    CubicIn = 4,
    CubicOut = 5,
    CubicInOut = 6,
    BackIn = 7,
    BackOut = 8,
    BackInOut = 9,
    Step {
        start: bool,
    },
    /// x 控制点须在 0 到 1 之间；y 允许超出这个范围以表达过冲。
    CubicBezier {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    ElasticIn,
    ElasticOut,
    ElasticInOut,
    BounceIn,
    BounceOut,
    BounceInOut,
}

/// 宿主传输函数编号及参数，带参数的变体经 ease_from_ffi 解码。
pub mod ease_ffi {
    pub const LINEAR: u32 = 0;
    pub const QUAD_IN: u32 = 1;
    pub const QUAD_OUT: u32 = 2;
    pub const QUAD_IN_OUT: u32 = 3;
    pub const CUBIC_IN: u32 = 4;
    pub const CUBIC_OUT: u32 = 5;
    pub const CUBIC_IN_OUT: u32 = 6;
    pub const BACK_IN: u32 = 7;
    pub const BACK_OUT: u32 = 8;
    pub const BACK_IN_OUT: u32 = 9;
    pub const STEP_END: u32 = 10;
    pub const STEP_START: u32 = 11;
    /// params = [x1, y1, x2, y2]
    pub const CUBIC_BEZIER: u32 = 12;
    pub const ELASTIC_IN: u32 = 13;
    pub const ELASTIC_OUT: u32 = 14;
    pub const ELASTIC_IN_OUT: u32 = 15;
    pub const BOUNCE_IN: u32 = 16;
    pub const BOUNCE_OUT: u32 = 17;
    pub const BOUNCE_IN_OUT: u32 = 18;
}

/// 无法识别的编号或无效控制点返回 None。
pub fn ease_from_ffi(kind: u32, params: [f32; 4]) -> Option<Ease> {
    use ease_ffi::*;
    Some(match kind {
        LINEAR => Ease::Linear,
        QUAD_IN => Ease::QuadIn,
        QUAD_OUT => Ease::QuadOut,
        QUAD_IN_OUT => Ease::QuadInOut,
        CUBIC_IN => Ease::CubicIn,
        CUBIC_OUT => Ease::CubicOut,
        CUBIC_IN_OUT => Ease::CubicInOut,
        BACK_IN => Ease::BackIn,
        BACK_OUT => Ease::BackOut,
        BACK_IN_OUT => Ease::BackInOut,
        STEP_END => Ease::Step { start: false },
        STEP_START => Ease::Step { start: true },
        CUBIC_BEZIER => {
            let [x1, y1, x2, y2] = params;
            if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
                return None;
            }
            Ease::CubicBezier { x1, y1, x2, y2 }
        }
        ELASTIC_IN => Ease::ElasticIn,
        ELASTIC_OUT => Ease::ElasticOut,
        ELASTIC_IN_OUT => Ease::ElasticInOut,
        BOUNCE_IN => Ease::BounceIn,
        BOUNCE_OUT => Ease::BounceOut,
        BOUNCE_IN_OUT => Ease::BounceInOut,
        _ => return None,
    })
}

impl Ease {
    pub fn try_from(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::Linear),
            1 => Some(Self::QuadIn),
            2 => Some(Self::QuadOut),
            3 => Some(Self::QuadInOut),
            4 => Some(Self::CubicIn),
            5 => Some(Self::CubicOut),
            6 => Some(Self::CubicInOut),
            7 => Some(Self::BackIn),
            8 => Some(Self::BackOut),
            9 => Some(Self::BackInOut),
            _ => None,
        }
    }
}

const OVERSHOOT: f32 = 1.70158;

impl Ease {
    /// 非正时长立即到达终点。过冲曲线允许进度超过 1。
    pub fn evaluate(self, t: f32, dur: f32) -> f32 {
        if dur <= 0.0 {
            return 1.0;
        }
        match self {
            Ease::Linear => t / dur,
            Ease::QuadIn => {
                let t = t / dur;
                t * t
            }
            Ease::QuadOut => {
                let t = t / dur;
                -t * (t - 2.0)
            }
            Ease::QuadInOut => {
                let t = t / (dur * 0.5);
                if t < 1.0 {
                    0.5 * t * t
                } else {
                    let t = t - 1.0;
                    -0.5 * (t * (t - 2.0) - 1.0)
                }
            }
            Ease::CubicIn => {
                let t = t / dur;
                t * t * t
            }
            Ease::CubicOut => {
                let t = t / dur - 1.0;
                t * t * t + 1.0
            }
            Ease::CubicInOut => {
                let t = t / (dur * 0.5);
                if t < 1.0 {
                    0.5 * t * t * t
                } else {
                    let t = t - 2.0;
                    0.5 * (t * t * t + 2.0)
                }
            }
            Ease::BackIn => {
                let t = t / dur;
                t * t * ((OVERSHOOT + 1.0) * t - OVERSHOOT)
            }
            Ease::BackOut => {
                let t = t / dur - 1.0;
                t * t * ((OVERSHOOT + 1.0) * t + OVERSHOOT) + 1.0
            }
            Ease::BackInOut => {
                let s = OVERSHOOT * 1.525;
                let t = t / (dur * 0.5);
                if t < 1.0 {
                    0.5 * (t * t * ((s + 1.0) * t - s))
                } else {
                    let t = t - 2.0;
                    0.5 * (t * t * ((s + 1.0) * t + s) + 2.0)
                }
            }
            Ease::Step { start } => {
                if start || t >= dur {
                    1.0
                } else {
                    0.0
                }
            }
            Ease::CubicBezier { x1, y1, x2, y2 } => {
                let p = (t / dur).clamp(0.0, 1.0);
                cubic_bezier_y(p, x1, y1, x2, y2)
            }
            Ease::ElasticIn => {
                let p = t / dur;
                if p == 0.0 || p == 1.0 {
                    p
                } else {
                    -(2.0f32.powf(10.0 * p - 10.0))
                        * ((p * 10.0 - 10.75) * (std::f32::consts::TAU / 3.0)).sin()
                }
            }
            Ease::ElasticOut => {
                let p = t / dur;
                if p == 0.0 || p == 1.0 {
                    p
                } else {
                    2.0f32.powf(-10.0 * p)
                        * ((p * 10.0 - 0.75) * (std::f32::consts::TAU / 3.0)).sin()
                        + 1.0
                }
            }
            Ease::ElasticInOut => {
                let p = t / dur;
                if p == 0.0 || p == 1.0 {
                    p
                } else if p < 0.5 {
                    -(2.0f32.powf(20.0 * p - 10.0))
                        * ((20.0 * p - 11.125) * (std::f32::consts::TAU / 4.5)).sin()
                        * 0.5
                } else {
                    2.0f32.powf(-20.0 * p + 10.0)
                        * ((20.0 * p - 11.125) * (std::f32::consts::TAU / 4.5)).sin()
                        * 0.5
                        + 1.0
                }
            }
            Ease::BounceIn => 1.0 - bounce_out(1.0 - t / dur),
            Ease::BounceOut => bounce_out(t / dur),
            Ease::BounceInOut => {
                let p = t / dur;
                if p < 0.5 {
                    (1.0 - bounce_out(1.0 - 2.0 * p)) / 2.0
                } else {
                    (1.0 + bounce_out(2.0 * p - 1.0)) / 2.0
                }
            }
        }
    }
}

fn bounce_out(p: f32) -> f32 {
    const N1: f32 = 7.5625;
    const D1: f32 = 2.75;
    if p < 1.0 / D1 {
        N1 * p * p
    } else if p < 2.0 / D1 {
        let p = p - 1.5 / D1;
        N1 * p * p + 0.75
    } else if p < 2.5 / D1 {
        let p = p - 2.25 / D1;
        N1 * p * p + 0.9375
    } else {
        let p = p - 2.625 / D1;
        N1 * p * p + 0.984375
    }
}

/// 对给定的横向进度先求曲线参数，再取 y。牛顿迭代失效时改用二分法。
fn cubic_bezier_y(p: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let dx = |u: f32| {
        3.0 * (1.0 - u) * (1.0 - u) * x1
            + 6.0 * (1.0 - u) * u * (x2 - x1)
            + 3.0 * u * u * (1.0 - x2)
    };
    let bx =
        |u: f32| 3.0 * (1.0 - u) * (1.0 - u) * u * x1 + 3.0 * (1.0 - u) * u * u * x2 + u * u * u;
    let by =
        |u: f32| 3.0 * (1.0 - u) * (1.0 - u) * u * y1 + 3.0 * (1.0 - u) * u * u * y2 + u * u * u;
    let mut u = p;
    for _ in 0..4 {
        let x = bx(u) - p;
        let d = dx(u);
        if d.abs() < 1e-6 {
            break;
        }
        u -= x / d;
        if !(0.0..=1.0).contains(&u) {
            break;
        }
    }
    if !(0.0..=1.0).contains(&u) || (bx(u) - p).abs() > 1e-4 {
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            u = (lo + hi) * 0.5;
            if bx(u) < p {
                lo = u;
            } else {
                hi = u;
            }
        }
    }
    by(u)
}

/// 只使用各属性所需的前几个分量。
pub type TweenValue = [f32; 8];

pub fn lerp_n(a: &TweenValue, b: &TweenValue, t: f32, n: usize) -> TweenValue {
    let mut out = [0.0; 8];
    for i in 0..n.min(8) {
        out[i] = a[i] + (b[i] - a[i]) * t;
    }
    out
}

#[derive(Debug, Clone)]
pub struct TweenSpec {
    pub prop: TweenProp,
    pub start: TweenValue,
    pub end: TweenValue,
    pub ease: Ease,
    pub delay: f32,
    pub duration: f32,
    pub tag: u32,
    /// 额外播放次数，0 表示只播放一遍。
    pub repeat: u32,
    /// 奇数次重播时反向。
    pub yoyo: bool,
    pub data: Option<Box<TweenData>>,
}

impl TweenSpec {
    pub fn new(prop: TweenProp, start: TweenValue, end: TweenValue) -> Self {
        Self {
            prop,
            start,
            end,
            ease: Ease::Linear,
            delay: 0.0,
            duration: 0.3,
            tag: 0,
            repeat: 0,
            yoyo: false,
            data: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TweenData {
    Filter {
        start: crate::style::color_filter::FilterList,
        end: crate::style::color_filter::FilterList,
    },
    BoxShadow {
        start: Vec<crate::style::resolved::BoxShadow>,
        end: Vec<crate::style::resolved::BoxShadow>,
    },
    Transform {
        start: crate::style::transform_list::TransformList,
        end: crate::style::transform_list::TransformList,
    },
}

#[derive(Debug, Clone)]
pub struct TransitionRequest {
    pub node: crate::scene::node::NodeId,
    pub prop: TweenProp,
    /// 变换依次存储 tx、ty、sx、sy、旋转角，宽高存储值和单位编号。
    pub start: [f32; 5],
    pub end: [f32; 5],
    pub ease: Ease,
    pub delay: f32,
    pub duration: f32,
    pub data: Option<Box<TweenData>>,
}

use crate::event::UiEvent;
use crate::scene::node::{AnimTable, NodeId, Scene};
use crate::transform::{self};

#[derive(Debug, Clone)]
pub(crate) struct Tween {
    pub(crate) node: NodeId,
    spec: TweenSpec,
    elapsed: f32,
    reversal: Option<Reversal>,
}

#[derive(Debug, Clone, PartialEq)]
enum TransitionValue {
    Filter(crate::style::color_filter::FilterList),
    Numbers(TweenValue),
    Shadows(Vec<crate::style::resolved::BoxShadow>),
    Transform(crate::style::transform_list::TransformList),
}

impl TweenSpec {
    fn endpoint(&self, at_end: bool) -> TransitionValue {
        match self.data.as_deref() {
            Some(TweenData::Filter { start, end }) => {
                TransitionValue::Filter(if at_end { end } else { start }.clone())
            }
            Some(TweenData::BoxShadow { start, end }) => {
                TransitionValue::Shadows(if at_end { end } else { start }.clone())
            }
            Some(TweenData::Transform { start, end }) => {
                TransitionValue::Transform(if at_end { end } else { start }.clone())
            }
            None => TransitionValue::Numbers(if at_end { self.end } else { self.start }),
        }
    }
}

#[derive(Debug, Clone)]
struct Reversal {
    start: TransitionValue,
    factor: f32,
}

fn transition_progress(spec: &TweenSpec, elapsed: f32) -> f32 {
    use crate::playback::{position, Phase};
    let cursor = position(elapsed, spec.delay, spec.duration, Some(1));
    match cursor.phase {
        Phase::Before => 0.0,
        Phase::Playing => spec.ease.evaluate(cursor.fraction, 1.0),
        Phase::Finished => 1.0,
    }
}

#[derive(Debug, Default)]
pub struct TweenManager {
    pub(crate) active: Vec<Tween>,
}

impl TweenManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.active.clear();
    }

    pub fn kill_node(&mut self, node: NodeId) {
        self.active.retain(|t| t.node != node);
    }

    pub(crate) fn kill_nodes(&mut self, retired: &std::collections::HashSet<NodeId>) {
        self.active.retain(|t| !retired.contains(&t.node));
    }

    pub fn kill(&mut self, node: NodeId, prop: TweenProp) {
        self.active
            .retain(|t| t.node != node || t.spec.prop != prop);
    }

    pub fn tween(&mut self, node: NodeId, spec: TweenSpec) {
        if !spec.duration.is_finite()
            || !spec.delay.is_finite()
            || (spec.prop == TweenProp::BoxShadow
                && !matches!(spec.data.as_deref(), Some(TweenData::BoxShadow { .. })))
            || (spec.prop == TweenProp::Filter
                && !matches!(spec.data.as_deref(),Some(TweenData::Filter { start, end }) if start.compatible(end)))
        {
            return;
        }
        self.kill(node, spec.prop);
        self.active.push(Tween {
            node,
            spec,
            elapsed: 0.0,
            reversal: None,
        });
    }

    pub(crate) fn cancel_unlisted_transitions(&mut self, scene: &mut Scene) {
        self.active.retain(|t| {
            if t.reversal.is_none() {
                return true;
            }
            let keep = scene.get(t.node).is_some_and(|n| {
                n.style
                    .transition
                    .iter()
                    .any(|spec| spec.prop.is_none_or(|p| p == t.spec.prop))
            });
            if !keep {
                scene.anim.clear_prop(t.node, t.spec.prop);
            }
            keep
        });
    }

    pub(crate) fn transition(&mut self, scene: &mut Scene, node: NodeId, mut spec: TweenSpec) {
        let old = self
            .active
            .iter()
            .find(|t| t.node == node && t.spec.prop == spec.prop);
        let end = spec.endpoint(true);
        let mut reversal = Reversal {
            start: spec.endpoint(false),
            factor: 1.0,
        };
        if let Some((old, previous)) = old.and_then(|t| Some((t, t.reversal.as_ref()?))) {
            if previous.start == end {
                // CSS Transitions 1, §3.1: repeated reversals keep the distance already traveled.
                reversal.factor = (transition_progress(&old.spec, old.elapsed) * previous.factor
                    + 1.0
                    - previous.factor)
                    .abs()
                    .min(1.0);
                reversal.start = old.spec.endpoint(true);
                spec.duration *= reversal.factor;
                if spec.delay < 0.0 {
                    spec.delay *= reversal.factor;
                }
            }
        }
        self.kill(node, spec.prop);
        if spec.duration + spec.delay <= 0.0 || spec.endpoint(false) == end {
            scene.anim.clear_prop(node, spec.prop);
            return;
        }
        apply(
            &mut scene.anim,
            node,
            spec.prop,
            &spec.start,
            &spec.end,
            spec.data.as_deref(),
            transition_progress(&spec, 0.0),
        );
        self.active.push(Tween {
            node,
            spec,
            elapsed: 0.0,
            reversal: Some(reversal),
        });
    }

    pub fn update(&mut self, dt: f32, scene: &mut Scene, out: &mut Vec<UiEvent>) {
        use crate::playback::{position, Phase};
        self.active.retain_mut(|t| {
            if scene.get(t.node).is_none() {
                return false;
            }
            let spec = &t.spec;
            t.elapsed += dt.max(0.0);
            let cursor = position(
                t.elapsed,
                spec.delay,
                spec.duration,
                Some(u64::from(spec.repeat) + 1),
            );
            if cursor.phase == Phase::Before {
                return true;
            }
            let finished = cursor.phase == Phase::Finished;
            let mut value = if finished {
                1.0
            } else {
                spec.ease.evaluate(cursor.fraction, 1.0)
            };
            if spec.yoyo && !cursor.cycle.is_multiple_of(2) {
                value = 1.0 - value;
            }
            apply(
                &mut scene.anim,
                t.node,
                spec.prop,
                &spec.start,
                &spec.end,
                spec.data.as_deref(),
                value,
            );
            if finished {
                if t.reversal.is_some() {
                    scene.anim.clear_prop(t.node, spec.prop);
                }
                out.push(UiEvent::new(
                    t.node,
                    Signal::TweenComplete {
                        property: spec.prop,
                        tag: spec.tag,
                    },
                ));
            }
            !finished
        });
    }
}

pub(crate) fn apply(
    anim: &mut AnimTable,
    node: NodeId,
    prop: TweenProp,
    start: &TweenValue,
    end: &TweenValue,
    data: Option<&TweenData>,
    n: f32,
) {
    let a = anim.ensure(node);
    let v = lerp_n(start, end, n, prop_value_size(prop) as usize);
    match prop {
        TweenProp::Opacity => a.opacity = Some(v[0]),
        TweenProp::Filter => {
            if let Some(TweenData::Filter { start, end }) = data {
                a.filter = Some(start.interpolate(end, n));
            }
        }
        TweenProp::Translate => a.transform = Some(transform::from_translate(v[0], v[1]).into()),
        TweenProp::Scale => a.transform = Some(transform::from_scale(v[0], v[1]).into()),
        TweenProp::Rotation => a.transform = Some(transform::from_rotate(v[0]).into()),
        TweenProp::Transform => {
            a.transform = Some(match data {
                Some(TweenData::Transform { start, end }) => start.interpolate(end, n).compose(),
                _ => transform::from_trs(v[0], v[1], v[2], v[3], v[4]).into(),
            })
        }
        TweenProp::BgColor => a.bg_color = Some([v[0], v[1], v[2], v[3]]),
        TweenProp::TextColor => a.text_color = Some([v[0], v[1], v[2], v[3]]),
        TweenProp::Width | TweenProp::Height => {
            let Some(domain) = crate::scene::animation::LenDomain::try_from_code(v[1] as u32)
            else {
                return;
            };
            let len = crate::scene::animation::AnimLen {
                domain,
                value: v[0],
            };
            match prop {
                TweenProp::Width => a.width = Some(len),
                _ => a.height = Some(len),
            }
        }
        TweenProp::FlexGrow => a.flex_grow = Some(v[0]),
        TweenProp::BoxShadow => {
            if let Some(TweenData::BoxShadow { start, end }) = data {
                a.box_shadow = Some(lerp_shadow_list(start, end, n));
            }
        }
    }
}

pub(crate) fn compatible_shadows(
    start: &[crate::style::resolved::BoxShadow],
    end: &[crate::style::resolved::BoxShadow],
) -> bool {
    start.iter().zip(end).all(|(a, b)| a.inset == b.inset)
}

/// 较短的列表用同类型的透明阴影补齐。任一对阴影的 inset 不同时整组在中点切换。
pub fn lerp_shadow_list(
    start: &[crate::style::resolved::BoxShadow],
    end: &[crate::style::resolved::BoxShadow],
    t: f32,
) -> Vec<crate::style::resolved::BoxShadow> {
    use crate::style::resolved::BoxShadow;
    if !compatible_shadows(start, end) {
        return (if t < 0.5 { start } else { end }).to_vec();
    }
    let n = start.len().max(end.len());
    let null = |inset: bool| BoxShadow {
        ox: 0.0,
        oy: 0.0,
        spread: 0.0,
        blur: 0.0,
        color: [0.0; 4],
        inset,
    };
    let pick = |list: &[BoxShadow], i: usize| list.get(i).copied();
    (0..n)
        .map(|i| {
            let (a, b) = (pick(start, i), pick(end, i));
            match (a, b) {
                (Some(mut x), Some(y)) => {
                    x.ox += (y.ox - x.ox) * t;
                    x.oy += (y.oy - x.oy) * t;
                    x.spread += (y.spread - x.spread) * t;
                    x.blur += (y.blur - x.blur) * t;
                    x.color = lerp_arr4(x.color, y.color, t);
                    x
                }
                (Some(mut x), None) => {
                    let e = null(x.inset);
                    x.ox += (e.ox - x.ox) * t;
                    x.oy += (e.oy - x.oy) * t;
                    x.spread += (e.spread - x.spread) * t;
                    x.blur += (e.blur - x.blur) * t;
                    x.color = lerp_arr4(x.color, e.color, t);
                    x
                }
                (None, Some(mut y)) => {
                    let s = null(y.inset);
                    y.ox = s.ox + (y.ox - s.ox) * t;
                    y.oy = s.oy + (y.oy - s.oy) * t;
                    y.spread = s.spread + (y.spread - s.spread) * t;
                    y.blur = s.blur + (y.blur - s.blur) * t;
                    y.color = lerp_arr4(s.color, y.color, t);
                    y
                }
                (None, None) => null(false),
            }
        })
        .collect()
}

fn lerp_arr4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(prop: TweenProp, start: [f32; 5], end: [f32; 5]) -> TweenSpec {
        TweenSpec {
            prop,
            start: pad5(start),
            end: pad5(end),
            ease: Ease::Linear,
            delay: 0.0,
            duration: 1.0,
            tag: 0,
            repeat: 0,
            yoyo: false,
            data: None,
        }
    }

    fn pad5(v: [f32; 5]) -> TweenValue {
        let mut out = [0.0; 8];
        out[..5].copy_from_slice(&v);
        out
    }

    #[test]
    fn prop_value_size_mapping() {
        assert_eq!(prop_value_size(TweenProp::Opacity), 1);
        assert_eq!(prop_value_size(TweenProp::Rotation), 1);
        assert_eq!(prop_value_size(TweenProp::Translate), 2);
        assert_eq!(prop_value_size(TweenProp::Scale), 2);
        assert_eq!(prop_value_size(TweenProp::BgColor), 4);
        assert_eq!(prop_value_size(TweenProp::TextColor), 4);
        assert_eq!(prop_value_size(TweenProp::Transform), 5);
        assert_eq!(prop_value_size(TweenProp::Width), 2);
        assert_eq!(prop_value_size(TweenProp::Height), 2);
        assert_eq!(prop_value_size(TweenProp::FlexGrow), 1);
        assert_eq!(prop_value_size(TweenProp::BoxShadow), 0);
    }

    #[test]
    fn lerp_n_leading_components_only() {
        let a = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        let b = [10.0; 8];
        let v = lerp_n(&a, &b, 0.5, 3);
        assert!((v[0] - 5.0).abs() < 1e-6);
        assert!((v[1] - 5.5).abs() < 1e-6);
        assert!((v[2] - 6.0).abs() < 1e-6);
        assert_eq!(v[3], 0.0, "n 之外分量不动（保持 0 槽）");
    }

    #[test]
    fn ease_endpoints_are_0_and_1() {
        let dur = 1.0;
        let beziers = [
            Ease::CubicBezier {
                x1: 0.25,
                y1: 0.1,
                x2: 0.25,
                y2: 1.0,
            },
            Ease::CubicBezier {
                x1: 0.42,
                y1: 0.0,
                x2: 1.0,
                y2: 1.0,
            },
            Ease::CubicBezier {
                x1: 0.0,
                y1: 0.0,
                x2: 0.58,
                y2: 1.0,
            },
        ];
        for ease in [
            Ease::Linear,
            Ease::QuadIn,
            Ease::QuadOut,
            Ease::QuadInOut,
            Ease::CubicIn,
            Ease::CubicOut,
            Ease::CubicInOut,
            Ease::BackIn,
            Ease::BackOut,
            Ease::BackInOut,
            Ease::ElasticIn,
            Ease::ElasticOut,
            Ease::ElasticInOut,
            Ease::BounceIn,
            Ease::BounceOut,
            Ease::BounceInOut,
        ]
        .into_iter()
        .chain(beziers)
        {
            assert!((ease.evaluate(0.0, dur)).abs() < 1e-4, "{:?}@0 != 0", ease);
            assert!(
                (ease.evaluate(dur, dur) - 1.0).abs() < 1e-4,
                "{:?}@dur != 1",
                ease
            );
        }
    }

    #[test]
    fn ease_dur_zero_returns_1() {
        assert_eq!(Ease::Linear.evaluate(0.5, 0.0), 1.0);
    }

    #[test]
    fn ease_step_jumps_at_start_or_end() {
        let dur = 1.0;
        assert_eq!(Ease::Step { start: true }.evaluate(0.0, dur), 1.0);
        assert_eq!(Ease::Step { start: true }.evaluate(0.5, dur), 1.0);
        assert_eq!(Ease::Step { start: false }.evaluate(0.0, dur), 0.0);
        assert_eq!(Ease::Step { start: false }.evaluate(0.5, dur), 0.0);
        assert_eq!(Ease::Step { start: false }.evaluate(dur, dur), 1.0);
        assert_eq!(Ease::Step { start: false }.evaluate(0.0, 0.0), 1.0);
    }

    #[test]
    fn cubic_bezier_matches_css_reference_values() {
        // CSS 的 ease 曲线在时间过半时约为 0.8024。
        let ease = Ease::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0,
        };
        let mid = ease.evaluate(0.5, 1.0);
        assert!((mid - 0.8024).abs() < 2e-3, "ease@0.5 ≈ 0.8024, got {mid}");
        let lin = Ease::CubicBezier {
            x1: 0.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        };
        for i in 0..=10 {
            let p = i as f32 / 10.0;
            assert!((lin.evaluate(p, 1.0) - p).abs() < 1e-3);
        }
    }

    #[test]
    fn cubic_bezier_overshoot_y_outside_unit() {
        let e = Ease::CubicBezier {
            x1: 0.3,
            y1: 1.5,
            x2: 0.7,
            y2: 1.5,
        };
        let mut max = 0.0f32;
        for i in 0..=100 {
            max = max.max(e.evaluate(i as f32 / 100.0, 1.0));
        }
        assert!(max > 1.0, "bezier y 越界 overshoot，got max {max}");
    }

    #[test]
    fn elastic_in_out_has_symmetric_displacement_and_a_continuous_midpoint() {
        for time in [0.25, 0.43, 0.49999] {
            let inward = Ease::ElasticInOut.evaluate(time, 1.0);
            let outward = Ease::ElasticInOut.evaluate(1.0 - time, 1.0);
            assert!((inward + outward - 1.0).abs() < 0.0001);
        }
        assert!((Ease::ElasticInOut.evaluate(0.49999, 1.0) - 0.5).abs() < 0.001);
    }

    #[test]
    fn elastic_bounce_shapes() {
        let mut over = false;
        for i in 0..100 {
            if Ease::ElasticOut.evaluate(i as f32 / 100.0, 1.0) > 1.0 {
                over = true;
            }
        }
        assert!(over, "ElasticOut 中段须 >1");
        let mut prev = 0.0f32;
        let mut bounced = false;
        for i in 1..=100 {
            let p = i as f32 / 100.0;
            let v = Ease::BounceOut.evaluate(p, 1.0);
            assert!((0.0..=1.0).contains(&v), "BounceOut 值域 [0,1]，got {v}");
            if v < prev {
                bounced = true;
            }
            prev = v;
        }
        assert!(bounced, "BounceOut 须有回落段");
    }

    #[test]
    fn ease_from_ffi_roundtrip_kinds() {
        use ease_ffi::*;
        assert_eq!(ease_from_ffi(LINEAR, [0.0; 4]), Some(Ease::Linear));
        assert_eq!(
            ease_from_ffi(STEP_START, [0.0; 4]),
            Some(Ease::Step { start: true })
        );
        assert_eq!(
            ease_from_ffi(CUBIC_BEZIER, [0.25, 0.1, 0.25, 1.0]),
            Some(Ease::CubicBezier {
                x1: 0.25,
                y1: 0.1,
                x2: 0.25,
                y2: 1.0
            })
        );
        assert_eq!(
            ease_from_ffi(CUBIC_BEZIER, [-0.1, 0.0, 1.0, 1.0]),
            None,
            "x1 越界 [0,1] 拒"
        );
        assert_eq!(ease_from_ffi(999, [0.0; 4]), None, "未知 kind 拒");
    }

    #[test]
    fn cubic_in_below_linear_below_cubic_out_at_mid() {
        let lin = Ease::Linear.evaluate(0.5, 1.0);
        let cin = Ease::CubicIn.evaluate(0.5, 1.0);
        let cout = Ease::CubicOut.evaluate(0.5, 1.0);
        assert!(
            cin < lin && lin < cout,
            "CubicIn({}) < Linear({}) < CubicOut({})",
            cin,
            lin,
            cout
        );
        assert!((cin - 0.125).abs() < 1e-5);
        assert!((cout - 0.875).abs() < 1e-5);
    }

    #[test]
    fn back_out_overshoots_above_1_mid() {
        let mut max_v = 0.0f32;
        for i in 0..100 {
            let t = i as f32 / 100.0;
            let v = Ease::BackOut.evaluate(t, 1.0);
            if v > max_v {
                max_v = v;
            }
        }
        assert!(
            max_v > 1.0,
            "BackOut 中段须 >1（overshoot），实达 {}",
            max_v
        );
    }

    #[test]
    fn back_in_undershoots_below_0_early() {
        let v = Ease::BackIn.evaluate(0.1, 1.0);
        assert!(v < 0.0, "BackIn 初段须 <0，得 {}", v);
    }

    use crate::input::EVT_TWEEN_COMPLETE;
    use crate::scene::node::{Node, NodeKind, Rect};

    fn one_node_scene() -> (Scene, NodeId) {
        let mut n = Node::default();
        n.kind = NodeKind::Container;
        n.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let scene = Scene::from_nodes(vec![n], vec![]);
        let id = scene.roots[0];
        (scene, id)
    }

    #[test]
    fn update_writes_opacity_override_per_tick() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            TweenSpec {
                tag: 42,
                ..spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0])
            },
        );
        let mut out = Vec::new();
        mgr.update(0.5, &mut s, &mut out);
        assert!(
            (s.anim.0.get(&nid).unwrap().opacity.unwrap() - 0.5).abs() < 1e-5,
            "半程 opacity=0.5"
        );
        assert!(out.is_empty(), "未结束 → 无 complete 事件");
    }

    #[test]
    fn update_emits_complete_with_tag_and_prop() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            TweenSpec {
                tag: 7,
                ..spec(
                    TweenProp::Scale,
                    [1.0, 1.0, 0.0, 0.0, 0.0],
                    [2.0, 3.0, 0.0, 0.0, 0.0],
                )
            },
        );
        let mut out = Vec::new();
        mgr.update(1.0, &mut s, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].kind(), EVT_TWEEN_COMPLETE);
        assert_eq!(
            out[0].signal,
            Signal::TweenComplete {
                property: TweenProp::Scale,
                tag: 7
            }
        );
        let m = s.anim.0.get(&nid).unwrap().transform.unwrap().matrix;
        assert!(
            (m[0] - 2.0).abs() < 1e-5 && (m[3] - 3.0).abs() < 1e-5,
            "末值 scale(2,3)"
        );
        let mut out2 = Vec::new();
        mgr.update(1.0, &mut s, &mut out2);
        assert!(out2.is_empty(), "完成后不再产事件");
    }

    #[test]
    fn update_repeat_plays_multiple_cycles() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            TweenSpec {
                repeat: 2,
                ..spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0])
            },
        );
        let mut out = Vec::new();
        mgr.update(0.5, &mut s, &mut out);
        assert!(
            (s.anim.0.get(&nid).unwrap().opacity.unwrap() - 0.5).abs() < 1e-5,
            "第 1 轮中点 0.5"
        );
        mgr.update(2.5, &mut s, &mut out);
        assert_eq!(out.len(), 1, "3 轮跑满产 1 次 complete");
        assert!(
            (s.anim.0.get(&nid).unwrap().opacity.unwrap() - 1.0).abs() < 1e-5,
            "末值 = end"
        );
    }

    #[test]
    fn update_yoyo_alternates_direction() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            TweenSpec {
                repeat: 1,
                yoyo: true,
                ..spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0])
            },
        );
        let mut out = Vec::new();
        mgr.update(2.0, &mut s, &mut out);
        assert_eq!(out.len(), 1);
        assert!(
            (s.anim.0.get(&nid).unwrap().opacity.unwrap() - 0.0).abs() < 1e-5,
            "yoyo 偶数次轮（repeat=1）末轮奇 → 终态回 start"
        );
        mgr.tween(
            nid,
            TweenSpec {
                repeat: 1,
                ..spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0])
            },
        );
        let mut out2 = Vec::new();
        mgr.update(2.0, &mut s, &mut out2);
        assert!(
            (s.anim.0.get(&nid).unwrap().opacity.unwrap() - 1.0).abs() < 1e-5,
            "非 yoyo 末态 = end"
        );
    }

    #[test]
    fn update_transform_composes_srt_midway() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            spec(
                TweenProp::Transform,
                [0.0, 0.0, 1.0, 1.0, 0.0],
                [10.0, 4.0, 2.0, 1.0, std::f32::consts::FRAC_PI_2],
            ),
        );
        let mut out = Vec::new();
        mgr.update(0.5, &mut s, &mut out);
        let m = s.anim.0.get(&nid).unwrap().transform.unwrap().matrix;
        let (sn, cs) = std::f32::consts::FRAC_PI_4.sin_cos();
        assert!((m[0] - cs * 1.5).abs() < 1e-5, "a {m:?}");
        assert!((m[1] - sn * 1.5).abs() < 1e-5, "b {m:?}");
        assert!((m[2] + sn).abs() < 1e-5, "c {m:?}");
        assert!((m[3] - cs).abs() < 1e-5, "d {m:?}");
        assert!(
            (m[4] - 5.0).abs() < 1e-5 && (m[5] - 2.0).abs() < 1e-5,
            "t {m:?}"
        );
        assert!(out.is_empty(), "未结束");
    }

    #[test]
    fn update_delay_gates_apply() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            TweenSpec {
                delay: 1.0,
                ..spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0])
            },
        );
        let mut out = Vec::new();
        mgr.update(0.5, &mut s, &mut out);
        assert!(
            !s.anim.0.contains_key(&nid),
            "delay 内不写 override（HashMap 无条目）"
        );
        assert!(out.is_empty());
        mgr.update(1.0, &mut s, &mut out);
        assert!(
            (s.anim.0.get(&nid).unwrap().opacity.unwrap() - 0.5).abs() < 1e-5,
            "越过 delay 后按 tt 插值"
        );
    }

    #[test]
    fn kill_stops_update_keeps_override() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0]),
        );
        let mut out = Vec::new();
        mgr.update(0.3, &mut s, &mut out);
        let v = s.anim.0.get(&nid).unwrap().opacity.unwrap();
        mgr.kill(nid, TweenProp::Opacity);
        mgr.update(0.5, &mut s, &mut out);
        assert_eq!(
            s.anim.0.get(&nid).unwrap().opacity.unwrap(),
            v,
            "kill 后 override 保留末值不变"
        );
        assert!(out.is_empty(), "kill 不产 complete");
    }

    #[test]
    fn update_skips_out_of_range_node() {
        let (mut s, _nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        let oob = NodeId(99 | (1 << 32));
        mgr.tween(
            oob,
            spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0]),
        );
        let mut out = Vec::new();
        mgr.update(1.0, &mut s, &mut out);
        assert!(out.is_empty(), "越界 node 不产事件");
    }

    #[test]
    fn kill_node_kills_all_tweens_for_node() {
        let (mut s, nid) = one_node_scene();
        let other = {
            let mut n = Node::default();
            n.kind = NodeKind::Container;
            n.layout_rect = Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            };
            let key = s.nodes.insert(n);
            NodeId::from_key(key)
        };
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0]),
        );
        mgr.tween(
            nid,
            spec(TweenProp::BgColor, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0]),
        );
        mgr.tween(
            other,
            spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0]),
        );
        mgr.kill_node(nid);
        assert!(
            mgr.active.iter().all(|t| t.node != nid),
            "kill_node 杀该 node 全 tween"
        );
        assert!(
            mgr.active.iter().any(|t| t.node == other),
            "其他 node tween 不被误杀"
        );
        let mut out = Vec::new();
        mgr.update(1.0, &mut s, &mut out);
        assert!(
            out.iter().all(|e| e.target.0 != nid.0),
            "nid killed tween 不产 complete"
        );
        assert!(
            mgr.active.iter().all(|t| t.node != nid),
            "nid killed tween 被清出 active"
        );
    }

    #[test]
    fn completed_tweens_release_payloads_and_reuse_vector_capacity() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0]),
        );
        let capacity = mgr.active.capacity();
        let mut out = Vec::new();
        mgr.update(1.0, &mut s, &mut out);
        assert_eq!(mgr.active.len(), 0, "完成后清出 active");
        assert_eq!(mgr.active.capacity(), capacity);
        mgr.tween(
            nid,
            TweenSpec {
                tag: 9,
                duration: 2.0,
                ..spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0])
            },
        );
        assert_eq!(mgr.active.capacity(), capacity);
        assert_eq!(mgr.active.len(), 1);
        assert_eq!(mgr.active[0].spec.tag, 9, "复用槽字段已覆写");
        assert!((mgr.active[0].spec.duration - 2.0).abs() < 1e-6);
        let mut mgr2 = TweenManager::new();
        mgr2.tween(
            nid,
            TweenSpec {
                tag: 1,
                duration: 5.0,
                ..spec(TweenProp::Opacity, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0])
            },
        );
        mgr2.tween(
            nid,
            TweenSpec {
                tag: 2,
                duration: 1.0,
                ..spec(TweenProp::Scale, [1.0; 5], [2.0, 2.0, 0.0, 0.0, 0.0])
            },
        );
        mgr2.tween(
            nid,
            TweenSpec {
                tag: 3,
                duration: 5.0,
                ..spec(TweenProp::BgColor, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0])
            },
        );
        let mut out2 = Vec::new();
        mgr2.update(1.0, &mut s, &mut out2);
        let tags: Vec<u32> = mgr2.active.iter().map(|t| t.spec.tag).collect();
        assert_eq!(tags, vec![1, 3], "活槽保序（tag2 完成回池）");
    }

    use crate::style::resolved::BoxShadow;

    fn shadow(
        ox: f32,
        oy: f32,
        blur: f32,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
        inset: bool,
    ) -> BoxShadow {
        BoxShadow {
            ox,
            oy,
            spread: 0.0,
            blur,
            color: [r, g, b, a],
            inset,
        }
    }

    #[test]
    fn lerp_shadow_list_pads_shorter_list_with_transparent_null() {
        let a = vec![shadow(0.0, 4.0, 8.0, 0.0, 0.0, 0.0, 1.0, false)];
        let b = vec![
            shadow(0.0, 4.0, 8.0, 0.0, 0.0, 0.0, 1.0, false),
            shadow(0.0, 8.0, 16.0, 1.0, 1.0, 1.0, 1.0, false),
        ];
        let mid = lerp_shadow_list(&a, &b, 0.5);
        assert_eq!(mid.len(), 2);
        assert!((mid[0].oy - 4.0).abs() < 1e-5, "既有层几何不变");
        assert!(
            (mid[1].color[3] - 0.5).abs() < 1e-5,
            "新增层 alpha 从 0 淡入"
        );
        assert!(
            (mid[1].oy - 4.0).abs() < 1e-5,
            "新增层几何半程（端点 8 的中点）"
        );
        assert!((mid[1].blur - 8.0).abs() < 1e-5, "新增层 blur 半程");
    }

    #[test]
    fn lerp_shadow_list_discrete_on_inset_mismatch() {
        let a = vec![shadow(0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, false)];
        let b = vec![shadow(0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, true)];
        let before = lerp_shadow_list(&a, &b, 0.49);
        assert!(
            !before[0].inset && (before[0].color[0] - 1.0).abs() < 1e-5,
            "t<0.5 取 start"
        );
        let after = lerp_shadow_list(&a, &b, 0.5);
        assert!(
            after[0].inset && (after[0].color[1] - 1.0).abs() < 1e-5,
            "t≥0.5 取 end"
        );
    }

    #[test]
    fn lerp_shadow_list_fades_out_to_empty() {
        let a = vec![shadow(0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, false)];
        let mid = lerp_shadow_list(&a, &[], 0.5);
        assert_eq!(mid.len(), 1);
        assert!((mid[0].color[3] - 0.5).abs() < 1e-5, "alpha 半程衰减");
    }

    #[test]
    fn update_writes_width_override_with_domain() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            TweenSpec {
                start: [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                end: [50.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                ..spec(TweenProp::Width, [0.0; 5], [0.0; 5])
            },
        );
        let mut out = Vec::new();
        mgr.update(0.5, &mut s, &mut out);
        let w = s.anim.0.get(&nid).unwrap().width.unwrap();
        assert!((w.value - 25.0).abs() < 1e-5, "半程 width=25");
        assert_eq!(w.domain, crate::scene::LenDomain::Pct, "域码 = 载荷第 2 槽");
    }

    #[test]
    fn update_writes_box_shadow_override() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            TweenSpec {
                data: Some(Box::new(TweenData::BoxShadow {
                    start: vec![shadow(0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, false)],
                    end: vec![shadow(0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, false)],
                })),
                ..spec(TweenProp::BoxShadow, [0.0; 5], [0.0; 5])
            },
        );
        let mut out = Vec::new();
        mgr.update(0.5, &mut s, &mut out);
        let list = s.anim.0.get(&nid).unwrap().box_shadow.clone().unwrap();
        assert_eq!(list.len(), 1);
        assert!((list[0].color[3] - 0.5).abs() < 1e-5, "alpha 半程");
    }

    #[test]
    fn tween_rejects_boxshadow_without_payload() {
        let (mut s, nid) = one_node_scene();
        let mut mgr = TweenManager::new();
        mgr.tween(
            nid,
            spec(TweenProp::BoxShadow, [0.0; 5], [1.0, 0.0, 0.0, 0.0, 0.0]),
        );
        assert!(mgr.active.is_empty(), "BoxShadow 缺列表载荷 = 无效提交拒收");
        let mut out = Vec::new();
        mgr.update(1.0, &mut s, &mut out);
        assert!(out.is_empty() && !s.anim.0.contains_key(&nid));
    }
}
