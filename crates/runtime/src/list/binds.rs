use crate::scene::node::{NodeId, Scene};

/// 改变列表长度时保留已有项的测量结果。
pub fn set_item_count(stage: &mut crate::stage::Stage, ul: NodeId, count: usize) {
    if let Some(scene) = stage.scene.as_mut() {
        if let Some(ls) = scene.lists.get_mut(ul) {
            ls.item_count = count;
            ls.heights.resize(count);
            ls.template_ids.resize(count, ls.default_bp as u16);
            ls.dirty = true;
        }
    }
}

/// 取出并清空所有待绑定的行。
pub fn take_pending_binds(scene: &mut Scene, ul: NodeId) -> Vec<(NodeId, usize)> {
    scene
        .lists
        .get_mut(ul)
        .map(|ls| std::mem::take(&mut ls.pending_binds))
        .unwrap_or_default()
}

/// 最多取出 max 条绑定，其余留给宿主下次读取。
pub fn drain_pending_binds_bounded(
    scene: &mut Scene,
    ul: NodeId,
    max: usize,
) -> Vec<(NodeId, usize)> {
    match scene.lists.get_mut(ul) {
        Some(ls) if max > 0 => {
            let n = ls.pending_binds.len().min(max);
            ls.pending_binds.drain(..n).collect()
        }
        _ => Vec::new(),
    }
}
