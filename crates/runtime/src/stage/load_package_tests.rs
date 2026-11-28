use super::*;
use crate::asset::{PackageInput, TemplateNode};
use crate::scene::NodeKind;
use crate::style::resolved::ResolvedStyle;

fn make_test_pkg(_comp_name: &str) -> Vec<u8> {
    let nodes = [TemplateNode {
        kind: NodeKind::Container,
        style: ResolvedStyle::default(),
        parent_idx: None,
        classes: vec![],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        href: None,
        component_scope: false,
    }];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![(_comp_name, &nodes, &rules, &[])],
    };
    crate::asset::write_package(&input)
}

#[test]
fn load_package_into_pool_without_scene() {
    let mut s = Stage::new_for_test();
    let pkg_bytes = make_test_pkg("comp1");
    s.load_package("bag", &pkg_bytes).unwrap();
    assert!(s.host.borrow().packages.contains_key("bag"), "进资源池");
    assert!(s.scene.is_some(), "scene 不变（load 不建/不清 scene）");
    assert!(
        s.scene.as_ref().unwrap().roots.is_empty(),
        "scene roots 仍空（load 不建 scene）"
    );
}

#[test]
fn load_package_multi_pkg_coexist() {
    let mut s = Stage::new_for_test();
    s.load_package("bag", &make_test_pkg("c1")).unwrap();
    s.load_package("mail", &make_test_pkg("c2")).unwrap();
    assert_eq!(s.host.borrow().packages.len(), 2, "多包共存");
    assert!(s.host.borrow().packages.contains_key("bag"));
    assert!(s.host.borrow().packages.contains_key("mail"));
}

#[test]
fn load_package_replace_same_name() {
    let mut s = Stage::new_for_test();
    s.load_package("bag", &make_test_pkg("c1")).unwrap();
    assert_eq!(s.host.borrow().packages.len(), 1);
    s.load_package("bag", &make_test_pkg("c2")).unwrap();
    assert_eq!(s.host.borrow().packages.len(), 1, "同名替换（不堆积）");
    assert!(
        s.host.borrow().packages["bag"]
            .components
            .contains_key("c2"),
        "替换后是新包（含 c2）"
    );
}

#[test]
fn load_package_does_not_touch_scene() {
    let mut s = Stage::new_for_test();
    let root = s.create_root("div", "width:100px;height:100px").unwrap();
    let scene_root_count_before = s.scene.as_ref().unwrap().roots.len();
    assert_eq!(scene_root_count_before, 1);
    s.load_package("bag", &make_test_pkg("c1")).unwrap();
    let scene = s.scene.as_ref().unwrap();
    assert_eq!(scene.roots.len(), 1, "scene roots 不变");
    assert_eq!(scene.roots[0], root, "scene root NodeId 不变");
    assert_eq!(scene.nodes.len(), 1, "scene 节点数不变");
}
