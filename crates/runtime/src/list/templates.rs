use crate::scene::node::{NodeId, NodeKind, Scene};

/// 首次登记时克隆模板，之后可用原句柄找到副本，即使原节点已移除。
pub(super) fn adopt_blueprint(scene: &mut Scene, ul: NodeId, src: NodeId) -> Result<u32, String> {
    if let Some(ls) = scene.lists.get(ul) {
        if let Some(&idx) = ls.bp_by_src.get(&src) {
            return Ok(idx);
        }
    }
    if scene.get(src).is_none() {
        return Err(format!(
            "template source node {} is not alive and was never adopted (stale UITemplate?)",
            src.0
        ));
    }
    let master = scene.clone_subtree(src)?;
    let Some(ls) = scene.lists.get_mut(ul) else {
        return Err("ListView disappeared during adopt".into());
    };
    let idx = ls.blueprints.len() as u32;
    if idx >= u16::MAX as u32 {
        return Err("blueprint count overflow (u16 template_ids)".into());
    }
    ls.blueprints.push(super::state::Blueprint {
        root: master,
        src_key: src,
        estimate: 0.0,
    });
    ls.bp_by_src.insert(src, idx);
    Ok(idx)
}

/// 可以在进入虚拟列表前指定各项模板。已进入时，更换模板会清除相应项的测量缓存。
pub fn set_item_templates(
    scene: &mut Scene,
    ul: NodeId,
    start: usize,
    src: &[NodeId],
) -> Result<(), String> {
    if scene.lists.get(ul).is_none() {
        let cfg = scene.pending_lists.entry(ul).or_default();
        if cfg.item_templates.len() < start + src.len() {
            cfg.item_templates.resize(start + src.len(), None);
        }
        for (k, s) in src.iter().enumerate() {
            cfg.item_templates[start + k] = Some(*s);
        }
        cfg.has_map = true;
        return Ok(());
    }
    let mut resolved: Vec<u32> = Vec::with_capacity(src.len());
    for s in src {
        resolved.push(adopt_blueprint(scene, ul, *s)?);
    }
    let changed: Vec<usize> = {
        let Some(ls) = scene.lists.get_mut(ul) else {
            return Ok(());
        };
        if ls.template_ids.len() < start + resolved.len() {
            let fill = ls.default_bp as u16;
            ls.template_ids.resize(start + resolved.len(), fill);
        }
        let mut changed = Vec::new();
        for (k, idx) in resolved.iter().enumerate() {
            let i = start + k;
            let v = *idx as u16;
            if ls.template_ids[i] != v {
                ls.template_ids[i] = v;
                ls.heights.clear(i);
                changed.push(i);
            }
        }
        if !changed.is_empty() {
            ls.dirty = true;
        }
        changed
    };
    if changed.is_empty() {
        return Ok(());
    }
    let changed_set: std::collections::HashSet<usize> = changed.into_iter().collect();
    let to_park: std::collections::HashSet<NodeId> = {
        let Some(ls) = scene.lists.get(ul) else {
            return Ok(());
        };
        ls.slots
            .iter()
            .filter(|s| !s.parked && changed_set.contains(&s.item_index))
            .map(|s| s.node)
            .collect()
    };
    if to_park.is_empty() {
        return Ok(());
    }
    if let Some(ls) = scene.lists.get_mut(ul) {
        for s in ls.slots.iter_mut() {
            if to_park.contains(&s.node) {
                s.parked = true;
            }
        }
        // 已休眠的行不能再接收旧的绑定。
        ls.pending_binds.retain(|(n, _)| !to_park.contains(n));
    }
    for node in &to_park {
        let _ = crate::scene::dynamic::set_inline_override(scene, *node, "display:none");
    }
    Ok(())
}

/// 指定默认模板，多个列表项可以共享其副本。
pub fn set_list_template(scene: &mut Scene, ul: NodeId, src: NodeId) -> Result<(), String> {
    if scene.lists.get(ul).is_none() {
        scene.pending_lists.entry(ul).or_default().override_src = Some(src);
        return Ok(());
    }
    let idx = adopt_blueprint(scene, ul, src)?;
    let Some(ls) = scene.lists.get_mut(ul) else {
        return Ok(());
    };
    let old = ls.default_bp as u16;
    ls.default_bp = idx;
    let new = idx as u16;
    for (i, t) in ls.template_ids.iter_mut().enumerate() {
        if *t == old && old != new {
            *t = new;
            ls.heights.clear(i);
        }
    }
    ls.heights.invalidate();
    Ok(())
}

pub fn template_child_count(scene: &Scene, ul: NodeId) -> usize {
    scene
        .get(ul)
        .map(|n| {
            n.children
                .iter()
                .filter(|&c| scene.get(*c).map(|cn| cn.kind) == Some(NodeKind::Template))
                .count()
        })
        .unwrap_or(0)
}

pub fn check_multi_template_selection(scene: &Scene, ul: NodeId) -> Result<(), String> {
    if template_child_count(scene, ul) <= 1 {
        return Ok(());
    }
    let selection_given = scene
        .pending_lists
        .get(&ul)
        .map(|p| p.override_src.is_some() || p.has_map)
        .unwrap_or(false);
    if selection_given {
        return Ok(());
    }
    Err("multiple <template> under the list but no ItemTemplate/TemplateSelector given".into())
}
