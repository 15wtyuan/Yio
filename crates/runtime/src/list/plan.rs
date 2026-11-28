use super::state::{HeightCache, ListState, INITIAL_SLOTS};
use super::viewport::{ancestor_scroll_viewport, warn_no_pane_once};
use crate::scene::node::{NodeId, Scene};

pub fn compute_visible_range(
    item_count: usize,
    scroll_pos_y: f32,
    listview_offset: f32,
    viewport_h: f32,
    heights: &HeightCache,
    fallback_of: &dyn Fn(usize) -> f32,
    gap: f32,
) -> std::ops::Range<usize> {
    super::metrics::RowOffsets::new(item_count, |i| heights.height_of(i, fallback_of(i))).window(
        scroll_pos_y - listview_offset,
        viewport_h,
        gap,
        heights.any_known(),
    )
}

pub struct PendingOps {
    pub list_ul: NodeId,
    pub to_bind: Vec<usize>,
    pub new_visible: std::ops::Range<usize>,
    pub spacer_head_h: f32,
    pub spacer_tail_h: f32,
}

/// 首次布局后才能读取类规则决定的 flex 方向和换行方式。
fn ensure_grid_detected(scene: &mut Scene, ul: NodeId) {
    if scene.lists.get(ul).map(|ls| ls.grid).unwrap_or(false) {
        return;
    }
    let is_grid = scene
        .get(ul)
        .map(|n| {
            let ts = &n.style.taffy_style;
            ts.flex_direction == taffy::style::FlexDirection::Row
                && ts.flex_wrap == taffy::style::FlexWrap::Wrap
        })
        .unwrap_or(false);
    if !is_grid {
        return;
    }
    let spacers = scene
        .lists
        .get(ul)
        .map(|ls| (ls.head_spacer, ls.tail_spacer));
    if let Some(ls) = scene.lists.get_mut(ul) {
        ls.grid = true;
    }
    if let Some((h, t)) = spacers {
        for spacer in [h, t] {
            if let Some(n) = scene.get_mut(spacer) {
                let full = taffy::style::Dimension::percent(1.0);
                n.base_style.taffy_style.size.width = full;
                n.style.taffy_style.size.width = full;
                n.dirty_mesh = true;
            }
        }
    }
}

fn measure_grid(scene: &Scene, ul: NodeId, slot0: NodeId) -> Option<(usize, f32)> {
    let slot = scene.get(slot0)?;
    let uln = scene.get(ul)?;
    let ts = &uln.style.taffy_style;
    let gap_x = crate::render::resolve_lp(ts.gap.width);
    let gap_y = crate::render::resolve_lp(ts.gap.height);
    let pad_l = crate::render::resolve_lp(ts.padding.left);
    let pad_r = crate::render::resolve_lp(ts.padding.right);
    let content_w = (uln.layout_rect.w - pad_l - pad_r).max(0.0);
    let item_w = slot.layout_rect.w;
    if item_w <= 0. || slot.layout_rect.h <= 0. || content_w <= 0. {
        return None;
    }
    let columns = ((content_w + gap_x) / (item_w + gap_x)).floor().max(1.0) as usize;
    let row_pitch = slot.layout_rect.h + gap_y;
    Some((columns, row_pitch))
}

/// 网格以整行为单位虚拟化，末行可以不满。
pub(super) fn grid_visible_spacers(
    item_count: usize,
    columns: usize,
    row_h: f32,
    gap_y: f32,
    scroll_y: f32,
    ul_y: f32,
    viewport_h: f32,
) -> (std::ops::Range<usize>, f32, f32) {
    super::metrics::grid_window(
        item_count,
        columns,
        row_h,
        gap_y,
        scroll_y - ul_y,
        viewport_h,
    )
}

pub(super) fn column_gap(scene: &Scene, ul: NodeId) -> f32 {
    scene
        .get(ul)
        .filter(|n| n.style.taffy_style.display == taffy::Display::Flex)
        .map_or(0., |n| {
            crate::render::resolve_lp(n.style.taffy_style.gap.height)
        })
}

fn compute_visible_spacers(
    ls: &ListState,
    scene: &Scene,
    ul: NodeId,
    columns: usize,
    row_pitch: f32,
    scroll_y: f32,
    ul_y: f32,
    viewport_h: f32,
) -> (std::ops::Range<usize>, f32, f32) {
    if ls.grid {
        let gap_y = crate::render::resolve_lp(scene.get(ul).unwrap().style.taffy_style.gap.height);
        let row_h = (row_pitch - gap_y).max(0.0);
        return grid_visible_spacers(
            ls.item_count,
            columns,
            row_h,
            gap_y,
            scroll_y,
            ul_y,
            viewport_h,
        );
    }
    let gap = column_gap(scene, ul);
    let visible = ls
        .offsets()
        .window(scroll_y - ul_y, viewport_h, gap, ls.heights.any_known());
    // 布局会在占位节点与可见行之间加一个 gap，占位高度只补被隐藏项之间的间距。
    let head_count = visible.start;
    let tail_count = ls.item_count.saturating_sub(visible.end);
    let spacer_head_h =
        (ls.sum_heights(0..visible.start) + (head_count.saturating_sub(1) as f32) * gap).max(0.0);
    let spacer_tail_h = (ls.sum_heights(visible.end..ls.item_count)
        + (tail_count.saturating_sub(1) as f32) * gap)
        .max(0.0);
    (visible, spacer_head_h, spacer_tail_h)
}

pub fn plan_visible(scene: &mut Scene) -> Vec<PendingOps> {
    let uls: Vec<NodeId> = scene.lists.0.keys().copied().collect();
    let mut out = Vec::new();
    for ul in uls {
        if let Some(op) = plan_one(scene, ul) {
            out.push(op);
        }
    }
    out
}

fn plan_one(scene: &mut Scene, ul: NodeId) -> Option<PendingOps> {
    ensure_grid_detected(scene, ul);
    if let Some(ls) = scene.lists.get_mut(ul) {
        ls.plans_seen = ls.plans_seen.saturating_add(1);
    }
    let (visible, spacer_head_h, spacer_tail_h, measured) =
        match ancestor_scroll_viewport(scene, ul) {
            None if scene.world_transforms.get(ul.index()).is_none()
                || scene
                    .get(ul)
                    .is_some_and(|n| n.layout_rect == crate::scene::node::Rect::default()) =>
            {
                // Synchronous bind can run repeatedly before the first CSS/layout pass.
                // Wait for that pass before committing to a full non-virtualized pool.
                let count = scene.lists.get(ul)?.item_count.min(INITIAL_SLOTS);
                (0..count, 0., 0., None)
            }
            None => {
                // 完成布局后仍找不到滚动容器时，显示所有项。
                warn_no_pane_once(scene, ul);
                let count = scene.lists.get(ul)?.item_count;
                (0..count, 0.0, 0.0, None)
            }
            Some((scroll_y, viewport_h)) => {
                // 自滚动列表的内容原点在本地坐标系内。
                let ul_y = super::viewport::list_origin(scene, ul);
                let ls = scene.lists.get(ul)?;
                let measured = if ls.grid {
                    ls.slots
                        .iter()
                        .find(|slot| !slot.parked)
                        .map(|s| s.node)
                        .and_then(|s| measure_grid(scene, ul, s))
                } else {
                    None
                };
                let (columns, row_pitch) = measured.unwrap_or((ls.columns.max(1), ls.row_pitch));
                let res = compute_visible_spacers(
                    ls, scene, ul, columns, row_pitch, scroll_y, ul_y, viewport_h,
                );
                (res.0, res.1, res.2, measured)
            }
        };
    if let Some((c, rp)) = measured {
        if let Some(ls) = scene.lists.get_mut(ul) {
            ls.columns = c;
            ls.row_pitch = rp;
        }
    }
    let (to_bind, to_park): (Vec<usize>, Vec<NodeId>) = {
        let ls = scene.lists.get_mut(ul)?;
        let mut to_park = Vec::new();
        for s in ls.slots.iter_mut() {
            if !visible.contains(&s.item_index) && !s.parked {
                s.parked = true;
                to_park.push(s.node);
            }
        }
        let bound_items: std::collections::HashSet<usize> = ls
            .slots
            .iter()
            .filter(|s| !s.parked)
            .map(|s| s.item_index)
            .collect();
        let to_bind = visible
            .clone()
            .filter(|i| !bound_items.contains(i))
            .collect();
        (to_bind, to_park)
    };
    for node in &to_park {
        let _ = crate::scene::dynamic::set_inline_override(scene, *node, "display:none");
    }
    Some(PendingOps {
        list_ul: ul,
        to_bind,
        new_visible: visible,
        spacer_head_h,
        spacer_tail_h,
    })
}
