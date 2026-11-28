//! 场景内 CSS 关键帧的采样、事件派发和属性覆盖。

use serde::{Deserialize, Serialize};

use crate::event::{AnimationPhase, Signal, UiEvent};
use crate::scene::node::{AnimTable, NodeId, Scene};
use crate::style::resolved::{
    AnimationDirection, AnimationFillMode, AnimationPlayState, AnimationSpec,
};
pub use crate::style::transform_list::TransformList as TransformAnim;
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
    underlying: AnimatableProps,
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
        keyframes.stops.dedup_by(|later, earlier| {
            if later.selector.percent() != earlier.selector.percent() { return false; }
            macro_rules! take_later { ($($field:ident),+) => { $(
                if later.props.$field.is_some() { earlier.props.$field = later.props.$field.take(); }
            )+ }; }
            take_later!(opacity, transform, bg_color, text_color, width, height, flex_grow, box_shadow);
            earlier.timing = later.timing.or(earlier.timing);
            if later.hook.is_some() { earlier.hook = later.hook.take(); }
            true
        });
        Self {
            node,
            spec,
            keyframes,
            underlying: AnimatableProps::default(),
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

    pub(crate) fn set_underlying(&mut self, style: &crate::style::resolved::ResolvedStyle) {
        use crate::style::dynamic::size_anim_len;
        self.underlying = AnimatableProps {
            opacity: Some(style.opacity),
            transform: Some(style.transform.clone()),
            bg_color: Some(style.background_color.unwrap_or([0.0; 4])),
            text_color: Some(style.color),
            width: size_anim_len(style.viewport.width, &style.taffy_style.size.width),
            height: size_anim_len(style.viewport.height, &style.taffy_style.size.height),
            flex_grow: Some(style.taffy_style.flex_grow),
            box_shadow: Some(style.box_shadow.clone()),
        };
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
        let fraction = if self.spec.iteration_count == Some(0) {
            0.0
        } else {
            cursor.fraction
        };
        let progress = apply_direction(self.spec.direction, cursor.cycle, fraction);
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
            sample(
                &self.keyframes,
                progress,
                self.spec.timing_function,
                &self.underlying,
            )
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

fn sample(
    rule: &KeyframesRule,
    progress: f32,
    default_ease: Ease,
    base: &AnimatableProps,
) -> AnimatableProps {
    let stops = &rule.stops;
    macro_rules! channel {
        ($field:ident, $mix:expr) => {
            sample_channel(
                stops,
                progress,
                default_ease,
                base.$field.as_ref(),
                |p| p.$field.as_ref(),
                $mix,
            )
        };
    }
    fn number(a: &f32, b: &f32, t: f32) -> f32 {
        a + (b - a) * t
    }
    fn length(a: &AnimLen, b: &AnimLen, t: f32) -> AnimLen {
        if a.domain == b.domain {
            AnimLen {
                domain: a.domain,
                value: number(&a.value, &b.value, t),
            }
        } else if t < 0.5 {
            *a
        } else {
            *b
        }
    }
    AnimatableProps {
        opacity: channel!(opacity, number),
        transform: channel!(transform, TransformAnim::interpolate),
        bg_color: channel!(bg_color, |a, b, t| lerp_arr4(*a, *b, t)),
        text_color: channel!(text_color, |a, b, t| lerp_arr4(*a, *b, t)),
        width: channel!(width, length),
        height: channel!(height, length),
        flex_grow: channel!(flex_grow, number),
        box_shadow: channel!(box_shadow, |a, b, t| crate::tween::lerp_shadow_list(
            a, b, t
        )),
    }
}

// Each property has its own stops. Missing end stops use the underlying style.
fn sample_channel<T: Clone>(
    stops: &[KeyframeStop],
    progress: f32,
    ease: Ease,
    base: Option<&T>,
    value: impl Fn(&AnimatableProps) -> Option<&T>,
    mix: impl Fn(&T, &T, f32) -> T,
) -> Option<T> {
    let mut left = None;
    let mut right = None;
    for stop in stops {
        let Some(v) = value(&stop.props) else {
            continue;
        };
        let position = stop.selector.percent();
        if position <= progress {
            left = Some((position, v, stop.timing.unwrap_or(ease)));
        } else {
            right = Some((position, v));
            break;
        }
    }
    if left.is_none() && right.is_none() {
        return None;
    }
    let fallback = left.map(|(_, v, _)| v).or_else(|| right.map(|(_, v)| v))?;
    let (from, a, curve) = left.unwrap_or((0.0, base.unwrap_or(fallback), ease));
    let (to, b) = right.unwrap_or((1.0, base.unwrap_or(fallback)));
    if to <= from {
        return Some(a.clone());
    }
    let t = curve.evaluate((progress - from) / (to - from), 1.0);
    Some(mix(a, b, t))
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
    player.set_underlying(&scene.get(node)?.style);
    player.programmatic = true;
    let first = player.advance(0.0);
    let key = scene.players.insert(player);
    if matches!(
        spec.fill_mode,
        AnimationFillMode::Backwards | AnimationFillMode::Both
    ) {
        write_frame(&mut scene.anim, node, first.props);
    }
    Some(key)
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
        if self.elapsed < self.spec.delay || (was_complete && !first) {
            return frame;
        }
        if first {
            self.fired_start = true;
            self.emit(key, AnimationPhase::Start, names, out);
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
            write_frame(&mut scene.anim, p.node, frame.props);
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

pub(crate) fn write_frame(anim: &mut AnimTable, node: NodeId, props: AnimatableProps) {
    let a = anim.ensure(node);
    if let Some(v) = props.opacity {
        a.opacity = Some(v);
    }
    if let Some(transform) = props.transform {
        a.transform = Some(transform.compose());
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
                            transform: TransformAnim::parse("translateX(0%)"),
                            ..Default::default()
                        },
                        timing: None,
                        hook: None,
                    },
                    KeyframeStop {
                        selector: KeyframeStopSelector::To,
                        props: AnimatableProps {
                            transform: TransformAnim::parse("translateX(-50%)"),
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
            .expect("transform override written")
            .resolve(200.0, 100.0);
        assert!(
            (m[4] - (-25.0)).abs() < 1e-4,
            "p=0.25 → -50%×0.25 = -12.5% × w200 = -25px，got tx={}",
            m[4]
        );
    }

    #[test]
    fn sparse_stops_share_the_underlying_value_and_duplicate_offsets_cascade_by_property() {
        let (mut scene, ids) = scene_with_animated_nodes(1);
        let node = ids[0];
        scene.get_mut(node).unwrap().style.opacity = 0.25;
        scene.get_mut(node).unwrap().style.animation[0].duration = 1.0;
        let stop = |percent, props| KeyframeStop {
            selector: KeyframeStopSelector::Percent(percent),
            props,
            timing: None,
            hook: None,
        };
        let mut rule = rule();
        rule.stops = vec![
            stop(
                50,
                AnimatableProps {
                    opacity: Some(0.75),
                    ..Default::default()
                },
            ),
            stop(
                50,
                AnimatableProps {
                    flex_grow: Some(2.0),
                    ..Default::default()
                },
            ),
            stop(
                100,
                AnimatableProps {
                    opacity: Some(1.0),
                    ..Default::default()
                },
            ),
        ];
        scene.keyframes.insert("fade".into(), rule);
        crate::style::dynamic::sync_animation_players(&mut scene);
        update_all(&mut scene, 0.25, &mut Vec::new());
        assert_eq!(scene.anim.get(node).unwrap().opacity, Some(0.5));
        update_all(&mut scene, 0.25, &mut Vec::new());
        assert_eq!(scene.anim.get(node).unwrap().flex_grow, Some(2.0));
        assert_eq!(scene.anim.get(node).unwrap().opacity, Some(0.75));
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
        let mid1 = sample(&kf, 0.25, Ease::Linear, &AnimatableProps::default());
        assert!((mid1.opacity.unwrap() - 0.25).abs() < 1e-5);
        let mid2 = sample(&kf, 0.75, Ease::Linear, &AnimatableProps::default());
        assert!(
            (mid2.opacity.unwrap() - 0.5).abs() < 1e-5,
            "step-end 段内保持段首值，got {}",
            mid2.opacity.unwrap()
        );
        let end = sample(&kf, 1.0, Ease::Linear, &AnimatableProps::default());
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
        let mid = sample(
            &kf,
            0.5,
            crate::tween::Ease::Linear,
            &AnimatableProps::default(),
        );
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
        let before = sample(
            &kf,
            0.49,
            crate::tween::Ease::Linear,
            &AnimatableProps::default(),
        );
        assert_eq!(
            before.width.unwrap().domain,
            LenDomain::Px,
            "t<0.5 取 from 域"
        );
        let after = sample(
            &kf,
            0.5,
            crate::tween::Ease::Linear,
            &AnimatableProps::default(),
        );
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
        let mid = sample(
            &kf,
            0.5,
            crate::tween::Ease::Linear,
            &AnimatableProps::default(),
        );
        let list = mid.box_shadow.expect("box-shadow 通道采样");
        assert_eq!(list.len(), 2, "补齐空阴影成对");
        assert!(
            (list[1].color[3] - 0.5).abs() < 1e-5,
            "新增层透明淡入 alpha=0.5"
        );
    }
}
