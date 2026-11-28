use crate::event::Signal;
use crate::event::UiEvent;
use crate::scene::node::{ControlState, NodeFlags, NodeId, Scene};
use crate::scene::text_cursor::{hit_byte_offset, line_byte_ranges};

use super::dropdown::{
    close_dropdown, commit_dropdown_selection, dropdown_option_at_pos, open_dropdown, pos_in_popup,
    world_rect_contains,
};
use super::roles::ROLE_TAB;
use super::tablist::set_tablist_selected_index;
use super::text_buffer::{display_to_value_byte, display_value_masked, mask_char};

/// 命中控件内部的视觉部件时，沿父链找到处理交互的控件。
pub fn find_control_at(scene: &Scene, hit: Option<NodeId>) -> Option<NodeId> {
    let mut cur = hit;
    while let Some(id) = cur {
        if scene.controls.get(id).is_some() {
            return Some(id);
        }
        cur = scene.get(id).and_then(|n| n.parent);
    }
    None
}

/// 滑块接管拖动。文本框只接管鼠标选区，触摸拖动仍可滚动祖先容器。
pub fn occupies_gesture(scene: &Scene, id: NodeId, is_mouse: bool) -> bool {
    let disabled = scene
        .get(id)
        .is_some_and(|n| n.interaction.flags.contains(NodeFlags::DISABLED));
    if disabled {
        return false;
    }
    let is_slider = matches!(scene.controls.get(id), Some(ControlState::Slider { .. }));
    let is_text = matches!(
        scene.controls.get(id),
        Some(
            ControlState::TextField(_)
                | ControlState::TextArea(_)
                | ControlState::NumberField { .. }
        )
    );
    is_slider || (is_mouse && is_text)
}

pub fn on_pointer_down(scene: &mut Scene, id: NodeId, pos: [f32; 2]) -> Vec<UiEvent> {
    let mut out = Vec::new();
    if scene
        .get(id)
        .is_some_and(|n| n.interaction.flags.contains(NodeFlags::DISABLED))
    {
        return out;
    }
    let Some(state) = scene.controls.get(id).cloned() else {
        return out;
    };
    match state {
        ControlState::Toggle { .. } | ControlState::Radio { .. } => {
            activate_checked(scene, id, &mut out)
        }
        ControlState::Slider { .. } => {
            if let Some(ControlState::Slider { dragging, .. }) = scene.controls.get_mut(id) {
                *dragging = true;
            }
            if let Some(v) = slider_pos_to_value(scene, id, pos) {
                set_slider_value(scene, id, v, &mut out);
            }
        }
        // 文本布局以内容盒为原点，先将世界坐标换算到该坐标系。
        ControlState::TextField(_)
        | ControlState::TextArea(_)
        | ControlState::NumberField { .. } => {
            if let Some(n) = scene.get(id) {
                let lr = n.layout_rect;
                let border_left = crate::render::resolve_lp(n.style.taffy_style.border.left);
                let padding_left = crate::render::resolve_lp(n.style.taffy_style.padding.left);
                let border_top = crate::render::resolve_lp(n.style.taffy_style.border.top);
                let padding_top = crate::render::resolve_lp(n.style.taffy_style.padding.top);
                let local_x = pos[0] - lr.x - border_left - padding_left;
                let local_y = pos[1] - lr.y - border_top - padding_top;
                on_text_pointer_down(scene, id, local_x, local_y);
            }
        }
        ControlState::Progress { .. } => {}
        ControlState::Dropdown { open, .. } => {
            if open {
                if let Some(idx) = dropdown_option_at_pos(scene, id, pos) {
                    commit_dropdown_selection(scene, id, idx, &mut out);
                } else if !pos_in_popup(scene, id, pos) {
                    close_dropdown(scene, id);
                }
            } else {
                open_dropdown(scene, id);
            }
        }
        ControlState::TabList { .. } => {
            let tab_ids: Vec<NodeId> = scene
                .get(id)
                .map(|n| n.children.clone())
                .unwrap_or_default()
                .into_iter()
                .filter(|&c| scene.roles.role_of(c) == Some(ROLE_TAB))
                .collect();
            for (i, &tab) in tab_ids.iter().enumerate() {
                if world_rect_contains(scene, tab, pos) {
                    set_tablist_selected_index(scene, id, i, &mut out);
                    break;
                }
            }
        }
        ControlState::TreeItem { .. } => {
            super::tree::activate_tree_item(scene, id, &mut out);
        }
        ControlState::Tree { .. } => {}
    }
    out
}

/// 拖动滑块时连续更新值，释放时另发提交事件。
pub fn on_pointer_move(
    scene: &mut Scene,
    id: NodeId,
    pos: [f32; 2],
    is_mouse: bool,
) -> Vec<UiEvent> {
    let mut out = Vec::new();
    let dragging = matches!(
        scene.controls.get(id),
        Some(ControlState::Slider { dragging: true, .. })
    );
    if dragging {
        if let Some(v) = slider_pos_to_value(scene, id, pos) {
            set_slider_value(scene, id, v, &mut out);
        }
        return out;
    }
    let is_text = matches!(
        scene.controls.get(id),
        Some(
            ControlState::TextField(_)
                | ControlState::TextArea(_)
                | ControlState::NumberField { .. }
        )
    );
    let disabled = scene
        .get(id)
        .is_some_and(|n| n.interaction.flags.contains(NodeFlags::DISABLED));
    if is_mouse && is_text && !disabled {
        if let Some(n) = scene.get(id) {
            let lr = n.layout_rect;
            let border_left = crate::render::resolve_lp(n.style.taffy_style.border.left);
            let padding_left = crate::render::resolve_lp(n.style.taffy_style.padding.left);
            let border_top = crate::render::resolve_lp(n.style.taffy_style.border.top);
            let padding_top = crate::render::resolve_lp(n.style.taffy_style.padding.top);
            let local_x = pos[0] - lr.x - border_left - padding_left;
            let local_y = pos[1] - lr.y - border_top - padding_top;
            on_text_pointer_drag(scene, id, local_x, local_y);
        }
    }
    out
}

pub fn on_pointer_up(scene: &mut Scene, id: NodeId) -> Vec<UiEvent> {
    let mut out = Vec::new();
    let prev = scene.controls.get(id).cloned();
    if let Some(ControlState::Slider {
        value, dragging, ..
    }) = prev
    {
        if dragging {
            if let Some(ControlState::Slider { dragging: d, .. }) = scene.controls.get_mut(id) {
                *d = false;
            }
            out.push(UiEvent::new(id, Signal::ValueCommitted(value)));
        }
    }
    out
}

/// 点击在显示文本中定位，存入选区的则是原值的字节偏移。
pub fn on_text_pointer_down(scene: &mut Scene, id: NodeId, local_x: f32, local_y: f32) {
    let Some(offset) = text_hit_offset(scene, id, local_x, local_y) else {
        return;
    };
    if let Some(
        ControlState::TextField(e)
        | ControlState::TextArea(e)
        | ControlState::NumberField { edit: e, .. },
    ) = scene.controls.get_mut(id)
    {
        e.cursor = offset;
        e.anchor = offset;
        e.ideal_cursor_valid = false;
        e.cursor_visible = true;
        e.cursor_timer = 0.0;
    }
}

/// 拖动只移动选区的活动端。
pub fn on_text_pointer_drag(scene: &mut Scene, id: NodeId, local_x: f32, local_y: f32) {
    let Some(offset) = text_hit_offset(scene, id, local_x, local_y) else {
        return;
    };
    if let Some(
        ControlState::TextField(e)
        | ControlState::TextArea(e)
        | ControlState::NumberField { edit: e, .. },
    ) = scene.controls.get_mut(id)
    {
        e.cursor = offset;
        e.ideal_cursor_valid = false;
        e.cursor_visible = true;
        e.cursor_timer = 0.0;
    }
}

fn text_hit_offset(scene: &mut Scene, id: NodeId, local_x: f32, local_y: f32) -> Option<usize> {
    let (view_x, view_y, value) = match scene.controls.get(id) {
        Some(
            ControlState::TextField(e)
            | ControlState::TextArea(e)
            | ControlState::NumberField { edit: e, .. },
        ) => (e.view_x, e.view_y, e.value.clone()),
        _ => return None,
    };
    // 加上已滚出视口的部分，才得到布局中的字形位置。
    let local_x = local_x + view_x;
    let local_y = local_y + view_y;
    let layout = scene.text_layouts[id.index()].as_ref().cloned()?;
    // 掩码字符和输入法预编辑串可能改变字节长度，命中结果须换算回原值。
    let display = {
        let mask = scene
            .get(id)
            .and_then(|n| n.style.text_security)
            .map(mask_char);
        match scene.controls.get(id) {
            Some(
                ControlState::TextField(e)
                | ControlState::TextArea(e)
                | ControlState::NumberField { edit: e, .. },
            ) => display_value_masked(e, mask).0,
            _ => return None,
        }
    };
    let ranges = line_byte_ranges(&layout, &display);
    let display_off = hit_byte_offset(&layout, &ranges, local_x, local_y);
    let offset = display_to_value_byte(&display, &value, display_off);
    Some(value.floor_char_boundary(offset))
}

/// 同名单选的互斥对用户操作和宿主写入都生效。
pub fn set_checked(scene: &mut Scene, id: NodeId, value: bool) -> Option<bool> {
    let (previous, group) = match scene.controls.get(id)? {
        ControlState::Toggle { checked } => (*checked, None),
        ControlState::Radio { checked, name } => (*checked, value.then(|| name.clone())),
        _ => return None,
    };
    if let Some(group) = group {
        for (other, state) in scene.controls.0.iter_mut() {
            if *other != id {
                if let ControlState::Radio { name, checked } = state {
                    if *name == group {
                        *checked = false;
                    }
                }
            }
        }
    }
    match scene.controls.get_mut(id)? {
        ControlState::Toggle { checked } | ControlState::Radio { checked, .. } => *checked = value,
        _ => return None,
    }
    Some(previous != value)
}

fn activate_checked(scene: &mut Scene, id: NodeId, out: &mut Vec<UiEvent>) {
    let value = match scene.controls.get(id) {
        Some(ControlState::Toggle { checked }) => !checked,
        Some(ControlState::Radio { .. }) => true,
        _ => return,
    };
    if set_checked(scene, id, value) == Some(true) {
        out.push(UiEvent::new(id, Signal::Checked(value)));
    }
}

pub(crate) fn on_choice_key(
    scene: &mut Scene,
    id: NodeId,
    key: u32,
    down: bool,
    out: &mut Vec<UiEvent>,
) -> bool {
    use crate::input::{
        activation_disabled, focus_node, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_SPACE, KEY_UP,
    };
    if !matches!(
        scene.controls.get(id),
        Some(ControlState::Toggle { .. } | ControlState::Radio { .. })
    ) {
        return false;
    }
    if key == KEY_SPACE {
        if down {
            scene.space_pressed_button = Some(id);
        } else if scene.space_pressed_button.take() == Some(id) {
            activate_checked(scene, id, out);
        }
        return true;
    }
    let Some(ControlState::Radio { name, .. }) = scene.controls.get(id) else {
        return false;
    };
    if !down || !matches!(key, KEY_DOWN | KEY_UP | KEY_RIGHT | KEY_LEFT) {
        return false;
    }
    let mut radios = Vec::new();
    let mut pending: Vec<_> = scene.roots.iter().rev().copied().collect();
    while let Some(candidate) = pending.pop() {
        let Some(node) = scene.get(candidate) else {
            continue;
        };
        if !crate::scene::stacking::screen_node(scene, node)
            || activation_disabled(scene, candidate)
        {
            continue;
        }
        if matches!(scene.controls.get(candidate), Some(ControlState::Radio { name: group, .. }) if group == name)
        {
            radios.push(candidate);
        }
        pending.extend(node.children.iter().rev().copied());
    }
    if let Some(index) = radios.iter().position(|candidate| *candidate == id) {
        let len = radios.len();
        let offset = if matches!(key, KEY_UP | KEY_LEFT) {
            len - 1
        } else {
            1
        };
        let next = radios[(index + offset) % len];
        focus_node(scene, Some(next), out);
        activate_checked(scene, next, out);
    }
    true
}

fn slider_pos_to_value(scene: &Scene, slider: NodeId, pos: [f32; 2]) -> Option<f32> {
    let (min, max, step) = match scene.controls.get(slider)? {
        ControlState::Slider { min, max, step, .. } => (*min, *max, *step),
        _ => return None,
    };
    if min > max {
        return None;
    }
    // 指针位于世界坐标中，滑轨的比较范围必须使用相同坐标系。
    let n = scene.get(slider)?;
    let r = n.layout_rect;
    if r.w <= 0.0 {
        return None;
    }
    let (x0, x1) = match scene.world_transforms.get(slider.index()).copied() {
        Some(wt) => {
            let (a, _) = crate::transform::apply_point(&wt, 0.0, 0.0);
            let (b, _) = crate::transform::apply_point(&wt, r.w, 0.0);
            (a, b)
        }
        None => (r.x, r.x + r.w),
    };
    if x1 - x0 <= 0.0 {
        return None;
    }
    let ratio = ((pos[0] - x0) / (x1 - x0)).clamp(0.0, 1.0);
    let raw = min + ratio * (max - min);
    let v = if step > 0.0 {
        min + ((raw - min) / step).round() * step
    } else {
        raw
    };
    Some(v.clamp(min, max))
}

pub(crate) fn on_slider_key(
    scene: &mut Scene,
    id: NodeId,
    key: u32,
    out: &mut Vec<UiEvent>,
) -> bool {
    use crate::input::{KEY_DOWN, KEY_END, KEY_HOME, KEY_LEFT, KEY_RIGHT, KEY_UP};
    let Some(ControlState::Slider {
        value,
        min,
        max,
        step,
        ..
    }) = scene.controls.get(id)
    else {
        return false;
    };
    let increment = if *step > 0.0 { *step } else { 1.0 };
    let next = match key {
        KEY_LEFT | KEY_DOWN => *value - increment,
        KEY_RIGHT | KEY_UP => *value + increment,
        KEY_HOME => *min,
        KEY_END => *max,
        _ => return false,
    };
    let next = next.clamp(min.min(*max), min.max(*max));
    if next != *value {
        set_slider_value(scene, id, next, out);
        out.push(UiEvent::new(id, Signal::ValueCommitted(next)));
    }
    true
}

fn set_slider_value(scene: &mut Scene, id: NodeId, value: f32, out: &mut Vec<UiEvent>) {
    if let Some(ControlState::Slider {
        value: v, min, max, ..
    }) = scene.controls.get_mut(id)
    {
        let (lo, hi) = if *min <= *max {
            (*min, *max)
        } else {
            (*max, *min)
        };
        let clamped = value.clamp(lo, hi);
        if *v != clamped {
            *v = clamped;
            out.push(UiEvent::new(id, Signal::ValueChanged(clamped)));
        }
    }
}
