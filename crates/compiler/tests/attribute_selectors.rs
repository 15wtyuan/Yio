use yio_compiler::build::{pack_components, Component};
use yio_core::stage::Stage;

#[test]
fn authored_attributes_still_match_after_restyling_the_ancestor() {
    let html = r#"<style>
        .row {display:flex;flex-direction:column;align-items:flex-start}
        .plate {width:30px;height:8px}
        .active [data-rarity] {width:50px}
        .active [data-rarity="gold"] {width:100px}
        .active [--tone="gold"][aria-label="seal"] {width:100px}
        .active [aria-pressed="true"] {width:100px}
        .active [aria-pressed="false"] {width:80px}
    </style><div class="row">
        <div class="plate" id="absent"></div>
        <div class="plate" id="empty" data-rarity=""></div>
        <div class="plate" id="gold" data-rarity="gold"></div>
        <div class="plate" id="tone" --tone="gold" aria-label="seal"></div>
        <div class="plate" id="pressed" aria-pressed="true"></div>
        <div class="plate" id="released" aria-pressed="false"></div>
    </div>"#;
    let packed = pack_components(&[Component {
        name: "samples".into(),
        html_rel: "samples.html".into(),
        src: html.into(),
    }])
    .unwrap();
    let mut stage = Stage::new((320.0, 180.0)).unwrap();
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("ui", &packed.bytes).unwrap();
    let row = stage.instantiate("ui", "samples").unwrap();
    stage.append_child(root, row).unwrap();
    let widths = |stage: &mut Stage| {
        stage.tick_and_render();
        let scene = stage.scene.as_ref().unwrap();
        ["absent", "empty", "gold", "tone", "pressed", "released"].map(|name| {
            let child = scene.find_node_by_id_in_subtree(row, name).unwrap();
            scene.get(child).unwrap().layout_rect.w
        })
    };
    assert_eq!(widths(&mut stage), [30.; 6]);
    stage.add_class(row, "active").unwrap();
    assert_eq!(widths(&mut stage), [30., 50., 100., 100., 100., 80.]);
    stage.remove_class(row, "active").unwrap();
    assert_eq!(widths(&mut stage), [30.; 6]);
}
