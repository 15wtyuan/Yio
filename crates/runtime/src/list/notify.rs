use super::pool::reorder_active_slots;
use crate::scene::node::{NodeId, Scene};

/// 插入后，索引发生变化的可见行需要重新绑定。
pub fn notify_inserted(
    scene: &mut Scene,
    ul: NodeId,
    at: usize,
    count: usize,
) -> Result<(), String> {
    let ls = scene
        .lists
        .get_mut(ul)
        .ok_or("notify_inserted: ListView not in data-driven mode")?;
    if at > ls.item_count {
        return Err("notify_inserted: at out of range".into());
    }
    let size = ls
        .item_count
        .checked_add(count)
        .ok_or("notify_inserted: count overflow")?;
    ls.heights.insert(at, count);
    ls.template_ids
        .splice(at..at, std::iter::repeat_n(ls.default_bp as u16, count));
    ls.item_count = size;
    let to_rebind: Vec<(NodeId, usize)> = ls
        .slots
        .iter()
        .filter(|s| s.item_index >= at && !s.parked)
        .map(|s| (s.node, s.item_index + count))
        .collect();
    for s in ls.slots.iter_mut() {
        if s.item_index >= at {
            s.item_index += count;
        }
    }
    ls.pending_binds.extend(to_rebind);
    ls.dirty = true;
    reorder_active_slots(scene, ul);
    Ok(())
}

/// 移除半开区间 [at, at + count) 中的项。
pub fn notify_removed(
    scene: &mut Scene,
    ul: NodeId,
    at: usize,
    count: usize,
) -> Result<(), String> {
    let end = {
        let ls = scene
            .lists
            .get(ul)
            .ok_or("notify_removed: ListView not in data-driven mode")?;
        let end = at
            .checked_add(count)
            .ok_or("notify_removed: range overflow")?;
        if at >= ls.item_count || end > ls.item_count {
            return Err("notify_removed: range out of bounds".into());
        }
        end
    };
    if let Some(class) = scene.exit_classes.get(&ul).cloned() {
        let visible: Vec<_> = scene
            .lists
            .get(ul)
            .unwrap()
            .slots
            .iter()
            .filter(|s| !s.parked && (at..end).contains(&s.item_index))
            .map(|s| s.node)
            .collect();
        for row in visible {
            super::exit::begin_exit(scene, row, &class);
        }
    }
    let (to_recycle, to_shift, shift_binds): (
        std::collections::HashSet<NodeId>,
        std::collections::HashMap<NodeId, usize>,
        Vec<(NodeId, usize)>,
    ) = {
        let ls = scene.lists.get_mut(ul).unwrap();
        let end = end.min(ls.heights.known.len());
        ls.heights.remove(at..end);
        ls.template_ids.drain(at..end.min(ls.template_ids.len()));
        ls.item_count -= count;
        let mut recycle = std::collections::HashSet::new();
        let mut shift = std::collections::HashMap::new();
        let mut binds = Vec::new();
        for s in ls.slots.iter() {
            if s.item_index >= at && s.item_index < end {
                recycle.insert(s.node);
            } else if s.item_index >= end {
                let new_idx = s.item_index - count;
                shift.insert(s.node, new_idx);
                if !s.parked {
                    binds.push((s.node, new_idx));
                }
            }
        }
        (recycle, shift, binds)
    };
    {
        let ls = scene.lists.get_mut(ul).unwrap();
        for s in ls.slots.iter_mut() {
            if to_recycle.contains(&s.node) {
                s.parked = true;
            } else if let Some(&new_idx) = to_shift.get(&s.node) {
                s.item_index = new_idx;
            }
        }
        ls.pending_binds
            .retain(|(node, _)| !to_recycle.contains(node));
        ls.pending_binds.extend(shift_binds);
        ls.dirty = true;
    }
    for node in &to_recycle {
        if scene.exiting_rows.contains_key(node) {
            continue;
        }
        let _ = crate::scene::dynamic::set_inline_override(scene, *node, "display:none");
    }
    reorder_active_slots(scene, ul);
    Ok(())
}

/// 移动时同时迁移该项的测量值和模板选择。
pub fn notify_moved(scene: &mut Scene, ul: NodeId, from: usize, to: usize) -> Result<(), String> {
    let max = {
        let ls = scene
            .lists
            .get(ul)
            .ok_or("notify_moved: ListView not in data-driven mode")?;
        let max = ls.item_count;
        if from >= max || to >= max {
            return Err("notify_moved: index out of range".into());
        }
        max
    };
    if from == to {
        return Ok(());
    }
    {
        let ls = scene.lists.get_mut(ul).unwrap();
        ls.heights.moved(from, to);
        if from < ls.template_ids.len() {
            let t = ls.template_ids.remove(from);
            ls.template_ids.insert(to.min(ls.template_ids.len()), t);
        }
        let mut to_rebind: Vec<(NodeId, usize)> = Vec::new();
        for s in ls.slots.iter_mut() {
            let i = s.item_index;
            if i == from {
                s.item_index = to;
                if !s.parked {
                    to_rebind.push((s.node, to));
                }
            } else if from < to && i > from && i <= to {
                s.item_index = i - 1;
                if !s.parked {
                    to_rebind.push((s.node, s.item_index));
                }
            } else if from > to && i >= to && i < from {
                s.item_index = i + 1;
                if !s.parked {
                    to_rebind.push((s.node, s.item_index));
                }
            }
        }
        ls.pending_binds.extend(to_rebind);
        ls.dirty = true;
    }
    let _ = max;
    reorder_active_slots(scene, ul);
    Ok(())
}

/// 重新绑定指定范围内当前可见的行。
pub fn refresh_items(
    scene: &mut Scene,
    ul: NodeId,
    start: usize,
    count: usize,
) -> Result<(), String> {
    let end = start.saturating_add(count);
    let to_requeue: Vec<(NodeId, usize)> = {
        let ls = scene
            .lists
            .get_mut(ul)
            .ok_or("refresh_items: ListView not in data-driven mode")?;
        if start >= ls.item_count {
            return Err("refresh_items: start out of range".into());
        }
        ls.slots
            .iter()
            // 休眠行保留上一次绑定的索引。
            .filter(|s| !s.parked && s.item_index >= start && s.item_index < end)
            .map(|s| (s.node, s.item_index))
            .collect()
    };
    if let Some(ls) = scene.lists.get_mut(ul) {
        ls.pending_binds.extend(to_requeue);
    }
    Ok(())
}
