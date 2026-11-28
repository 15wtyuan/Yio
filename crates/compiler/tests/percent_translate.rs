use yio_compiler::build::{pack_components_with_css, Component};
use yio_compiler::expand::ComponentRegistry;
use yio_core::scene::NodeId;
use yio_core::stage::Stage;
use yio_core::transform::apply_point;

fn center(stage: &Stage, id: NodeId) -> (f32, f32) {
    let rect = stage.scene.as_ref().unwrap().get(id).unwrap().layout_rect;
    apply_point(
        &stage.get_node_world_matrix(id).unwrap(),
        rect.w * 0.5,
        rect.h * 0.5,
    )
}

fn assert_close(a: (f32, f32), b: (f32, f32)) {
    assert!(
        (a.0 - b.0).abs() < 0.02 && (a.1 - b.1).abs() < 0.02,
        "{a:?} != {b:?}"
    );
}

#[test]
fn museum_translates_each_card_against_its_current_dimensions() {
    let package = pack_components_with_css(
        &[Component {
            name: "A01".into(),
            html_rel: "museum/A01.html".into(),
            src: include_str!("../../../examples/museum/ui/museum/A01.html").into(),
        }],
        &ComponentRegistry::empty(),
        &|path| {
            (path == "museum/museum.css")
                .then(|| include_str!("../../../examples/museum/ui/museum/museum.css").into())
        },
    )
    .unwrap();
    let mut stage = Stage::new((640.0, 900.0)).unwrap();
    let font = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/museum/ui/fonts/wqy-microhei.ttc"
    ))
    .unwrap();
    stage.register_font("Museum", font, true).unwrap();
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("museum", &package.bytes).unwrap();
    let page = stage.instantiate("museum", "A01").unwrap();
    stage.append_child(root, page).unwrap();
    stage.tick_and_render();
    let id = |name| {
        stage
            .scene
            .as_ref()
            .unwrap()
            .find_node_by_id_in_subtree(page, name)
            .unwrap()
    };
    let sample = id("sample");
    let cards = [id("count"), id("state-card"), id("frame-card")];
    let tracks = [id("static-track"), id("state-track"), id("frame-track")];
    let offset = |stage: &Stage, i: usize| {
        let c = center(stage, cards[i]);
        let t = center(stage, tracks[i]);
        (c.0 - t.0, c.1 - t.1)
    };
    assert_close(offset(&stage, 0), (0.0, 0.0));
    assert_close(offset(&stage, 1), (50.0, 0.0));
    assert_close(offset(&stage, 2), (50.0, 0.0));

    stage.add_class(sample, "selected").unwrap();
    stage.add_class(sample, "playing").unwrap();
    stage.add_class(sample, "turned").unwrap();
    stage.tick_and_render();
    stage.advance_time(0.12);
    stage.tick_and_render();
    let mid = offset(&stage, 2).0;
    assert!(mid > 0.0 && mid < 50.0, "animation offset {mid}");

    stage.add_class(sample, "variant").unwrap();
    stage.tick_and_render();
    assert_close(offset(&stage, 2), (mid * 1.6, 0.0));
    stage.advance_time(0.5);
    stage.tick_and_render();
    for i in 0..3 {
        assert_close(offset(&stage, i), (0.0, 0.0));
    }

    let (cx, cy) = center(&stage, cards[0]);
    assert_eq!(
        yio_core::hit::hit_test(stage.scene.as_ref().unwrap(), (cx - 16.0, cy)),
        Some(cards[0])
    );
}

#[test]
fn transform_transition_interpolates_in_css_order_while_the_card_resizes() {
    let src = r#"<style>
        .card { width:100px; height:40px; transform-origin:left top; transform:rotate(0deg) translateX(0%); transition:transform 1s linear; }
        .card.selected { transform:rotate(90deg) translateX(50%); }
    </style><div class="card"></div>"#;
    let package = yio_compiler::build::pack_components(&[Component {
        name: "card".into(),
        html_rel: "card.html".into(),
        src: src.into(),
    }])
    .unwrap();
    let mut stage = Stage::new((400.0, 200.0)).unwrap();
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("ui", &package.bytes).unwrap();
    let card = stage.instantiate("ui", "card").unwrap();
    stage.append_child(root, card).unwrap();
    stage.tick_and_render();
    stage.add_class(card, "selected").unwrap();
    stage.tick_and_render();
    stage.advance_time(0.5);
    stage.tick_and_render();
    let origin = |stage: &Stage| apply_point(&stage.get_node_world_matrix(card).unwrap(), 0.0, 0.0);
    let d = 25.0 * std::f32::consts::FRAC_1_SQRT_2;
    assert_close(origin(&stage), (d, d));
    stage.set_inline_override(card, "width:160px").unwrap();
    stage.tick_and_render();
    assert_close(origin(&stage), (d * 1.6, d * 1.6));
    stage.advance_time(0.5);
    stage.tick_and_render();
    assert_close(origin(&stage), (0.0, 80.0));
}
