use yio_compiler::build::{pack_components, Component};
use yio_core::{render::node::ChangeLevel, stage::Stage};

#[test]
fn group_effects_change_independently_of_the_child_meshes() {
    let source = r#"<style>
      .card { width:100px; height:60px; background-color:#e04040; filter:grayscale(0); transition:filter 2s linear; }
      .card.disabled { filter:grayscale(100%); } .card.faded {opacity:50%;}
      .stack {width:60px; height:30px; opacity:.5; background-color:#ff0000;}
      .ink {width:40px; height:30px; background-color:#4080c0;}
      </style><div class="card"><div class="stack" id="stack"><div class="ink" id="ink"></div></div></div>"#;
    let package = pack_components(&[Component {
        name: "card".into(),
        html_rel: "card.html".into(),
        src: source.into(),
    }])
    .unwrap();
    let mut stage = Stage::new((160.0, 100.0)).unwrap();
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("cards", &package.bytes).unwrap();
    let card = stage.instantiate("cards", "card").unwrap();
    stage.append_child(root, card).unwrap();
    let frame = stage.tick_and_render();
    let scene = stage.scene.as_ref().unwrap();
    let stack = scene.find_node_by_id_in_subtree(card, "stack").unwrap();
    let ink = scene.find_node_by_id_in_subtree(card, "ink").unwrap();
    assert_eq!(frame.composite.owners[&ink.0], stack.0);
    let inner = frame
        .composite
        .groups
        .iter()
        .find(|g| g.id == stack.0)
        .unwrap();
    assert_eq!(inner.parent, Some(card.0));
    assert_eq!(inner.opacity, 0.5);
    stage.add_class(card, "disabled").unwrap();
    stage.add_class(card, "faded").unwrap();
    stage.tick_and_render();
    stage.advance_time(1.0);
    let mid = stage.tick_and_render();
    let group = mid
        .composite
        .groups
        .iter()
        .find(|g| g.id == card.0)
        .unwrap();
    assert_eq!(group.opacity, 0.5);
    assert!((group.matrices[0][0] - 0.6063).abs() < 0.00001);
    assert!(mid
        .nodes
        .iter()
        .filter(|n| mid.composite.owners.contains_key(&n.node_id))
        .all(|n| n.change_level == ChangeLevel::Skip));
    stage.remove_class(card, "disabled").unwrap();
    stage.tick_and_render();
    stage.advance_time(1.0);
    let restored = stage.tick_and_render();
    assert_eq!(
        restored
            .composite
            .groups
            .iter()
            .find(|g| g.id == card.0)
            .unwrap()
            .matrices[0],
        yio_core::style::color_filter::IDENTITY
    );
}
