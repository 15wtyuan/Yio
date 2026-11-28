use super::pool::encode_reuse_key;
use super::state::{Blueprint, ListState, INITIAL_SLOTS};
use super::templates::check_multi_template_selection;
use super::viewport::ancestor_pane;
use crate::scene::node::{NodeFlags, NodeId, NodeKind, Scene};

/// 将静态列表切换为虚拟列表。列表高度须为 auto，多模板列表须指定模板选择方式。
pub fn enter_data_driven(
    stage: &mut crate::stage::Stage,
    ul: NodeId,
    list_ordinal: u32,
) -> Result<(), String> {
    let (bp_sources, all_children, stretch_warn): (Vec<NodeId>, Vec<NodeId>, Option<String>) = {
        let scene = stage.scene.as_ref().ok_or("no scene")?;
        if scene.get(ul).map(|n| n.kind) != Some(NodeKind::ListView) {
            return Err("enter_data_driven: node is not a ListView".into());
        }
        check_ul_height_auto(scene, ul)?;
        check_multi_template_selection(scene, ul)?;
        let stretch_warn = ul_flex_stretch_warning(scene, ul);
        let ul_node = scene.get(ul).unwrap();
        let mut bp_sources: Vec<NodeId> = Vec::new();
        for &c in &ul_node.children {
            if scene.get(c).map(|cn| cn.kind) != Some(NodeKind::Template) {
                continue;
            }
            let Some(tn) = scene.get(c) else { continue };
            if let Some(li) = tn
                .children
                .iter()
                .copied()
                .find(|&gc| scene.get(gc).map(|gcn| gcn.kind) == Some(NodeKind::ListItem))
            {
                bp_sources.push(li);
            }
        }
        // 没有显式模板时以第一个静态列表项作为模板。
        if bp_sources.is_empty() {
            if let Some(li) = ul_node
                .children
                .iter()
                .copied()
                .find(|&c| scene.get(c).map(|cn| cn.kind) == Some(NodeKind::ListItem))
            {
                bp_sources.push(li);
            }
        }
        (bp_sources, ul_node.children.clone(), stretch_warn)
    };
    if let Some(msg) = stretch_warn {
        if let Some(scene) = stage.scene.as_mut() {
            scene.warnings.push(msg);
        }
    }
    if bp_sources.is_empty() {
        return Err("ListView 无模板来源：无 <template>、无设计期 li、未设 ItemTemplate".into());
    }
    let mut blueprints: Vec<Blueprint> = Vec::with_capacity(bp_sources.len());
    let mut bp_by_src: std::collections::HashMap<NodeId, u32> = std::collections::HashMap::new();
    let mut default_bp = 0u32;
    // 先解析模板选择，再移除静态节点，以免使来源句柄失效。
    let pending = stage
        .scene
        .as_mut()
        .ok_or("no scene")?
        .pending_lists
        .remove(&ul);
    let resolve = |stage: &mut crate::stage::Stage,
                   blueprints: &mut Vec<Blueprint>,
                   bp_by_src: &mut std::collections::HashMap<NodeId, u32>,
                   src: NodeId|
     -> Result<u32, String> {
        if let Some(&idx) = bp_by_src.get(&src) {
            return Ok(idx);
        }
        if stage
            .scene
            .as_ref()
            .map(|s| s.get(src).is_none())
            .unwrap_or(true)
        {
            return Err(format!(
                "template source node {} is not alive and was never adopted (stale UITemplate?)",
                src.0
            ));
        }
        let master = stage.clone_subtree(src)?;
        let idx = blueprints.len() as u32;
        bp_by_src.insert(src, idx);
        blueprints.push(Blueprint {
            root: master,
            src_key: src,
            estimate: 0.0,
        });
        Ok(idx)
    };
    let resolve_result: Result<(u32, Vec<u16>), String> = (|| {
        let mut template_ids: Vec<u16> = Vec::new();
        if let Some(pending) = &pending {
            if let Some(src) = pending.override_src {
                default_bp = resolve(stage, &mut blueprints, &mut bp_by_src, src)?;
            }
            if pending.has_map && !pending.item_templates.is_empty() {
                template_ids = vec![default_bp as u16; pending.item_templates.len()];
                for (i, src) in pending.item_templates.iter().enumerate() {
                    if let Some(src) = src {
                        template_ids[i] =
                            resolve(stage, &mut blueprints, &mut bp_by_src, *src)? as u16;
                    }
                }
            }
        }
        Ok((default_bp, template_ids))
    })();
    let (default_bp, template_ids) = match resolve_result {
        Ok(v) => v,
        Err(e) => {
            for bp in &blueprints {
                stage.remove_node(bp.root);
            }
            return Err(e);
        }
    };
    for src in bp_sources {
        resolve(stage, &mut blueprints, &mut bp_by_src, src)?;
    }
    for child in &all_children {
        stage.remove_node(*child);
    }
    let head = stage.create_node("div", "")?;
    let tail = stage.create_node("div", "")?;
    configure_spacer(stage, head);
    configure_spacer(stage, tail);
    stage.append_child(ul, head)?;
    stage.append_child(ul, tail)?;
    let default_master = blueprints[default_bp as usize].root;
    // 行节点在可见区外仍挂在列表上。重新显示时可以复用同一个节点句柄。
    let mut slots = Vec::with_capacity(INITIAL_SLOTS);
    for ordinal in 0..INITIAL_SLOTS {
        let node = stage.clone_subtree(default_master)?;
        stage.insert_before(ul, node, tail)?;
        let scene = stage.scene.as_mut().ok_or("no scene")?;
        // 行节点建立独立的查找范围，样式仍使用页面的作用域。
        if let Some(n) = scene.get_mut(node) {
            n.interaction.flags.insert(NodeFlags::LOOKUP_SCOPE);
        }
        crate::scene::dynamic::set_reuse_key(scene, node, encode_reuse_key(list_ordinal, ordinal));
        crate::scene::dynamic::set_inline_override(scene, node, "display:none")?;
        slots.push(super::state::Slot {
            node,
            item_index: 0,
            parked: true,
            template_idx: default_bp as u16,
        });
    }
    let ls = ListState {
        item_count: 0,
        blueprints,
        bp_by_src,
        default_bp,
        template_ids,
        heights: super::state::HeightCache::new(0),
        slots,
        visible: 0..0,
        head_spacer: head,
        tail_spacer: tail,
        pending_binds: Vec::new(),
        list_ordinal,
        anchoring_active: false,
        dirty: true,
        grid: false,
        columns: 0,
        row_pitch: 0.0,
        warned_no_pane: false,
        plans_seen: 0,
    };
    stage.scene.as_mut().unwrap().lists.0.insert(ul, ls);
    Ok(())
}

/// 占位节点通过撑高列表形成可滚动区域。
fn check_ul_height_auto(scene: &Scene, ul: NodeId) -> Result<(), String> {
    let n = scene.get(ul).ok_or("ul not found")?;
    if !n.base_style.taffy_style.size.height.is_auto() {
        return Err("数据驱动 ListView 高度必须为 auto（否则虚拟化无法撑出可滚内容）".into());
    }
    Ok(())
}

/// 父级 flex 拉伸可能将列表高度固定在视口高度。短列表可以正常显示，因此只发出警告。
fn ul_flex_stretch_warning(scene: &Scene, ul: NodeId) -> Option<String> {
    let ul_node = scene.get(ul)?;
    if scene.scroll.get(ul).is_some() {
        return None;
    }
    ancestor_pane(scene, ul)?;
    let parent = ul_node.parent?;
    let ps = &scene.get(parent)?.style.taffy_style;
    if !matches!(ps.display, taffy::Display::Flex) {
        return None;
    }
    let cause = match ps.flex_direction {
        taffy::FlexDirection::Column | taffy::FlexDirection::ColumnReverse => {
            if ul_node.style.taffy_style.flex_grow <= 0.0 {
                return None;
            }
            "flex-grow on a flex-column parent"
        }
        taffy::FlexDirection::Row | taffy::FlexDirection::RowReverse => {
            let effective = ps
                .align_items
                .map(|a| a.keyword)
                .unwrap_or(taffy::AlignItemsKeyword::Stretch);
            if ul_node
                .style
                .taffy_style
                .align_self
                .map(|a| a.keyword)
                .unwrap_or(effective)
                != taffy::AlignItemsKeyword::Stretch
            {
                return None;
            }
            "align-items:stretch (the default) on a flex-row parent"
        }
    };
    Some(format!(
        "ListView node {}: its height is stretched by the parent flex container ({cause}) — \
         a stretched list is pinned to the viewport height and can never scroll. \
         Fix: height:auto on the list, or align-self:flex-start, or remove the flex-grow",
        ul.0
    ))
}

/// 极小的上内边距用于阻止占位节点与相邻项的外边距折叠。
fn configure_spacer(stage: &mut crate::stage::Stage, spacer: NodeId) {
    let scene = stage.scene.as_mut().unwrap();
    let n = scene.get_mut(spacer).unwrap();
    n.base_style.taffy_style.flex_shrink = 0.0;
    n.base_style.taffy_style.padding.top = taffy::style::LengthPercentage::length(0.01);
    n.base_style.taffy_style.size.height = taffy::style::Dimension::length(0.0);
    n.style = n.base_style.clone();
    n.dirty_mesh = true;
}
