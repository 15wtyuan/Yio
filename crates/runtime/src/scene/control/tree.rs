//! 单选树按先序导航，折叠的后代从键盘导航中排除。

use crate::event::{Signal, UiEvent};
use crate::input::{
    focus_node, KEY_DOWN, KEY_END, KEY_HOME, KEY_LEFT, KEY_RETURN, KEY_RIGHT, KEY_SPACE, KEY_UP,
};
use crate::scene::node::{ControlState, NodeId, NodeKind, Scene};

pub(crate) fn tree_owner(scene: &Scene, item: NodeId) -> Option<NodeId> {
    let mut cur = scene.get(item)?.parent?;
    for _ in 0..100_000 {
        let n = scene.get(cur)?;
        if n.kind == NodeKind::Tree {
            return Some(cur);
        }
        cur = n.parent?;
    }
    None
}

pub fn is_branch(scene: &Scene, item: NodeId) -> bool {
    !direct_treeitem_children(scene, item).is_empty()
}

fn direct_treeitem_children(scene: &Scene, node: NodeId) -> Vec<NodeId> {
    scene
        .get(node)
        .map(|n| n.children.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|&c| scene.get(c).is_some_and(|n| n.kind == NodeKind::TreeItem))
        .collect()
}

/// 初始选择保存的是完整先序索引，包含折叠的后代。
pub fn tree_items_document_order(scene: &Scene, tree: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    walk_all(scene, tree, &mut out);
    out
}

fn walk_all(scene: &Scene, node: NodeId, out: &mut Vec<NodeId>) {
    let children = scene
        .get(node)
        .map(|n| n.children.clone())
        .unwrap_or_default();
    for c in children {
        if scene.get(c).is_some_and(|n| n.kind == NodeKind::TreeItem) {
            out.push(c);
            walk_all(scene, c, out);
        } else {
            walk_all(scene, c, out);
        }
    }
}

/// 键盘导航只访问可见项。
pub(crate) fn visible_tree_items(scene: &Scene, tree: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    walk_visible(scene, tree, &mut out);
    out
}

fn walk_visible(scene: &Scene, node: NodeId, out: &mut Vec<NodeId>) {
    let children = scene
        .get(node)
        .map(|n| n.children.clone())
        .unwrap_or_default();
    for c in children {
        if scene.get(c).is_some_and(|n| n.kind == NodeKind::TreeItem) {
            out.push(c);
            let expanded = matches!(
                scene.controls.get(c),
                Some(ControlState::TreeItem { expanded: true })
            );
            if expanded {
                walk_visible(scene, c, out);
            }
        } else {
            walk_visible(scene, c, out);
        }
    }
}

pub fn tree_item_selected(scene: &Scene, item: NodeId) -> Option<bool> {
    if scene.get(item)?.kind != NodeKind::TreeItem {
        return None;
    }
    let owner = tree_owner(scene, item)?;
    match scene.controls.get(owner) {
        Some(ControlState::Tree { selected }) => Some(*selected == Some(item)),
        _ => None,
    }
}

/// Apply a programmatic selection without emitting an input event.
pub fn set_tree_selection(scene: &mut Scene, tree: NodeId, item: Option<NodeId>) -> bool {
    if item.is_some_and(|item| {
        !matches!(
            scene.controls.get(item),
            Some(ControlState::TreeItem { .. })
        ) || tree_owner(scene, item) != Some(tree)
    }) {
        return false;
    }
    let Some(ControlState::Tree { selected }) = scene.controls.get_mut(tree) else {
        return false;
    };
    *selected = item;
    true
}

pub fn select_tree_item(scene: &mut Scene, item: NodeId) -> bool {
    tree_owner(scene, item).is_some_and(|tree| set_tree_selection(scene, tree, Some(item)))
}

/// 顶层项的 aria-level 为 1。
pub fn tree_item_level(scene: &Scene, item: NodeId) -> Option<u32> {
    if scene.get(item)?.kind != NodeKind::TreeItem {
        return None;
    }
    let mut level = 1u32;
    let mut cur = scene.get(item)?.parent?;
    for _ in 0..100_000 {
        let n = scene.get(cur)?;
        if n.kind == NodeKind::Tree {
            return Some(level);
        }
        if n.kind == NodeKind::TreeItem {
            level += 1;
        }
        cur = n.parent?;
    }
    None
}

/// 选择事件通知树发生了变化，选中项的句柄通过树的状态读取。
pub(super) fn set_tree_selected(
    scene: &mut Scene,
    tree: NodeId,
    item: NodeId,
    out: &mut Vec<UiEvent>,
) {
    let changed = matches!(
        scene.controls.get(tree),
        Some(ControlState::Tree { selected: cur }) if *cur != Some(item)
    );
    if let Some(ControlState::Tree { selected }) = scene.controls.get_mut(tree) {
        *selected = Some(item);
    }
    if changed {
        out.push(UiEvent::new(tree, Signal::Selection(0)));
    }
}

/// 只对分支切换展开状态，值改变后通知该项。
pub(super) fn set_treeitem_expanded(
    scene: &mut Scene,
    item: NodeId,
    expanded: bool,
    out: &mut Vec<UiEvent>,
) {
    let changed = matches!(
        scene.controls.get(item),
        Some(ControlState::TreeItem { expanded: cur }) if *cur != expanded
    );
    if let Some(ControlState::TreeItem { expanded: e }) = scene.controls.get_mut(item) {
        *e = expanded;
    }
    if changed {
        out.push(UiEvent::new(item, Signal::Expanded(expanded)));
    }
}

pub(super) fn activate_tree_item(scene: &mut Scene, item: NodeId, out: &mut Vec<UiEvent>) {
    let Some(owner) = tree_owner(scene, item) else {
        return;
    };
    set_tree_selected(scene, owner, item, out);
    if is_branch(scene, item) {
        let next = !matches!(
            scene.controls.get(item),
            Some(ControlState::TreeItem { expanded: true })
        );
        set_treeitem_expanded(scene, item, next, out);
    }
}

pub(crate) fn resolve_tree_initial_selection(scene: &mut Scene, tree: NodeId) {
    let Some(crate::asset::ControlInit::Tree { selected_item }) =
        scene.control_inits.get(&tree).cloned()
    else {
        return;
    };
    let items = tree_items_document_order(scene, tree);
    let picked = items
        .get((selected_item as usize).min(items.len().saturating_sub(1)))
        .copied();
    if let Some(ControlState::Tree { selected }) = scene.controls.get_mut(tree) {
        *selected = picked;
    }
}

/// 焦点必须位于本树的可见项上。方向键导航时选中项跟随焦点。
pub(crate) fn on_tree_key(
    scene: &mut Scene,
    tree: NodeId,
    key_code: u32,
    out: &mut Vec<UiEvent>,
) -> bool {
    let routed = matches!(
        key_code,
        KEY_UP | KEY_DOWN | KEY_LEFT | KEY_RIGHT | KEY_HOME | KEY_END | KEY_RETURN | KEY_SPACE
    );
    if !routed {
        return false;
    }
    let Some(focused) = scene.focused_node else {
        return false;
    };
    if scene.get(focused).map(|n| n.kind) != Some(NodeKind::TreeItem)
        || tree_owner(scene, focused) != Some(tree)
    {
        return false;
    }
    let items = visible_tree_items(scene, tree);
    let Some(pos) = items.iter().position(|&i| i == focused) else {
        return false;
    };
    let move_to = |scene: &mut Scene, target: NodeId, out: &mut Vec<UiEvent>| {
        set_tree_selected(scene, tree, target, out);
        focus_node(scene, Some(target), out);
    };
    match key_code {
        KEY_UP => {
            if let Some(&t) = pos.checked_sub(1).and_then(|p| items.get(p)) {
                move_to(scene, t, out);
            }
            true
        }
        KEY_DOWN => {
            if let Some(&t) = items.get(pos + 1) {
                move_to(scene, t, out);
            }
            true
        }
        KEY_HOME => {
            if let Some(&t) = items.first() {
                move_to(scene, t, out);
            }
            true
        }
        KEY_END => {
            if let Some(&t) = items.last() {
                move_to(scene, t, out);
            }
            true
        }
        KEY_RIGHT => {
            if is_branch(scene, focused) {
                if matches!(
                    scene.controls.get(focused),
                    Some(ControlState::TreeItem { expanded: true })
                ) {
                    if let Some(child) = direct_treeitem_children(scene, focused).first().copied() {
                        move_to(scene, child, out);
                    }
                } else {
                    set_treeitem_expanded(scene, focused, true, out);
                }
            }
            true
        }
        KEY_LEFT => {
            if is_branch(scene, focused)
                && matches!(
                    scene.controls.get(focused),
                    Some(ControlState::TreeItem { expanded: true })
                )
            {
                set_treeitem_expanded(scene, focused, false, out);
            } else {
                let parent_item = scene
                    .get(focused)
                    .and_then(|n| n.parent)
                    .filter(|&p| scene.get(p).is_some_and(|n| n.kind == NodeKind::TreeItem));
                if let Some(p) = parent_item {
                    move_to(scene, p, out);
                }
            }
            true
        }
        KEY_RETURN | KEY_SPACE => {
            activate_tree_item(scene, focused, out);
            true
        }
        _ => unreachable!("routed set checked above"),
    }
}
