use super::execute::execute_visible;
use super::plan::plan_visible;
use super::viewport::ancestor_pane;
use crate::scene::node::{NodeId, NodeKind, Scene};

fn item_offset(scene: &Scene, ul: NodeId, index: usize) -> Option<f32> {
    let list = scene.lists.get(ul)?;
    if index >= list.item_count {
        return None;
    }
    let offset = if list.grid && list.columns > 0 {
        (index / list.columns) as f32 * list.row_pitch
    } else {
        list.sum_heights(0..index) + index as f32 * super::plan::column_gap(scene, ul)
    };
    Some(super::viewport::list_origin(scene, ul) + offset)
}

/// 在本帧更新可见行，产生的绑定留给宿主读取。
pub fn drain_now(stage: &mut crate::stage::Stage, ul: NodeId) {
    let scene = stage.scene.as_mut().expect("scene");
    if scene.lists.get(ul).is_none() {
        return;
    }
    let ops = plan_visible(scene);
    execute_visible(scene, ops);
}

/// 先定位滚动容器，再按新位置准备可见行。behavior 为 1 时平滑滚动。
pub fn scroll_to_item(
    stage: &mut crate::stage::Stage,
    ul: NodeId,
    index: usize,
    behavior: u8,
) -> Result<(), String> {
    let pane = {
        let scene = stage.scene.as_ref().ok_or("no scene")?;
        if scene.get(ul).map(|n| n.kind) != Some(NodeKind::ListView) {
            return Err("scroll_to_item: node is not a ListView".into());
        }
        let ls = scene
            .lists
            .get(ul)
            .ok_or("scroll_to_item: ListView not in data-driven mode")?;
        if index >= ls.item_count {
            return Err("scroll_to_item: index out of range".into());
        }
        ancestor_pane(scene, ul)
    };
    let target = item_offset(stage.scene.as_ref().unwrap(), ul, index).unwrap();
    if let Some(pane) = pane {
        let scene = stage.scene.as_mut().ok_or("no scene")?;
        if let Some(st) = scene.scroll.get_mut(pane) {
            let x = st.scroll_pos.0;
            st.set_pos((x, target), behavior == 1);
            if behavior == 1 {
                st.smooth_scroll_to = Some((ul, index));
            }
        }
    }
    drain_now(stage, ul);
    Ok(())
}

/// 新测得的行高会移动目标项。平滑滚动期间据此修正终点。
pub fn recompute_smooth_scroll_targets(scene: &mut Scene) {
    let anchored: Vec<(NodeId, NodeId, usize)> = scene
        .scroll
        .0
        .iter()
        .filter_map(|(&pane, st)| st.smooth_scroll_to.map(|(ul, idx)| (pane, ul, idx)))
        .collect();
    for (pane, ul, index) in anchored {
        let Some(target) = item_offset(scene, ul, index) else {
            if let Some(st) = scene.scroll.get_mut(pane) {
                st.smooth_scroll_to = None;
            }
            continue;
        };
        if let Some(st) = scene.scroll.get_mut(pane) {
            if st.tweening[1] != 1 {
                st.smooth_scroll_to = None;
                continue;
            }
            let t = target.clamp(0.0, st.overlap.1);
            st.tween_change.1 = t - st.tween_start.1;
        }
    }
}
