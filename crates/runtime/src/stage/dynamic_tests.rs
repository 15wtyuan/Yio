use super::*;
use crate::scene::node::NodeKind;

#[test]
fn create_node_and_append_builds_tree() {
    let mut s = Stage::new_for_test();
    let root = s.create_root("div", "width:100px;height:100px").unwrap();
    let child = s.create_node("div", "width:50px;height:50px").unwrap();
    s.append_child(root, child).unwrap();
    let sc = s.scene.as_ref().unwrap();
    assert_eq!(sc.roots, vec![root]);
    assert_eq!(sc.get(root).unwrap().children, vec![child]);
    assert_eq!(sc.get(child).unwrap().parent, Some(root));
    use taffy::style::Dimension;
    assert_eq!(
        sc.get(root).unwrap().base_style.taffy_style.size.width,
        Dimension::length(100.0)
    );
}

#[test]
fn set_text_changes_content_and_marks_dirty() {
    let mut s = Stage::new_for_test();
    let t = s.create_node("span", "").unwrap();
    s.scene.as_mut().unwrap().get_mut(t).unwrap().dirty_text = false;
    s.set_text(t, "hello").unwrap();
    let sc = s.scene.as_ref().unwrap();
    assert!(sc.get(t).unwrap().dirty_text);
    match &sc.get(t).unwrap().kind {
        NodeKind::TextNode => assert_eq!(sc.text_contents.get(&t).unwrap(), "hello"),
        _ => panic!("expected Text"),
    }
}

#[test]
fn remove_child_detaches_but_keeps_node() {
    let mut s = Stage::new_for_test();
    let root = s.create_root("div", "").unwrap();
    let child = s.create_node("div", "").unwrap();
    s.append_child(root, child).unwrap();
    s.remove_child(root, child).unwrap();
    let sc = s.scene.as_ref().unwrap();
    assert!(sc.get(root).unwrap().children.is_empty());
    assert!(
        sc.get(child).unwrap().parent.is_none(),
        "child 变孤立但仍存活"
    );
    assert!(sc.get(child).is_some());
}

#[test]
fn dynamic_tree_tick_and_render_does_not_panic() {
    let mut s = Stage::new_for_test();
    let root = s.create_root("div", "width:200px;height:200px").unwrap();
    let child = s
        .create_node("div", "width:100px;height:100px;background-color:#00ff00")
        .unwrap();
    s.append_child(root, child).unwrap();
    let frame = s.tick_and_render();
    assert!(!frame.nodes.is_empty(), "动态建的树应渲染出节点");
    let has_mesh = frame.nodes.iter().any(|rn| {
            matches!(&rn.payload, crate::render::node::NodePayload::Mesh { verts, .. } if !verts.is_empty())
        });
    assert!(has_mesh, "应有含几何的 Mesh 节点（动态树渲染产出）");
    s.tick_and_render();
}

#[test]
fn editable_text_enters_and_leaves_the_frame_with_its_parent_link() {
    let mut stage = Stage::new_for_test();
    let font = crate::test_fonts::DEJAVU;
    stage.register_font("DejaVu", font.to_vec(), true).unwrap();
    let text = stage
        .create_node("span", "width:100px;height:20px")
        .unwrap();
    stage.set_text(text, "hi").unwrap();
    assert!(stage.tick_and_render().nodes.is_empty());

    let root = stage.create_root("div", "width:100px;height:20px").unwrap();
    stage.append_child(root, text).unwrap();
    let drawn = |frame: &crate::render::FrameData| {
        frame.nodes.iter().any(|row| matches!(
        &row.payload, crate::render::node::NodePayload::Mesh {program: 1, verts, ..} if !verts.is_empty()
    ))
    };
    assert!(drawn(&stage.tick_and_render()));
    stage.remove_child(root, text).unwrap();
    assert!(!drawn(&stage.tick_and_render()));
    stage.set_text(text, "again").unwrap();
    stage.append_child(root, text).unwrap();
    assert!(drawn(&stage.tick_and_render()));
}

#[test]
fn create_node_rejects_unknown_tag() {
    let mut s = Stage::new_for_test();
    assert!(s.create_node("ul", "").is_err());
}

#[test]
fn stage_insert_before_middle() {
    let mut s = Stage::new_for_test();
    let root = s.create_root("div", "").unwrap();
    let a = s.create_node("div", "").unwrap();
    let b = s.create_node("div", "").unwrap();
    let c = s.create_node("div", "").unwrap();
    s.append_child(root, a).unwrap();
    s.append_child(root, b).unwrap();
    s.insert_before(root, c, a).unwrap();
    let sc = s.scene.as_ref().unwrap();
    assert_eq!(sc.get(root).unwrap().children, vec![c, a, b]);
}

#[test]
fn viewport_font_size_resolves_and_inherits() {
    let mut s = Stage::new_for_test();
    let root = s.create_root("div", "font-size:2vmin").unwrap();
    let child = s.create_node("span", "").unwrap();
    s.append_child(root, child).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    assert_eq!(sc.get(root).unwrap().style.font_size, 4.0);
    assert_eq!(sc.get(child).unwrap().style.font_size, 4.0);
    s.set_root_size(400.0, 100.0).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    assert_eq!(sc.get(root).unwrap().style.font_size, 2.0);
    assert_eq!(sc.get(child).unwrap().style.font_size, 2.0);
}

#[test]
fn env_safe_inset_flows_through_layout() {
    let mut s = Stage::new_for_test();
    let root = s
        .create_root(
            "div",
            "position:relative;padding-top:env(safe-area-inset-top);width:100px;height:100px",
        )
        .unwrap();
    let kid = s.create_node("div", "width:10px;height:10px").unwrap();
    s.append_child(root, kid).unwrap();
    s.set_safe_insets([20.0, 0.0, 0.0, 0.0]).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    assert_eq!(sc.get(kid).unwrap().layout_rect.y, 20.0);

    let abs = s
        .create_node(
            "div",
            "position:absolute;top:env(safe-area-inset-top);width:5px;height:5px",
        )
        .unwrap();
    s.append_child(root, abs).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    assert_eq!(sc.get(abs).unwrap().layout_rect.y, 20.0);

    s.set_safe_insets([50.0, 0.0, 0.0, 0.0]).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    assert_eq!(sc.get(kid).unwrap().layout_rect.y, 50.0);
    assert_eq!(sc.get(abs).unwrap().layout_rect.y, 50.0);
}

#[test]
fn fractional_css_geometry_survives_fit_width_scaling() {
    let mut s = Stage::new_for_test();
    let scale = 3168.0 / 960.0;
    s.set_root_size(960.0, 1440.0 / scale).unwrap();
    s.set_safe_insets([0.0, 0.0, 0.0, 160.0 / scale]).unwrap();
    let root = s
        .create_root("div", "padding-left:env(safe-area-inset-left)")
        .unwrap();
    let bar = s.create_node("div", "width:25vh;height:10px").unwrap();
    s.append_child(root, bar).unwrap();
    s.tick_and_render();
    let rect = s.scene.as_ref().unwrap().get(bar).unwrap().layout_rect;
    assert!(
        (rect.x * scale - 160.0).abs() < 0.001,
        "left edge: {rect:?}"
    );
    assert!((rect.w * scale - 360.0).abs() < 0.001, "25vh: {rect:?}");
}

#[test]
fn root_padding_insets_content_instead_of_overflowing() {
    let mut s = Stage::new_for_test();
    let root = s
        .create_root("div", "width:100vw;height:100vh;padding:10px")
        .unwrap();
    let kid = s.create_node("div", "width:100%;height:100%").unwrap();
    s.append_child(root, kid).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    let rr = sc.get(root).unwrap().layout_rect;
    assert_eq!((rr.w, rr.h), (200.0, 200.0), "根 border box = 视口，不外溢");
    let kr = sc.get(kid).unwrap().layout_rect;
    assert_eq!((kr.x, kr.y, kr.w, kr.h), (10.0, 10.0, 180.0, 180.0));
}

#[test]
fn root_zero_padding_border_box_equivalent() {
    let mut s = Stage::new_for_test();
    let root = s.create_root("div", "width:100vw;height:100vh").unwrap();
    let kid = s.create_node("div", "width:100%;height:100%").unwrap();
    s.append_child(root, kid).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    let kr = sc.get(kid).unwrap().layout_rect;
    assert_eq!((kr.x, kr.y, kr.w, kr.h), (0.0, 0.0, 200.0, 200.0));
}

#[test]
fn root_env_padding_clamped_to_viewport() {
    let mut s = Stage::new_for_test();
    let root = s
        .create_root(
            "div",
            "width:100vw;height:100vh;padding-top:env(safe-area-inset-top)",
        )
        .unwrap();
    let kid = s.create_node("div", "width:100%;height:100%").unwrap();
    s.append_child(root, kid).unwrap();
    s.set_safe_insets([20.0, 0.0, 0.0, 0.0]).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    let rr = sc.get(root).unwrap().layout_rect;
    assert_eq!((rr.w, rr.h), (200.0, 200.0), "根不因 env padding 外溢");
    assert_eq!(sc.get(kid).unwrap().layout_rect.y, 20.0);
}

#[test]
fn viewport_font_size_child_own_px_decl_wins() {
    let mut s = Stage::new_for_test();
    let root = s.create_root("div", "font-size:4vmin").unwrap();
    let child = s.create_node("span", "font-size:12px").unwrap();
    s.append_child(root, child).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    assert_eq!(sc.get(root).unwrap().style.font_size, 8.0);
    assert_eq!(sc.get(child).unwrap().style.font_size, 12.0);
}

#[test]
fn viewport_padding_gap_flow_into_layout() {
    let mut s = Stage::new_for_test();
    let root = s
        .create_root(
            "div",
            "padding:5vmin;row-gap:2vmin;width:100px;height:100px",
        )
        .unwrap();
    let a = s.create_node("div", "width:10px;height:10px").unwrap();
    let b = s.create_node("div", "width:10px;height:10px").unwrap();
    s.append_child(root, a).unwrap();
    s.append_child(root, b).unwrap();
    s.tick_and_render();
    let sc = s.scene.as_ref().unwrap();
    assert_eq!(sc.get(a).unwrap().layout_rect.y, 10.0);
    assert_eq!(sc.get(a).unwrap().layout_rect.x, 10.0);
}
