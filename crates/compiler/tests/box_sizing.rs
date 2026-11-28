use yio_compiler::build::{pack_components, Component};
use yio_core::stage::Stage;

#[test]
fn box_sizing_controls_packed_card_bounds_while_the_stage_fits_the_viewport() {
    let src = r#"<style>
        .card { width:240px; height:60px; border:2px solid #000; padding:16px; }
        .border { box-sizing:border-box; }
    </style>
    <div><div id="default" class="card"></div><div id="border" class="card border"></div>
         <div id="content" class="card border" style="box-sizing:content-box"></div></div>"#;
    let package = pack_components(&[Component {
        name: "cards".into(),
        html_rel: "cards.html".into(),
        src: src.into(),
    }])
    .unwrap();
    let mut stage = Stage::new((400.0, 320.0)).unwrap();
    let root = stage
        .create_root("div", "box-sizing:content-box;padding:8px")
        .unwrap();
    stage.load_package("ui", &package.bytes).unwrap();
    let cards = stage.instantiate("ui", "cards").unwrap();
    stage.append_child(root, cards).unwrap();
    stage.tick_and_render();
    let scene = stage.scene.as_ref().unwrap();
    let bounds = |id| {
        let rect = scene.get(id).unwrap().layout_rect;
        (rect.w, rect.h)
    };
    assert_eq!(bounds(root), (400.0, 320.0));
    let card = |id| bounds(scene.find_node_by_id_in_subtree(cards, id).unwrap());
    assert_eq!(card("default"), (276.0, 96.0));
    assert_eq!(card("border"), (240.0, 60.0));
    assert_eq!(card("content"), (276.0, 96.0));
}
