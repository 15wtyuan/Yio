use super::plan::grid_visible_spacers;
use super::*;
use crate::scene::node::{NodeFlags, NodeId};

#[cfg(test)]
fn stage_with_ul_li() -> (crate::stage::Stage, NodeId, NodeId) {
    use crate::scene::node::{NodeKind, Scene};
    use crate::style::resolved::ResolvedStyle;
    let mut s = crate::stage::Stage::new_for_test();
    let entries: [(
        Option<usize>,
        NodeKind,
        crate::style::resolved::ResolvedStyle,
        Vec<String>,
        Option<String>,
        bool,
        Option<i32>,
        Option<String>,
        Option<String>,
        Option<String>,
    ); 2] = [
        (
            None,
            NodeKind::ListView,
            ResolvedStyle::default(),
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
        (
            Some(0),
            NodeKind::ListItem,
            ResolvedStyle::default(),
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
    ];
    let scene = Scene::build(&entries);
    let ul = scene.roots[0];
    let li = scene.get(ul).unwrap().children[0];
    s.scene = Some(scene);
    (s, ul, li)
}

#[cfg(test)]
fn stage_with_pane_ul_li() -> (crate::stage::Stage, NodeId, NodeId, NodeId) {
    use crate::scene::node::{Node, NodeKind};
    use crate::style::resolved::OverflowMode;
    let pane_node = Node {
        kind: NodeKind::Container,
        style: crate::style::resolved::ResolvedStyle {
            overflow_y: OverflowMode::Scroll,
            ..Default::default()
        },
        ..Node::default()
    };
    let ul_node = Node {
        kind: NodeKind::ListView,
        ..Node::default()
    };
    let li = Node {
        kind: NodeKind::ListItem,
        ..Node::default()
    };
    let scene =
        crate::scene::node::Scene::from_nodes(vec![pane_node, ul_node, li], vec![(0, 1), (1, 2)]);
    let pane = scene.roots[0];
    let ul = scene.get(pane).unwrap().children[0];
    let li = scene.get(ul).unwrap().children[0];
    let mut s = crate::stage::Stage::new_for_test();
    s.scene = Some(scene);
    (s, ul, li, pane)
}

#[test]
fn height_cache_sum_with_mixed_known_fallback() {
    let mut hc = HeightCache::new(3);
    hc.set(0, 10.0);
    hc.set(2, 30.0);
    approx_eq(hc.sum(0..3, |_| 20.0), 60.0);
}

#[test]
fn height_cache_mean_known() {
    let mut hc = HeightCache::new(5);
    assert!(!hc.any_known());
    assert_eq!(hc.mean_known(), None);
    hc.set(0, 10.0);
    hc.set(1, 30.0);
    assert!(hc.any_known());
    approx_eq(hc.mean_known().unwrap(), 20.0);
}

#[test]
fn height_cache_clear_drops_known() {
    let mut hc = HeightCache::new(2);
    hc.set(0, 10.0);
    hc.clear(0);
    assert!(!hc.any_known());
    approx_eq(hc.sum(0..2, |_| 5.0), 10.0);
}

#[test]
fn height_cache_sum_empty_range_zero() {
    let hc = HeightCache::new(10);
    approx_eq(hc.sum(5..5, |_| 50.0), 0.0);
}

#[test]
fn visible_range_basic() {
    let r = compute_visible_range(
        100,
        0.0,
        0.0,
        100.0,
        &uniform_heights(100, 10.0),
        &|_| 10.0,
        0.0,
    );
    assert_eq!(r, 0..12);
}

#[test]
fn visible_range_counts_flex_gap_in_item_positions() {
    let h = uniform_heights(100, 75.0);
    let gap = 12.0_f32;
    let top = 50.0 * 75.0 + 50.0 * gap;
    let r = compute_visible_range(100, top, 0.0, 965.0, &h, &|_| 75.0, gap);
    assert!(
        (48..=50).contains(&r.start),
        "gap 计入后 start 应 ~48，got {} (漏 gap 会给 56)",
        r.start
    );
}

#[test]
fn visible_range_scrolled_mid() {
    let r = compute_visible_range(
        100,
        50.0,
        0.0,
        100.0,
        &uniform_heights(100, 10.0),
        &|_| 10.0,
        0.0,
    );
    assert_eq!(r, 3..17);
}

#[test]
fn visible_range_clamps_to_count() {
    let r = compute_visible_range(
        5,
        50.0,
        0.0,
        100.0,
        &uniform_heights(5, 10.0),
        &|_| 10.0,
        0.0,
    );
    assert_eq!(r.start, 0);
    assert_eq!(r.end, 5);
}

#[test]
fn visible_range_empty_count() {
    let r = compute_visible_range(0, 0.0, 0.0, 100.0, &HeightCache::new(0), &|_| 10.0, 0.0);
    assert_eq!(r, 0..0);
}

#[test]
fn visible_range_cold_start_viewport_zero() {
    let r = compute_visible_range(
        1000,
        0.0,
        0.0,
        0.0,
        &uniform_heights(1000, 10.0),
        &|_| 10.0,
        0.0,
    );
    assert_eq!(r, 0..INITIAL_SLOTS);
}

#[test]
fn grid_visible_full_rows_and_spacers() {
    let (r, head, tail) = grid_visible_spacers(200, 5, 120.0, 12.0, 0.0, 0.0, 965.0);
    assert_eq!(r, 0..50, "full rows 0..10");
    approx_eq(head, 0.0);
    approx_eq(tail, 3948.0);
}

#[test]
fn grid_visible_advances_by_rows_on_scroll() {
    let (r, head, _tail) = grid_visible_spacers(200, 5, 120.0, 12.0, 1000.0, 0.0, 965.0);
    assert_eq!(r, 25..85, "rows 5..17 = items 25..85");
    approx_eq(head, 648.0);
}

#[test]
fn grid_visible_clamps_partial_last_row() {
    let (r, _h, _t) = grid_visible_spacers(47, 5, 120.0, 12.0, 0.0, 0.0, 965.0);
    assert_eq!(r.start, 0);
    assert_eq!(r.end, 47, "end clamps to item_count (partial last row)");
}

#[test]
fn grid_visible_cold_start_returns_buffer_rows() {
    let (r, head, tail) = grid_visible_spacers(200, 5, 120.0, 12.0, 0.0, 0.0, 0.0);
    assert_eq!(r, 0..(BUFFER * 5), "BUFFER rows worth of items");
    approx_eq(head, 0.0);
    approx_eq(tail, 0.0);
}

fn uniform_heights(n: usize, h: f32) -> HeightCache {
    let mut hc = HeightCache::new(n);
    for i in 0..n {
        hc.set(i, h);
    }
    hc
}

#[cfg(test)]
fn stage_with_ul_two_templates() -> (crate::stage::Stage, NodeId, Vec<NodeId>) {
    use crate::scene::node::{Node, NodeKind};
    let ul = Node {
        kind: NodeKind::ListView,
        ..Node::default()
    };
    let tpl1 = Node {
        kind: NodeKind::Template,
        ..Node::default()
    };
    let li1 = Node {
        kind: NodeKind::ListItem,
        ..Node::default()
    };
    let tpl2 = Node {
        kind: NodeKind::Template,
        ..Node::default()
    };
    let li2 = Node {
        kind: NodeKind::ListItem,
        ..Node::default()
    };
    let scene = crate::scene::node::Scene::from_nodes(
        vec![ul, tpl1, li1, tpl2, li2],
        vec![(0, 1), (1, 2), (0, 3), (3, 4)],
    );
    let ul = scene.roots[0];
    let lis: Vec<NodeId> = {
        let sc = &scene;
        let uln = sc.get(ul).unwrap();
        let mut li_ids = Vec::new();
        for &c in &uln.children {
            if sc.get(c).map(|n| n.kind) == Some(NodeKind::Template) {
                for &gc in &sc.get(c).unwrap().children {
                    if sc.get(gc).map(|n| n.kind) == Some(NodeKind::ListItem) {
                        li_ids.push(gc);
                    }
                }
            }
        }
        li_ids
    };
    let mut s = crate::stage::Stage::new_for_test();
    s.scene = Some(scene);
    (s, ul, lis)
}

#[cfg(test)]
fn multi_template_enter_with_map(
    s: &mut crate::stage::Stage,
    ul: NodeId,
    lis: &[NodeId],
    map: &[usize],
) {
    let ids: Vec<NodeId> = map.iter().map(|&i| lis[i]).collect();
    let sc = s.scene.as_mut().unwrap();
    crate::list::set_item_templates(sc, ul, 0, &ids).unwrap();
    crate::list::enter_data_driven(s, ul, 0).unwrap();
}

#[test]
fn multi_template_pool_separation_on_scroll() {
    let (mut s, ul, lis) = stage_with_ul_two_templates();
    multi_template_enter_with_map(&mut s, ul, &lis, &[0, 1, 0, 1]);
    crate::list::set_item_count(&mut s, ul, 4);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        let mut active: Vec<(usize, u16)> = ls
            .slots
            .iter()
            .filter(|sl| !sl.parked)
            .map(|sl| (sl.item_index, sl.template_idx))
            .collect();
        active.sort_unstable();
        assert_eq!(
            active,
            vec![(0, 0), (1, 1), (2, 0), (3, 1)],
            "per-item blueprint dispatch"
        );
        assert_eq!(
            ls.slots.len(),
            INITIAL_SLOTS + 2,
            "INITIAL batch (bp0) + grown bp1 slots"
        );
    }
    let sc = s.scene.as_mut().unwrap();
    crate::list::set_item_templates(sc, ul, 1, &[lis[0]]).unwrap();
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    let item1_slots: Vec<&super::Slot> = ls.slots.iter().filter(|sl| sl.item_index == 1).collect();
    assert_eq!(
        item1_slots.len(),
        2,
        "old bp1 slot parked + new bp0 slot grown"
    );
    let active1: Vec<u16> = item1_slots
        .iter()
        .filter(|sl| !sl.parked)
        .map(|sl| sl.template_idx)
        .collect();
    assert_eq!(active1, vec![0], "item1 now shown by a bp0 slot");
    assert!(
        item1_slots
            .iter()
            .any(|sl| sl.parked && sl.template_idx == 1),
        "old bp1 slot parked (never detached)"
    );
    assert_eq!(ls.heights.known[1], None);
}

#[test]
fn multi_template_notify_shifts_map() {
    let (mut s, ul, lis) = stage_with_ul_two_templates();
    multi_template_enter_with_map(&mut s, ul, &lis, &[0, 1]);
    crate::list::set_item_count(&mut s, ul, 2);
    let scene = s.scene.as_mut().unwrap();
    crate::list::notify_inserted(scene, ul, 1, 2).unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.template_ids, vec![0, 0, 0, 1]);
    crate::list::notify_removed(scene, ul, 0, 1).unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.template_ids, vec![0, 0, 1]);
    crate::list::notify_moved(scene, ul, 2, 0).unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.template_ids, vec![1, 0, 0]);
    crate::list::set_item_templates(scene, ul, 0, &[lis[1], lis[0], lis[0]]).unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.template_ids, vec![1, 0, 0]);
}

#[test]
fn per_blueprint_estimates_after_collect() {
    let (mut s, ul, lis) = stage_with_ul_two_templates();
    multi_template_enter_with_map(&mut s, ul, &lis, &[0, 1, 0, 1]);
    crate::list::set_item_count(&mut s, ul, 4);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    {
        let scene = s.scene.as_mut().unwrap();
        let targets: Vec<(NodeId, f32)> = scene
            .lists
            .get(ul)
            .unwrap()
            .slots
            .iter()
            .map(|sl| (sl.node, if sl.template_idx == 0 { 10.0 } else { 30.0 }))
            .collect();
        for (node, h) in targets {
            scene.get_mut(node).unwrap().layout_rect.h = h;
        }
    }
    crate::list::collect_heights(s.scene.as_mut().unwrap());
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    approx_eq(ls.blueprints[0].estimate, 10.0);
    approx_eq(ls.blueprints[1].estimate, 30.0);
}

#[test]
fn pre_enter_item_template_override_buffered() {
    let (mut s, ul, lis) = stage_with_ul_two_templates();
    {
        let sc = s.scene.as_mut().unwrap();
        crate::list::set_list_template(sc, ul, lis[1]).unwrap();
    }
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(
        ls.blueprints.len(),
        2,
        "override deduped against HTML template"
    );
    assert_eq!(ls.default_bp, 0, "override is default");
    assert_eq!(ls.bp_by_src[&lis[1]], 0, "override source keyed to default");
    assert!(ls.slots.iter().all(|sl| sl.template_idx == 0));
    crate::list::set_item_count(&mut s, ul, 3);
    let ls = s.scene.as_ref().unwrap().lists.get(ul).unwrap();
    assert_eq!(ls.template_ids, vec![0, 0, 0]);
}

#[test]
fn post_enter_set_template_rewrites_implicit_only() {
    let (mut s, ul, lis) = stage_with_ul_two_templates();
    multi_template_enter_with_map(&mut s, ul, &lis, &[1, 0]);
    crate::list::set_item_count(&mut s, ul, 2);
    let fresh = s.create_node("div", "").unwrap();
    let sc = s.scene.as_mut().unwrap();
    crate::list::set_list_template(sc, ul, fresh).unwrap();
    let ls = sc.lists.get(ul).unwrap();
    assert_eq!(ls.default_bp, 2, "fresh subtree adopted as new default");
    assert_eq!(ls.template_ids, vec![2, 1]);
    crate::list::set_item_count(&mut s, ul, 3);
    let ls = s.scene.as_ref().unwrap().lists.get(ul).unwrap();
    assert_eq!(ls.template_ids, vec![2, 1, 2]);
}

#[test]
fn set_item_templates_rejects_stale_source() {
    let (mut s, ul, _lis) = stage_with_ul_two_templates();
    let dead = NodeId(0xDEAD_BEEF);
    let sc = s.scene.as_mut().unwrap();
    assert!(
        crate::list::set_item_templates(sc, ul, 0, &[dead]).is_ok(),
        "pre-enter buffers without validation"
    );
    assert!(crate::list::enter_data_driven(&mut s, ul, 0).is_err());
    let scene = s.scene.as_ref().unwrap();
    assert_eq!(
        scene.get(ul).unwrap().children.len(),
        2,
        "ul children untouched on failed enter"
    );
    assert!(scene.lists.get(ul).is_none(), "no ListState left behind");
}

fn approx_eq(a: f32, b: f32) {
    assert!((a - b).abs() < 0.01, "{a} != {b}");
}

fn assert_all_slots_well_parented(scene: &crate::scene::node::Scene, ul: NodeId) {
    let ls = scene.lists.get(ul).expect("list state");
    let head = ls.head_spacer;
    let tail = ls.tail_spacer;
    let ul_node = scene.get(ul).unwrap();
    assert_eq!(ul_node.children.first(), Some(&head), "head spacer first");
    assert_eq!(ul_node.children.last(), Some(&tail), "tail spacer last");
    let mut seen = std::collections::HashSet::new();
    for &c in &ul_node.children {
        assert!(seen.insert(c), "duplicate child in ul.children");
    }
    let active_of: std::collections::HashMap<NodeId, usize> = ls
        .slots
        .iter()
        .filter(|s| !s.parked)
        .map(|s| (s.node, s.item_index))
        .collect();
    let all_slots: std::collections::HashSet<NodeId> = ls.slots.iter().map(|s| s.node).collect();
    let mut physical_order: Vec<usize> = Vec::new();
    for &c in &ul_node.children[1..ul_node.children.len() - 1] {
        let cn = scene.get(c).unwrap();
        assert_eq!(cn.parent, Some(ul), "slot parent must be ul");
        assert!(all_slots.contains(&c), "child maps to a slot");
        if let Some(&idx) = active_of.get(&c) {
            physical_order.push(idx);
        }
    }
    let mut sorted = physical_order.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(
        physical_order, sorted,
        "active slot physical order must match sorted item_index (no drift)"
    );
}

#[test]
fn enter_data_driven_creates_spacers_and_backups_li() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ul_node = scene.get(ul).unwrap();
    assert_eq!(
        ul_node.children.len(),
        2 + INITIAL_SLOTS,
        "ul has spacers + pre-allocated parked batch only"
    );
    let ls = scene.lists.get(ul).expect("list state created");
    assert!(
        !ls.blueprints.is_empty(),
        "design-time li backed up as blueprint"
    );
}

#[test]
fn enter_data_driven_pre_allocates_parked_slots() {
    use crate::style::dynamic::INLINE_DISPLAY;
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).expect("list state created");
    assert_eq!(ls.slots.len(), INITIAL_SLOTS, "pre-allocated initial batch");
    let ul_node = scene.get(ul).unwrap();
    assert_eq!(
        ul_node.children.len(),
        2 + INITIAL_SLOTS,
        "ul = head spacer + INITIAL_SLOTS slots + tail spacer"
    );
    assert_eq!(
        ul_node.children.first(),
        Some(&ls.head_spacer),
        "head spacer first"
    );
    assert_eq!(
        ul_node.children.last(),
        Some(&ls.tail_spacer),
        "tail spacer last"
    );
    let mut keys = std::collections::HashSet::new();
    for slot in &ls.slots {
        let n = scene.get(slot.node).expect("slot node live");
        assert_eq!(
            n.parent,
            Some(ul),
            "slot attached under ul (never detached)"
        );
        assert!(slot.parked, "initial batch is all parked");
        assert_ne!(
            n.inline_set.0 & INLINE_DISPLAY,
            0,
            "display inline override bit set on parked slot"
        );
        assert_eq!(
            n.inline_override.taffy_style.display,
            taffy::Display::None,
            "parked slot's inline override value is display:none"
        );
        assert_ne!(n.reuse_key, 0, "slot keyed at birth");
        assert!(
            keys.insert(n.reuse_key),
            "each slot has a distinct reuse_key"
        );
        assert!(
            n.interaction.flags.contains(NodeFlags::LOOKUP_SCOPE),
            "slot root carries LOOKUP_SCOPE"
        );
    }
}

fn stage_with_ul_template_li() -> (crate::stage::Stage, NodeId) {
    use crate::scene::node::{Node, NodeKind};
    let ul = Node {
        kind: NodeKind::ListView,
        ..Node::default()
    };
    let tpl = Node {
        kind: NodeKind::Template,
        ..Node::default()
    };
    let li = Node {
        kind: NodeKind::ListItem,
        ..Node::default()
    };
    let scene = crate::scene::node::Scene::from_nodes(vec![ul, tpl, li], vec![(0, 1), (1, 2)]);
    let ul = scene.roots[0];
    let mut s = crate::stage::Stage::new_for_test();
    s.scene = Some(scene);
    (s, ul)
}

#[test]
fn enter_data_driven_adopts_template_child() {
    let (mut s, ul) = stage_with_ul_template_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ul_node = scene.get(ul).unwrap();
    assert_eq!(
        ul_node.children.len(),
        2 + INITIAL_SLOTS,
        "ul has spacers + pre-allocated parked batch only"
    );
    let ls = scene.lists.get(ul).expect("list state created");
    assert!(
        !ls.blueprints.is_empty(),
        "template blueprint (ListItem inside <template>) adopted as template source"
    );
}

#[test]
fn enter_data_driven_rejects_multiple_templates() {
    use crate::scene::node::{Node, NodeKind};
    let ul = Node {
        kind: NodeKind::ListView,
        ..Node::default()
    };
    let tpl1 = Node {
        kind: NodeKind::Template,
        ..Node::default()
    };
    let li1 = Node {
        kind: NodeKind::ListItem,
        ..Node::default()
    };
    let tpl2 = Node {
        kind: NodeKind::Template,
        ..Node::default()
    };
    let li2 = Node {
        kind: NodeKind::ListItem,
        ..Node::default()
    };
    let scene = crate::scene::node::Scene::from_nodes(
        vec![ul, tpl1, li1, tpl2, li2],
        vec![(0, 1), (1, 2), (0, 3), (3, 4)],
    );
    let ul = scene.roots[0];
    let mut s = crate::stage::Stage::new_for_test();
    s.scene = Some(scene);
    let err = crate::list::enter_data_driven(&mut s, ul, 0)
        .expect_err("multiple <template> without selection should be rejected");
    assert!(err.contains("multiple <template>"), "got: {err}");
}

#[test]
fn enter_data_driven_multiple_templates_with_map_ok() {
    use crate::scene::node::{Node, NodeKind};
    let ul = Node {
        kind: NodeKind::ListView,
        ..Node::default()
    };
    let tpl1 = Node {
        kind: NodeKind::Template,
        ..Node::default()
    };
    let li1 = Node {
        kind: NodeKind::ListItem,
        ..Node::default()
    };
    let tpl2 = Node {
        kind: NodeKind::Template,
        ..Node::default()
    };
    let li2 = Node {
        kind: NodeKind::ListItem,
        ..Node::default()
    };
    let scene = crate::scene::node::Scene::from_nodes(
        vec![ul, tpl1, li1, tpl2, li2],
        vec![(0, 1), (1, 2), (0, 3), (3, 4)],
    );
    let ul = scene.roots[0];
    let mut s = crate::stage::Stage::new_for_test();
    s.scene = Some(scene);
    {
        let ids: Vec<crate::scene::node::NodeId> = {
            let sc = s.scene.as_ref().unwrap();
            let uln = sc.get(ul).unwrap();
            let mut li_ids = Vec::new();
            for &c in &uln.children {
                if sc.get(c).map(|n| n.kind) == Some(NodeKind::Template) {
                    for &gc in &sc.get(c).unwrap().children {
                        if sc.get(gc).map(|n| n.kind) == Some(NodeKind::ListItem) {
                            li_ids.push(gc);
                        }
                    }
                }
            }
            li_ids
        };
        assert_eq!(ids.len(), 2);
        let sc = s.scene.as_mut().unwrap();
        crate::list::set_item_templates(sc, ul, 0, &ids).unwrap();
    }
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).expect("entered with map");
    assert_eq!(ls.blueprints.len(), 2, "both templates adopted");
    assert_eq!(ls.template_ids, vec![0u16, 1], "per-item map resolved");
}

#[test]
fn update_visible_instantiates_initial_slots() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 1000);
    {
        let scene = s.scene.as_mut().unwrap();
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 0.0);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let scene = s.scene.as_ref().unwrap();
    let ul_node = scene.get(ul).unwrap();
    assert_eq!(
        ul_node.children.len(),
        2 + crate::list::INITIAL_SLOTS,
        "2 spacers + INITIAL_SLOTS slots for cold-start count=1000"
    );
    assert!(
        scene.warnings.is_empty(),
        "pane present: no no-pane warning"
    );
    let slot_node = scene.get(ul_node.children[2]).unwrap();
    assert!(
        slot_node
            .interaction
            .flags
            .contains(NodeFlags::LOOKUP_SCOPE),
        "slot root carries LOOKUP_SCOPE"
    );
    assert!(
        !slot_node.interaction.flags.contains(NodeFlags::SCOPE_ROOT),
        "slot root must NOT carry SCOPE_ROOT (CSS rules still apply)"
    );
}

#[test]
fn no_pane_degenerates_to_full_render_with_warning() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    s.scene
        .as_mut()
        .unwrap()
        .world_transforms
        .resize(ul.index() + 1, crate::transform::IDENTITY);
    let early = crate::list::plan_visible(s.scene.as_mut().unwrap());
    assert!(early
        .iter()
        .all(|op| op.new_visible.len() <= super::INITIAL_SLOTS));
    s.scene.as_mut().unwrap().get_mut(ul).unwrap().layout_rect.w = 100.;
    s.scene
        .as_mut()
        .unwrap()
        .lists
        .get_mut(ul)
        .unwrap()
        .plans_seen = 0;
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        assert_eq!(ls.visible, 0..100, "full render: all items visible");
        let ul_node = scene.get(ul).unwrap();
        assert_eq!(
            ul_node.children.len(),
            102,
            "2 spacers + 100 slots (no silent truncation to INITIAL_SLOTS)"
        );
    }
    assert_eq!(
        s.scene.as_ref().unwrap().warnings.len(),
        0,
        "首帧宽限：不警"
    );
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    assert_eq!(
        s.scene.as_ref().unwrap().warnings.len(),
        1,
        "warning is once-per-list, not per-frame"
    );
}

#[test]
fn flex_stretched_ul_warns_at_enter() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    {
        let scene = s.scene.as_mut().unwrap();
        scene.scroll.ensure(pane);
    }
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    let warns = &s.scene.as_ref().unwrap().warnings;
    assert_eq!(warns.len(), 1, "stretched ul (cross-axis) warns");
    assert!(warns[0].contains("stretched"), "got: {:?}", warns[0]);

    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    {
        let scene = s.scene.as_mut().unwrap();
        scene.get_mut(pane).unwrap().style.taffy_style.align_items =
            Some(taffy::AlignItems::FLEX_START);
        scene.scroll.ensure(pane);
    }
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    assert!(
        s.scene.as_ref().unwrap().warnings.is_empty(),
        "align-items:flex-start breaks the stretch"
    );

    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    {
        let scene = s.scene.as_mut().unwrap();
        scene.get_mut(ul).unwrap().style.taffy_style.align_self =
            Some(taffy::AlignSelf::FLEX_START);
        scene.scroll.ensure(pane);
    }
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    assert!(
        s.scene.as_ref().unwrap().warnings.is_empty(),
        "align-self:flex-start on the list opts out of the stretch"
    );

    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    {
        let scene = s.scene.as_mut().unwrap();
        let pn = scene.get_mut(pane).unwrap();
        pn.style.taffy_style.flex_direction = taffy::FlexDirection::Column;
        scene.get_mut(ul).unwrap().style.taffy_style.flex_grow = 1.0;
        scene.scroll.ensure(pane);
    }
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    assert_eq!(
        s.scene.as_ref().unwrap().warnings.len(),
        1,
        "flex-grow on a column parent stretches the list (main axis)"
    );

    let (mut s, ul, _li, _pane) = stage_with_pane_ul_li();
    {
        let scene = s.scene.as_mut().unwrap();
        scene.scroll.ensure(ul);
    }
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    assert!(
        s.scene.as_ref().unwrap().warnings.is_empty(),
        "self-scroll list: stretch is harmless"
    );

    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    assert!(
        s.scene.as_ref().unwrap().warnings.is_empty(),
        "no pane: no stretch warning at enter"
    );
}

#[test]
fn update_visible_recycles_slots_across_frames() {
    use crate::scene::node::{Node, NodeKind};
    let ancestor = Node {
        kind: NodeKind::Container,
        ..Node::default()
    };
    let ul_node = Node {
        kind: NodeKind::ListView,
        ..Node::default()
    };
    let li = Node {
        kind: NodeKind::ListItem,
        ..Node::default()
    };
    let scene =
        crate::scene::node::Scene::from_nodes(vec![ancestor, ul_node, li], vec![(0, 1), (1, 2)]);
    let ancestor_id = scene.roots[0];
    let ul = scene.get(ancestor_id).unwrap().children[0];
    let mut s = crate::stage::Stage::new_for_test();
    s.scene = Some(scene);

    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 1000);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..1000 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(ancestor_id);
        st.viewport_size = (1000.0, 100.0);
        st.scroll_pos = (0.0, 0.0);
    }

    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.slots.len(), 7, "first frame: visible 0..7 → 7 slots");
    assert_all_slots_well_parented(scene, ul);

    {
        let scene = s.scene.as_mut().unwrap();
        let st = scene.scroll.ensure(ancestor_id);
        st.scroll_pos = (0.0, 100.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.visible, 3..12, "second frame: scrolled to 3..12");
    assert_eq!(ls.slots.len(), 9, "second frame: 9 visible slots");
    assert_all_slots_well_parented(scene, ul);
}

#[test]
fn remove_node_frees_template_root_subtree() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    let (template_root, slot_nodes) = {
        let ls = s.scene.as_ref().unwrap().lists.get(ul).unwrap();
        (
            ls.blueprints[0].root,
            ls.slots.iter().map(|s| s.node).collect::<Vec<_>>(),
        )
    };
    assert!(
        s.scene.as_ref().unwrap().get(template_root).is_some(),
        "template live before remove"
    );
    s.remove_node(ul);
    assert!(
        s.scene.as_ref().unwrap().get(ul).is_none(),
        "ul removed (slotmap slot freed)"
    );
    assert!(
        s.scene.as_ref().unwrap().get(template_root).is_none(),
        "template subtree freed (no leak)"
    );
    for node in slot_nodes {
        assert!(
            s.scene.as_ref().unwrap().get(node).is_none(),
            "pre-allocated parked slot freed with ul (no leak)"
        );
    }
    assert!(
        s.scene.as_ref().unwrap().lists.get(ul).is_none(),
        "list state entry removed"
    );
}

#[test]
fn take_pending_binds_returns_new_slots_then_empty() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let binds = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    assert_eq!(binds.len(), crate::list::INITIAL_SLOTS);
    let binds2 = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    assert!(binds2.is_empty(), "second take empty");
}

#[test]
fn drain_pending_binds_bounded_leaves_remainder_for_next_call() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let scene = s.scene.as_mut().unwrap();
    let total = crate::list::INITIAL_SLOTS;
    let first = crate::list::drain_pending_binds_bounded(scene, ul, 2);
    assert_eq!(first.len(), 2, "bounded drain respects max");
    let rest = crate::list::drain_pending_binds_bounded(scene, ul, total);
    assert_eq!(rest.len(), total - 2, "remainder stays for next call");
    let third = crate::list::drain_pending_binds_bounded(scene, ul, total);
    assert!(third.is_empty(), "queue drained");
    let mut all: Vec<usize> = first.into_iter().chain(rest).map(|(_, idx)| idx).collect();
    all.sort();
    let expected: Vec<usize> = (0..total).collect();
    assert_eq!(all, expected, "no bind lost or duplicated");
}

#[test]
fn collect_heights_writes_slot_layout_height() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 10);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        let slots: Vec<(NodeId, usize)> = ls.slots.iter().map(|s| (s.node, s.item_index)).collect();
        for (node, idx) in slots {
            let n = scene.get_mut(node).unwrap();
            n.layout_rect.h = (idx as f32) * 10.0 + 5.0;
        }
    }
    crate::list::collect_heights(s.scene.as_mut().unwrap());
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.heights.height_of(0, 0.0), 5.0);
    assert_eq!(ls.heights.height_of(1, 0.0), 15.0);
    assert_eq!(ls.heights.height_of(2, 0.0), 25.0);
}

#[test]
fn collect_heights_uses_margin_box_not_border_box() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 10);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    {
        let scene = s.scene.as_mut().unwrap();
        let slots: Vec<(NodeId, usize)> = scene
            .lists
            .get(ul)
            .unwrap()
            .slots
            .iter()
            .map(|s| (s.node, s.item_index))
            .collect();
        for (node, _idx) in slots {
            let n = scene.get_mut(node).unwrap();
            n.layout_rect.h = 20.0;
            let ts = &mut n.style.taffy_style;
            ts.margin.top = taffy::style::LengthPercentageAuto::length(3.0);
            ts.margin.bottom = taffy::style::LengthPercentageAuto::length(8.0);
        }
    }
    crate::list::collect_heights(s.scene.as_mut().unwrap());
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    approx_eq(ls.heights.height_of(0, 0.0), 31.0);
    let _ = pane;
}

#[test]
fn collect_heights_skips_parked_slots() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        let slots: Vec<(NodeId, usize)> = ls.slots.iter().map(|s| (s.node, s.item_index)).collect();
        for (node, idx) in slots {
            let n = scene.get_mut(node).unwrap();
            n.layout_rect.h = (idx as f32 + 1.0) * 10.0;
        }
    }
    crate::list::collect_heights(s.scene.as_mut().unwrap());
    {
        let scene = s.scene.as_mut().unwrap();
        let node = scene.lists.get(ul).unwrap().slots[2].node;
        scene.lists.get_mut(ul).unwrap().slots[2].parked = true;
        scene.get_mut(node).unwrap().layout_rect.h = 0.0;
    }
    crate::list::collect_heights(s.scene.as_mut().unwrap());
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert!(
        ls.heights.height_of(2, 0.0) > 0.0,
        "parked slot should not overwrite height cache with zero"
    );
    assert_eq!(
        ls.heights.height_of(2, 0.0),
        30.0,
        "parked slot should leave existing known height unchanged"
    );
    assert_eq!(ls.heights.height_of(0, 0.0), 10.0);
    assert_eq!(ls.heights.height_of(1, 0.0), 20.0);
    assert_eq!(ls.heights.height_of(3, 0.0), 40.0);
    assert_eq!(ls.heights.height_of(4, 0.0), 50.0);
}

#[test]
fn anchoring_compensates_head_height_delta() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..3 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 100.0);
        st.scroll_pos = (0.0, 200.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let visible_start = s
        .scene
        .as_ref()
        .unwrap()
        .lists
        .get(ul)
        .unwrap()
        .visible
        .start;
    let head_before = s
        .scene
        .as_ref()
        .unwrap()
        .lists
        .get(ul)
        .unwrap()
        .sum_heights(0..visible_start);
    {
        let scene = s.scene.as_mut().unwrap();
        let slots: Vec<(NodeId, usize)> = scene
            .lists
            .get(ul)
            .unwrap()
            .slots
            .iter()
            .map(|s| (s.node, s.item_index))
            .collect();
        for (node, _idx) in slots {
            let n = scene.get_mut(node).unwrap();
            n.layout_rect.h = 30.0;
        }
    }
    let scroll_y_before = s
        .scene
        .as_ref()
        .unwrap()
        .scroll
        .get(pane)
        .unwrap()
        .scroll_pos
        .1;
    crate::list::collect_heights(s.scene.as_mut().unwrap());
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    let head_after = ls.sum_heights(0..visible_start);
    let scroll_y_after = scene.scroll.get(pane).unwrap().scroll_pos.1;
    let delta = head_after - head_before;
    assert!(
        delta.abs() > 0.001,
        "head sum should have changed via estimate update: {delta}"
    );
    approx_eq(scroll_y_after - scroll_y_before, delta);
    assert!(
        ls.anchoring_active,
        "anchoring_active must be set this frame"
    );
}

/// 布局会自动添加占位节点与可见行之间的 gap，因此占位高度只补内部间距。
#[test]
fn flex_gap_spacer_head_matches_non_virtualized_reference() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    {
        let scene = s.scene.as_mut().unwrap();
        let n = scene.get_mut(ul).unwrap();
        n.style.taffy_style.display = taffy::Display::Flex;
        n.style.taffy_style.gap.height = taffy::style::LengthPercentage::length(5.0);
    }
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 10);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..10 {
            ls.heights.set(i, 10.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 30.0);
        st.scroll_pos = (0.0, 55.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    assert_eq!(ops.len(), 1, "one ListView planned");
    let op = &ops[0];
    assert!(
        op.new_visible.start > 1,
        "precondition: visible.start>1 to exercise multi-gap head region, got {}",
        op.new_visible.start
    );
    let start = op.new_visible.start;
    let expected_head = (start * 10) as f32 + ((start - 1) as f32) * 5.0;
    approx_eq(op.spacer_head_h, expected_head);
    let old_wrong = (start * 10) as f32 - 5.0;
    assert!(
        (op.spacer_head_h - old_wrong).abs() > 0.01,
        "spacer_head_h {} must differ from old wrong `sum-gap` {} ",
        op.spacer_head_h,
        old_wrong
    );
}

#[test]
fn scroll_to_item_drains_pipeline_and_targets_index() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..100 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 100.0);
        st.content_size = (1000.0, 2000.0);
        st.overlap = (0.0, 1900.0);
        st.scroll_pos = (0.0, 0.0);
    }
    crate::list::scroll_to_item(&mut s, ul, 50, 0).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert!(
        !ls.pending_binds.is_empty(),
        "drain should have queued binds for the newly-visible slots"
    );
    let scroll_y = scene.scroll.get(pane).unwrap().scroll_pos.1;
    approx_eq(scroll_y, 1000.0);
}

/// 平滑滚动期间新测得的行高会改变目标项的最终位置。
#[test]
fn scroll_to_item_smooth_recomputes_target_on_height_backfill() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..100 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 100.0);
        st.content_size = (1000.0, 4000.0);
        st.overlap = (0.0, 3900.0);
        st.scroll_pos = (0.0, 0.0);
    }
    crate::list::scroll_to_item(&mut s, ul, 50, 1).unwrap();
    {
        let st = s.scene.as_ref().unwrap().scroll.get(pane).unwrap();
        assert_eq!(st.tweening[1], 1, "Smooth 启 tween");
        assert_eq!(st.smooth_scroll_to, Some((ul, 50)), "锚记录 (ul, index)");
    }
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..60 {
            ls.heights.set(i, 30.0);
        }
    }
    crate::list::recompute_smooth_scroll_targets(s.scene.as_mut().unwrap());
    {
        let st = s.scene.as_ref().unwrap().scroll.get(pane).unwrap();
        approx_eq(st.tween_start.1 + st.tween_change.1, 1500.0);
    }
    let st = s.scene.as_mut().unwrap().scroll.get_mut(pane).unwrap();
    st.advance(1.0);
    let st = s.scene.as_ref().unwrap().scroll.get(pane).unwrap();
    approx_eq(st.scroll_pos.1, 1500.0);
    assert_eq!(st.tweening[1], 0, "tween 完成");
    assert_eq!(st.smooth_scroll_to, None, "完成清锚");

    crate::list::scroll_to_item(&mut s, ul, 10, 1).unwrap();
    {
        let st = s.scene.as_mut().unwrap().scroll.get_mut(pane).unwrap();
        st.apply_wheel((0.0, -3.0));
        assert_eq!(st.smooth_scroll_to, None, "滚轮接管清锚");
    }
    crate::list::recompute_smooth_scroll_targets(s.scene.as_mut().unwrap());
    let st = s.scene.as_ref().unwrap().scroll.get(pane).unwrap();
    assert_eq!(st.smooth_scroll_to, None, "重算不复活已清锚");
}

#[test]
fn scroll_to_item_out_of_range_errs() {
    let (mut s, ul, _li, _pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    assert!(crate::list::scroll_to_item(&mut s, ul, 5, 0).is_err());
    assert!(crate::list::scroll_to_item(&mut s, ul, 100, 0).is_err());
}

#[test]
fn notify_inserted_shifts_heights_and_slot_indices() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..5 {
            ls.heights.set(i, 10.0);
        }
    }
    crate::list::notify_inserted(s.scene.as_mut().unwrap(), ul, 2, 1).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.item_count, 6);
    assert_eq!(ls.heights.known.len(), 6);
    assert!(
        ls.heights.known[2].is_none(),
        "inserted slot is unknown height"
    );
    assert_eq!(ls.heights.known[0], Some(10.0));
    assert_eq!(ls.heights.known[3], Some(10.0));
    let indices: Vec<usize> = ls.slots.iter().map(|s| s.item_index).collect();
    let mut sorted = indices.clone();
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        vec![0, 1, 3, 4, 5],
        "slots shifted past insert point"
    );
}

#[test]
fn notify_removed_drains_range_and_recycles_slots() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let slot_count_before = s.scene.as_ref().unwrap().lists.get(ul).unwrap().slots.len();
    assert_eq!(
        slot_count_before, 5,
        "precondition: all 5 items instantiated"
    );
    crate::list::notify_removed(s.scene.as_mut().unwrap(), ul, 2, 2).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.item_count, 3);
    assert_eq!(ls.heights.known.len(), 3);
    assert_eq!(
        ls.slots.len(),
        slot_count_before,
        "high-water: slots never shrink; parked slots stay in vec"
    );
    assert_eq!(
        ls.slots.iter().filter(|s| s.parked).count(),
        2,
        "two slots parked (items 2,3 removed)"
    );
    let mut active_indices: Vec<usize> = ls
        .slots
        .iter()
        .filter(|s| !s.parked)
        .map(|s| s.item_index)
        .collect();
    active_indices.sort_unstable();
    assert_eq!(
        active_indices,
        vec![0, 1, 2],
        "active slots cover remaining items after shift"
    );
    for s in &ls.slots {
        assert_eq!(
            scene.get(s.node).unwrap().parent,
            Some(ul),
            "no detach on remove: every slot still parented to ul"
        );
    }
    for s in ls.slots.iter().filter(|s| s.parked) {
        let n = scene.get(s.node).unwrap();
        assert!(
            n.inline_set.0 & crate::style::dynamic::INLINE_DISPLAY != 0,
            "parked slot {:?} has display:none inline override set",
            s.node
        );
    }
}

#[test]
fn notify_moved_remaps_height_and_slot_index() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        ls.heights.set(1, 77.0);
    }
    crate::list::notify_moved(s.scene.as_mut().unwrap(), ul, 1, 3).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.heights.known[3], Some(77.0), "height moved from→to");
    assert_eq!(
        ls.heights.known[1], None,
        "from slot now holds the shifted item"
    );
    let mut indices: Vec<usize> = ls.slots.iter().map(|s| s.item_index).collect();
    indices.sort_unstable();
    assert_eq!(
        indices,
        vec![0, 1, 2, 3, 4],
        "indices still cover full range"
    );
}

#[test]
fn notify_out_of_range_errs() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    assert!(crate::list::notify_inserted(s.scene.as_mut().unwrap(), ul, 6, 1).is_err());
    assert!(crate::list::notify_removed(s.scene.as_mut().unwrap(), ul, 0, 6).is_err());
    assert!(crate::list::notify_moved(s.scene.as_mut().unwrap(), ul, 5, 0).is_err());
}

#[test]
fn notify_removed_parks_not_detaches() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let _ = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    assert_eq!(
        s.scene.as_ref().unwrap().lists.get(ul).unwrap().slots.len(),
        5,
        "precondition: 5 slots instantiated"
    );
    crate::list::notify_removed(s.scene.as_mut().unwrap(), ul, 3, 2).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.item_count, 3, "item_count reduced by 2");
    for s in &ls.slots {
        assert_eq!(
            scene.get(s.node).unwrap().parent,
            Some(ul),
            "no detach on remove: slot still parented to ul"
        );
    }
    assert_eq!(
        ls.slots.iter().filter(|s| s.parked).count(),
        2,
        "two slots parked (items 3,4 removed)"
    );
    let active_indices: Vec<usize> = ls
        .slots
        .iter()
        .filter(|s| !s.parked)
        .map(|s| s.item_index)
        .collect();
    let mut sorted = active_indices.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, vec![0, 1, 2], "active slots cover remaining items");
    let slot_count = ls.slots.len();
    assert_eq!(slot_count, 5, "high-water pool: slots never shrink");
}

#[test]
fn notify_inserted_shifts_indices_no_detach() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    crate::list::notify_inserted(s.scene.as_mut().unwrap(), ul, 2, 2).unwrap();
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(ls.item_count, 7, "item_count grown by 2");
    for s in &ls.slots {
        assert_eq!(
            scene.get(s.node).unwrap().parent,
            Some(ul),
            "no detach on insert"
        );
    }
    let indices: Vec<usize> = ls.slots.iter().map(|s| s.item_index).collect();
    let mut sorted = indices.clone();
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        vec![0, 1, 4, 5, 6],
        "indices shifted: 0,1 stay; 2→4, 3→5, 4→6"
    );
}

#[test]
fn notify_moved_filters_parked_from_binds() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let _ = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    crate::list::notify_removed(s.scene.as_mut().unwrap(), ul, 3, 2).unwrap();
    let _ = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    crate::list::notify_inserted(s.scene.as_mut().unwrap(), ul, 3, 1).unwrap();
    let _ = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    crate::list::notify_moved(s.scene.as_mut().unwrap(), ul, 0, 2).unwrap();
    let binds = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    let ls = s.scene.as_ref().unwrap().lists.get(ul).unwrap();
    let parked_nodes: std::collections::HashSet<NodeId> = ls
        .slots
        .iter()
        .filter(|s| s.parked)
        .map(|s| s.node)
        .collect();
    assert!(
        !parked_nodes.is_empty(),
        "there must be parked slots in the pool"
    );
    for (node, _idx) in &binds {
        assert!(
            !parked_nodes.contains(node),
            "parked slot {:?} leaked into bind queue",
            node
        );
    }
    let active_nodes: std::collections::HashSet<NodeId> = ls
        .slots
        .iter()
        .filter(|s| !s.parked)
        .map(|s| s.node)
        .collect();
    let in_bind: std::collections::HashSet<NodeId> = binds.iter().map(|(n, _)| *n).collect();
    assert_eq!(
        in_bind, active_nodes,
        "all active (non-parked) slots must appear in bind queue"
    );
}

#[test]
fn refresh_items_requeues_visible_slots_in_range() {
    let (mut s, ul, _li) = stage_with_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 10);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let _ = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    crate::list::refresh_items(s.scene.as_mut().unwrap(), ul, 1, 2).unwrap();
    let binds = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    let mut idxs: Vec<usize> = binds.iter().map(|(_, i)| *i).collect();
    idxs.sort_unstable();
    assert_eq!(
        idxs,
        vec![1, 2],
        "refresh re-queues only in-range instantiated slots"
    );
}

#[test]
fn refresh_items_skips_parked_slots() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 10);
    {
        let scene = s.scene.as_mut().unwrap();
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 0.0);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    crate::list::notify_removed(s.scene.as_mut().unwrap(), ul, 3, 2).unwrap();
    {
        let ls = s.scene.as_ref().unwrap().lists.get(ul).unwrap();
        assert_eq!(ls.slots.len(), 5, "high-water pool keeps all 5 slots");
        assert_eq!(
            ls.slots.iter().filter(|s| s.parked).count(),
            2,
            "precondition: removed-range slots parked (still item_index 3/4)"
        );
    }
    let _ = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    crate::list::refresh_items(s.scene.as_mut().unwrap(), ul, 0, 8).unwrap();
    let binds = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    let mut idxs: Vec<usize> = binds.iter().map(|(_, i)| *i).collect();
    idxs.sort_unstable();
    assert_eq!(
        idxs,
        vec![0, 1, 2],
        "only active slots re-queued (parked slots' stale item_index must not bind)"
    );
}

#[test]
fn plan_visible_marks_park_no_detach() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..100 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 100.0);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let (slots_before, children_before) = {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        assert_eq!(ls.visible, 0..7, "frame 1 visible");
        assert!(ls.slots.iter().all(|s| !s.parked), "frame 1: all active");
        (ls.slots.len(), scene.get(ul).unwrap().children.len())
    };
    let _ = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.scroll_pos = (0.0, 60.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    assert_eq!(ops.len(), 1, "one ListView planned");
    let op = &ops[0];
    assert_eq!(op.new_visible, 1..10, "frame 2 visible");
    let mut to_bind = op.to_bind.clone();
    to_bind.sort_unstable();
    assert_eq!(
        to_bind,
        vec![7, 8, 9],
        "visible items lacking an active slot collected for execute"
    );

    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert_eq!(
        ls.slots.len(),
        slots_before,
        "high-water pool never shrinks"
    );
    assert_eq!(
        scene.get(ul).unwrap().children.len(),
        children_before,
        "no slot removed from ul.children"
    );
    for slot in &ls.slots {
        let n = scene.get(slot.node).expect("slot node still live");
        assert_eq!(n.parent, Some(ul), "no slot detached");
        assert!(
            scene.get(ul).unwrap().children.contains(&slot.node),
            "slot still a child of ul"
        );
    }
    let parked: Vec<usize> = ls
        .slots
        .iter()
        .filter(|s| s.parked)
        .map(|s| s.item_index)
        .collect();
    let mut active: Vec<usize> = ls
        .slots
        .iter()
        .filter(|s| !s.parked)
        .map(|s| s.item_index)
        .collect();
    active.sort_unstable();
    assert_eq!(
        parked,
        vec![0],
        "off-range slot parked (item 0 scrolled out)"
    );
    assert_eq!(active, vec![1, 2, 3, 4, 5, 6], "in-range slots stay active");
    let parked_node = ls.slots.iter().find(|s| s.parked).unwrap().node;
    let pn = scene.get(parked_node).unwrap();
    assert_ne!(
        pn.inline_set.0 & crate::style::dynamic::INLINE_DISPLAY,
        0,
        "parked slot carries the display inline override bit"
    );
    assert_eq!(
        pn.inline_override.taffy_style.display,
        taffy::Display::None,
        "parked slot's override value is display:none"
    );
    assert!(
        ls.pending_binds.is_empty(),
        "plan must not queue binds (execute does)"
    );

    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    let op = &ops[0];
    assert_eq!(op.new_visible, 0..7, "frame 3 scrolled back to top");
    assert!(
        op.to_bind.contains(&0),
        "item 0 must be re-bound: its slot is parked, and a parked slot's stale \
         item_index never counts as bound (to_bind={:?})",
        op.to_bind
    );
}

#[test]
fn execute_unparks_and_binds_visible_items() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..100 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 400.0);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let _ = crate::list::take_pending_binds(s.scene.as_mut().unwrap(), ul);
    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.viewport_size = (1000.0, 100.0);
        st.scroll_pos = (0.0, 500.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);

    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    let visible = ls.visible.clone();
    assert_eq!(visible, 23..32, "frame 2 visible");
    let mut active: Vec<usize> = ls
        .slots
        .iter()
        .filter(|s| !s.parked)
        .map(|s| s.item_index)
        .collect();
    active.sort_unstable();
    assert_eq!(
        active,
        visible.clone().collect::<Vec<_>>(),
        "active slots bind exactly the visible items (one each)"
    );
    let parked_count = ls.slots.iter().filter(|s| s.parked).count();
    assert!(
        parked_count > 0,
        "scrolled-out slots stay in pool as parked"
    );
    for slot in ls.slots.iter().filter(|s| s.parked) {
        let n = scene.get(slot.node).expect("parked slot still live");
        assert_ne!(
            n.inline_set.0 & crate::style::dynamic::INLINE_DISPLAY,
            0,
            "parked slot carries the display inline override bit"
        );
        assert_eq!(
            n.inline_override.taffy_style.display,
            taffy::Display::None,
            "parked slot's override value is display:none"
        );
        assert_eq!(n.parent, Some(ul), "parked slot never detached");
    }
    let mut bound: Vec<usize> = ls.pending_binds.iter().map(|(_, i)| *i).collect();
    bound.sort_unstable();
    assert_eq!(
        bound,
        visible.clone().collect::<Vec<_>>(),
        "every newly-unparked slot queued a bind for its item"
    );
    assert_eq!(
        ls.slots.len(),
        22,
        "pool reused in place (no clone, no shrink)"
    );
    assert_all_slots_well_parented(scene, ul);
}

#[test]
fn execute_grows_by_cloning_when_no_parked_slot() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 1000);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..1000 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 400.0);
        st.scroll_pos = (0.0, 0.0);
    }
    let before = {
        let ls = s.scene.as_ref().unwrap().lists.get(ul).unwrap();
        assert_eq!(
            ls.slots.len(),
            crate::list::INITIAL_SLOTS,
            "precondition: only the pre-allocated batch exists"
        );
        ls.slots.len()
    };
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let after = {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        let visible_len = ls.visible.len();
        assert!(
            visible_len > before,
            "precondition: visible ({visible_len}) exceeds pool ({before})"
        );
        assert_eq!(ls.slots.len(), visible_len, "grew to cover visible range");
        for slot in &ls.slots {
            let n = scene.get(slot.node).expect("slot live");
            assert_eq!(n.parent, Some(ul), "cloned slot parented to ul");
            assert_ne!(n.reuse_key, 0, "cloned slot got a reuse_key at birth");
        }
        assert_all_slots_well_parented(scene, ul);
        ls.slots.len()
    };
    assert!(after > before, "grew by cloning");
    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let scene = s.scene.as_ref().unwrap();
    assert_eq!(
        scene.lists.get(ul).unwrap().slots.len(),
        after,
        "high-water pool never shrinks (no eviction)"
    );
}

#[test]
fn execute_unpark_clears_display_bit_not_sets_block() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..100 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 100.0);
        st.scroll_pos = (0.0, 0.0);
    }
    {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        assert!(
            ls.slots.iter().all(|s| s.parked),
            "precondition: all parked"
        );
        for slot in &ls.slots {
            assert_ne!(
                scene.get(slot.node).unwrap().inline_set.0 & crate::style::dynamic::INLINE_DISPLAY,
                0,
                "precondition: pre-allocated slot carries display:none note"
            );
        }
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let frame1_active: std::collections::HashMap<NodeId, usize> = {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        for slot in ls.slots.iter().filter(|s| !s.parked) {
            let n = scene.get(slot.node).unwrap();
            assert_eq!(
                n.inline_set.0 & crate::style::dynamic::INLINE_DISPLAY,
                0,
                "unpark must CLEAR the display bit (unset_inline_override), \
                 not set a display:block override"
            );
            assert_ne!(
                n.inline_override.taffy_style.display,
                taffy::Display::Block,
                "unpark must not stamp display:block over the author's style"
            );
        }
        ls.slots
            .iter()
            .filter(|s| !s.parked)
            .map(|s| (s.node, s.item_index))
            .collect()
    };
    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.scroll_pos = (0.0, 200.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    let recycled = ls
        .slots
        .iter()
        .filter(|s| !s.parked)
        .filter(|s| {
            frame1_active
                .get(&s.node)
                .is_some_and(|&old| old != s.item_index)
        })
        .count();
    assert!(
        recycled > 0,
        "some slots round-tripped park→unpark and re-bound to a new item"
    );
    for slot in ls.slots.iter().filter(|s| !s.parked) {
        assert_eq!(
            scene.get(slot.node).unwrap().inline_set.0 & crate::style::dynamic::INLINE_DISPLAY,
            0,
            "re-unparked slot's display bit cleared again (park→unpark round-trip)"
        );
    }
}

#[test]
fn reuse_key_stable_across_scroll_frames() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 1000);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..1000 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 200.0);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let key_of_slot0 = {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        assert!(!ls.slots.is_empty(), "slot[0] exists");
        scene.get(ls.slots[0].node).unwrap().reuse_key
    };
    assert_ne!(key_of_slot0, 0, "slot[0] has a non-zero reuse_key at birth");

    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.scroll_pos = (0.0, 500.0 * 20.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    crate::list::collect_heights(s.scene.as_mut().unwrap());

    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);

    let key_after_scroll = {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        scene.get(ls.slots[0].node).unwrap().reuse_key
    };
    assert_eq!(
        key_after_scroll, key_of_slot0,
        "reuse_key permanent — never rotated across park/unpark/rebind"
    );
}

#[test]
fn taffy_display_none_excludes_parked_slot_from_flow() {
    let (mut s, ul, _li, _pane) = stage_with_pane_ul_li();
    {
        let scene = s.scene.as_mut().unwrap();
        use taffy::style::Dimension;
        let li = scene.get(ul).unwrap().children[0];
        scene.get_mut(li).unwrap().style.taffy_style.size.height = Dimension::length(40.0);
    }
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 5);
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    crate::list::notify_removed(s.scene.as_mut().unwrap(), ul, 2, 2).unwrap();
    crate::style::dynamic::rematch_pseudo_classes(
        s.scene.as_mut().unwrap(),
        s.root_size,
        s.safe_insets,
    );
    let host = s.host.borrow();
    crate::layout::solve(
        s.scene.as_mut().unwrap(),
        &host.fonts,
        s.root_size,
        [0.0; 4],
        &host.image_sizes,
    );
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    for slot in ls.slots.iter().filter(|s| s.parked) {
        let n = scene.get(slot.node).unwrap();
        assert_eq!(
            n.style.taffy_style.display,
            taffy::Display::None,
            "parked slot style.display == None after rematch"
        );
        assert_eq!(
            n.layout_rect.h, 0.0,
            "parked slot layout_rect.h == 0 (taffy skipped)"
        );
    }
    let mut active_bottoms: Vec<f32> = Vec::new();
    for slot in ls.slots.iter().filter(|s| !s.parked) {
        let n = scene.get(slot.node).unwrap();
        assert_ne!(
            n.style.taffy_style.display,
            taffy::Display::None,
            "active slot style.display != None"
        );
        assert!(
            n.layout_rect.h > 0.0,
            "active slot has non-zero layout height"
        );
        active_bottoms.push(n.layout_rect.y + n.layout_rect.h);
    }
    if active_bottoms.len() >= 2 {
        for w in active_bottoms.windows(2) {
            let gap = (w[0] - w[1]).abs();
            assert!(
                gap < 0.5,
                "active slots contiguous: bottom={:.1} vs next top (gap={:.1})",
                w[0],
                gap
            );
        }
    }
}

#[test]
fn insert_before_keeps_spacer_ordering_with_parked_slots() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..100 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 200.0);
        st.scroll_pos = (0.0, 0.0);
    }
    for scroll_y in [0.0, 400.0, 0.0, 800.0, 0.0, 200.0] {
        {
            let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
            st.scroll_pos = (0.0, scroll_y);
        }
        let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
        crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
        crate::list::collect_heights(s.scene.as_mut().unwrap());
    }
    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);
    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    let ul_node = scene.get(ul).unwrap();
    assert_eq!(
        ul_node.children.first(),
        Some(&ls.head_spacer),
        "head_spacer is always children[0] after park/unpark cycles"
    );
    assert_eq!(
        ul_node.children.last(),
        Some(&ls.tail_spacer),
        "tail_spacer is always children.last() after park/unpark cycles"
    );
    assert_all_slots_well_parented(scene, ul);
}

#[test]
fn tick_order_one_solve_per_frame_with_parking() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..100 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 200.0);
        st.scroll_pos = (0.0, 0.0);
    }
    s.tick_and_render();
    {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        let active_with_layout = ls
            .slots
            .iter()
            .filter(|s| !s.parked)
            .filter(|s| {
                let n = scene.get(s.node).unwrap();
                n.layout_rect.h > 0.0
            })
            .count();
        assert!(
            active_with_layout > 0,
            "solve ran: active slots have non-zero layout_rect"
        );
        for slot in ls.slots.iter().filter(|s| s.parked) {
            assert_eq!(
                scene.get(slot.node).unwrap().style.taffy_style.display,
                taffy::Display::None,
                "rematch applied display:none to parked slot before solve"
            );
        }
    }
    let pre_scroll_parked: usize = {
        s.scene
            .as_ref()
            .unwrap()
            .lists
            .get(ul)
            .unwrap()
            .slots
            .iter()
            .filter(|s| s.parked)
            .count()
    };
    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.scroll_pos = (0.0, 400.0);
    }
    s.tick_and_render();
    {
        let scene = s.scene.as_ref().unwrap();
        let ls = scene.lists.get(ul).unwrap();
        let post_scroll_parked = ls.slots.iter().filter(|s| s.parked).count();
        let active_set_changed = ls
            .slots
            .iter()
            .filter(|s| !s.parked)
            .any(|s| s.item_index >= 10);
        assert!(
            post_scroll_parked != pre_scroll_parked || active_set_changed,
            "scroll tick caused state change: parked {}→{} (pre→post)",
            pre_scroll_parked,
            post_scroll_parked
        );
        let active_with_layout = ls
            .slots
            .iter()
            .filter(|s| !s.parked)
            .filter(|s| {
                let n = scene.get(s.node).unwrap();
                n.layout_rect.h > 0.0
            })
            .count();
        assert!(
            active_with_layout > 0,
            "post-scroll solve ran: active slots still have layout"
        );
    }
}

#[test]
fn reuse_key_pairwise_distinct_and_positive() {
    let (mut s, ul, _li, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut s, ul, 0).unwrap();
    crate::list::set_item_count(&mut s, ul, 100);
    {
        let scene = s.scene.as_mut().unwrap();
        let ls = scene.lists.get_mut(ul).unwrap();
        for i in 0..100 {
            ls.heights.set(i, 20.0);
        }
        let st = scene.scroll.ensure(pane);
        st.viewport_size = (1000.0, 200.0);
        st.scroll_pos = (0.0, 0.0);
    }
    let ops = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops);

    {
        let st = s.scene.as_mut().unwrap().scroll.ensure(pane);
        st.scroll_pos = (0.0, 500.0);
    }
    let ops2 = crate::list::plan_visible(s.scene.as_mut().unwrap());
    crate::list::execute_visible(s.scene.as_mut().unwrap(), ops2);

    let scene = s.scene.as_ref().unwrap();
    let ls = scene.lists.get(ul).unwrap();
    assert!(!ls.slots.is_empty(), "at least one slot");
    let mut keys = std::collections::HashSet::new();
    for slot in &ls.slots {
        let key = scene.get(slot.node).unwrap().reuse_key;
        assert_ne!(key, 0, "each slot has a positive reuse_key");
        assert!(
            keys.insert(key),
            "each slot has a distinct reuse_key; duplicate: {key}"
        );
    }
}

#[test]
fn scrolling_past_a_large_list_materializes_only_its_trailing_window() {
    let heights = uniform_heights(10_000, 20.);
    let end = compute_visible_range(10_000, 400_000., 0., 100., &heights, &|_| 20., 0.);
    assert_eq!(end, 9993..10_000);
}

#[test]
fn scroll_to_item_uses_list_origin_and_gaps_inside_an_offset_pane() {
    let (mut stage, list, _, pane) = stage_with_pane_ul_li();
    crate::list::enter_data_driven(&mut stage, list, 0).unwrap();
    crate::list::set_item_count(&mut stage, list, 100);
    let scene = stage.scene.as_mut().unwrap();
    scene.get_mut(pane).unwrap().layout_rect.y = 100.;
    let list_node = scene.get_mut(list).unwrap();
    list_node.layout_rect.y = 130.;
    list_node.style.taffy_style.display = taffy::Display::Flex;
    list_node.style.taffy_style.gap.height = taffy::style::LengthPercentage::length(4.);
    let rows = scene.lists.get_mut(list).unwrap();
    for i in 0..100 {
        rows.heights.set(i, 20.);
    }
    let scroll = scene.scroll.ensure(pane);
    scroll.viewport_size = (200., 100.);
    scroll.overlap = (0., 2300.);
    crate::list::scroll_to_item(&mut stage, list, 50, 0).unwrap();
    let scene = stage.scene.as_ref().unwrap();
    approx_eq(scene.scroll.get(pane).unwrap().scroll_pos.1, 1230.);
    assert!(scene.lists.get(list).unwrap().visible.contains(&50));
}
