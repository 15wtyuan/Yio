use crate::scene::node::{NodeId, Scene};

/// 优先使用列表自身的滚动视口，其次使用最近的滚动祖先。
pub(super) fn ancestor_scroll_viewport(scene: &Scene, node: NodeId) -> Option<(f32, f32)> {
    use crate::style::resolved::OverflowMode;
    let mut cur = Some(node);
    while let Some(id) = cur {
        if let Some(st) = scene.scroll.get(id) {
            return Some((st.scroll_pos.1, st.viewport_size.1));
        }
        let parent = scene.get(id)?;
        if matches!(
            parent.style.overflow_y,
            OverflowMode::Auto | OverflowMode::Scroll
        ) {
            // ItemCount can be set before the first layout has registered the scroll pane.
            return Some((0., 0.));
        }
        cur = parent.parent;
    }
    None
}

pub(super) fn warn_no_pane_once(scene: &mut Scene, ul: NodeId) {
    let warned = scene
        .lists
        .get(ul)
        .map(|ls| ls.warned_no_pane)
        .unwrap_or(true);
    // 首次准备可见行时，样式可能尚未建立滚动容器。
    let grace = scene
        .lists
        .get(ul)
        .map(|ls| ls.plans_seen >= 2)
        .unwrap_or(true);
    if !warned && grace {
        if let Some(ls) = scene.lists.get_mut(ul) {
            ls.warned_no_pane = true;
        }
        scene.warnings.push(format!(
            "ListView node {}: no scrollable ancestor (no overflow:auto/scroll pane) — \
             virtualization is disabled and every item renders up front; wrap the list in a \
             scroll pane or set overflow:auto on the list itself",
            ul.0
        ));
    }
}

pub(super) fn ancestor_pane(scene: &Scene, node: NodeId) -> Option<NodeId> {
    if scene.scroll.get(node).is_some() {
        return Some(node);
    }
    let mut cur = scene.get(node).and_then(|n| n.parent);
    while let Some(pid) = cur {
        if scene.scroll.get(pid).is_some() {
            return Some(pid);
        }
        cur = scene.get(pid).and_then(|n| n.parent);
    }
    None
}

pub(super) fn list_origin(scene: &Scene, list: NodeId) -> f32 {
    ancestor_pane(scene, list)
        .and_then(|p| Some(scene.get(list)?.layout_rect.y - scene.get(p)?.layout_rect.y))
        .unwrap_or(0.)
}
