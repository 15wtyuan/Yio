use crate::scene::node::{NodeId, Scene};

/// 高 16 位为列表序号加一，低 16 位为行槽位。零值保留给未启用复用的节点。
pub(super) fn encode_reuse_key(list_ordinal: u32, slot_idx: usize) -> u32 {
    ((list_ordinal + 1) << 16) | ((slot_idx as u32) & 0xFFFF)
}

/// 可见行按数据索引排列在首尾占位节点之间，休眠行仍挂在列表内。
pub(super) fn reorder_active_slots(scene: &mut Scene, ul: NodeId) {
    let (head, tail, active_rank, parked): (
        NodeId,
        NodeId,
        std::collections::HashMap<NodeId, usize>,
        std::collections::HashSet<NodeId>,
    ) = match scene.lists.get(ul) {
        Some(ls) => (
            ls.head_spacer,
            ls.tail_spacer,
            ls.slots
                .iter()
                .filter(|s| !s.parked)
                .map(|s| (s.node, s.item_index))
                .collect(),
            ls.slots
                .iter()
                .filter(|s| s.parked)
                .map(|s| s.node)
                .collect(),
        ),
        None => return,
    };
    let Some(ul_node) = scene.get_mut(ul) else {
        return;
    };
    let mut actives: Vec<NodeId> = Vec::with_capacity(active_rank.len());
    let mut parked_children: Vec<NodeId> = Vec::with_capacity(parked.len());
    let mut others: Vec<NodeId> = Vec::new();
    for &c in &ul_node.children {
        if c == head || c == tail {
            continue;
        }
        if active_rank.contains_key(&c) {
            actives.push(c);
        } else if parked.contains(&c) {
            parked_children.push(c);
        } else {
            others.push(c);
        }
    }
    actives.sort_by_key(|c| active_rank[c]);
    let mut new_children = Vec::with_capacity(ul_node.children.len());
    if ul_node.children.contains(&head) {
        new_children.push(head);
    }
    new_children.append(&mut actives);
    new_children.append(&mut parked_children);
    new_children.append(&mut others);
    if ul_node.children.contains(&tail) {
        new_children.push(tail);
    }
    ul_node.children = new_children;
}
