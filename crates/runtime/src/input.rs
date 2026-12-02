//! Keyboard, text and pointer input in design-space coordinates.

use crate::event::{Signal, UiEvent};
use crate::scene::node::{ControlState, NodeFlags, NodeId, NodeKind, Scene};
use crate::scroll::{SCROLL_THRESHOLD_MOUSE, SCROLL_THRESHOLD_TOUCH};

/// 宿主读取该枚举的数值来选择平台光标。
#[repr(u32)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CursorIntent {
    #[default]
    Arrow = 0,
    Hand = 1,
    Hidden = 2,
}

impl CursorIntent {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => CursorIntent::Hand,
            2 => CursorIntent::Hidden,
            _ => CursorIntent::Arrow,
        }
    }

    pub fn as_u32(self) -> u32 {
        self as u32
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct PointerEvent {
    pub kind: PointerKind,
    pub button: u8,
    pub pad: [u8; 2],
    pub touch_id: i32, // 鼠标使用 -1，触点使用平台分配的编号。
    pub x: f32,
    pub y: f32,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerKind {
    Down = 0,
    Up = 1,
    Move = 2,
    Canceled = 3,
    /// The mouse left the host surface. Its buttons can still have pointer capture.
    Leave = 4,
}

/// Key codes and modifier bits are part of the host input ABI.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct KeyEvent {
    pub key_code: u32,
    pub modifiers: u8, // bit0=shift / bit1=ctrl / bit2=alt
    pub is_down: bool,
    pub pad: [u8; 2],
}

pub const MOD_SHIFT: u8 = 0x01;
pub const MOD_CTRL: u8 = 0x02;
pub const MOD_ALT: u8 = 0x04;

pub const KEY_TAB: u32 = 9;
pub const KEY_BACKSPACE: u32 = 8;
pub const KEY_RETURN: u32 = 13;
pub const KEY_SPACE: u32 = 32;
pub const KEY_ESCAPE: u32 = 27;
pub const KEY_DELETE: u32 = 127;
// Older native clients sent 323 for forward delete.
const LEGACY_KEY_DELETE: u32 = 323;
pub const KEY_LEFT: u32 = 276;
pub const KEY_RIGHT: u32 = 275;
pub const KEY_UP: u32 = 273;
pub const KEY_DOWN: u32 = 274;
pub const KEY_HOME: u32 = 278;
pub const KEY_END: u32 = 279;
pub const KEY_A: u32 = 97;
pub const KEY_C: u32 = 99;
pub const KEY_V: u32 = 118;
pub const KEY_X: u32 = 120;
pub const KEY_Z: u32 = 122;

pub const EVT_DOWN: u8 = 0;
pub const EVT_UP: u8 = 1;
pub const EVT_MOVE: u8 = 2;
pub const EVT_CLICK: u8 = 3;
pub const EVT_ROLL_OVER: u8 = 4;
pub const EVT_ROLL_OUT: u8 = 5;
pub const EVT_DRAG_START: u8 = 6;
pub const EVT_DRAG_MOVE: u8 = 7;
pub const EVT_DRAG_END: u8 = 8;
pub const EVT_LONG_PRESS: u8 = 9;
pub const EVT_KEY_DOWN: u8 = 12;
pub const EVT_KEY_UP: u8 = 13;
pub const EVT_FOCUS_IN: u8 = 14;
pub const EVT_FOCUS_OUT: u8 = 15;
pub const EVT_TWEEN_COMPLETE: u8 = 16;
pub const EVT_TRANSITION_SNAP: u8 = 29;
pub const EVT_VALUE_CHANGED: u8 = 22;
pub const EVT_CHECKED_CHANGED: u8 = 23;
pub const EVT_CHANGE_COMMITTED: u8 = 24;
pub const EVT_SUBMITTED: u8 = 25;
pub const EVT_SELECTION_CHANGED: u8 = 26;
pub const EVT_EXPAND_CHANGED: u8 = 30;
pub const EVT_PAGE_CHANGED: u8 = 31;
pub const EVT_SCROLL_CHANGED: u8 = 17;

const CLICK_THRESHOLD_MOUSE: f32 = 10.0;
const CLICK_THRESHOLD_TOUCH: f32 = 50.0;
const DOUBLE_CLICK_TIME: f32 = 0.35;
const MOVE_CANCEL_PX: f32 = 50.0;
const DRAG_THRESHOLD_MOUSE: f32 = 2.0;
const DRAG_THRESHOLD_TOUCH: f32 = 10.0;
const LONGPRESS_TRIGGER: f32 = 1.5;

fn click_threshold(touch_id: i32) -> f32 {
    if touch_id == -1 {
        CLICK_THRESHOLD_MOUSE
    } else {
        CLICK_THRESHOLD_TOUCH
    }
}

fn drag_threshold(touch_id: i32) -> f32 {
    if touch_id == -1 {
        DRAG_THRESHOLD_MOUSE
    } else {
        DRAG_THRESHOLD_TOUCH
    }
}

/// 滚动阈值高于拖动阈值，给可拖动控件优先接管手势的机会。
fn scroll_threshold(touch_id: i32) -> f32 {
    if touch_id == -1 {
        SCROLL_THRESHOLD_MOUSE
    } else {
        SCROLL_THRESHOLD_TOUCH
    }
}

mod pointer;
pub use pointer::{PendingDialogClick, PointerState};

fn ancestors(scene: &Scene, start: Option<NodeId>) -> impl Iterator<Item = &crate::scene::Node> {
    let root = crate::scene::dialog::active(scene);
    std::iter::successors(start.and_then(|id| scene.get(id)), move |node| {
        if Some(node.id) == root {
            return None;
        }
        scene.get(node.parent?)
    })
}

pub(crate) fn activation_disabled(scene: &Scene, id: NodeId) -> bool {
    ancestors(scene, Some(id)).any(|node| {
        node.interaction.flags.contains(NodeFlags::DISABLED)
            || scene
                .roles
                .get(node.id)
                .and_then(|role| role.attr("aria-disabled"))
                == Some("true")
    })
}

pub(crate) fn accepts_pointer(scene: &Scene, id: NodeId) -> bool {
    crate::scene::dialog::permits(scene, id)
        && crate::scene::stacking::on_screen(scene, id)
        && !activation_disabled(scene, id)
}

fn close_outside_dropdowns(scene: &mut Scene, hit: Option<NodeId>) {
    let open: Vec<_> = scene
        .controls
        .iter()
        .filter_map(|(id, control)| {
            (matches!(control, ControlState::Dropdown { open: true, .. })
                && !ancestors(scene, hit).any(|node| node.id == id))
            .then_some(id)
        })
        .collect();
    for id in open {
        crate::scene::control::close_dropdown(scene, id);
    }
}

/// 切换焦点时，先通知旧节点失焦，再通知新节点获焦。
pub(crate) fn focus_node(scene: &mut Scene, new: Option<NodeId>, out: &mut Vec<UiEvent>) {
    if let Some(root) = crate::scene::dialog::active(scene) {
        if new.is_none_or(|id| !crate::scene::dialog::permits(scene, id)) {
            if scene
                .focused_node
                .is_some_and(|id| crate::scene::dialog::permits(scene, id))
            {
                return;
            }
            return focus_node(scene, Some(root), out);
        }
    }
    let old = scene.focused_node;
    if old == new {
        return;
    }
    scene.space_pressed_button = None;
    if let Some(o) = old {
        if let Some(n) = scene.get_mut(o) {
            n.interaction.flags.remove(NodeFlags::FOCUSED);
        }
        out.push(UiEvent::new(o, Signal::Focus(false)));
    }
    if let Some(n) = new {
        if let Some(node) = scene.get_mut(n) {
            node.interaction.flags.insert(NodeFlags::FOCUSED);
        }
        out.push(UiEvent::new(n, Signal::Focus(true)));
    }
    scene.focused_node = new;
}

pub(crate) fn build_tab_chain(scene: &Scene) -> Vec<NodeId> {
    let roots = crate::scene::dialog::active(scene)
        .map(|id| vec![id])
        .unwrap_or_else(|| scene.roots.iter().rev().copied().collect());
    build_tab_chain_from(scene, roots)
}

pub(crate) fn build_tab_chain_from(scene: &Scene, mut work: Vec<NodeId>) -> Vec<NodeId> {
    let mut ordered = Vec::new();
    let mut natural = Vec::new();

    while let Some(id) = work.pop() {
        let Some(node) = scene.get(id) else { continue };
        if !crate::scene::stacking::screen_node(scene, node)
            || node.interaction.flags.contains(NodeFlags::DISABLED)
        {
            continue;
        }
        let tabindex = if let Some((owner, index)) = crate::scene::control::tab_index(scene, id) {
            match scene
                .focused_node
                .and_then(|focused| crate::scene::control::tab_index(scene, focused))
            {
                Some((focused_owner, focused_index)) if focused_owner == owner => {
                    // In manual mode, Tab leaves relative to the focused tab even before activation.
                    (focused_index == index).then_some(0)
                }
                _ => node
                    .interaction
                    .tabindex
                    .filter(|_| crate::scene::control::tab_selected(scene, id) == Some(true)),
            }
        } else {
            node.interaction.tabindex
        };
        match tabindex {
            Some(0) => natural.push(id),
            Some(index) if index > 0 => ordered.push((index, id)),
            _ => {}
        }
        work.extend(node.children.iter().rev().copied());
    }
    ordered.sort_by_key(|&(index, _)| index);
    ordered
        .into_iter()
        .map(|(_, id)| id)
        .chain(natural)
        .collect()
}

/// 焦点不在链中时，正向从首项开始，反向从末项开始。
fn next_focus(chain: &[NodeId], current: Option<NodeId>, backward: bool) -> Option<NodeId> {
    if chain.is_empty() {
        return None;
    }
    let idx = current.and_then(|c| chain.iter().position(|n| *n == c));
    let next = match idx {
        Some(i) => {
            let len = chain.len();
            let ni = if backward {
                (i + len - 1) % len
            } else {
                (i + 1) % len
            };
            chain[ni]
        }
        None => {
            if backward {
                *chain.last().unwrap()
            } else {
                chain[0]
            }
        }
    };
    Some(next)
}

/// 被控件处理的按键会被消费。其余按键传给焦点节点。
pub(crate) fn process_keys_with_clipboard(
    scene: &mut Scene,
    keys: &[KeyEvent],
    out: &mut Vec<UiEvent>,
    clipboard: &dyn crate::scene::control::Clipboard,
) {
    for ke in keys {
        let modal = crate::scene::dialog::active(scene);
        if ke.is_down {
            if let Some(root) = modal {
                scene.modal_key_owners.insert(ke.key_code, root);
            }
        } else if scene
            .modal_key_owners
            .remove(&ke.key_code)
            .is_some_and(|root| modal != Some(root))
        {
            continue;
        }
        if ke.is_down && ke.key_code == KEY_ESCAPE {
            if let Some(root) = crate::scene::dialog::active(scene) {
                crate::scene::dialog::close(scene, root, out);
                continue;
            }
        }
        let focused = scene.focused_node;
        if ke.is_down && ke.key_code == KEY_TAB {
            let chain = build_tab_chain(scene);
            if chain.is_empty() {
                continue;
            }
            let backward = (ke.modifiers & MOD_SHIFT) != 0;
            let next = next_focus(&chain, focused, backward);
            focus_node(scene, next, out);
            continue;
        }
        if focused.is_some_and(|id| activation_disabled(scene, id)) {
            scene.space_pressed_button = None;
            continue;
        }
        if focused.is_some_and(|id| {
            crate::scene::control::on_choice_key(scene, id, ke.key_code, ke.is_down, out)
        }) {
            continue;
        }
        if ke.is_down {
            if let Some(fid) = focused {
                let kind = scene.get(fid).map(|n| n.kind);
                if kind == Some(NodeKind::Slider)
                    && crate::scene::control::on_slider_key(scene, fid, ke.key_code, out)
                {
                    continue;
                }
                if matches!(ke.key_code, KEY_UP | KEY_DOWN) {
                    if let Some(state @ ControlState::NumberField { .. }) =
                        scene.controls.get_mut(fid)
                    {
                        let ControlState::NumberField { edit, step, .. } = state else {
                            unreachable!()
                        };
                        if !edit.readonly {
                            let step = if *step > 0.0 { *step } else { 1.0 };
                            let delta = if ke.key_code == KEY_UP { step } else { -step };
                            let value = edit.value.parse::<f32>().unwrap_or(0.0) + delta;
                            if crate::scene::control::set_number_value(state, value) == Some(true) {
                                if let ControlState::NumberField { edit, .. } = state {
                                    crate::scene::control::emit_edit_changed(
                                        out,
                                        fid,
                                        NodeKind::NumberField,
                                        edit,
                                    );
                                }
                            }
                        }
                        continue;
                    }
                }
                let is_text = matches!(
                    kind,
                    Some(NodeKind::TextField)
                        | Some(NodeKind::TextArea)
                        | Some(NodeKind::NumberField)
                );
                if is_text {
                    let ctrl = ke.modifiers & MOD_CTRL != 0;
                    let shift = ke.modifiers & MOD_SHIFT != 0;
                    let mut routed = false;
                    let mut changed = false;
                    let mask = scene
                        .get(fid)
                        .and_then(|node| node.style.text_security)
                        .map(crate::scene::control::mask_char);
                    let layout = scene.text_layouts.get(fid.index()).and_then(Option::as_ref);
                    if let Some((editor_kind, e)) = scene
                        .controls
                        .get_mut(fid)
                        .and_then(ControlState::editor_mut)
                    {
                        let nav_ctx = if editor_kind == NodeKind::TextArea
                            && matches!(ke.key_code, KEY_UP | KEY_DOWN | KEY_HOME | KEY_END)
                        {
                            layout.and_then(|layout| {
                                crate::scene::control::TextNavCtx::new(layout, e, mask)
                            })
                        } else {
                            None
                        };
                        match ke.key_code {
                            KEY_BACKSPACE => {
                                let deleted = if ctrl {
                                    crate::scene::control::delete_word(e, true)
                                } else {
                                    crate::scene::control::delete_char(e, editor_kind, true)
                                };
                                if deleted {
                                    changed = true;
                                }
                                routed = true;
                            }
                            KEY_DELETE | LEGACY_KEY_DELETE => {
                                let deleted = if ctrl {
                                    crate::scene::control::delete_word(e, false)
                                } else {
                                    crate::scene::control::delete_char(e, editor_kind, false)
                                };
                                if deleted {
                                    changed = true;
                                }
                                routed = true;
                            }
                            KEY_LEFT => {
                                if ctrl {
                                    crate::scene::control::move_word(e, false, shift);
                                } else {
                                    crate::scene::control::move_cursor(
                                        e,
                                        editor_kind,
                                        false,
                                        shift,
                                    );
                                }
                                routed = true;
                            }
                            KEY_RIGHT => {
                                if ctrl {
                                    crate::scene::control::move_word(e, true, shift);
                                } else {
                                    crate::scene::control::move_cursor(e, editor_kind, true, shift);
                                }
                                routed = true;
                            }
                            // 多行框的 Home/End 作用于视觉行，Ctrl 修饰时作用于整段文本。
                            KEY_HOME => {
                                match nav_ctx.as_ref() {
                                    Some(ctx) if !ctrl => {
                                        crate::scene::control::line_home_end(e, ctx, true, shift);
                                    }
                                    _ => {
                                        e.cursor = 0;
                                        if !shift {
                                            e.anchor = 0;
                                        }
                                    }
                                }
                                routed = true;
                            }
                            KEY_END => {
                                match nav_ctx.as_ref() {
                                    Some(ctx) if !ctrl => {
                                        crate::scene::control::line_home_end(e, ctx, false, shift);
                                    }
                                    _ => {
                                        e.cursor = e.value.len();
                                        if !shift {
                                            e.anchor = e.cursor;
                                        }
                                    }
                                }
                                routed = true;
                            }
                            KEY_UP if nav_ctx.is_some() => {
                                crate::scene::control::move_vertical(
                                    e,
                                    nav_ctx.as_ref().unwrap(),
                                    false,
                                    shift,
                                );
                                routed = true;
                            }
                            KEY_DOWN if nav_ctx.is_some() => {
                                crate::scene::control::move_vertical(
                                    e,
                                    nav_ctx.as_ref().unwrap(),
                                    true,
                                    shift,
                                );
                                routed = true;
                            }
                            KEY_A if ctrl => {
                                e.anchor = 0;
                                e.cursor = e.value.len();
                                routed = true;
                            }
                            KEY_RETURN => {
                                crate::scene::control::line_break(e, editor_kind, out, fid);
                                routed = true;
                            }
                            KEY_C if ctrl => {
                                crate::scene::control::copy_selection(e, clipboard);
                                routed = true;
                            }
                            KEY_X if ctrl => {
                                if crate::scene::control::cut_selection(e, clipboard) {
                                    changed = true;
                                }
                                routed = true;
                            }
                            KEY_V if ctrl => {
                                if crate::scene::control::paste(e, editor_kind, clipboard) {
                                    changed = true;
                                }
                                routed = true;
                            }
                            _ => {}
                        }
                        if changed {
                            crate::scene::control::emit_edit_changed(out, fid, editor_kind, e);
                        }
                    }
                    if !routed && ke.key_code == KEY_ESCAPE {
                        focus_node(scene, None, out);
                        routed = true;
                    }
                    if routed {
                        continue;
                    }
                }
                if kind == Some(NodeKind::Dropdown)
                    && crate::scene::control::on_dropdown_key(scene, fid, ke.key_code, out)
                {
                    continue;
                }
                // 手动激活模式的方向键只移动焦点，由提交键确认选择。
                if ke.is_down {
                    if let Some(tl) = crate::scene::control::find_tablist_ancestor(scene, Some(fid))
                    {
                        if crate::scene::control::on_tablist_key(scene, tl, ke.key_code, out) {
                            continue;
                        }
                    }
                }
                if ke.is_down
                    && scene.get(fid).map(|n| n.kind)
                        == Some(crate::scene::node::NodeKind::TreeItem)
                {
                    if let Some(tree) = crate::scene::control::tree_owner(scene, fid) {
                        if crate::scene::control::on_tree_key(scene, tree, ke.key_code, out) {
                            continue;
                        }
                    }
                }
            }
        }
        if let Some(n) = focused {
            out.push(UiEvent::new(
                n,
                Signal::Key {
                    down: ke.is_down,
                    code: ke.key_code,
                    modifiers: ke.modifiers,
                },
            ));
            if scene
                .get(n)
                .is_some_and(|node| node.kind == NodeKind::Button)
                && crate::scene::stacking::on_screen(scene, n)
            {
                let activate = match (ke.key_code, ke.is_down) {
                    (KEY_RETURN, true) => true,
                    (KEY_SPACE, true) => {
                        scene.space_pressed_button = Some(n);
                        false
                    }
                    (KEY_SPACE, false) => scene.space_pressed_button.take() == Some(n),
                    _ => false,
                };
                if activate {
                    out.push(UiEvent::new(
                        n,
                        Signal::Pointer(
                            crate::event::Gesture::Click,
                            crate::event::PointerSample {
                                contact: -1,
                                ..Default::default()
                            },
                        ),
                    ));
                    crate::scene::dialog::activate(scene, n, out);
                }
            }
        }
    }
}

pub use crate::scene::control::{filter_number_field_text, is_number_input_char};

pub(crate) fn process_text_input(scene: &mut Scene, codepoints: &[u32], out: &mut Vec<UiEvent>) {
    let Some(node) = scene.focused_node else {
        return;
    };
    if activation_disabled(scene, node) {
        return;
    }
    let Some((kind, edit)) = scene
        .controls
        .get_mut(node)
        .and_then(ControlState::editor_mut)
    else {
        return;
    };
    if codepoints.is_empty() {
        return;
    }
    let text: String = codepoints
        .iter()
        .copied()
        .filter_map(char::from_u32)
        .collect();
    if crate::scene::control::insert_text(edit, kind, &text) {
        crate::scene::control::emit_edit_changed(out, node, kind, edit);
    }
}
