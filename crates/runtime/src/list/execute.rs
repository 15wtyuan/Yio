use super::plan::PendingOps;
use super::pool::{encode_reuse_key, reorder_active_slots};
use super::state::Slot;
use crate::scene::node::{NodeFlags, NodeId, Scene};

pub fn execute_visible(scene: &mut Scene, ops: Vec<PendingOps>) {
    for op in ops {
        execute_one(scene, op);
    }
}

fn execute_one(scene: &mut Scene, op: PendingOps) {
    let (list_ordinal, tail_spacer) = {
        let ls = match scene.lists.get(op.list_ul) {
            Some(ls) => ls,
            None => return,
        };
        (ls.list_ordinal, ls.tail_spacer)
    };
    for item_index in &op.to_bind {
        let bp_idx = scene
            .lists
            .get(op.list_ul)
            .map(|ls| ls.bp_of(*item_index))
            .unwrap_or(0);
        let bp_master = {
            let ls = scene.lists.get(op.list_ul).unwrap();
            match ls.blueprints.get(bp_idx as usize) {
                Some(b) => b.root,
                None => return,
            }
        };
        // 只复用来自同一模板的行，优先选上次绑定到该项的节点。
        let parked_pos = scene.lists.get(op.list_ul).and_then(|ls| {
            ls.slots
                .iter()
                .position(|s| {
                    s.parked
                        && !scene.exiting_rows.contains_key(&s.node)
                        && s.template_idx as u32 == bp_idx
                        && s.item_index == *item_index
                })
                .or_else(|| {
                    ls.slots.iter().position(|s| {
                        s.parked
                            && !scene.exiting_rows.contains_key(&s.node)
                            && s.template_idx as u32 == bp_idx
                    })
                })
        });
        let node = match parked_pos {
            Some(pos) => {
                let node = {
                    let ls = scene.lists.get_mut(op.list_ul).unwrap();
                    let s = &mut ls.slots[pos];
                    s.parked = false;
                    s.item_index = *item_index;
                    s.node
                };
                // 移除临时 display 覆盖，让模板声明的显示方式重新生效。
                let _ = crate::scene::dynamic::unset_inline_override(scene, node, "display");
                node
            }
            None => {
                let Ok(node) = scene.clone_subtree(bp_master) else {
                    continue;
                };
                if let Some(n) = scene.get_mut(node) {
                    n.interaction.flags.insert(NodeFlags::LOOKUP_SCOPE);
                }
                let ordinal = scene
                    .lists
                    .get(op.list_ul)
                    .map(|ls| ls.slots.len())
                    .unwrap_or(0);
                crate::scene::dynamic::set_reuse_key(
                    scene,
                    node,
                    encode_reuse_key(list_ordinal, ordinal),
                );
                let _ = crate::scene::dynamic::insert_before(scene, op.list_ul, node, tail_spacer);
                if let Some(ls) = scene.lists.get_mut(op.list_ul) {
                    ls.slots.push(Slot {
                        node,
                        item_index: *item_index,
                        parked: false,
                        template_idx: bp_idx as u16,
                    });
                }
                node
            }
        };
        if let Some(ls) = scene.lists.get_mut(op.list_ul) {
            ls.pending_binds.push((node, *item_index));
        }
    }
    // CSS 布局按子节点顺序排列，因此复用后的行须按项序重排。
    reorder_active_slots(scene, op.list_ul);
    let (head, tail) = {
        let ls = scene.lists.get_mut(op.list_ul).unwrap();
        ls.visible = op.new_visible;
        (ls.head_spacer, ls.tail_spacer)
    };
    set_spacer_height(scene, head, op.spacer_head_h);
    set_spacer_height(scene, tail, op.spacer_tail_h);
}

fn set_spacer_height(scene: &mut Scene, spacer: NodeId, h: f32) {
    if let Some(n) = scene.get_mut(spacer) {
        let d = taffy::style::Dimension::length(h);
        n.base_style.taffy_style.size.height = d;
        n.style.taffy_style.size.height = d;
        n.dirty_mesh = true;
    }
}
