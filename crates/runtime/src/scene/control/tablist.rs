use crate::event::{Signal, UiEvent};
use crate::input::{
    activation_disabled, focus_node, KEY_DOWN, KEY_END, KEY_HOME, KEY_LEFT, KEY_RETURN, KEY_RIGHT,
    KEY_SPACE, KEY_UP,
};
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

pub(crate) fn reflect_tab_stops(scene: &mut Scene, tablist: NodeId) {
    let Some(&ControlState::TabList { selected_index, .. }) = scene.controls.get(tablist) else {
        return;
    };
    let children: Vec<_> = tabs(scene, tablist).collect();
    for (i, tab) in children.into_iter().enumerate() {
        scene.reflect_tab_stop(tab, i == selected_index);
    }
}

pub fn set_tab_selection(scene: &mut Scene, tablist: NodeId, index: usize) -> Option<bool> {
    let ControlState::TabList { selected_index, .. } = scene.controls.get_mut(tablist)? else {
        return None;
    };
    let changed = *selected_index != index;
    *selected_index = index;
    reflect_tab_stops(scene, tablist);
    Some(changed)
}

pub(super) fn set_tablist_selected_index(
    scene: &mut Scene,
    tablist: NodeId,
    new_index: usize,
    out: &mut Vec<UiEvent>,
) {
    if set_tab_selection(scene, tablist, new_index) == Some(true) {
        out.push(UiEvent::new(tablist, Signal::Selection(new_index as i32)));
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
        (.., KEY_HOME | KEY_END) => 0,
        (taffy::FlexDirection::Row, KEY_LEFT) => -1,
        (taffy::FlexDirection::Row, KEY_RIGHT) => 1,
        (taffy::FlexDirection::RowReverse, KEY_LEFT) => 1,
        (taffy::FlexDirection::RowReverse, KEY_RIGHT) => -1,
        (taffy::FlexDirection::Column, KEY_UP) => -1,
        (taffy::FlexDirection::Column, KEY_DOWN) => 1,
        (taffy::FlexDirection::ColumnReverse, KEY_UP) => 1,
        (taffy::FlexDirection::ColumnReverse, KEY_DOWN) => -1,
        (.., KEY_RETURN) | (.., KEY_SPACE) if manual => {
            return match focused_tab_index(scene, tablist) {
                Some(idx) => {
                    set_tablist_selected_index(scene, tablist, idx, out);
                    true
                }
                None => false,
            }
        }
        _ => return false,
    };
    let seed = focused_tab_index(scene, tablist).unwrap_or(current);
    let enabled: Vec<_> = tabs(scene, tablist)
        .enumerate()
        .filter(|(_, id)| {
            !activation_disabled(scene, *id)
                && scene
                    .get(*id)
                    .is_some_and(|n| crate::scene::stacking::screen_node(scene, n))
        })
        .collect();
    let next = match key_code {
        KEY_HOME => enabled.first(),
        KEY_END => enabled.last(),
        _ if delta < 0 => enabled.iter().rev().find(|(idx, _)| *idx < seed),
        _ => enabled.iter().find(|(idx, _)| *idx > seed),
    }
    .or_else(|| enabled.iter().find(|(idx, _)| *idx == seed))
    .copied();
    let Some((target_idx, target)) = next else {
        return true;
    };
    if !manual {
        set_tablist_selected_index(scene, tablist, target_idx, out);
    }
    focus_node(scene, Some(target), out);
    true
}

fn focused_tab_index(scene: &Scene, tablist: NodeId) -> Option<usize> {
    let (owner, idx) = tab_index(scene, scene.focused_node?)?;
    (owner == tablist).then_some(idx)
}
