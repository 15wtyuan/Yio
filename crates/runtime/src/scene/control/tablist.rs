use crate::event::{Signal, UiEvent};
use crate::input::{focus_node, KEY_DOWN, KEY_LEFT, KEY_RETURN, KEY_RIGHT, KEY_SPACE, KEY_UP};
use crate::scene::node::{ControlState, NodeId, Scene};

use super::roles::ROLE_TAB;

fn tabs(scene: &Scene, owner: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    scene
        .get(owner)
        .into_iter()
        .flat_map(|node| node.children.iter().copied())
        .filter(move |&id| scene.roles.role_of(id) == Some(ROLE_TAB))
}

pub fn tab_index(scene: &Scene, tab: NodeId) -> Option<(NodeId, usize)> {
    let owner = scene.get(tab)?.parent?;
    if !matches!(
        scene.controls.get(owner),
        Some(ControlState::TabList { .. })
    ) {
        return None;
    }
    tabs(scene, owner)
        .position(|id| id == tab)
        .map(|index| (owner, index))
}

pub fn tab_selected(scene: &Scene, tab: NodeId) -> Option<bool> {
    let (owner, idx) = tab_index(scene, tab)?;
    match scene.controls.get(owner) {
        Some(ControlState::TabList { selected_index, .. }) => Some(*selected_index == idx),
        _ => None,
    }
}

pub(super) fn set_tablist_selected_index(
    scene: &mut Scene,
    tablist: NodeId,
    new_index: usize,
    out: &mut Vec<UiEvent>,
) {
    if let Some(ControlState::TabList { selected_index, .. }) = scene.controls.get_mut(tablist) {
        if *selected_index != new_index {
            *selected_index = new_index;
            out.push(UiEvent::new(tablist, Signal::Selection(new_index as i32)));
        }
    }
}

pub(crate) fn find_tablist_ancestor(scene: &Scene, start: Option<NodeId>) -> Option<NodeId> {
    let mut cur = start;
    while let Some(id) = cur {
        if matches!(scene.controls.get(id), Some(ControlState::TabList { .. })) {
            return Some(id);
        }
        cur = scene.get(id).and_then(|n| n.parent);
    }
    None
}

/// Arrow keys move focus along the visual axis. Manual activation commits only on Enter or Space.
pub(crate) fn on_tablist_key(
    scene: &mut Scene,
    tablist: NodeId,
    key_code: u32,
    out: &mut Vec<UiEvent>,
) -> bool {
    let Some(node) = scene.get(tablist) else {
        return false;
    };
    let Some(&ControlState::TabList {
        selected_index: current,
        manual_activation: manual,
    }) = scene.controls.get(tablist)
    else {
        return false;
    };
    let flex_dir = node.style.taffy_style.flex_direction;
    let delta: isize = match (flex_dir, key_code) {
        (taffy::FlexDirection::Row, KEY_LEFT) => -1,
        (taffy::FlexDirection::Row, KEY_RIGHT) => 1,
        (taffy::FlexDirection::RowReverse, KEY_LEFT) => 1,
        (taffy::FlexDirection::RowReverse, KEY_RIGHT) => -1,
        (taffy::FlexDirection::Column, KEY_UP) => -1,
        (taffy::FlexDirection::Column, KEY_DOWN) => 1,
        (taffy::FlexDirection::ColumnReverse, KEY_UP) => 1,
        (taffy::FlexDirection::ColumnReverse, KEY_DOWN) => -1,
        // manual 模式的提交键：焦点在 tab 上才消费（焦点在 tablist 后代非 tab 节点上
        // 时 Enter 是普通 keydown，不误吞——如 tab 内嵌输入框）。
        (.., KEY_RETURN) | (.., KEY_SPACE) if manual => {
            return match focused_tab_index(scene, tablist) {
                Some(idx) => {
                    set_tablist_selected_index(scene, tablist, idx, out);
                    true
                }
                None => false,
            }
        }
        _ => return false, // 跨轴键 / 非路由键 → 不路由
    };
    let seed = focused_tab_index(scene, tablist).unwrap_or(current);
    let index = seed.saturating_add_signed(delta);
    // At either end focus stays on the last available tab in that direction.
    let Some((target_idx, target)) = tabs(scene, tablist)
        .enumerate()
        .take(index.saturating_add(1))
        .last()
    else {
        return false;
    };
    if !manual {
        // automatic：焦点跟随选中（WAI-ARIA automatic activation）。
        set_tablist_selected_index(scene, tablist, target_idx, out);
    }
    // 两模型共同：焦点移到目标 tab（manual 只做这步；automatic 与选中同步）。
    focus_node(scene, Some(target), out);
    true
}

/// 焦点节点若是本 tablist 的 tab → 其序号。焦点不在 tab 上 / 属其它 tablist / 无焦点 → None。
fn focused_tab_index(scene: &Scene, tablist: NodeId) -> Option<usize> {
    let (owner, idx) = tab_index(scene, scene.focused_node?)?;
    (owner == tablist).then_some(idx)
}
