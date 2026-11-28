use super::*;
use crate::input::{
    EVT_EXPAND_CHANGED, EVT_SELECTION_CHANGED, KEY_DOWN, KEY_END, KEY_HOME, KEY_LEFT, KEY_RETURN,
    KEY_RIGHT, KEY_UP,
};
use crate::scene::dynamic::{append_child, create_node_from_template};
use crate::scene::node::{ControlState, NodeId, NodeKind, Scene};
use crate::style::resolved::ResolvedStyle;

fn make_tree(scene: &mut Scene) -> (NodeId, NodeId, NodeId, NodeId, NodeId, NodeId) {
    let mk = |scene: &mut Scene, kind: NodeKind| {
        create_node_from_template(scene, kind, ResolvedStyle::default(), None)
    };
    let ensure_item = |scene: &mut Scene, id: NodeId, expanded: bool| {
        scene
            .controls
            .ensure(id, ControlState::TreeItem { expanded });
    };
    let tree = mk(scene, NodeKind::Tree);
    scene
        .controls
        .ensure(tree, ControlState::Tree { selected: None });

    let branch_a = mk(scene, NodeKind::TreeItem);
    append_child(scene, tree, branch_a).unwrap();
    ensure_item(scene, branch_a, true);
    let leaf_a1 = mk(scene, NodeKind::TreeItem);
    append_child(scene, branch_a, leaf_a1).unwrap();
    ensure_item(scene, leaf_a1, false);
    let leaf_a2 = mk(scene, NodeKind::TreeItem);
    append_child(scene, branch_a, leaf_a2).unwrap();
    ensure_item(scene, leaf_a2, false);

    let branch_b = mk(scene, NodeKind::TreeItem);
    append_child(scene, tree, branch_b).unwrap();
    ensure_item(scene, branch_b, false);
    let leaf_b1 = mk(scene, NodeKind::TreeItem);
    append_child(scene, branch_b, leaf_b1).unwrap();
    ensure_item(scene, leaf_b1, false);
    (tree, branch_a, leaf_a1, leaf_a2, branch_b, leaf_b1)
}

#[test]
fn tree_leaf_hit_refines_to_leaf_not_parent_branch() {
    let mut scene = Scene::default();
    let (_tree, branch_a, leaf_a1, ..) = make_tree(&mut scene);
    let label = create_node_from_template(
        &mut scene,
        NodeKind::Container,
        ResolvedStyle::default(),
        None,
    );
    append_child(&mut scene, leaf_a1, label).unwrap();
    assert_eq!(find_control_at(&scene, Some(label)), Some(leaf_a1));
    assert!(!is_branch(&scene, leaf_a1));
    assert!(is_branch(&scene, branch_a));
}

#[test]
fn tree_visible_and_document_order_items() {
    let mut scene = Scene::default();
    let (tree, branch_a, leaf_a1, leaf_a2, branch_b, leaf_b1) = make_tree(&mut scene);
    assert_eq!(
        tree_items_document_order(&scene, tree),
        vec![branch_a, leaf_a1, leaf_a2, branch_b, leaf_b1]
    );
    assert_eq!(
        visible_tree_items(&scene, tree),
        vec![branch_a, leaf_a1, leaf_a2, branch_b]
    );
}

#[test]
fn tree_selection_sets_and_derives_aria() {
    let mut scene = Scene::default();
    let (tree, branch_a, leaf_a1, ..) = make_tree(&mut scene);
    let mut out = Vec::new();
    set_tree_selected(&mut scene, tree, leaf_a1, &mut out);
    assert_eq!(
        out.iter()
            .filter(|e| e.kind() == EVT_SELECTION_CHANGED)
            .count(),
        1,
        "净变选中 → 发 SelectionChanged@tree"
    );
    assert_eq!(tree_item_selected(&scene, leaf_a1), Some(true));
    assert_eq!(tree_item_selected(&scene, branch_a), Some(false));
    out.clear();
    set_tree_selected(&mut scene, tree, leaf_a1, &mut out);
    assert!(out.is_empty(), "重复选中不发事件");
}

#[test]
fn tree_collapse_prunes_and_expand_restores_display() {
    let mut scene = Scene::default();
    let (_, branch_a, leaf_a1, leaf_a2, ..) = make_tree(&mut scene);
    sync_control_visuals(&mut scene, branch_a, 0.0);
    assert_eq!(
        scene.get(leaf_a1).unwrap().inline_set.0 & crate::style::dynamic::INLINE_DISPLAY,
        0,
        "expanded → 不覆写 display"
    );
    scene
        .controls
        .ensure(branch_a, ControlState::TreeItem { expanded: false });
    sync_control_visuals(&mut scene, branch_a, 0.0);
    for leaf in [leaf_a1, leaf_a2] {
        assert_eq!(
            scene.get(leaf).unwrap().inline_override.taffy_style.display,
            taffy::Display::None,
            "collapsed → 直接子 display:none"
        );
    }
    scene
        .controls
        .ensure(branch_a, ControlState::TreeItem { expanded: true });
    sync_control_visuals(&mut scene, branch_a, 0.0);
    assert_eq!(
        scene.get(leaf_a1).unwrap().inline_set.0 & crate::style::dynamic::INLINE_DISPLAY,
        0,
        "re-expanded → 覆写 bit 清、子可见"
    );
}

#[test]
fn tree_activate_selects_and_toggles_branch() {
    let mut scene = Scene::default();
    let (tree, branch_a, leaf_a1, ..) = make_tree(&mut scene);
    let mut out = Vec::new();
    activate_tree_item(&mut scene, branch_a, &mut out);
    assert_eq!(tree_item_selected(&scene, branch_a), Some(true));
    assert!(matches!(
        scene.controls.get(branch_a),
        Some(ControlState::TreeItem { expanded: false })
    ));
    assert_eq!(
        out.iter()
            .filter(|e| e.target.0 == branch_a.0 && e.kind() == EVT_EXPAND_CHANGED)
            .count(),
        1,
        "branch 激活发一次 ExpandChanged@item"
    );
    out.clear();
    activate_tree_item(&mut scene, leaf_a1, &mut out);
    assert_eq!(tree_item_selected(&scene, leaf_a1), Some(true));
    assert!(
        out.iter()
            .filter(|e| e.kind() == EVT_EXPAND_CHANGED)
            .count()
            == 0,
        "leaf 激活不发 ExpandChanged"
    );
    let _ = tree;
}

#[test]
fn tree_keyboard_navigation_apg_core() {
    let mut scene = Scene::default();
    let (tree, branch_a, leaf_a1, leaf_a2, branch_b, leaf_b1) = make_tree(&mut scene);
    scene.focused_node = Some(branch_a);
    scene.controls.ensure(
        tree,
        ControlState::Tree {
            selected: Some(branch_a),
        },
    );
    let mut out = Vec::new();
    assert!(on_tree_key(&mut scene, tree, KEY_DOWN, &mut out));
    assert_eq!(scene.focused_node, Some(leaf_a1));
    assert_eq!(tree_item_selected(&scene, leaf_a1), Some(true));
    assert!(on_tree_key(&mut scene, tree, KEY_HOME, &mut out));
    assert_eq!(scene.focused_node, Some(branch_a));
    assert!(on_tree_key(&mut scene, tree, KEY_END, &mut out));
    assert_eq!(scene.focused_node, Some(branch_b));
    assert!(on_tree_key(&mut scene, tree, KEY_RIGHT, &mut out));
    assert!(matches!(
        scene.controls.get(branch_b),
        Some(ControlState::TreeItem { expanded: true })
    ));
    assert_eq!(
        scene.focused_node,
        Some(branch_b),
        "折叠 branch 的 Right 只展开不移焦点"
    );
    assert!(on_tree_key(&mut scene, tree, KEY_RIGHT, &mut out));
    assert_eq!(scene.focused_node, Some(leaf_b1));
    assert!(on_tree_key(&mut scene, tree, KEY_UP, &mut out));
    assert_eq!(scene.focused_node, Some(branch_b));
    assert!(on_tree_key(&mut scene, tree, KEY_LEFT, &mut out));
    assert!(matches!(
        scene.controls.get(branch_b),
        Some(ControlState::TreeItem { expanded: false })
    ));
    assert!(on_tree_key(&mut scene, tree, KEY_LEFT, &mut out));
    assert_eq!(scene.focused_node, Some(branch_b));
    assert!(on_tree_key(&mut scene, tree, KEY_RETURN, &mut out));
    assert!(matches!(
        scene.controls.get(branch_b),
        Some(ControlState::TreeItem { expanded: true })
    ));
    assert!(on_tree_key(&mut scene, tree, KEY_HOME, &mut out));
    assert!(on_tree_key(&mut scene, tree, KEY_DOWN, &mut out));
    assert!(on_tree_key(&mut scene, tree, KEY_DOWN, &mut out));
    assert_eq!(scene.focused_node, Some(leaf_a2));
}

#[test]
fn tree_keyboard_ignores_focus_not_on_treeitem() {
    let mut scene = Scene::default();
    let (tree, ..) = make_tree(&mut scene);
    scene.focused_node = Some(tree);
    let mut out = Vec::new();
    assert!(!on_tree_key(&mut scene, tree, KEY_DOWN, &mut out));
}

#[test]
fn tree_item_level_counts_nesting() {
    let mut scene = Scene::default();
    let (tree, branch_a, leaf_a1, ..) = make_tree(&mut scene);
    assert_eq!(tree_item_level(&scene, branch_a), Some(1), "顶层 = 1");
    assert_eq!(tree_item_level(&scene, leaf_a1), Some(2), "二层 = 2");
    assert_eq!(tree_item_level(&scene, tree), None, "Tree 容器无 level");
}

#[test]
fn tree_resolve_initial_selection_ordinal() {
    let mut scene = Scene::default();
    let (tree, branch_a, leaf_a1, _leaf_a2, _branch_b, _leaf_b1) = make_tree(&mut scene);
    scene
        .control_inits
        .insert(tree, crate::asset::ControlInit::Tree { selected_item: 1 });
    resolve_tree_initial_selection(&mut scene, tree);
    assert_eq!(
        tree_item_selected(&scene, leaf_a1),
        Some(true),
        "文档序序号 1 解析成 leaf_a1 并置选中"
    );
    assert_eq!(tree_item_selected(&scene, branch_a), Some(false));
    scene
        .control_inits
        .insert(tree, crate::asset::ControlInit::Tree { selected_item: 99 });
    resolve_tree_initial_selection(&mut scene, tree);
    assert_eq!(
        tree_item_selected(&scene, _leaf_b1),
        Some(true),
        "越界序号 clamp 到文档序末项"
    );
    scene.control_inits.remove(&tree);
    resolve_tree_initial_selection(&mut scene, tree);
    assert_eq!(tree_item_selected(&scene, _leaf_b1), Some(true));
}
