//! 滚动容器的运行时几何、惯性和翻页吸附。

use crate::event::{Signal, UiEvent};
use crate::scene::node::{Node, NodeId, Rect, Scene};
use crate::style::resolved::{OverflowMode, SnapAlign, SnapTypeMode};

/// 宿主传入的滚轮事件。指针位置使用设计坐标，增量使用滚轮步数。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct WheelEvent {
    pub x: f32,
    pub y: f32,
    pub delta_x: f32,
    pub delta_y: f32,
}
const _: () = {
    assert!(std::mem::size_of::<WheelEvent>() == 16);
};

pub const SCROLL_THRESHOLD_MOUSE: f32 = 8.0;
pub const SCROLL_THRESHOLD_TOUCH: f32 = 20.0;
/// 每 1/60 秒保留的惯性速度比例。
pub const DECELERATION_RATE: f64 = 0.967;
pub const VELOCITY_SMOOTH: f32 = 10.0;
/// 惯性速度阈值以设计像素/秒计。
pub const INERTIA_THRESH_PC: f32 = 500.0;
pub const INERTIA_THRESH_TOUCH: f32 = 1000.0;
pub const INERTIA_DIST_COEFF: f32 = 0.4;
pub const TWEEN_TIME_DEFAULT: f32 = 0.3;
pub const PULL_RATIO: f32 = 0.5;
pub const BOUNCE_THRESHOLD: f32 = 20.0;
pub const SNAP_FORWARD_RATIO: f32 = 0.3;
pub const SNAP_REVERSE_RATIO: f32 = 0.7;
pub const SNAP_FLING_HALF_RATIO: f32 = 0.5;
/// 每单位滚轮增量对应的设计像素数。
pub const SCROLL_STEP: f32 = 100.0;
pub const SCROLLBAR_TRACK_THICKNESS: f32 = 8.0;
pub const MIN_THUMB_SIZE: f32 = 20.0;

/// 标记合成滚动条的绘制句柄，低位保留所属容器的槽位和代数。
pub const V_THUMB_FLAG: u64 = 16 << 56;
pub const H_THUMB_FLAG: u64 = 17 << 56;

fn cubic_out(t: f32) -> f32 {
    let u = t - 1.0;
    u * u * u + 1.0
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScrollPaneState {
    pub content_size: (f32, f32),
    pub viewport_size: (f32, f32),
    pub overlap: (f32, f32),
    pub scroll_pos: (f32, f32),
    /// 单位为设计像素/秒。
    pub velocity: (f32, f32),
    /// 每轴独立。0 表示静止，1 表示程序滚动，2 表示可回弹的惯性滚动。
    pub tweening: [u8; 2],
    pub tween_start: (f32, f32),
    pub tween_change: (f32, f32),
    pub tween_time: (f32, f32),
    pub tween_duration: (f32, f32),
    pub content_size_dirty: bool,
    pub content_size_overridden: bool,
    /// 平滑滚向未测量的列表项时记录目标索引，以便测得行高后更新终点。
    pub smooth_scroll_to: Option<(NodeId, usize)>,
    /// 沿吸附轴排序和去重，位置限制在可滚范围内。
    pub snap_points: Vec<f32>,
    /// 0 为横轴，1 为纵轴。
    pub snap_axis: Option<u8>,
    pub snap_ref_pos: f32,
    pub scroll_dragging: bool,
    /// -1 表示尚未结算，以便首次静止时也能通知当前页。
    pub settled_page: i32,
    pub reported_pos: (f32, f32),
}

impl Default for ScrollPaneState {
    fn default() -> Self {
        Self {
            content_size: (0.0, 0.0),
            viewport_size: (0.0, 0.0),
            overlap: (0.0, 0.0),
            scroll_pos: (0.0, 0.0),
            velocity: (0.0, 0.0),
            tweening: [0, 0],
            tween_start: (0.0, 0.0),
            tween_change: (0.0, 0.0),
            tween_time: (0.0, 0.0),
            tween_duration: (0.0, 0.0),
            content_size_dirty: false,
            content_size_overridden: false,
            smooth_scroll_to: None,
            snap_points: Vec::new(),
            snap_axis: None,
            snap_ref_pos: 0.0,
            scroll_dragging: false,
            settled_page: -1,
            reported_pos: (0.0, 0.0),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScrollTable(pub std::collections::HashMap<NodeId, ScrollPaneState>);

impl ScrollTable {
    pub fn get(&self, id: NodeId) -> Option<&ScrollPaneState> {
        self.0.get(&id)
    }
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut ScrollPaneState> {
        self.0.get_mut(&id)
    }
    pub fn ensure(&mut self, id: NodeId) -> &mut ScrollPaneState {
        self.0.entry(id).or_default()
    }
    pub fn remove(&mut self, id: NodeId) {
        self.0.remove(&id);
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

impl ScrollPaneState {
    pub fn tweening_idle(&self) -> bool {
        self.tweening[0] == 0 && self.tweening[1] == 0
    }
    pub fn tweening_any(&self) -> bool {
        self.tweening[0] != 0 || self.tweening[1] != 0
    }

    pub fn drag_follow(&mut self, delta: (f32, f32), dt: f32) {
        if dt > 0.0 {
            let smoothing = (dt * VELOCITY_SMOOTH).clamp(0.0, 1.0);
            self.velocity.0 += (delta.0 / dt - self.velocity.0) * smoothing;
            self.velocity.1 += (delta.1 / dt - self.velocity.1) * smoothing;
        }
        for ax in 0..2u8 {
            let cur = if ax == 0 {
                self.scroll_pos.0
            } else {
                self.scroll_pos.1
            };
            let d = if ax == 0 { delta.0 } else { delta.1 };
            let ov = if ax == 0 {
                self.overlap.0
            } else {
                self.overlap.1
            };
            if ov <= 0.0 {
                continue;
            } // 该轴没有可滚范围，斜向拖动也不应使其偏移。
            let vp = if ax == 0 {
                self.viewport_size.0
            } else {
                self.viewport_size.1
            };
            let mut np = cur + d;
            let lo = 0.0f32;
            let hi = ov;
            if np < lo {
                let dampened = ((lo - np) * PULL_RATIO).min(vp * PULL_RATIO);
                np = lo - dampened;
            } else if np > hi {
                let dampened = ((np - hi) * PULL_RATIO).min(vp * PULL_RATIO);
                np = hi + dampened;
            }
            if ax == 0 {
                self.scroll_pos.0 = np;
            } else {
                self.scroll_pos.1 = np;
            }
        }
        self.tweening = [0, 0];
        self.smooth_scroll_to = None;
    }

    /// 松手时先处理当前越界，再按释放时的速度决定是否启动惯性。
    pub fn begin_inertia(&mut self, is_touch: bool) {
        let thresh = if is_touch {
            INERTIA_THRESH_TOUCH
        } else {
            INERTIA_THRESH_PC
        };
        self.tweening = [0, 0];
        self.smooth_scroll_to = None;
        for ax in 0..2u8 {
            let v = if ax == 0 {
                self.velocity.0
            } else {
                self.velocity.1
            };
            let ov = if ax == 0 {
                self.overlap.0
            } else {
                self.overlap.1
            };
            let start = if ax == 0 {
                self.scroll_pos.0
            } else {
                self.scroll_pos.1
            };
            let over_lo = start < 0.0;
            let over_hi = ov > 0.0 && start > ov;
            if over_lo || over_hi {
                let boundary = if over_lo { 0.0 } else { ov };
                let change = boundary - start;
                if ax == 0 {
                    self.tween_start.0 = start;
                    self.tween_change.0 = change;
                    self.tween_duration.0 = TWEEN_TIME_DEFAULT;
                    self.tween_time.0 = 0.0;
                } else {
                    self.tween_start.1 = start;
                    self.tween_change.1 = change;
                    self.tween_duration.1 = TWEEN_TIME_DEFAULT;
                    self.tween_time.1 = 0.0;
                }
                self.tweening[ax as usize] = 2;
                continue;
            }
            let v2 = v.abs();
            if ov <= 0.0 || v2 <= thresh {
                continue;
            }
            let ratio = (((v2 - thresh) / thresh).powi(2)).min(1.0);
            let v2_eff = v2 * ratio;
            let v_eff = v * ratio;
            // 按每秒 60 次的衰减率换算总时长。
            let dur = ((60.0f64 / v2_eff as f64).log(DECELERATION_RATE).abs() / 60.0) as f32;
            let dur = dur.max(TWEEN_TIME_DEFAULT);
            let change = v_eff * dur * INERTIA_DIST_COEFF;
            if ax == 0 {
                self.tween_start.0 = start;
                self.tween_change.0 = change;
                self.tween_duration.0 = dur;
                self.tween_time.0 = 0.0;
            } else {
                self.tween_start.1 = start;
                self.tween_change.1 = change;
                self.tween_duration.1 = dur;
                self.tween_time.1 = 0.0;
            }
            self.tweening[ax as usize] = 2;
        }
    }

    /// 越界达到阈值时启动回弹，较小的偏差在滚动停止时修正。
    pub fn begin_bounce(&mut self) {
        for ax in 0..2u8 {
            let cur = if ax == 0 {
                self.scroll_pos.0
            } else {
                self.scroll_pos.1
            };
            let ov = if ax == 0 {
                self.overlap.0
            } else {
                self.overlap.1
            };
            let boundary = if cur < 0.0 {
                0.0
            } else if cur > ov {
                ov
            } else {
                continue;
            };
            if (cur - boundary).abs() < BOUNCE_THRESHOLD {
                continue;
            }
            let start = cur;
            let change = boundary - cur;
            if ax == 0 {
                self.tween_start.0 = start;
                self.tween_change.0 = change;
                self.tween_duration.0 = TWEEN_TIME_DEFAULT;
                self.tween_time.0 = 0.0;
            } else {
                self.tween_start.1 = start;
                self.tween_change.1 = change;
                self.tween_duration.1 = TWEEN_TIME_DEFAULT;
                self.tween_time.1 = 0.0;
            }
            self.tweening[ax as usize] = 2;
        }
    }

    /// 与两个吸附点等距时取较小下标。
    fn nearest_index(points: &[f32], pos: f32) -> usize {
        let mut best = 0usize;
        let mut best_d = f32::INFINITY;
        for (i, &p) in points.iter().enumerate() {
            let d = (p - pos).abs();
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        best
    }

    fn page_size_at(points: &[f32], p: usize) -> f32 {
        if p + 1 < points.len() {
            points[p + 1] - points[p]
        } else if p > 0 {
            points[p] - points[p - 1]
        } else {
            0.0
        }
    }

    /// 没有吸附点时返回 -1。
    pub fn page_index(&self) -> i32 {
        let Some(ax) = self.snap_axis else {
            return -1;
        };
        if self.snap_points.is_empty() {
            return -1;
        }
        let pos = if ax == 0 {
            self.scroll_pos.0
        } else {
            self.scroll_pos.1
        };
        Self::nearest_index(&self.snap_points, pos) as i32
    }

    /// 一次手势最多翻一页，以手势开始时的页为基准。另一轴仍可作惯性滚动。
    pub fn begin_snap_release(&mut self, is_touch: bool) {
        let ax = match self.snap_axis {
            Some(a) if !self.snap_points.is_empty() => a as usize,
            _ => {
                self.begin_inertia(is_touch);
                return;
            }
        };
        self.begin_inertia(is_touch);
        let cur = if ax == 0 {
            self.scroll_pos.0
        } else {
            self.scroll_pos.1
        };
        let v = if ax == 0 {
            self.velocity.0
        } else {
            self.velocity.1
        };
        let p = Self::nearest_index(&self.snap_points, self.snap_ref_pos);
        let page = Self::page_size_at(&self.snap_points, p);
        let thresh = if is_touch {
            INERTIA_THRESH_TOUCH
        } else {
            INERTIA_THRESH_PC
        };
        let v2 = v.abs();
        let pred = if v2 > thresh {
            let ratio = (((v2 - thresh) / thresh).powi(2)).min(1.0);
            let dur = ((60.0f64 / (v2 * ratio) as f64).log(DECELERATION_RATE).abs() / 60.0) as f32;
            v * ratio * dur.max(TWEEN_TIME_DEFAULT) * INERTIA_DIST_COEFF
        } else {
            0.0
        };
        let total = cur - self.snap_ref_pos + pred;
        // 用预计的惯性终点决定翻页，短距离快速甩动也可越过阈值。
        let delta = cur + pred - self.snap_points[p];
        let mut target_i = p as i32;
        if page > 0.0 {
            let (thr_pos, thr_neg) = if total.abs() > page {
                (SNAP_FLING_HALF_RATIO, SNAP_FLING_HALF_RATIO)
            } else if total >= 0.0 {
                (SNAP_FORWARD_RATIO, SNAP_REVERSE_RATIO)
            } else {
                (SNAP_REVERSE_RATIO, SNAP_FORWARD_RATIO)
            };
            if delta > page * thr_pos {
                target_i = p as i32 + 1;
            } else if delta < -(page * thr_neg) {
                target_i = p as i32 - 1;
            }
            target_i = target_i.clamp(0, self.snap_points.len() as i32 - 1);
        }
        let target = self.snap_points[target_i as usize];
        let change = target - cur;
        let dur = TWEEN_TIME_DEFAULT;
        if ax == 0 {
            self.tween_start.0 = cur;
            self.tween_change.0 = change;
            self.tween_duration.0 = dur;
            self.tween_time.0 = 0.0;
        } else {
            self.tween_start.1 = cur;
            self.tween_change.1 = change;
            self.tween_duration.1 = dur;
            self.tween_time.1 = 0.0;
        }
        self.tweening[ax] = 2;
    }

    /// 超出范围的页码取最近的有效页。缺少吸附点时不移动。
    pub fn scroll_to_page(&mut self, index: i32, animated: bool) {
        let Some(ax) = self.snap_axis else {
            return;
        };
        if self.snap_points.is_empty() {
            return;
        }
        let i = index.clamp(0, self.snap_points.len() as i32 - 1) as usize;
        let target = self.snap_points[i];
        let idx = ax as usize;
        self.smooth_scroll_to = None;
        if !animated {
            if idx == 0 {
                self.scroll_pos.0 = target;
            } else {
                self.scroll_pos.1 = target;
            }
            self.tweening[idx] = 0;
            return;
        }
        let cur = if idx == 0 {
            self.scroll_pos.0
        } else {
            self.scroll_pos.1
        };
        if idx == 0 {
            self.tween_start.0 = cur;
            self.tween_change.0 = target - cur;
            self.tween_duration.0 = TWEEN_TIME_DEFAULT;
            self.tween_time.0 = 0.0;
        } else {
            self.tween_start.1 = cur;
            self.tween_change.1 = target - cur;
            self.tween_duration.1 = TWEEN_TIME_DEFAULT;
            self.tween_time.1 = 0.0;
        }
        self.tweening[idx] = 1;
    }

    /// 推进每轴滚动，惯性越过边界时可在本次更新中切换到回弹。
    pub fn advance(&mut self, dt: f32) {
        if self.tweening[0] == 0 && self.tweening[1] == 0 {
            return;
        }
        for ax in 0..2u8 {
            let dur = if ax == 0 {
                self.tween_duration.0
            } else {
                self.tween_duration.1
            };
            if dur <= 0.0 {
                continue;
            }
            let change = if ax == 0 {
                self.tween_change.0
            } else {
                self.tween_change.1
            };
            if change == 0.0 {
                continue;
            }
            let start = if ax == 0 {
                self.tween_start.0
            } else {
                self.tween_start.1
            };
            let ov = if ax == 0 {
                self.overlap.0
            } else {
                self.overlap.1
            };
            if ax == 0 {
                self.tween_time.0 += dt;
            } else {
                self.tween_time.1 += dt;
            }
            let t = if ax == 0 {
                self.tween_time.0
            } else {
                self.tween_time.1
            };
            let pos = if t >= dur {
                let p = start + change;
                if ax == 0 {
                    self.tween_change.0 = 0.0;
                } else {
                    self.tween_change.1 = 0.0;
                }
                p
            } else {
                start + change * cubic_out(t / dur)
            };
            if ax == 0 {
                self.scroll_pos.0 = pos;
            } else {
                self.scroll_pos.1 = pos;
            }
            if self.tweening[ax as usize] == 2 {
                let cc = if ax == 0 {
                    self.tween_change.0
                } else {
                    self.tween_change.1
                };
                let bounce = if (pos < -BOUNCE_THRESHOLD && cc < 0.0) || (pos < 0.0 && cc == 0.0) {
                    Some((0.0_f32, 0.0 - pos))
                } else if ov > 0.0
                    && ((pos > ov + BOUNCE_THRESHOLD && cc > 0.0) || (pos > ov && cc == 0.0))
                {
                    Some((ov, ov - pos))
                } else {
                    None
                };
                if let Some((_boundary, new_change)) = bounce {
                    if ax == 0 {
                        self.tween_start.0 = pos;
                        self.tween_change.0 = new_change;
                        self.tween_duration.0 = TWEEN_TIME_DEFAULT;
                        self.tween_time.0 = 0.0;
                    } else {
                        self.tween_start.1 = pos;
                        self.tween_change.1 = new_change;
                        self.tween_duration.1 = TWEEN_TIME_DEFAULT;
                        self.tween_time.1 = 0.0;
                    }
                }
            }
        }
        if self.tween_change.0 == 0.0 && self.tween_change.1 == 0.0 {
            self.scroll_pos.0 = self.scroll_pos.0.clamp(0.0, self.overlap.0);
            self.scroll_pos.1 = self.scroll_pos.1.clamp(0.0, self.overlap.1);
            self.tweening = [0, 0];
            self.smooth_scroll_to = None;
        }
    }

    /// 正的滚轮增量使滚动位置减小。吸附轴每次输入最多移动到相邻页。
    pub fn apply_wheel(&mut self, delta: (f32, f32)) {
        self.smooth_scroll_to = None;
        for ax in 0..2u8 {
            let d = if ax == 0 { delta.0 } else { delta.1 };
            if d == 0.0 {
                continue;
            }
            let cur = if ax == 0 {
                self.scroll_pos.0
            } else {
                self.scroll_pos.1
            };
            let ov = if ax == 0 {
                self.overlap.0
            } else {
                self.overlap.1
            };
            let target = if self.snap_axis == Some(ax) && !self.snap_points.is_empty() {
                let near = Self::nearest_index(&self.snap_points, cur) as i32;
                let step = if d > 0.0 { near - 1 } else { near + 1 };
                let clamped = step.clamp(0, self.snap_points.len() as i32 - 1) as usize;
                self.snap_points[clamped]
            } else {
                (cur - d * SCROLL_STEP).clamp(0.0, ov)
            };
            let start = cur;
            if ax == 0 {
                self.tween_start.0 = start;
                self.tween_change.0 = target - start;
                self.tween_duration.0 = TWEEN_TIME_DEFAULT;
                self.tween_time.0 = 0.0;
            } else {
                self.tween_start.1 = start;
                self.tween_change.1 = target - start;
                self.tween_duration.1 = TWEEN_TIME_DEFAULT;
                self.tween_time.1 = 0.0;
            }
            self.tweening[ax as usize] = 1;
        }
    }

    pub fn set_pos(&mut self, target: (f32, f32), animated: bool) {
        self.smooth_scroll_to = None;
        if !animated {
            self.scroll_pos = (
                target.0.clamp(0.0, self.overlap.0),
                target.1.clamp(0.0, self.overlap.1),
            );
            self.tweening = [0, 0];
            return;
        }
        for ax in 0..2u8 {
            let t = if ax == 0 {
                target.0.clamp(0.0, self.overlap.0)
            } else {
                target.1.clamp(0.0, self.overlap.1)
            };
            let start = if ax == 0 {
                self.scroll_pos.0
            } else {
                self.scroll_pos.1
            };
            if ax == 0 {
                self.tween_start.0 = start;
                self.tween_change.0 = t - start;
                self.tween_duration.0 = TWEEN_TIME_DEFAULT;
                self.tween_time.0 = 0.0;
            } else {
                self.tween_start.1 = start;
                self.tween_change.1 = t - start;
                self.tween_duration.1 = TWEEN_TIME_DEFAULT;
                self.tween_time.1 = 0.0;
            }
            self.tweening[ax as usize] = 1;
        }
    }
}

pub fn capable(ovf: OverflowMode) -> bool {
    matches!(ovf, OverflowMode::Scroll | OverflowMode::Auto)
}

pub fn effective(ovf: OverflowMode, content: f32, viewport: f32) -> bool {
    capable(ovf) && (ovf == OverflowMode::Scroll || content > viewport)
}

/// 合成滚动条独立绘制，其位置需要扣除祖先滚动量。容器自身的滚动量只影响内容。
fn ancestor_scroll_offset(scene: &Scene, id: NodeId) -> (f32, f32) {
    let mut off = (0.0f32, 0.0f32);
    let mut cur = scene.get(id).and_then(|n| n.parent);
    while let Some(pid) = cur {
        if let Some(st) = scene.scroll.get(pid) {
            off.0 += st.scroll_pos.0;
            off.1 += st.scroll_pos.1;
        }
        cur = scene.get(pid).and_then(|n| n.parent);
    }
    off
}

pub fn v_thumb_rect(scene: &Scene, id: NodeId) -> Option<Rect> {
    let s = scene.scroll.get(id)?;
    if s.overlap.1 <= 0.0 {
        return None;
    }
    let lr = scene.get_live(id, "scroll/v_thumb_rect").layout_rect;
    let anc = ancestor_scroll_offset(scene, id);
    let track_w = SCROLLBAR_TRACK_THICKNESS;
    let track_h = lr.h;
    let thumb_h = (s.viewport_size.1 * (s.viewport_size.1 / s.content_size.1))
        .max(MIN_THUMB_SIZE)
        .min(track_h);
    let perc = if s.overlap.1 > 0.0 {
        (s.scroll_pos.1 / s.overlap.1).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let thumb_y = lr.y + (track_h - thumb_h) * perc - anc.1;
    Some(Rect {
        x: lr.x + lr.w - track_w - anc.0,
        y: thumb_y,
        w: track_w,
        h: thumb_h,
    })
}

pub fn h_thumb_rect(scene: &Scene, id: NodeId) -> Option<Rect> {
    let s = scene.scroll.get(id)?;
    if s.overlap.0 <= 0.0 {
        return None;
    }
    let lr = scene.get_live(id, "scroll/h_thumb_rect").layout_rect;
    let anc = ancestor_scroll_offset(scene, id);
    let track_h = SCROLLBAR_TRACK_THICKNESS;
    let track_w = lr.w;
    let thumb_w = (s.viewport_size.0 * (s.viewport_size.0 / s.content_size.0))
        .max(MIN_THUMB_SIZE)
        .min(track_w);
    let perc = if s.overlap.0 > 0.0 {
        (s.scroll_pos.0 / s.overlap.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let thumb_x = lr.x + (track_w - thumb_w) * perc - anc.0;
    Some(Rect {
        x: thumb_x,
        y: lr.y + lr.h - track_h - anc.1,
        w: thumb_w,
        h: track_h,
    })
}

/// 布局后更新视口和内容范围。显式提供的内容尺寸只参与边界计算。
pub fn refresh_content_sizes(scene: &mut Scene) {
    let mut work: Vec<(NodeId, Vec<NodeId>, (f32, f32))> = Vec::new();
    for n in scene.nodes.values() {
        if n.style.overflow_x != OverflowMode::Visible
            || n.style.overflow_y != OverflowMode::Visible
        {
            let kids = n.children.clone();
            let viewport = content_box_size(n);
            work.push((n.id, kids, viewport));
        }
    }
    for (nid, kids, viewport) in work {
        let overridden = scene
            .scroll
            .get(nid)
            .map(|s| s.content_size_overridden)
            .unwrap_or(false);
        let anchoring = scene_is_anchoring(scene, nid);
        if overridden {
            let st = scene.scroll.ensure(nid);
            st.viewport_size = viewport;
            let new_overlap = (
                (st.content_size.0 - viewport.0).max(0.0),
                (st.content_size.1 - viewport.1).max(0.0),
            );
            let old_overlap = st.overlap;
            st.overlap = new_overlap;
            if new_overlap != old_overlap {
                let out_of_range = st.scroll_pos.0 < 0.0
                    || st.scroll_pos.0 > new_overlap.0
                    || st.scroll_pos.1 < 0.0
                    || st.scroll_pos.1 > new_overlap.1;
                if out_of_range {
                    st.scroll_pos.0 = st.scroll_pos.0.clamp(0.0, new_overlap.0);
                    st.scroll_pos.1 = st.scroll_pos.1.clamp(0.0, new_overlap.1);
                    if !anchoring {
                        st.tweening = [0, 0];
                    }
                }
            }
            continue;
        }
        // 零尺寸的布局节点不能撑大滚动范围。
        let (mut min_x, mut min_y) = (f32::MAX, f32::MAX);
        let (mut max_x, mut max_y) = (f32::MIN, f32::MIN);
        let mut counted = 0u32;
        for c in &kids {
            let r = scene
                .get_live(*c, "scroll/refresh_content_sizes")
                .layout_rect;
            if r.w == 0.0 && r.h == 0.0 {
                continue;
            }
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.x + r.w);
            max_y = max_y.max(r.y + r.h);
            counted += 1;
        }
        let content = if counted == 0 {
            (0.0, 0.0)
        } else {
            ((max_x - min_x).max(0.0), (max_y - min_y).max(0.0))
        };
        let anchoring = scene_is_anchoring(scene, nid);
        let snap_data: Option<(u8, Vec<f32>)> = if overridden {
            None
        } else {
            collect_snap_points(scene, nid, &kids)
        };
        let st = scene.scroll.ensure(nid);
        st.content_size_dirty = st.content_size != content;
        st.content_size = content;
        st.viewport_size = viewport;
        let new_overlap = (
            (content.0 - viewport.0).max(0.0),
            (content.1 - viewport.1).max(0.0),
        );
        let old_overlap = st.overlap;
        st.overlap = new_overlap;
        match snap_data {
            Some((axis, mut pts)) => {
                for p in pts.iter_mut() {
                    *p = p.clamp(
                        0.0,
                        if axis == 0 {
                            new_overlap.0
                        } else {
                            new_overlap.1
                        },
                    );
                }
                pts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                pts.dedup_by(|a, b| (*a - *b).abs() < 0.5);
                st.snap_axis = Some(axis);
                st.snap_points = pts;
            }
            None => {
                st.snap_axis = None;
                st.snap_points.clear();
            }
        }
        if new_overlap != old_overlap {
            let out_of_range = st.scroll_pos.0 < 0.0
                || st.scroll_pos.0 > new_overlap.0
                || st.scroll_pos.1 < 0.0
                || st.scroll_pos.1 > new_overlap.1;
            if out_of_range {
                st.scroll_pos.0 = st.scroll_pos.0.clamp(0.0, new_overlap.0);
                st.scroll_pos.1 = st.scroll_pos.1.clamp(0.0, new_overlap.1);
                if !anchoring {
                    st.tweening = [0, 0];
                }
            }
        }
    }
}

/// 内容范围不含容器内边距，计算视口大小时也要扣除内边距。
fn content_box_size(node: &Node) -> (f32, f32) {
    let lr = node.layout_rect;
    let ts = &node.style.taffy_style;
    let pl = crate::render::resolve_lp(ts.padding.left);
    let pr = crate::render::resolve_lp(ts.padding.right);
    let pt = crate::render::resolve_lp(ts.padding.top);
    let pb = crate::render::resolve_lp(ts.padding.bottom);
    ((lr.w - pl - pr).max(0.0), (lr.h - pt - pb).max(0.0))
}

/// 返回直接子节点提供的吸附点，在更新可滚范围之后再裁剪这些位置。
fn collect_snap_points(scene: &Scene, nid: NodeId, kids: &[NodeId]) -> Option<(u8, Vec<f32>)> {
    let node = scene.get_live(nid, "scroll/collect_snap_points");
    let axis = match node.style.scroll_snap_type {
        SnapTypeMode::XMandatory => 0u8,
        SnapTypeMode::YMandatory => 1u8,
        SnapTypeMode::None => return None,
    };
    let lr = node.layout_rect;
    let ts = &node.style.taffy_style;
    let pl = crate::render::resolve_lp(ts.padding.left);
    let pt = crate::render::resolve_lp(ts.padding.top);
    let (origin, vp) = if axis == 0 {
        (
            lr.x + pl,
            (lr.w - pl - crate::render::resolve_lp(ts.padding.right)).max(0.0),
        )
    } else {
        (
            lr.y + pt,
            (lr.h - pt - crate::render::resolve_lp(ts.padding.bottom)).max(0.0),
        )
    };
    let mut pts = Vec::new();
    for c in kids {
        let cn = scene.get_live(*c, "scroll/collect_snap_points");
        let align = cn.style.scroll_snap_align;
        if align == SnapAlign::None {
            continue;
        }
        let r = cn.layout_rect;
        if r.w == 0.0 && r.h == 0.0 {
            continue;
        }
        let (lead, size) = if axis == 0 { (r.x, r.w) } else { (r.y, r.h) };
        let pos = match align {
            SnapAlign::Start => lead - origin,
            SnapAlign::Center => lead - origin - (vp - size) * 0.5,
            SnapAlign::End => lead - origin - (vp - size),
            SnapAlign::None => unreachable!("早退"),
        };
        pts.push(pos);
    }
    Some((axis, pts))
}

/// 拖动或滚动动画结束后才通知页码变化。
pub fn drain_page_events(scene: &mut Scene, out: &mut Vec<crate::event::UiEvent>) {
    let mut fired: Vec<(NodeId, i32)> = Vec::new();
    for (id, st) in scene.scroll.0.iter_mut() {
        if st.snap_axis.is_none() || st.snap_points.is_empty() {
            continue;
        }
        if st.scroll_dragging || st.tweening_any() {
            continue;
        }
        let idx = st.page_index();
        if idx >= 0 && idx != st.settled_page {
            st.settled_page = idx;
            fired.push((*id, idx));
        }
    }
    for (id, idx) in fired {
        out.push(UiEvent::new(id, Signal::Page(idx)));
    }
}

pub fn drain_scroll_events(scene: &mut Scene, out: &mut Vec<crate::event::UiEvent>) {
    for (id, pane) in &mut scene.scroll.0 {
        let (x, y) = pane.scroll_pos;
        if (x, y) == pane.reported_pos {
            continue;
        }
        let (old_x, old_y) = std::mem::replace(&mut pane.reported_pos, (x, y));
        out.push(UiEvent::new(
            *id,
            Signal::Scroll {
                position: [x, y],
                delta: [x - old_x, y - old_y],
            },
        ));
    }
}

/// 回填列表行高会改变可滚范围，此时保留进行中的平滑滚动。
fn scene_is_anchoring(scene: &Scene, pane: NodeId) -> bool {
    scene
        .lists
        .0
        .iter()
        .any(|(ul, ls)| ls.anchoring_active && ancestor_chain_contains(scene, *ul, pane))
}

fn ancestor_chain_contains(scene: &Scene, start: NodeId, target: NodeId) -> bool {
    let mut cur = Some(start);
    while let Some(id) = cur {
        if id == target {
            return true;
        }
        cur = scene.get(id).and_then(|n| n.parent);
    }
    false
}

/// 将滚轮交给命中节点向上最近的可滚容器。
pub fn apply_wheel_to_hit(scene: &mut Scene, w: WheelEvent) {
    let mut pane = crate::hit::hit_test(scene, (w.x, w.y));
    let mut dead_pane: Option<NodeId> = None;
    while let Some(id) = pane {
        // 点击合成滚动条时，从它所属的容器开始查找。
        const THUMB_FLAGS: u64 = V_THUMB_FLAG | H_THUMB_FLAG;
        let id = if id.0 & THUMB_FLAGS != 0 {
            NodeId(id.0 & !THUMB_FLAGS)
        } else {
            id
        };
        if let Some(n) = scene.get(id) {
            let eff_y = effective(
                n.style.overflow_y,
                scene.scroll.get(id).map_or(0.0, |s| s.content_size.1),
                scene.scroll.get(id).map_or(0.0, |s| s.viewport_size.1),
            );
            let eff_x = effective(
                n.style.overflow_x,
                scene.scroll.get(id).map_or(0.0, |s| s.content_size.0),
                scene.scroll.get(id).map_or(0.0, |s| s.viewport_size.0),
            );
            if eff_y || eff_x {
                if let Some(s) = scene.scroll.get_mut(id) {
                    s.apply_wheel((w.delta_x, w.delta_y));
                }
                return;
            }
            let declared = capable(n.style.overflow_x) || capable(n.style.overflow_y);
            if declared && dead_pane.is_none() {
                dead_pane = Some(id);
            }
        } else {
            break;
        }
        pane = scene.get_live(id, "scroll/apply_wheel_to_hit").parent;
    }
    if let Some(id) = dead_pane {
        scene.warn_once(
            &format!("wheel-dead-pane:{}", id.0),
            format!(
                "wheel ignored: node {} declares overflow:auto/scroll but has no overflow \
                 to scroll (content fits the viewport, overlap=0) — either the content is \
                 shorter than expected or the scroll container is not needed",
                id.0
            ),
        );
    }
}

pub fn advance_all(dt: f32, scene: &mut Scene) {
    for st in scene.scroll.0.values_mut() {
        if st.tweening[0] != 0 || st.tweening[1] != 0 {
            st.advance(dt);
        }
    }
}

#[cfg(test)]
mod tests;
