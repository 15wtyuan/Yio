use crate::scene::node::{NodeId, Scene};

pub const ROLE_LISTBOX: &str = "listbox";
pub const ROLE_OPTION: &str = "option";
pub const ROLE_TABLIST: &str = "tablist";
pub const ROLE_TAB: &str = "tab";
pub const ROLE_TREE: &str = "tree";
pub const ROLE_TREEITEM: &str = "treeitem";
pub const SLOT_FILL: &str = "fill";
pub const SLOT_THUMB: &str = "thumb";
pub const SLOT_VALUE: &str = "value";

/// 只查直接子节点。嵌套控件可以复用相同的角色。
pub fn find_child_by_role(scene: &Scene, parent: NodeId, role: &str) -> Option<NodeId> {
    scene
        .get(parent)?
        .children
        .iter()
        .copied()
        .find(|&cid| scene.roles.role_of(cid) == Some(role))
}

/// 按声明顺序深度优先查找后代，不含根自身。
pub fn find_child_by_role_recursive(scene: &Scene, root: NodeId, role: &str) -> Option<NodeId> {
    let mut stack: Vec<NodeId> = scene.get(root)?.children.iter().copied().rev().collect();
    while let Some(id) = stack.pop() {
        if scene.roles.role_of(id) == Some(role) {
            return Some(id);
        }
        if let Some(n) = scene.get(id) {
            for &c in n.children.iter().rev() {
                stack.push(c);
            }
        }
    }
    None
}

pub fn find_child_by_slot(scene: &Scene, parent: NodeId, slot: &str) -> Option<NodeId> {
    scene
        .get(parent)?
        .children
        .iter()
        .copied()
        .find(|&cid| scene.roles.slot_of(cid, slot).is_some())
}
