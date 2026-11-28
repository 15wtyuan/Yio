use super::viewport::ancestor_pane;
use crate::scene::node::Scene;

pub fn collect_heights(scene: &mut Scene) {
    let lists: Vec<_> = scene.lists.0.keys().copied().collect();
    for id in lists {
        let list = scene.lists.get(id).unwrap();
        let first = list.visible.start;
        let before = list.sum_heights(0..first);
        let measurements: Vec<_> = list
            .slots
            .iter()
            .filter(|s| !s.parked)
            .filter_map(|slot| {
                let row = scene.get(slot.node)?;
                let margin = row.style.taffy_style.margin;
                Some((
                    slot.item_index,
                    row.layout_rect.h
                        + resolve_margin_px(margin.top)
                        + resolve_margin_px(margin.bottom),
                ))
            })
            .collect();
        let pane = ancestor_pane(scene, id);
        let list = scene.lists.get_mut(id).unwrap();
        for (index, height) in measurements {
            list.heights.set(index, height);
        }
        list.update_estimates();
        let shift = list.sum_heights(0..first) - before;
        list.anchoring_active = false;
        if shift.abs() > 0.001 {
            if let Some(scroll) = pane.and_then(|p| scene.scroll.get_mut(p)) {
                // Keep the first visible item at the same viewport position as estimates settle.
                scroll.scroll_pos.1 += shift;
                list.anchoring_active = true;
            }
        }
    }
}

fn resolve_margin_px(m: taffy::style::LengthPercentageAuto) -> f32 {
    if m.is_auto() {
        0.0
    } else {
        let cl = m.into_raw();
        if cl.tag() == taffy::style::CompactLength::LENGTH_TAG {
            cl.value()
        } else {
            0.0
        }
    }
}
