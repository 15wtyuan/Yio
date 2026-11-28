use yio_compiler::build::{pack_components, pack_components_with_css, Component};
use yio_compiler::expand::ComponentRegistry;
use yio_core::{event::Signal, scene::NodeId, stage::Stage, tween::TweenProp};

fn mount(src: &str) -> (Stage, NodeId) {
    let package = pack_components_with_css(
        &[Component {
            name: "sample".into(),
            html_rel: "museum/sample.html".into(),
            src: src.into(),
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
    stage.load_package("ui", &package.bytes).unwrap();
    let page = stage.instantiate("ui", "sample").unwrap();
    stage.append_child(root, page).unwrap();
    stage.tick_and_render();
    (stage, page)
}

fn advance(stage: &mut Stage, seconds: f32) -> Vec<(NodeId, TweenProp)> {
    stage.advance_time(seconds);
    stage.tick_and_render();
    stage
        .last_events()
        .iter()
        .filter_map(|e| match e.signal {
            Signal::TweenComplete { property, .. } => Some((e.target, property)),
            _ => None,
        })
        .collect()
}
fn width(stage: &Stage, node: NodeId) -> f32 {
    stage
        .scene
        .as_ref()
        .unwrap()
        .get(node)
        .unwrap()
        .layout_rect
        .w
}

#[test]
fn museum_color_and_layout_reverse_at_the_current_value_and_end_in_order() {
    let (mut stage, page) = mount(include_str!("../../../examples/museum/ui/museum/A02.html"));
    let find = |id| {
        stage
            .scene
            .as_ref()
            .unwrap()
            .find_node_by_id_in_subtree(page, id)
            .unwrap()
    };
    let (sample, bar, chip) = (find("sample"), find("bar"), find("chip"));
    stage.add_class(sample, "variant").unwrap();
    assert!(advance(&mut stage, 0.0).is_empty());
    assert_eq!(width(&stage, bar), 64.0);
    assert_eq!(advance(&mut stage, 0.4), vec![(chip, TweenProp::Transform)]);
    assert_eq!(width(&stage, bar), 64.0);
    assert!(advance(&mut stage, 1.2).is_empty());
    assert_eq!(width(&stage, bar), 112.0);
    let color = stage
        .scene
        .as_ref()
        .unwrap()
        .anim
        .get(bar)
        .unwrap()
        .bg_color
        .unwrap();
    assert!((color[0] * 255.0 - 128.0).abs() < 0.01);
    stage.remove_class(sample, "variant").unwrap();
    assert!(advance(&mut stage, 0.0).is_empty());
    assert_eq!(width(&stage, bar), 112.0);
    assert_eq!(advance(&mut stage, 0.4), vec![(chip, TweenProp::Transform)]);
    assert!(advance(&mut stage, 0.6).is_empty());
    assert_eq!(width(&stage, bar), 88.0);
    let done = advance(&mut stage, 0.61);
    assert_eq!(
        done,
        vec![(bar, TweenProp::Width), (bar, TweenProp::BgColor)]
    );
    assert_eq!(width(&stage, bar), 64.0);
    assert!(advance(&mut stage, 2.0).is_empty());
}

#[test]
fn delayed_snap_negative_delay_and_removing_transition_use_the_current_frame() {
    let (mut stage, id) = mount(
        r#"<style>
       .card { width:60px; height:20px; transition:width 0s 1s; }
       .card.open { width:120px; }
       .card.early { transition:width 2s linear -1s; }
       .card.stop { transition:none; }
       </style><div class="card"></div>"#,
    );
    stage.add_class(id, "open").unwrap();
    advance(&mut stage, 0.0);
    advance(&mut stage, 0.5);
    assert_eq!(width(&stage, id), 60.0);
    assert_eq!(advance(&mut stage, 0.51), vec![(id, TweenProp::Width)]);
    assert_eq!(width(&stage, id), 120.0);
    stage.add_class(id, "early").unwrap();
    stage.remove_class(id, "open").unwrap();
    advance(&mut stage, 0.0);
    assert_eq!(width(&stage, id), 90.0);
    stage.add_class(id, "stop").unwrap();
    advance(&mut stage, 0.0);
    assert_eq!(width(&stage, id), 60.0);
    assert!(advance(&mut stage, 2.0).is_empty());
}

#[test]
fn an_unsupported_channel_in_a_list_rejects_the_package() {
    let result = pack_components(&[Component {
        name: "bad".into(),
        html_rel: "bad.html".into(),
        src: "<style>.card { transition:opacity 1s, margin 1s; }</style><div class=\"card\"></div>"
            .into(),
    }]);
    let failure = result.err().expect("package must fail");
    let report = format!("{failure:?}");
    assert!(
        report.contains("bad.html")
            && report.contains("margin")
            && report.contains("FenceTransitionUnsupportedProp"),
        "{report}"
    );
}
