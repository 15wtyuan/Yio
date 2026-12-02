use super::{
    accepts_pointer, ancestors, click_threshold, close_outside_dropdowns, drag_threshold,
    focus_node, scroll_threshold, CursorIntent, PointerEvent, PointerKind, DOUBLE_CLICK_TIME,
    LONGPRESS_TRIGGER, MOVE_CANCEL_PX,
};
use crate::event::{Gesture, PointerSample, Signal, UiEvent};
use crate::hit::hit_test;
use crate::scene::{control, node::NodeFlags, NodeId, Scene};
use crate::scroll;
use crate::style::resolved::CursorStyle;

type Point = (f32, f32);

#[derive(Clone, Copy)]
pub struct PendingDialogClick {
    pub target: NodeId,
    pub press_id: u32,
}

fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Motion {
    Pending {
        drag: Option<NodeId>,
        pan: Option<NodeId>,
    },
    Drag {
        owner: NodeId,
        previous: Point,
    },
    Pan(NodeId),
    Grip {
        owner: NodeId,
        vertical: bool,
        offset: f32,
    },
}

impl Motion {
    fn pane(self) -> Option<NodeId> {
        match self {
            Self::Pan(id) | Self::Grip { owner: id, .. } => Some(id),
            _ => None,
        }
    }
}

struct Press {
    id: u32,
    button: u8,
    origin: Point,
    path: Vec<NodeId>,
    control: Option<NodeId>,
    long_press_at: Option<f32>,
    click: bool,
    motion: Motion,
}

#[derive(Clone, Copy)]
struct Click {
    finger: i32,
    button: u8,
    time: f32,
    position: Point,
    count: u8,
}

#[derive(Default)]
struct Contact {
    finger: Option<i32>,
    position: Point,
    hit: Option<NodeId>,
    outside: bool,
    hover: Vec<NodeId>,
    capture: Vec<NodeId>,
    presses: Vec<Press>,
    click: Option<Click>,
}

fn emit(out: &mut Vec<UiEvent>, id: NodeId, gesture: Gesture, sample: PointerSample) {
    out.push(UiEvent::new(id, Signal::Pointer(gesture, sample)));
}

fn nearest_pane(scene: &Scene, start: Option<NodeId>) -> Option<NodeId> {
    ancestors(scene, start)
        .take_while(|n| crate::scene::dialog::permits(scene, n.id))
        .map(|n| n.id)
        .find(|&id| scroll::effective_axes(scene, id) != (false, false))
}

fn thumb(id: NodeId) -> Option<(NodeId, bool)> {
    const TAG: u64 = 0xff << 56;
    let vertical = match id.0 & TAG {
        scroll::V_THUMB_FLAG => true,
        scroll::H_THUMB_FLAG => false,
        _ => return None,
    };
    Some((NodeId(id.0 & !TAG), vertical))
}

impl Contact {
    fn sample(&self) -> PointerSample {
        PointerSample {
            contact: self.finger.expect("active contact"),
            position: [self.position.0, self.position.1],
            ..PointerSample::default()
        }
    }

    fn isolate_modal(&mut self, scene: &mut Scene) {
        if crate::scene::dialog::active(scene).is_none() {
            return;
        }
        self.capture
            .retain(|&id| crate::scene::dialog::permits(scene, id));
        self.hover
            .retain(|&id| crate::scene::dialog::permits(scene, id));
        let sample = self.sample();
        self.presses.retain(|p| {
            let owner = p.path.first().copied().or_else(|| p.motion.pane());
            let outside = owner.is_some_and(|id| !crate::scene::dialog::permits(scene, id));
            if outside {
                p.finish(
                    scene,
                    PointerSample {
                        button: p.button,
                        ..sample
                    },
                    true,
                    &mut Vec::new(),
                );
            }
            !outside
        });
    }

    fn update_hover(&mut self, scene: &Scene, out: &mut Vec<UiEvent>) {
        let next: Vec<_> = ancestors(scene, self.hit).map(|n| n.id).collect();
        let common = next
            .iter()
            .rev()
            .zip(self.hover.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let sample = self.sample();
        for &id in &self.hover[..self.hover.len() - common] {
            emit(out, id, Gesture::Leave, sample);
        }
        // Enter fires outer-to-inner to match DOM pointerenter; Leave stays inner-to-outer.
        for &id in next[..next.len() - common].iter().rev() {
            emit(out, id, Gesture::Enter, sample);
        }
        self.hover = next;
    }

    fn hold(&mut self, scene: &Scene, now: f32, out: &mut Vec<UiEvent>) {
        let sample = self.sample();
        for press in &mut self.presses {
            if press.long_press_at.is_some_and(|deadline| now >= deadline) {
                press.long_press_at = None;
                if let Some(&id) = press.path.first().filter(|&&id| accepts_pointer(scene, id)) {
                    emit(
                        out,
                        id,
                        Gesture::LongPress,
                        PointerSample {
                            press_id: press.id,
                            button: press.button,
                            ..sample
                        },
                    );
                }
            }
        }
    }

    fn down(
        &mut self,
        scene: &mut Scene,
        event: &PointerEvent,
        press_id: u32,
        time: f32,
        out: &mut Vec<UiEvent>,
    ) {
        let sample = PointerSample {
            press_id,
            button: event.button,
            ..self.sample()
        };
        if let Some(i) = self.presses.iter().position(|p| p.button == event.button) {
            let prior = self.presses.remove(i);
            prior.finish(scene, sample, true, out);
            if self.presses.is_empty() {
                self.capture.clear();
            }
        }
        if self.hit.is_none() && crate::scene::dialog::active(scene).is_some() {
            return;
        }
        // One physical mouse can drive only one drag or scrollbar at a time.
        let owns_motion = self.presses.is_empty();
        if let Some((id, vertical)) = self.hit.and_then(thumb).filter(|_| owns_motion) {
            let rect = if vertical {
                scroll::v_thumb_rect(scene, id)
            } else {
                scroll::h_thumb_rect(scene, id)
            };
            if let (Some(rect), Some(state)) = (rect, scene.scroll.get_mut(id)) {
                state.scroll_dragging = true;
                let offset = if vertical {
                    event.y - rect.y
                } else {
                    event.x - rect.x
                };
                self.presses.push(Press {
                    id: press_id,
                    button: event.button,
                    origin: self.position,
                    path: Vec::new(),
                    control: None,
                    long_press_at: None,
                    click: false,
                    motion: Motion::Grip {
                        owner: id,
                        vertical,
                        offset,
                    },
                });
            }
            return;
        }
        let hit = self.hit.filter(|&id| accepts_pointer(scene, id));
        close_outside_dropdowns(scene, self.hit);
        let path: Vec<_> = ancestors(scene, hit).map(|n| n.id).collect();
        let drag = ancestors(scene, hit)
            .find(|n| n.interaction.draggable)
            .map(|n| n.id);
        let focus = ancestors(scene, hit)
            .find(|n| n.interaction.tabindex.is_some_and(|i| i >= 0))
            .map(|n| n.id);
        let owner = if event.button == 0 {
            control::find_control_at(scene, hit)
        } else {
            None
        };
        let pan =
            if owner.is_some_and(|id| control::occupies_gesture(scene, id, event.touch_id < 0)) {
                None
            } else {
                nearest_pane(scene, hit)
            };
        self.presses.push(Press {
            id: press_id,
            button: event.button,
            origin: self.position,
            path,
            control: owner,
            long_press_at: Some(time + LONGPRESS_TRIGGER),
            click: true,
            motion: Motion::Pending {
                drag: drag.filter(|_| owns_motion),
                pan: pan.filter(|_| owns_motion),
            },
        });
        if let Some(id) = owner {
            out.extend(control::on_pointer_down(scene, id, sample.position));
        }
        focus_node(scene, focus, out);
        if let Some(id) = hit {
            emit(out, id, Gesture::Down, sample);
        }
    }

    fn moved(&mut self, scene: &mut Scene, previous: Point, dt: f32, out: &mut Vec<UiEvent>) {
        let sample = self.sample();
        for press in &mut self.presses {
            let sample = PointerSample {
                press_id: press.id,
                button: press.button,
                ..sample
            };
            if distance(self.position, press.origin) > MOVE_CANCEL_PX {
                press.click = false;
                press.long_press_at = None;
            }
            if let Some(id) = press.control {
                out.extend(control::on_pointer_move(
                    scene,
                    id,
                    sample.position,
                    sample.contact < 0,
                ));
            }
            press.advance(scene, self.position, previous, dt, sample, out);
        }
        self.update_hover(scene, out);
        for &id in &self.capture {
            if scene.get(id).is_some() {
                emit(out, id, Gesture::Move, sample);
            }
        }
    }

    fn release(
        &mut self,
        scene: &mut Scene,
        event: &PointerEvent,
        now: f32,
        defer_dialogs: bool,
        out: &mut Vec<UiEvent>,
    ) -> Option<PendingDialogClick> {
        let mut pending = None;
        let sample = PointerSample {
            button: event.button,
            ..self.sample()
        };
        let canceled = event.kind == PointerKind::Canceled;
        let hit = self.hit.filter(|&id| accepts_pointer(scene, id));
        let press = self
            .presses
            .iter()
            .position(|p| p.button == event.button)
            .map(|i| self.presses.remove(i));
        let sample = PointerSample {
            press_id: press.as_ref().map_or(0, |press| press.id),
            ..sample
        };
        if let Some(press) = &press {
            press.finish(scene, sample, canceled, out);
        }
        let grip = press
            .as_ref()
            .is_some_and(|p| matches!(p.motion, Motion::Grip { .. }));
        if let Some(id) = hit.filter(|_| !grip) {
            emit(out, id, Gesture::Up, sample);
            let target = press
                .as_ref()
                .filter(|p| {
                    !canceled
                        && p.click
                        && distance(self.position, p.origin) <= click_threshold(event.touch_id)
                })
                .and_then(|p| {
                    p.path
                        .first()
                        .copied()
                        .filter(|&leaf| accepts_pointer(scene, leaf))
                        .or_else(|| {
                            ancestors(scene, hit)
                                .find(|n| p.path.contains(&n.id))
                                .map(|n| n.id)
                        })
                });
            if let Some(id) = target {
                let count = self.record_click(event, now);
                emit(
                    out,
                    id,
                    Gesture::Click,
                    PointerSample {
                        clicks: count,
                        ..sample
                    },
                );
                if event.button == 0 {
                    if defer_dialogs {
                        if crate::scene::dialog::button_action(scene, id).is_some() {
                            pending = Some(PendingDialogClick {
                                target: id,
                                press_id: sample.press_id,
                            });
                        }
                    } else {
                        crate::scene::dialog::activate(scene, id, out);
                    }
                }
            } else {
                self.click = None;
            }
        }
        if canceled {
            self.click = None;
        }
        for &id in &self.capture {
            if scene.get(id).is_some() && !ancestors(scene, hit).any(|n| n.id == id) {
                emit(out, id, Gesture::Up, sample);
            }
        }
        if self.presses.is_empty() {
            self.capture.clear();
        }
        if event.touch_id >= 0 {
            self.hit = None;
        }
        self.update_hover(scene, out);
        if event.touch_id >= 0 {
            self.finger = None;
        }
        pending
    }

    fn record_click(&mut self, event: &PointerEvent, now: f32) -> u8 {
        let second = self.click.is_some_and(|prior| {
            prior.count == 1
                && prior.finger == event.touch_id
                && prior.button == event.button
                && now - prior.time < DOUBLE_CLICK_TIME
                && distance(prior.position, self.position) < click_threshold(event.touch_id)
        });
        let count = if second { 2 } else { 1 };
        self.click = Some(Click {
            finger: event.touch_id,
            button: event.button,
            time: now,
            position: self.position,
            count,
        });
        count
    }
}

impl Press {
    fn finish(
        &self,
        scene: &mut Scene,
        sample: PointerSample,
        canceled: bool,
        out: &mut Vec<UiEvent>,
    ) {
        if let Some(id) = self.control {
            out.extend(control::on_pointer_up(scene, id));
        }
        if let Motion::Drag { owner, .. } = self.motion {
            if scene.get(owner).is_some() {
                emit(
                    out,
                    owner,
                    Gesture::DragEnd,
                    PointerSample {
                        press_id: self.id,
                        ..sample
                    },
                );
            }
        }
        if let Some(state) = self.motion.pane().and_then(|id| scene.scroll.get_mut(id)) {
            if !canceled && matches!(self.motion, Motion::Pan(_)) {
                state.begin_snap_release(sample.contact >= 0);
            }
            state.scroll_dragging = false;
        }
    }

    fn advance(
        &mut self,
        scene: &mut Scene,
        pos: Point,
        previous: Point,
        dt: f32,
        sample: PointerSample,
        out: &mut Vec<UiEvent>,
    ) {
        if let Motion::Pending { drag, pan } = self.motion {
            let travel = distance(pos, self.origin);
            if let Some(owner) = pan.filter(|_| travel >= scroll_threshold(sample.contact)) {
                let (x, y) = scroll::effective_axes(scene, owner);
                let dx = (pos.0 - self.origin.0).abs();
                let dy = (pos.1 - self.origin.1).abs();
                if (x && dx >= dy) || (y && dy >= dx) {
                    self.motion = Motion::Pan(owner);
                    let state = scene.scroll.get_mut(owner).unwrap();
                    state.scroll_dragging = true;
                    state.snap_ref_pos = match state.snap_axis {
                        Some(0) => state.scroll_pos.0,
                        Some(_) => state.scroll_pos.1,
                        None => 0.0,
                    };
                } else {
                    let parent = scene.get(owner).and_then(|n| n.parent);
                    self.motion = Motion::Pending {
                        drag,
                        pan: nearest_pane(scene, parent),
                    };
                }
            }
            if let Some(id) = drag.filter(|&id| {
                matches!(self.motion, Motion::Pending { .. })
                    && travel > drag_threshold(sample.contact)
                    && accepts_pointer(scene, id)
            }) {
                self.motion = Motion::Drag {
                    owner: id,
                    previous: self.origin,
                };
                emit(out, id, Gesture::DragStart, sample);
            }
            if !matches!(self.motion, Motion::Pending { .. }) {
                self.click = false;
                self.long_press_at = None;
            }
        }
        match &mut self.motion {
            Motion::Drag {
                owner,
                previous: origin,
            } => {
                if scene.get(*owner).is_some() {
                    emit(
                        out,
                        *owner,
                        Gesture::DragMove,
                        PointerSample {
                            delta: [pos.0 - origin.0, pos.1 - origin.1],
                            ..sample
                        },
                    );
                }
                *origin = pos;
            }
            Motion::Pan(id) => {
                let (x, y) = scroll::effective_axes(scene, *id);
                if let Some(state) = scene.scroll.get_mut(*id) {
                    let dx = if x { previous.0 - pos.0 } else { 0.0 };
                    let dy = if y { previous.1 - pos.1 } else { 0.0 };
                    state.drag_follow((dx, dy), dt);
                }
            }
            Motion::Grip {
                owner,
                vertical,
                offset,
            } => move_grip(scene, *owner, *vertical, *offset, pos),
            Motion::Pending { .. } => {}
        }
    }
}

fn move_grip(scene: &mut Scene, id: NodeId, vertical: bool, offset: f32, pos: Point) {
    let rect = if vertical {
        scroll::v_thumb_rect(scene, id)
    } else {
        scroll::h_thumb_rect(scene, id)
    };
    let (Some(thumb), Some(owner)) = (rect, scene.get(id)) else {
        return;
    };
    let track = owner.layout_rect;
    let state = scene.scroll.get_mut(id).unwrap();
    let (pointer, edge, travel, overlap, current) = if vertical {
        (
            pos.1,
            thumb.y,
            track.h - thumb.h,
            state.overlap.1,
            &mut state.scroll_pos.1,
        )
    } else {
        (
            pos.0,
            thumb.x,
            track.w - thumb.w,
            state.overlap.0,
            &mut state.scroll_pos.0,
        )
    };
    if travel > 0.0 {
        // The painted thumb already includes scrolling by its ancestors.
        *current = (current.clamp(0.0, overlap) + (pointer - edge - offset) * overlap / travel)
            .clamp(0., overlap);
    }
}

pub struct PointerState {
    slots: [Contact; 5],
    press_id: u32,
    pub time_s: f32,
    styled: Vec<NodeId>,
}

impl Default for PointerState {
    fn default() -> Self {
        let mut slots: [Contact; 5] = std::array::from_fn(|_| Contact::default());
        slots[0].finger = Some(-1);
        slots[0].outside = true;
        Self {
            slots,
            press_id: 0,
            time_s: 0.0,
            styled: Vec::new(),
        }
    }
}

impl PointerState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn last_pos(&self) -> Point {
        self.slots[0].position
    }

    fn ui_target(scene: &Scene, id: NodeId) -> bool {
        thumb(id).is_some() || scene.get(id).is_some_and(|n| n.parent.is_some())
    }

    pub fn is_ui_at(scene: &Scene, position: (f32, f32)) -> bool {
        crate::scene::dialog::active(scene).is_some()
            || hit_test(scene, position).is_some_and(|id| Self::ui_target(scene, id))
    }

    pub fn is_pointer_on_ui(&self, scene: &Scene) -> bool {
        crate::scene::dialog::active(scene).is_some()
            || self
                .slots
                .iter()
                .filter(|s| s.finger.is_some())
                .filter_map(|s| s.hit)
                .any(|id| Self::ui_target(scene, id))
    }

    pub fn cursor_intent(&self, scene: &Scene) -> CursorIntent {
        for node in ancestors(scene, self.slots[0].hit) {
            match node.style.cursor {
                CursorStyle::Pointer => return CursorIntent::Hand,
                CursorStyle::System => return CursorIntent::Arrow,
                CursorStyle::Hidden => return CursorIntent::Hidden,
                CursorStyle::Auto => {}
            }
            if node.kind.ua_hover_hand() {
                return if node.interaction.touchable && accepts_pointer(scene, node.id) {
                    CursorIntent::Hand
                } else {
                    CursorIntent::Arrow
                };
            }
        }
        CursorIntent::Arrow
    }

    fn existing(&self, finger: i32) -> Option<usize> {
        self.slots.iter().position(|p| p.finger == Some(finger))
    }

    fn acquire(&mut self, finger: i32) -> Option<&mut Contact> {
        if finger < -1 {
            return None;
        }
        let idx = self
            .existing(finger)
            .or_else(|| {
                self.slots
                    .iter()
                    .position(|p| p.finger.is_none() && p.click.is_some_and(|c| c.finger == finger))
            })
            .or_else(|| self.slots.iter().position(|p| p.finger.is_none()))?;
        let slot = &mut self.slots[idx];
        slot.finger = Some(finger);
        Some(slot)
    }

    pub fn add_touch_monitor(&mut self, finger: i32, node: NodeId) {
        if let Some(i) = self.existing(finger) {
            let capture = &mut self.slots[i].capture;
            if !capture.contains(&node) {
                capture.push(node);
            }
        }
    }

    pub fn remove_touch_monitor(&mut self, node: NodeId) {
        for slot in &mut self.slots {
            slot.capture.retain(|&id| id != node);
        }
    }

    pub fn cancel_click(&mut self, finger: i32) {
        self.cancel_click_for_press(finger, None);
    }

    pub(crate) fn cancel_click_for_press(&mut self, finger: i32, press_id: Option<u32>) {
        if let Some(i) = self.existing(finger) {
            for press in &mut self.slots[i].presses {
                if press_id.is_none_or(|id| press.id == id) {
                    press.click = false;
                }
            }
        }
    }

    pub fn process(&mut self, scene: &mut Scene, events: &[PointerEvent]) -> Vec<UiEvent> {
        let mut output = Vec::new();
        self.dispatch(scene, events, 1.0 / 60.0, false, &mut output);
        output
    }

    pub(crate) fn dispatch(
        &mut self,
        scene: &mut Scene,
        events: &[PointerEvent],
        dt: f32,
        defer_dialogs: bool,
        out: &mut Vec<UiEvent>,
    ) -> Option<(usize, PendingDialogClick)> {
        let now = self.time_s;
        for slot in &mut self.slots {
            let Some(finger) = slot.finger else { continue };
            slot.isolate_modal(scene);
            if !slot.outside && !events.iter().any(|e| e.touch_id == finger) {
                slot.hit = hit_test(scene, slot.position);
                slot.update_hover(scene, out);
            }
            slot.hold(scene, now, out);
        }
        let mut deferred = None;
        for (index, event) in events.iter().enumerate() {
            if event.kind == PointerKind::Leave && event.touch_id != -1 {
                continue;
            }
            if event.kind == PointerKind::Down {
                self.press_id = self.press_id.wrapping_add(1).max(1);
            }
            let press_id = self.press_id;
            let Some(slot) = self.acquire(event.touch_id) else {
                continue;
            };
            slot.isolate_modal(scene);
            let previous = slot.position;
            if event.kind == PointerKind::Leave {
                slot.hit = None;
                slot.outside = true;
            } else if event.kind != PointerKind::Canceled || !slot.outside {
                slot.position = (event.x, event.y);
                slot.outside = false;
                slot.hit = hit_test(scene, slot.position);
            }
            match event.kind {
                PointerKind::Move => slot.moved(scene, previous, dt, out),
                PointerKind::Down => {
                    slot.down(scene, event, press_id, now, out);
                    slot.update_hover(scene, out);
                }
                PointerKind::Up | PointerKind::Canceled => {
                    if let Some(click) = slot.release(scene, event, now, defer_dialogs, out) {
                        // Later input must see the modal state after the host accepts or vetoes it.
                        deferred = Some((index + 1, click));
                        break;
                    }
                }
                PointerKind::Leave => slot.update_hover(scene, out),
            }
        }
        let flags = NodeFlags::HOVERED | NodeFlags::ACTIVE;
        for id in self.styled.drain(..) {
            if let Some(n) = scene.get_mut(id) {
                n.interaction.flags.remove(flags);
            }
        }
        for slot in self.slots.iter().filter(|p| p.finger.is_some()) {
            for &id in &slot.hover {
                if let Some(n) = scene.get_mut(id) {
                    n.interaction.flags.insert(NodeFlags::HOVERED);
                    self.styled.push(id);
                }
            }
            for press in &slot.presses {
                let mut next = press.path.first().copied();
                while let Some(node) = next.and_then(|id| scene.get_mut(id)) {
                    if node.interaction.flags.contains(NodeFlags::DISABLED) {
                        break;
                    }
                    node.interaction.flags.insert(NodeFlags::ACTIVE);
                    self.styled.push(node.id);
                    next = node.parent;
                }
            }
        }
        deferred
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
