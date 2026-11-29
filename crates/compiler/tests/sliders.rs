use yio_compiler::build::{pack_components, Component};
use yio_core::scene::{control, node::ControlState};
use yio_core::stage::Stage;

#[test]
fn existing_slider_package_without_control_init_recovers_its_authored_range() {
    use yio_core::asset::{write_package, PackageInput, TemplateNode};
    let nodes = [TemplateNode {
        kind: yio_core::scene::NodeKind::Slider,
        attrs: vec![
            ("aria-valuemin".into(), "5".into()),
            ("data-step".into(), "0.25".into()),
        ],
        ..Default::default()
    }];
    let rules = Default::default();
    let bytes = write_package(&PackageInput {
        components: vec![("old", &nodes, &rules, &[])],
    });
    let mut stage = Stage::new((200.0, 80.0)).unwrap();
    stage.create_root("div", "").unwrap();
    stage.load_package("ui", &bytes).unwrap();
    let id = stage.instantiate("ui", "old").unwrap();
    assert!(matches!(
        stage.scene.as_ref().unwrap().controls.get(id),
        Some(ControlState::Slider {
            value: 5.0,
            min: 5.0,
            max: 100.0,
            step: 0.25,
            ..
        })
    ));
}

#[test]
fn slider_without_value_tracks_click_and_drag_with_default_or_continuous_step() {
    for (attrs, expected) in [("", [34.0, 51.0]), ("data-step='0'", [33.5, 50.5])] {
        let source = format!(
            "<style>[role=slider]{{position:relative;width:200px;height:20px}}
            [data-slot=thumb]{{position:absolute;width:8px;height:10px}}</style>
            <div><div role='slider' id='track' {attrs}><div data-slot='thumb'></div></div></div>"
        );
        let packed = pack_components(&[Component {
            name: "slider".into(),
            html_rel: "slider.html".into(),
            src: source,
        }])
        .unwrap();
        let mut stage = Stage::new((320.0, 180.0)).unwrap();
        let root = stage.create_root("div", "").unwrap();
        stage.load_package("ui", &packed.bytes).unwrap();
        let page = stage.instantiate("ui", "slider").unwrap();
        stage.append_child(root, page).unwrap();
        stage.tick_and_render();
        let scene = stage.scene.as_mut().unwrap();
        let track = scene.find_node_by_id_in_subtree(page, "track").unwrap();
        let read = |scene: &yio_core::scene::Scene| match scene.controls.get(track) {
            Some(ControlState::Slider { value, .. }) => *value,
            _ => panic!("missing slider control state"),
        };
        assert_eq!(read(scene), 0.0);
        control::on_pointer_down(scene, track, [67.0, 5.0]);
        assert_eq!(read(scene), expected[0]);
        control::on_pointer_move(scene, track, [101.0, 5.0], true);
        assert_eq!(read(scene), expected[1]);
    }
}
