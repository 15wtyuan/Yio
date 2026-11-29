use crate::event::Signal;
use crate::event::UiEvent;
use crate::input::{KEY_DOWN, KEY_ESCAPE, KEY_RETURN, KEY_SPACE, KEY_UP};
use crate::scene::dynamic::{append_child, create_node_from_template, remove_child, set_text};
use crate::scene::node::{ControlState, NodeId, NodeKind, Scene};

use super::roles::{find_child_by_role_recursive, find_child_by_slot, ROLE_LISTBOX, SLOT_VALUE};

pub(super) fn sync_dropdown_label(scene: &mut Scene, owner: NodeId, index: usize) {
    let Some(slot) = find_child_by_slot(scene, owner, SLOT_VALUE) else {
        return;
    };
    let label = nth_option_text(scene, owner, index).unwrap_or_default();
    let mut pending = vec![slot];
    let mut leaves = Vec::new();
    while let Some(id) = pending.pop() {
        let Some(node) = scene.get(id) else { continue };
        if node.kind == NodeKind::TextNode {
            leaves.push(id);
        } else {
            pending.extend(node.children.iter().rev().copied());
        }
    }
    if leaves.is_empty() {
        if label.is_empty() {
            return;
        }
        let id = create_node_from_template(scene, NodeKind::TextNode, Default::default(), None);
        append_child(scene, slot, id).expect("attach new value text to its live slot");
        leaves.push(id);
    }
    let target = leaves
        .iter()
        .copied()
        .find(|id| {
            scene
                .text_contents
                .get(id)
                .is_some_and(|text| !text.trim().is_empty())
        })
        .unwrap_or(leaves[0]);
    for id in leaves {
        let value = if id == target { label.as_str() } else { "" };
        if scene.text_contents.get(&id).map(String::as_str) != Some(value) {
            set_text(scene, id, value).expect("value slot text");
        }
    }
}

/// 按声明顺序找到第 n 个选项，拼接其子树中的文字。
pub fn nth_option_text(scene: &Scene, select: NodeId, n: usize) -> Option<String> {
    let popup = find_child_by_role_recursive(scene, select, ROLE_LISTBOX)?;
    let children = scene.get(popup)?.children.clone();
    let opt = children
        .into_iter()
        .filter(|&cid| {
            scene
                .get(cid)
                .is_some_and(|c| c.kind == NodeKind::OptionItem)
        })
        .nth(n)?;
    let mut buf = String::new();
    collect_subtree_text(scene, opt, &mut buf);
    Some(buf)
}

/// 实例化时把直接声明的选项移入弹出列表，保持节点句柄和选项顺序。
pub fn reparent_options_into_popup(scene: &mut Scene, select: NodeId) {
    let Some(popup) = find_child_by_role_recursive(scene, select, ROLE_LISTBOX) else {
        return;
    };
    let options: Vec<NodeId> = scene
        .get(select)
        .map(|n| n.children.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|&cid| {
            scene
                .get(cid)
                .is_some_and(|c| c.kind == NodeKind::OptionItem)
        })
        .collect();
    for opt in options {
        let _ = remove_child(scene, select, opt);
        let _ = append_child(scene, popup, opt);
    }
}

pub(crate) fn initialize_dropdown(scene: &mut Scene, select: NodeId) {
    reparent_options_into_popup(scene, select);
    if let Some(&ControlState::Dropdown { selected_index, .. }) = scene.controls.get(select) {
        sync_dropdown_label(scene, select, selected_index);
    }
}

fn collect_subtree_text(scene: &Scene, id: NodeId, buf: &mut String) {
    if let Some(t) = scene.text_contents.get(&id) {
        buf.push_str(t);
    }
    if let Some(n) = scene.get(id) {
        for &c in n.children.clone().iter() {
            collect_subtree_text(scene, c, buf);
        }
    }
}

fn dropdown_owner(scene: &Scene, from: NodeId) -> Option<NodeId> {
    let mut cur = scene.get(from)?.parent?;
    for _ in 0..100_000 {
        let n = scene.get(cur)?;
        if matches!(scene.controls.get(cur), Some(ControlState::Dropdown { .. })) {
            return Some(cur);
        }
        cur = n.parent?;
    }
    None
}

/// 索引按弹出列表中选项节点的声明顺序计算，装饰节点不占序号。
pub fn option_index(scene: &Scene, option: NodeId) -> Option<(NodeId, usize)> {
    let owner = dropdown_owner(scene, option)?;
    let idx = dropdown_option_list(scene, owner)
        .iter()
        .position(|&(cid, _)| cid == option)?;
    Some((owner, idx))
}

/// 优先返回 value 属性，缺少该属性时返回选项的文本。
pub fn dropdown_selected_value(scene: &Scene, select: NodeId) -> Option<String> {
    let (selected_index, option_values) = match scene.controls.get(select) {
        Some(ControlState::Dropdown {
            selected_index,
            option_values,
            ..
        }) => (*selected_index, option_values),
        _ => return None,
    };
    if let Some(Some(v)) = option_values.get(selected_index) {
        return Some(v.clone());
    }
    nth_option_text(scene, select, selected_index).map(|label| fallback_option_value(&label))
}

pub fn option_value(scene: &Scene, option: NodeId) -> Option<String> {
    let (owner, idx) = option_index(scene, option)?;
    if let Some(ControlState::Dropdown { option_values, .. }) = scene.controls.get(owner) {
        if let Some(Some(v)) = option_values.get(idx) {
            return Some(v.clone());
        }
    }
    let mut buf = String::new();
    collect_subtree_text(scene, option, &mut buf);
    Some(fallback_option_value(&buf))
}

fn fallback_option_value(label: &str) -> String {
    label.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn option_selected(scene: &Scene, option: NodeId) -> Option<bool> {
    let (owner, idx) = option_index(scene, option)?;
    match scene.controls.get(owner) {
        Some(ControlState::Dropdown { selected_index, .. }) => Some(*selected_index == idx),
        _ => None,
    }
}

pub(crate) fn dropdown_option_list(scene: &Scene, select: NodeId) -> Vec<(NodeId, bool)> {
    let Some(popup) = find_child_by_role_recursive(scene, select, ROLE_LISTBOX) else {
        return Vec::new();
    };
    scene
        .get(popup)
        .map(|n| n.children.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|&cid| {
            scene
                .get(cid)
                .is_some_and(|c| c.kind == NodeKind::OptionItem)
        })
        .map(|cid| {
            let disabled = crate::input::activation_disabled(scene, cid);
            (cid, disabled)
        })
        .collect()
}

/// 命中使用世界坐标，以便处理滚动和变换后的弹出列表。
pub(crate) fn world_rect_contains(scene: &Scene, node: NodeId, pos: [f32; 2]) -> bool {
    let Some(n) = scene.get(node) else {
        return false;
    };
    let r = n.layout_rect;
    match scene.world_transforms.get(node.index()).copied() {
        Some(wt) => {
            let (x0, y0) = crate::transform::apply_point(&wt, 0.0, 0.0);
            let (x1, y1) = crate::transform::apply_point(&wt, r.w, r.h);
            pos[0] >= x0 && pos[0] <= x1 && pos[1] >= y0 && pos[1] <= y1
        }
        None => pos[0] >= r.x && pos[0] <= r.x + r.w && pos[1] >= r.y && pos[1] <= r.y + r.h,
    }
}

pub(crate) fn dropdown_option_at_pos(
    scene: &Scene,
    select: NodeId,
    pos: [f32; 2],
) -> Option<usize> {
    let mut idx = 0usize;
    for (cid, disabled) in dropdown_option_list(scene, select) {
        if disabled {
            idx += 1;
            continue;
        }
        if world_rect_contains(scene, cid, pos) {
            return Some(idx);
        }
        idx += 1;
    }
    None
}

pub(crate) fn pos_in_popup(scene: &Scene, select: NodeId, pos: [f32; 2]) -> bool {
    let Some(popup) = find_child_by_role_recursive(scene, select, ROLE_LISTBOX) else {
        return false;
    };
    world_rect_contains(scene, popup, pos)
}

/// 提交后关闭列表，选择发生变化才产生选择事件。
pub(super) fn commit_dropdown_selection(
    scene: &mut Scene,
    select: NodeId,
    idx: usize,
    out: &mut Vec<UiEvent>,
) {
    let prev_committed = match scene.controls.get(select) {
        Some(ControlState::Dropdown {
            open_selected_index,
            selected_index,
            ..
        }) => open_selected_index.unwrap_or(*selected_index),
        _ => idx,
    };
    let changed = idx != prev_committed;
    if let Some(ControlState::Dropdown {
        selected_index,
        open,
        value_lock,
        open_selected_index,
        ..
    }) = scene.controls.get_mut(select)
    {
        *selected_index = idx;
        *value_lock = true;
        *open = false;
        *open_selected_index = None;
    }
    if changed {
        out.push(UiEvent::new(select, Signal::Selection(idx as i32)));
    }
}

pub(super) fn open_dropdown(scene: &mut Scene, select: NodeId) {
    if let Some(ControlState::Dropdown {
        selected_index,
        open,
        open_selected_index,
        ..
    }) = scene.controls.get_mut(select)
    {
        if !*open {
            *open = true;
            *open_selected_index = Some(*selected_index);
        }
    }
}

/// 取消时还原打开列表之前的选中项。
pub(crate) fn close_dropdown(scene: &mut Scene, select: NodeId) {
    if let Some(ControlState::Dropdown {
        selected_index,
        open,
        open_selected_index,
        ..
    }) = scene.controls.get_mut(select)
    {
        if let Some(prev) = *open_selected_index {
            *selected_index = prev;
        }
        *open = false;
        *open_selected_index = None;
    }
}

/// 方向键跳过禁用项。Enter 提交，Escape 还原原选中项。
pub(crate) fn on_dropdown_key(
    scene: &mut Scene,
    select: NodeId,
    key_code: u32,
    out: &mut Vec<UiEvent>,
) -> bool {
    let is_open = matches!(
        scene.controls.get(select),
        Some(ControlState::Dropdown { open: true, .. })
    );
    if !is_open {
        if matches!(key_code, KEY_DOWN | KEY_UP | KEY_RETURN | KEY_SPACE) {
            open_dropdown(scene, select);
            return true;
        }
        return false;
    }
    match key_code {
        KEY_UP | KEY_DOWN => {
            let forward = key_code == KEY_DOWN;
            let opts = dropdown_option_list(scene, select);
            let cur = match scene.controls.get(select) {
                Some(ControlState::Dropdown { selected_index, .. }) => *selected_index,
                _ => return true,
            };
            let n = opts.len();
            if n == 0 {
                return true;
            }
            let dir: i64 = if forward { 1 } else { -1 };
            let mut i = cur as i64 + dir;
            while i >= 0 && i < n as i64 {
                if !opts[i as usize].1 {
                    if let Some(ControlState::Dropdown { selected_index, .. }) =
                        scene.controls.get_mut(select)
                    {
                        *selected_index = i as usize;
                    }
                    break;
                }
                i += dir;
            }
            true
        }
        KEY_RETURN | KEY_SPACE => {
            let idx = match scene.controls.get(select) {
                Some(ControlState::Dropdown { selected_index, .. }) => *selected_index,
                _ => return true,
            };
            commit_dropdown_selection(scene, select, idx, out);
            true
        }
        KEY_ESCAPE => {
            close_dropdown(scene, select);
            true
        }
        _ => false,
    }
}
