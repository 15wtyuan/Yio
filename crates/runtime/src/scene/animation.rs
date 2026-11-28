//! 场景内 CSS 关键帧的采样、事件派发和属性覆盖。

use serde::{Deserialize, Serialize};

use crate::event::{AnimationPhase, Signal, UiEvent};
use crate::scene::node::{AnimTable, NodeId, Scene};
use crate::style::resolved::{
    AnimationDirection, AnimationFillMode, AnimationPlayState, AnimationSpec,
};
use crate::transform::{self, Affine2, Affine2Ext, LenPct};
use crate::tween::Ease;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyframeStopSelector {
    From,
    To,
    /// 以整数百分比表示，范围为 0 到 100。
    Percent(u8),
}

impl KeyframeStopSelector {
    pub fn percent(self) -> f32 {
        match self {
            KeyframeStopSelector::From => 0.0,
            KeyframeStopSelector::To => 1.0,
            KeyframeStopSelector::Percent(n) => f32::from(n) / 100.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyframeStop {
    pub selector: KeyframeStopSelector,
    pub props: AnimatableProps,
    /// 当前停点到下一个停点之间的缓动函数。
    pub timing: Option<Ease>,
    /// 时间线越过此停点时发送的游戏标记。
    pub hook: Option<String>,
}

/// 停点保留声明顺序，以便处理相同百分比的重复声明。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyframesRule {
    pub name: String,
    pub stops: Vec<KeyframeStop>,
}

/// 长度保留其 CSS 单位，视口或父级尺寸变化时再解析。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum LenDomain {
    Px = 0,
    Pct = 1,
    Vw = 2,
    Vh = 3,
    Vmin = 4,
    Vmax = 5,
}

impl LenDomain {
    pub fn try_from_code(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::Px),
            1 => Some(Self::Pct),
            2 => Some(Self::Vw),
            3 => Some(Self::Vh),
            4 => Some(Self::Vmin),
            5 => Some(Self::Vmax),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AnimLen {
    pub domain: LenDomain,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AnimatableProps {
    pub opacity: Option<f32>,
    pub transform: Option<TransformAnim>,
    pub bg_color: Option<[f32; 4]>,
    pub text_color: Option<[f32; 4]>,
    pub width: Option<AnimLen>,
    pub height: Option<AnimLen>,
    pub flex_grow: Option<f32>,
    pub box_shadow: Option<Vec<crate::style::resolved::BoxShadow>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct TransformAnim {
    pub translate: Option<[LenPct; 2]>,
    pub scale: Option<[f32; 2]>,
    /// 弧度。
    pub rotate: Option<f32>,
}

pub type PlayerKey = slotmap::DefaultKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum PlayerPlayState {
    #[default]
    Playing = 0,
    Paused = 1,
    /// 是否保留末帧属性由填充模式决定。
    Completed = 2,
    /// 显式停止后，下一次更新会释放播放器。
    Stopped = 3,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerFrame {
    pub props: AnimatableProps,
    pub completed: bool,
    /// 一帧跨过多个边界时，记录最后一个完成的迭代。序号从 0 开始。
    pub iteration_boundary: Option<u32>,
    pub play_state: PlayerPlayState,
}

#[derive(Debug, Clone)]
pub struct KeyframePlayer {
    pub node: NodeId,
    pub spec: AnimationSpec,
    keyframes: KeyframesRule,
    pub elapsed: f32,
    pub last_progress: f32,
    pub iteration: u32,
    pub play_state: PlayerPlayState,
    pub programmatic: bool,
    pub on_key_percents: Vec<f32>,
    fired_keys: Vec<f32>,
    fired_hooks: Vec<f32>,
    fired_start: bool,
}

impl KeyframePlayer {
    pub fn new(node: NodeId, spec: AnimationSpec, mut keyframes: KeyframesRule) -> Self {
        keyframes
            .stops
            .sort_by(|a, b| a.selector.percent().total_cmp(&b.selector.percent()));
        // Equal stops use the last authored declaration, including its easing and hook.
        keyframes.stops.dedup_by(|later, earlier| {
            if later.selector.percent() == earlier.selector.percent() {
                std::mem::swap(later, earlier);
                true
            } else {
                false
            }
        });
        Self {
            node,
            spec,
            keyframes,
            elapsed: 0.0,
            last_progress: 0.0,
            iteration: 0,
            play_state: PlayerPlayState::Playing,
            programmatic: false,
            on_key_percents: Vec::new(),
            fired_keys: Vec::new(),
            fired_hooks: Vec::new(),
            fired_start: false,
        }
    }

    pub fn seek(&mut self, time: f32) {
        if !time.is_finite() || self.play_state == PlayerPlayState::Stopped {
            return;
        }
        self.elapsed = time;
        if self.play_state == PlayerPlayState::Completed {
            self.play_state = PlayerPlayState::Paused;
        }
    }

    pub fn advance(&mut self, dt: f32) -> PlayerFrame {
        use crate::playback::{position, Phase};
        if self.play_state == PlayerPlayState::Playing && dt.is_finite() {
            self.elapsed += dt.max(0.0);
        }
        let cursor = position(
            self.elapsed,
            self.spec.delay,
            self.spec.duration,
            self.spec.iteration_count.map(u64::from),
        );
        let progress = apply_direction(self.spec.direction, cursor.cycle, cursor.fraction);
        let completed = cursor.phase == Phase::Finished;
        let iteration_boundary = (cursor.cycle > self.iteration).then(|| cursor.cycle - 1);
        self.iteration = cursor.cycle;
        self.last_progress = progress;
        if completed {
            self.play_state = PlayerPlayState::Completed;
        }
        let applied = match cursor.phase {
            Phase::Before => matches!(
                self.spec.fill_mode,
                AnimationFillMode::Backwards | AnimationFillMode::Both
            ),
            Phase::Playing => true,
            Phase::Finished => matches!(
                self.spec.fill_mode,
                AnimationFillMode::Forwards | AnimationFillMode::Both
            ),
        };
        let props = if applied {
            sample(&self.keyframes, progress, self.spec.timing_function)
        } else {
            AnimatableProps::default()
        };
        PlayerFrame {
            props,
            completed,
            iteration_boundary,
            play_state: self.play_state,
        }
    }
}

fn apply_direction(direction: AnimationDirection, iteration: u32, progress: f32) -> f32 {
    let reverse = match direction {
        AnimationDirection::Normal => false,
        AnimationDirection::Reverse => true,
        AnimationDirection::Alternate => !iteration.is_multiple_of(2),
        AnimationDirection::AlternateReverse => iteration.is_multiple_of(2),
    };
    if reverse {
        1.0 - progress
    } else {
        progress
    }
}

fn sample(rule: &KeyframesRule, progress: f32, default_ease: Ease) -> AnimatableProps {
    let stops = &rule.stops;
    let split = stops.partition_point(|s| s.selector.percent() < progress);
    let Some(right) = stops.get(split) else {
        return stops
            .last()
            .map_or_else(AnimatableProps::default, |last| last.props.clone());
    };
    if split == 0 || right.selector.percent() == progress {
        return right.props.clone();
    }
    let left = &stops[split - 1];
    let from = left.selector.percent();
    let fraction = (progress - from) / (right.selector.percent() - from);
    let eased = left.timing.unwrap_or(default_ease).evaluate(fraction, 1.0);
    lerp_props(&left.props, &right.props, eased)
}

/// 颜色与透明度只有一端声明时保持该端。缺失的变换分量则按单位变换插值。
fn lerp_props(from: &AnimatableProps, to: &AnimatableProps, t: f32) -> AnimatableProps {
    AnimatableProps {
        opacity: lerp_opt_hold(from.opacity, to.opacity, t),
        bg_color: lerp_opt4_hold(from.bg_color, to.bg_color, t),
        text_color: lerp_opt4_hold(from.text_color, to.text_color, t),
        transform: match (from.transform, to.transform) {
            (Some(a), Some(b)) => normalize_transform(lerp_transform(a, b, t)),
            (Some(v), None) => normalize_transform(lerp_transform(v, TransformAnim::default(), t)),
            (None, Some(v)) => normalize_transform(lerp_transform(TransformAnim::default(), v, t)),
            (None, None) => None,
        },
        width: lerp_len_hold(from.width, to.width, t),
        height: lerp_len_hold(from.height, to.height, t),
        flex_grow: lerp_opt_hold(from.flex_grow, to.flex_grow, t),
        box_shadow: match (&from.box_shadow, &to.box_shadow) {
            (Some(a), Some(b)) => Some(crate::tween::lerp_shadow_list(a, b, t)),
            (a, b) => a.clone().or_else(|| b.clone()),
        },
    }
}

/// 长度在相同单位内插值。不同单位间在中点切换。
fn lerp_len_hold(a: Option<AnimLen>, b: Option<AnimLen>, t: f32) -> Option<AnimLen> {
    match (a, b) {
        (Some(x), Some(y)) if x.domain == y.domain => Some(AnimLen {
            domain: x.domain,
            value: x.value + (y.value - x.value) * t,
        }),
        (Some(x), Some(y)) => Some(if t < 0.5 { x } else { y }),
        (a, b) => a.or(b),
    }
}

fn lerp_transform(a: TransformAnim, b: TransformAnim, t: f32) -> TransformAnim {
    TransformAnim {
        translate: lerp_opt_len2(a.translate, b.translate, t),
        scale: lerp_opt2(a.scale, b.scale, t, [1.0, 1.0]),
        rotate: lerp_opt(a.rotate, b.rotate, t, 0.0),
    }
}

fn normalize_transform(t: TransformAnim) -> Option<TransformAnim> {
    if t.translate.is_none() && t.scale.is_none() && t.rotate.is_none() {
        None
    } else {
        Some(t)
    }
}

fn lerp_opt(a: Option<f32>, b: Option<f32>, t: f32, identity: f32) -> Option<f32> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x + (y - x) * t),
        (Some(x), None) => Some(x + (identity - x) * t),
        (None, Some(y)) => Some(identity + (y - identity) * t),
        (None, None) => None,
    }
}

fn lerp_opt2(
    a: Option<[f32; 2]>,
    b: Option<[f32; 2]>,
    t: f32,
    identity: [f32; 2],
) -> Option<[f32; 2]> {
    match (a, b) {
        (Some(x), Some(y)) => Some(lerp_arr2(x, y, t)),
        (Some(x), None) => Some(lerp_arr2(x, identity, t)),
        (None, Some(y)) => Some(lerp_arr2(identity, y, t)),
        (None, None) => None,
    }
}

fn lerp_opt_len2(a: Option<[LenPct; 2]>, b: Option<[LenPct; 2]>, t: f32) -> Option<[LenPct; 2]> {
    let lerp1 = |x: LenPct, y: LenPct| LenPct {
        px: x.px + (y.px - x.px) * t,
        pct: x.pct + (y.pct - x.pct) * t,
    };
    match (a, b) {
        (Some(x), Some(y)) => Some([lerp1(x[0], y[0]), lerp1(x[1], y[1])]),
        (Some(x), None) => Some([lerp1(x[0], LenPct::ZERO), lerp1(x[1], LenPct::ZERO)]),
        (None, Some(y)) => Some([lerp1(LenPct::ZERO, y[0]), lerp1(LenPct::ZERO, y[1])]),
        (None, None) => None,
    }
}

fn lerp_opt_hold(a: Option<f32>, b: Option<f32>, t: f32) -> Option<f32> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x + (y - x) * t),
        _ => a.or(b),
    }
}

fn lerp_opt4_hold(a: Option<[f32; 4]>, b: Option<[f32; 4]>, t: f32) -> Option<[f32; 4]> {
    match (a, b) {
        (Some(x), Some(y)) => Some(lerp_arr4(x, y, t)),
        _ => a.or(b),
    }
}

fn lerp_arr2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn lerp_arr4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// 宿主通过这个 64 位带代数的句柄标识播放实例。
pub fn player_key_as_u64(key: PlayerKey) -> u64 {
    slotmap::Key::data(&key).as_ffi()
}

pub fn player_key_from_u64(v: u64) -> PlayerKey {
    PlayerKey::from(slotmap::KeyData::from_ffi(v))
}

/// 在时间线跨越指定百分比时通知宿主。
pub fn register_on_key(scene: &mut Scene, key: PlayerKey, pct: f32) {
    if let Some(p) = scene.players.get_mut(key) {
        if pct.is_finite() && (0.0..=1.0).contains(&pct) && !p.on_key_percents.contains(&pct) {
            p.on_key_percents.push(pct);
            p.on_key_percents.sort_by(f32::total_cmp);
        }
    }
}

/// 按名称播放一次，默认用时一秒并保持末帧。首帧立即生效。
pub fn play_programmatic(scene: &mut Scene, node: NodeId, name: &str) -> Option<PlayerKey> {
    play_programmatic_with_duration(scene, node, name, 1.0)
}

/// 显式指定时长，单位为秒。非正数或非有限值采用一秒。
pub fn play_programmatic_with_duration(
    scene: &mut Scene,
    node: NodeId,
    name: &str,
    duration: f32,
) -> Option<PlayerKey> {
    if !scene.nodes.contains_key(node.to_key()) {
        return None;
    }
    let rule = scene.keyframes.get(name)?.clone();
    // 同节点上的程序化动画若同名或覆盖同一属性，新的播放会接替原播放。
    let new_channels = stops_channels(&rule.stops);
    let stale: Vec<PlayerKey> = scene
        .players
        .iter()
        .filter(|(_, p)| {
            p.programmatic
                && p.node == node
                && (p.spec.name == name
                    || owned_channels(p)
                        .iter()
                        .zip(new_channels.iter())
                        .any(|(a, b)| *a && *b))
        })
        .map(|(k, _)| k)
        .collect();
    for k in stale {
        if let Some(p) = scene.players.remove(k) {
            remove_player_clearing_channels(scene, p);
        }
    }
    let spec = AnimationSpec {
        name: name.to_string(),
        duration: if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            1.0
        },
        delay: 0.0,
        iteration_count: Some(1),
        direction: AnimationDirection::Normal,
        fill_mode: AnimationFillMode::Both,
        timing_function: Ease::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0,
        },
        play_state: AnimationPlayState::Running,
    };
    let mut player = KeyframePlayer::new(node, spec.clone(), rule);
    player.programmatic = true;
    let first = player.advance(0.0);
    let key = scene.players.insert(player);
    if matches!(
        spec.fill_mode,
        AnimationFillMode::Backwards | AnimationFillMode::Both
    ) {
        let size = node_size(scene, node);
        write_frame(&mut scene.anim, node, first.props, size);
    }
    Some(key)
}

fn node_size(scene: &Scene, node: NodeId) -> [f32; 2] {
    scene
        .get(node)
        .map(|n| [n.layout_rect.w, n.layout_rect.h])
        .unwrap_or([0.0, 0.0])
}

fn crossed(prev: f32, cur: f32, pct: f32) -> bool {
    (prev < pct && cur >= pct) || (prev > pct && cur <= pct)
}

impl KeyframePlayer {
    fn emit(
        &self,
        key: PlayerKey,
        phase: AnimationPhase,
        names: &mut crate::event::EventNames,
        out: &mut Vec<UiEvent>,
    ) {
        out.push(UiEvent::new(
            self.node,
            Signal::Animation {
                player: key,
                name: names.intern(&self.spec.name),
                phase,
            },
        ));
    }

    fn emit_markers(
        &mut self,
        key: PlayerKey,
        from: f32,
        to: f32,
        names: &mut crate::event::EventNames,
        out: &mut Vec<UiEvent>,
    ) {
        if from == to {
            return;
        }
        let mut markers = Vec::new();
        for &pct in &self.on_key_percents {
            if crossed(from, to, pct) && !self.fired_keys.contains(&pct) {
                self.fired_keys.push(pct);
                markers.push((pct, AnimationPhase::Key(pct)));
            }
        }
        for stop in &self.keyframes.stops {
            if let Some(hook) = &stop.hook {
                let pct = stop.selector.percent();
                if crossed(from, to, pct) && !self.fired_hooks.contains(&pct) {
                    self.fired_hooks.push(pct);
                    markers.push((pct, AnimationPhase::Hook(names.intern(hook))));
                }
            }
        }
        markers.sort_by(|(a, _), (b, _)| {
            if to > from {
                a.total_cmp(b)
            } else {
                b.total_cmp(a)
            }
        });
        for (_, phase) in markers {
            self.emit(key, phase, names, out);
        }
    }

    fn step(
        &mut self,
        key: PlayerKey,
        dt: f32,
        names: &mut crate::event::EventNames,
        out: &mut Vec<UiEvent>,
    ) -> PlayerFrame {
        let old_cycle = self.iteration;
        let previous = self.last_progress;
        let in_delay = self.elapsed < self.spec.delay;
        let first = !self.fired_start;
        let was_complete = self.play_state == PlayerPlayState::Completed;
        let frame = self.advance(dt);
        if first {
            self.fired_start = true;
            self.emit(key, AnimationPhase::Start, names, out);
        }
        if self.elapsed < self.spec.delay || (was_complete && !first) {
            return frame;
        }
        let mut from = if first || in_delay {
            apply_direction(self.spec.direction, old_cycle, 0.0)
        } else {
            previous
        };
        if let Some(last_finished) = frame.iteration_boundary {
            self.emit_markers(
                key,
                from,
                apply_direction(self.spec.direction, old_cycle, 1.0),
                names,
                out,
            );
            // A render tick publishes the last crossed boundary even when the host skipped several cycles.
            self.emit(key, AnimationPhase::Iteration(last_finished), names, out);
            self.fired_keys.clear();
            self.fired_hooks.clear();
            from = apply_direction(self.spec.direction, self.iteration, 0.0);
        }
        self.emit_markers(key, from, self.last_progress, names, out);
        if frame.completed {
            self.emit(key, AnimationPhase::End, names, out);
        }
        frame
    }
}

pub fn update_all(scene: &mut Scene, dt: f32, out: &mut Vec<UiEvent>) {
    if scene.players.is_empty() {
        return;
    }
    // 先推进所有播放器，再决定释放哪些属性，避免提前清除另一播放器仍在使用的值。
    let keys: Vec<PlayerKey> = scene.players.keys().collect();
    let mut remove_keys: Vec<PlayerKey> = Vec::new();
    let mut completions: Vec<(NodeId, ChannelMask)> = Vec::new();
    for k in keys {
        let Some(p) = scene.players.get_mut(k) else {
            continue;
        };
        if p.play_state == PlayerPlayState::Stopped || !scene.nodes.contains_key(p.node.to_key()) {
            clear_owned_channels(&mut scene.anim, p);
            remove_keys.push(k);
            continue;
        }
        let was_completed = p.play_state == PlayerPlayState::Completed;
        let frame = p.step(k, dt, &mut scene.event_strs, out);
        if frame.completed
            && !was_completed
            && !matches!(
                p.spec.fill_mode,
                AnimationFillMode::Forwards | AnimationFillMode::Both
            )
        {
            completions.push((p.node, owned_channels(p)));
        } else if !frame.completed
            || matches!(
                p.spec.fill_mode,
                AnimationFillMode::Forwards | AnimationFillMode::Both
            )
        {
            let size = scene
                .nodes
                .get(p.node.to_key())
                .map(|n| [n.layout_rect.w, n.layout_rect.h])
                .unwrap_or([0.0, 0.0]);
            write_frame(&mut scene.anim, p.node, frame.props, size);
        }
    }
    for (node, own) in completions {
        let mut others = [false; 8];
        for q in scene.players.values() {
            if q.node == node && holds_channels(q) {
                others = mask_or(others, owned_channels(q));
            }
        }
        let mut clear = [false; 8];
        for i in 0..8 {
            clear[i] = own[i] && !others[i];
        }
        clear_channels(&mut scene.anim, node, clear);
    }
    for k in remove_keys {
        scene.players.remove(k);
    }
}

/// 暂停和保持末帧的动画仍持有其属性。
fn holds_channels(p: &KeyframePlayer) -> bool {
    match p.play_state {
        PlayerPlayState::Playing | PlayerPlayState::Paused => true,
        PlayerPlayState::Completed => matches!(
            p.spec.fill_mode,
            AnimationFillMode::Forwards | AnimationFillMode::Both
        ),
        PlayerPlayState::Stopped => false,
    }
}

pub(crate) fn write_frame(
    anim: &mut AnimTable,
    node: NodeId,
    props: AnimatableProps,
    node_size: [f32; 2],
) {
    let a = anim.ensure(node);
    if let Some(v) = props.opacity {
        a.opacity = Some(v);
    }
    if let Some(m) = props
        .transform
        .and_then(|ta| compose_transform(ta, node_size[0], node_size[1]))
    {
        a.transform = Some(m);
    }
    if let Some(v) = props.bg_color {
        a.bg_color = Some(v);
    }
    if let Some(v) = props.text_color {
        a.text_color = Some(v);
    }
    if let Some(v) = props.width {
        a.width = Some(v);
    }
    if let Some(v) = props.height {
        a.height = Some(v);
    }
    if let Some(v) = props.flex_grow {
        a.flex_grow = Some(v);
    }
    if let Some(v) = props.box_shadow {
        a.box_shadow = Some(v);
    }
}

/// 先缩放、再旋转、后平移。平移百分比分别以节点的宽和高为基准。
fn compose_transform(ta: TransformAnim, w: f32, h: f32) -> Option<Affine2> {
    if ta.translate.is_none() && ta.scale.is_none() && ta.rotate.is_none() {
        return None;
    }
    let t = ta.translate.unwrap_or([LenPct::ZERO, LenPct::ZERO]);
    let s = ta.scale.unwrap_or([1.0, 1.0]);
    let r = ta.rotate.unwrap_or(0.0);
    Some(
        transform::from_translate(t[0].resolve(w), t[1].resolve(h))
            .mul(transform::from_rotate(r))
            .mul(transform::from_scale(s[0], s[1])),
    )
}

/// 顺序为 opacity、transform、背景色、文字色、width、height、flex-grow、box-shadow。
pub type ChannelMask = [bool; 8];

fn mask_or(acc: ChannelMask, m: ChannelMask) -> ChannelMask {
    let mut out = acc;
    for (o, b) in out.iter_mut().zip(m) {
        *o |= b;
    }
    out
}

pub(crate) fn owned_channels(p: &KeyframePlayer) -> ChannelMask {
    stops_channels(&p.keyframes.stops)
}

fn stops_channels(stops: &[KeyframeStop]) -> ChannelMask {
    let mut mask = [false; 8];
    for stop in stops {
        let props = &stop.props;
        for (i, held) in [
            props.opacity.is_some(),
            props.transform.is_some(),
            props.bg_color.is_some(),
            props.text_color.is_some(),
            props.width.is_some(),
            props.height.is_some(),
            props.flex_grow.is_some(),
            props.box_shadow.is_some(),
        ]
        .into_iter()
        .enumerate()
        {
            mask[i] |= held;
        }
    }
    mask
}

/// 只重启子树中的声明式动画。游戏显式启动的动画继续播放。
pub fn restart_animations(scene: &mut Scene, root: NodeId) {
    let mut subtree = std::collections::HashSet::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if !subtree.insert(id) {
            continue;
        }
        if let Some(n) = scene.nodes.get(id.to_key()) {
            stack.extend(n.children.iter().copied());
        }
    }
    let remove: Vec<_> = scene
        .players
        .iter()
        .filter(|(_, p)| !p.programmatic && subtree.contains(&p.node))
        .map(|(k, _)| k)
        .collect();
    for k in remove {
        let Some(p) = scene.players.remove(k) else {
            continue;
        };
        remove_player_clearing_channels(scene, p);
    }
}

pub(crate) fn clear_channels(anim: &mut AnimTable, node: NodeId, mask: ChannelMask) {
    if !mask.iter().any(|&b| b) {
        return;
    }
    if let Some(a) = anim.0.get_mut(&node) {
        if mask[0] {
            a.opacity = None;
        }
        if mask[1] {
            a.transform = None;
        }
        if mask[2] {
            a.bg_color = None;
        }
        if mask[3] {
            a.text_color = None;
        }
        if mask[4] {
            a.width = None;
        }
        if mask[5] {
            a.height = None;
        }
        if mask[6] {
            a.flex_grow = None;
        }
        if mask[7] {
            a.box_shadow = None;
        }
        if a.is_empty() {
            anim.0.remove(&node);
        }
    }
}

fn clear_owned_channels(anim: &mut AnimTable, p: &KeyframePlayer) {
    clear_channels(anim, p.node, owned_channels(p));
}

/// 释放播放器时，只清除它独占的属性。
fn remove_player_clearing_channels(scene: &mut Scene, p: KeyframePlayer) {
    let own = owned_channels(&p);
    let remaining = scene
        .players
        .values()
        .filter(|q| q.node == p.node)
        .fold([false; 8], |acc, q| mask_or(acc, owned_channels(q)));
    let mut clear = [false; 8];
    for i in 0..8 {
        clear[i] = own[i] && !remaining[i];
    }
    clear_channels(&mut scene.anim, p.node, clear);
}

#[cfg(test)]
mod restart_tests {
    use super::*;
    use crate::scene::node::{Node, NodeKind, Scene};
    use crate::style::resolved::{
        AnimationDirection, AnimationFillMode, AnimationPlayState, AnimationSpec,
    };

    fn spec() -> AnimationSpec {
        AnimationSpec {
            name: "fade".into(),
            duration: 0.5,
            delay: 0.0,
            iteration_count: Some(1),
            direction: AnimationDirection::Normal,
            fill_mode: AnimationFillMode::Both,
            timing_function: crate::tween::Ease::Linear,
            play_state: AnimationPlayState::Running,
        }
    }

    fn rule() -> KeyframesRule {
        KeyframesRule {
            name: "fade".into(),
            stops: vec![
                KeyframeStop {
                    selector: KeyframeStopSelector::From,
                    props: AnimatableProps {
                        opacity: Some(0.0),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
                KeyframeStop {
                    selector: KeyframeStopSelector::To,
                    props: AnimatableProps {
                        opacity: Some(1.0),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
            ],
        }
    }

    fn scene_with_animated_nodes(n: usize) -> (Scene, Vec<crate::scene::node::NodeId>) {
        let mut nodes: Vec<Node> = Vec::new();
        for _ in 0..n {
            let mut node = Node::default();
            node.kind = NodeKind::Container;
            node.style.animation = vec![spec()];
            nodes.push(node);
        }
        let scene = Scene::from_nodes(nodes, vec![]);
        let ids = scene.roots.clone();
        (scene, ids)
    }

    #[test]
    fn seeking_a_finished_player_exposes_the_requested_frame() {
        let mut player = KeyframePlayer::new(NodeId(1), spec(), rule());
        assert!(player.advance(2.0).completed);
        player.seek(0.125);
        let at = player.advance(1.0);
        assert_eq!(at.play_state, PlayerPlayState::Paused);
        assert_eq!(at.props.opacity, Some(0.25));
    }

    #[test]
    fn reverse_backfill_uses_the_directed_first_value() {
        let mut animation = spec();
        animation.delay = 0.4;
        animation.direction = AnimationDirection::Reverse;
        let mut player = KeyframePlayer::new(NodeId(1), animation, rule());
        assert_eq!(player.advance(0.0).props.opacity, Some(1.0));
        assert_eq!(player.advance(2.0).props.opacity, Some(0.0));
    }

    #[test]
    fn a_late_frame_delivers_terminal_markers_even_without_forwards_fill() {
        let (mut scene, ids) = scene_with_animated_nodes(1);
        let mut animation = spec();
        animation.fill_mode = AnimationFillMode::None;
        let mut frames = rule();
        frames.stops[1].hook = Some("landing".into());
        let key = scene
            .players
            .insert(KeyframePlayer::new(ids[0], animation, frames));
        register_on_key(&mut scene, key, 0.75);
        register_on_key(&mut scene, key, 0.25);
        let mut events = Vec::new();
        update_all(&mut scene, 3.0, &mut events);
        update_all(&mut scene, 0.5, &mut events);
        let phases: Vec<_> = events
            .into_iter()
            .filter_map(|e| match e.signal {
                Signal::Animation { phase, .. } => Some(phase),
                _ => None,
            })
            .collect();
        let hook = scene.event_strs.intern("landing");
        assert_eq!(
            phases,
            vec![
                AnimationPhase::Start,
                AnimationPhase::Key(0.25),
                AnimationPhase::Key(0.75),
                AnimationPhase::Hook(hook),
                AnimationPhase::End
            ]
        );
    }

    #[test]
    fn percent_translate_resolves_against_node_size_at_write() {
        use crate::transform::LenPct;
        let (mut scene, ids) = scene_with_animated_nodes(1);
        let node = ids[0];
        scene.get_mut(node).unwrap().layout_rect.w = 200.0;
        scene.get_mut(node).unwrap().layout_rect.h = 10.0;
        let mut slide_spec = spec();
        slide_spec.name = "slide".into();
        slide_spec.duration = 1.0;
        scene.get_mut(node).unwrap().style.animation = vec![slide_spec];
        scene.keyframes.insert(
            "slide".into(),
            KeyframesRule {
                name: "slide".into(),
                stops: vec![
                    KeyframeStop {
                        selector: KeyframeStopSelector::From,
                        props: AnimatableProps {
                            transform: Some(TransformAnim {
                                translate: Some([LenPct::ZERO, LenPct::ZERO]),
                                ..Default::default()
                            }),
                            ..Default::default()
                        },
                        timing: None,
                        hook: None,
                    },
                    KeyframeStop {
                        selector: KeyframeStopSelector::To,
                        props: AnimatableProps {
                            transform: Some(TransformAnim {
                                translate: Some([
                                    LenPct {
                                        px: 0.0,
                                        pct: -50.0,
                                    },
                                    LenPct::ZERO,
                                ]),
                                ..Default::default()
                            }),
                            ..Default::default()
                        },
                        timing: None,
                        hook: None,
                    },
                ],
            },
        );
        crate::style::dynamic::sync_animation_players(&mut scene);
        crate::scene::animation::update_all(&mut scene, 0.25, &mut Vec::new());
        let m = scene
            .anim
            .get(node)
            .and_then(|a| a.transform)
            .expect("transform override written");
        assert!(
            (m[4] - (-25.0)).abs() < 1e-4,
            "p=0.25 → -50%×0.25 = -12.5% × w200 = -25px，got tx={}",
            m[4]
        );
    }

    #[test]
    fn per_stop_timing_applies_to_segment() {
        let kf = KeyframesRule {
            name: "mix".into(),
            stops: vec![
                KeyframeStop {
                    selector: KeyframeStopSelector::From,
                    props: AnimatableProps {
                        opacity: Some(0.0),
                        ..Default::default()
                    },
                    timing: Some(Ease::Linear),
                    hook: None,
                },
                KeyframeStop {
                    selector: KeyframeStopSelector::Percent(50),
                    props: AnimatableProps {
                        opacity: Some(0.5),
                        ..Default::default()
                    },
                    timing: Some(Ease::Step { start: false }),
                    hook: None,
                },
                KeyframeStop {
                    selector: KeyframeStopSelector::To,
                    props: AnimatableProps {
                        opacity: Some(1.0),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
            ],
        };
        let mid1 = sample(&kf, 0.25, Ease::Linear);
        assert!((mid1.opacity.unwrap() - 0.25).abs() < 1e-5);
        let mid2 = sample(&kf, 0.75, Ease::Linear);
        assert!(
            (mid2.opacity.unwrap() - 0.5).abs() < 1e-5,
            "step-end 段内保持段首值，got {}",
            mid2.opacity.unwrap()
        );
        let end = sample(&kf, 1.0, Ease::Linear);
        assert!((end.opacity.unwrap() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn restart_removes_players_and_sync_rebuilds_from_zero() {
        let (mut scene, ids) = scene_with_animated_nodes(1);
        scene.keyframes.insert("fade".into(), rule());
        crate::style::dynamic::sync_animation_players(&mut scene);
        assert_eq!(scene.players.len(), 1, "sync 建 player");
        crate::scene::animation::update_all(&mut scene, 1.0, &mut Vec::new());
        assert_eq!(
            scene.players.len(),
            1,
            "Completed player 保留（fill both 持末值）"
        );

        restart_animations(&mut scene, ids[0]);
        assert_eq!(scene.players.len(), 0, "restart 清掉声明式 player");

        crate::style::dynamic::sync_animation_players(&mut scene);
        assert_eq!(scene.players.len(), 1, "sync 依声明重建");
        let p = scene.players.values().next().unwrap();
        assert_eq!(p.elapsed, 0.0, "重建后 elapsed 归零（delay 重计）");
        assert_eq!(p.play_state, PlayerPlayState::Playing);
    }

    #[test]
    fn restart_scoped_to_subtree() {
        let (mut scene, ids) = scene_with_animated_nodes(2);
        scene.keyframes.insert("fade".into(), rule());
        crate::style::dynamic::sync_animation_players(&mut scene);
        assert_eq!(scene.players.len(), 2);
        restart_animations(&mut scene, ids[0]);
        assert_eq!(scene.players.len(), 1, "子树外 player 保留");
        assert_eq!(scene.players.values().next().unwrap().node, ids[1]);
    }

    #[test]
    fn sample_interpolates_width_same_domain() {
        let kf = KeyframesRule {
            name: "grow".into(),
            stops: vec![
                KeyframeStop {
                    selector: KeyframeStopSelector::From,
                    props: AnimatableProps {
                        width: Some(AnimLen {
                            domain: LenDomain::Px,
                            value: 0.0,
                        }),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
                KeyframeStop {
                    selector: KeyframeStopSelector::To,
                    props: AnimatableProps {
                        width: Some(AnimLen {
                            domain: LenDomain::Px,
                            value: 200.0,
                        }),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
            ],
        };
        let mid = sample(&kf, 0.5, crate::tween::Ease::Linear);
        let w = mid.width.expect("width 通道采样");
        assert_eq!(w.domain, LenDomain::Px);
        assert!((w.value - 100.0).abs() < 1e-5, "px 同域半程 = 100");
    }

    #[test]
    fn sample_discrete_jump_on_cross_domain_width() {
        let kf = KeyframesRule {
            name: "mixed".into(),
            stops: vec![
                KeyframeStop {
                    selector: KeyframeStopSelector::From,
                    props: AnimatableProps {
                        width: Some(AnimLen {
                            domain: LenDomain::Px,
                            value: 100.0,
                        }),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
                KeyframeStop {
                    selector: KeyframeStopSelector::To,
                    props: AnimatableProps {
                        width: Some(AnimLen {
                            domain: LenDomain::Pct,
                            value: 50.0,
                        }),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
            ],
        };
        let before = sample(&kf, 0.49, crate::tween::Ease::Linear);
        assert_eq!(
            before.width.unwrap().domain,
            LenDomain::Px,
            "t<0.5 取 from 域"
        );
        let after = sample(&kf, 0.5, crate::tween::Ease::Linear);
        assert_eq!(
            after.width.unwrap().domain,
            LenDomain::Pct,
            "t≥0.5 取 to 域"
        );
    }

    #[test]
    fn sample_pads_box_shadow_lists_per_browser_semantics() {
        use crate::style::resolved::BoxShadow;
        let one = vec![BoxShadow {
            ox: 0.0,
            oy: 4.0,
            spread: 0.0,
            blur: 8.0,
            color: [0.0, 0.0, 0.0, 1.0],
            inset: false,
        }];
        let two = vec![
            BoxShadow {
                ox: 0.0,
                oy: 4.0,
                spread: 0.0,
                blur: 8.0,
                color: [0.0, 0.0, 0.0, 1.0],
                inset: false,
            },
            BoxShadow {
                ox: 0.0,
                oy: 8.0,
                spread: 0.0,
                blur: 16.0,
                color: [1.0, 1.0, 1.0, 1.0],
                inset: false,
            },
        ];
        let kf = KeyframesRule {
            name: "sh".into(),
            stops: vec![
                KeyframeStop {
                    selector: KeyframeStopSelector::From,
                    props: AnimatableProps {
                        box_shadow: Some(one),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
                KeyframeStop {
                    selector: KeyframeStopSelector::To,
                    props: AnimatableProps {
                        box_shadow: Some(two),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
            ],
        };
        let mid = sample(&kf, 0.5, crate::tween::Ease::Linear);
        let list = mid.box_shadow.expect("box-shadow 通道采样");
        assert_eq!(list.len(), 2, "补齐空阴影成对");
        assert!(
            (list[1].color[3] - 0.5).abs() < 1e-5,
            "新增层透明淡入 alpha=0.5"
        );
    }
}
