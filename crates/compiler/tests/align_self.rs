use yio_compiler::build::{pack_components, Component};
use yio_core::stage::Stage;

#[test]
fn align_self_auto_tracks_parent_alignment_after_class_changes() {
    let src = r#"<style>
        .row { display:flex; width:200px; height:80px; align-items:center }
        .row.end { align-items:flex-end }
        .item { width:20px; height:20px; align-self:flex-start }
    </style><div class="row"><div id="child" class="item" style="align-self:auto"></div></div>"#;
    let package = pack_components(&[Component {
        name: "row".into(),
        html_rel: "row.html".into(),
        src: src.into(),
    }])
    .unwrap();
    let mut stage = Stage::new((200.0, 80.0)).unwrap();
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("ui", &package.bytes).unwrap();
    let row = stage.instantiate("ui", "row").unwrap();
    stage.append_child(root, row).unwrap();
    let child = stage
        .scene
        .as_ref()
        .unwrap()
        .find_node_by_id_in_subtree(row, "child")
        .unwrap();
    let y = |stage: &mut Stage| {
        stage.tick_and_render();
        stage
            .scene
            .as_ref()
            .unwrap()
            .get(child)
            .unwrap()
            .layout_rect
            .y
    };
    assert_eq!(y(&mut stage), 30.0);
    stage.add_class(row, "end").unwrap();
    assert_eq!(y(&mut stage), 60.0);
    stage
        .set_inline_override(child, "align-self:flex-start")
        .unwrap();
    assert_eq!(y(&mut stage), 0.0);
    stage.set_inline_override(child, "align-self:auto").unwrap();
    assert_eq!(y(&mut stage), 60.0);
}
