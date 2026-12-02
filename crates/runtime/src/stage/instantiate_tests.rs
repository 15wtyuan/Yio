use super::*;
use crate::asset::{PackageInput, TemplateNode};
use crate::scene::node::{NodeFlags, NodeId};
use crate::scene::NodeKind;
use crate::style::dynamic::rematch_pseudo_classes;
use crate::style::dynamic::{
    Combinator, Compound, Declaration, DynamicRule, ParsedSelector, Specificity,
};
use crate::style::resolved::ResolvedStyle;
use taffy::style::FlexDirection;

fn make_test_pkg_with_subtree() -> Vec<u8> {
    let mut root_style = ResolvedStyle::default();
    crate::scene::dynamic::apply_css(&mut root_style, "width:100px;height:100px");
    let nodes = [
        TemplateNode {
            kind: NodeKind::Container,
            style: root_style,
            parent_idx: None,
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::Container,
            style: ResolvedStyle::default(),
            parent_idx: Some(0),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
    ];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("comp1", &nodes, &rules, &[])],
    };
    crate::asset::write_package(&input)
}

fn make_control_pkg(kind: NodeKind, control_init: crate::asset::ControlInit) -> Vec<u8> {
    let nodes = [TemplateNode {
        kind,
        style: ResolvedStyle::default(),
        parent_idx: None,
        classes: vec![],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        href: None,
        control_init: Some(control_init),
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    }];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    crate::asset::write_package(&input)
}

#[test]
fn instantiate_focusable_control_gets_default_tabindex_zero() {
    let pkg = make_control_pkg(
        NodeKind::NumberField,
        crate::asset::ControlInit::NumberField {
            edit: crate::asset::EditInit {
                value: "42".into(),
                placeholder: String::new(),
                max_length: None,
                readonly: false,
            },
            min: 0.0,
            max: 100.0,
            step: 1.0,
        },
    );
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &pkg).unwrap();
    let id = s.instantiate("bag", "c").unwrap();
    let scene = s.scene.as_ref().unwrap();
    let n = scene.get(id).expect("node");
    assert_eq!(
        n.interaction.tabindex,
        Some(0),
        "NumberField 无显式 tabindex → 默认 Some(0)（可聚焦）"
    );
}

#[test]
fn instantiate_explicit_tabindex_minus_one_is_respected() {
    let nodes = [TemplateNode {
        kind: NodeKind::NumberField,
        style: ResolvedStyle::default(),
        parent_idx: None,
        classes: vec![],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: Some(-1),
        content: None,
        src: None,
        href: None,
        control_init: Some(crate::asset::ControlInit::NumberField {
            edit: crate::asset::EditInit {
                value: "42".into(),
                placeholder: String::new(),
                max_length: None,
                readonly: false,
            },
            min: 0.0,
            max: 100.0,
            step: 1.0,
        }),
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    }];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = crate::asset::write_package(&input);
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &pkg).unwrap();
    let id = s.instantiate("bag", "c").unwrap();
    let scene = s.scene.as_ref().unwrap();
    let n = scene.get(id).expect("node");
    assert_eq!(
        n.interaction.tabindex,
        Some(-1),
        "显式 tabindex=-1 不被默认覆盖"
    );
}

#[test]
fn instantiate_non_focusable_progress_stays_no_tabindex() {
    let pkg = make_control_pkg(
        NodeKind::ProgressBar,
        crate::asset::ControlInit::Progress {
            value: 0.0,
            min: 0.0,
            max: 100.0,
            indeterminate: false,
        },
    );
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &pkg).unwrap();
    let id = s.instantiate("bag", "c").unwrap();
    let scene = s.scene.as_ref().unwrap();
    let n = scene.get(id).expect("node");
    assert_eq!(
        n.interaction.tabindex, None,
        "ProgressBar 只读 → 不补默认 tabindex"
    );
}

#[test]
fn instantiate_clones_subtree_returns_orphan_root() {
    let mut s = Stage::new_for_test();
    s.create_root("div", "width:100px;height:100px").unwrap();
    s.load_package("bag", &make_test_pkg_with_subtree())
        .unwrap();
    let root = s.instantiate("bag", "comp1").unwrap();
    let scene = s.scene.as_ref().unwrap();
    assert!(scene.get(root).unwrap().parent.is_none(), "孤立根");
    assert_eq!(scene.get(root).unwrap().children.len(), 1, "root 有 1 子");
    let child = scene.get(root).unwrap().children[0];
    assert_eq!(
        scene.get(child).unwrap().parent,
        Some(root),
        "child.parent=root"
    );
    assert_eq!(scene.nodes.len(), 3, "scene 多了组件的 2 节点");
}

#[test]
fn malformed_component_cannot_leave_nodes_or_rules_in_an_existing_scene() {
    let mut stage = Stage::new_for_test();
    let document = stage.create_root("div", "").unwrap();
    stage
        .load_package("bag", &make_test_pkg_with_subtree())
        .unwrap();
    let nodes = [TemplateNode::default(), TemplateNode::default()];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let invalid = PackageInput {
        components: vec![("two-roots", &nodes, &rules, &[])],
    };
    stage
        .load_package("invalid", &crate::asset::write_package(&invalid))
        .unwrap();
    assert!(stage.instantiate("invalid", "two-roots").is_err());
    let scene = stage.scene.as_ref().unwrap();
    assert_eq!(scene.nodes.len(), 1);
    assert_eq!(scene.roots, [document]);
    assert!(scene.dynamic_rules.entries.is_empty());
    let good = stage.instantiate("bag", "comp1").unwrap();
    stage.append_child(document, good).unwrap();
    assert_eq!(stage.get_child_count(good), Some(1));
}

#[test]
fn cloned_links_keep_their_target_and_keyboard_access_without_live_focus() {
    let nodes = [
        TemplateNode::default(),
        TemplateNode {
            kind: NodeKind::Link,
            parent_idx: Some(0),
            href: Some("inventory/details".into()),
            tabindex: Some(3),
            draggable: true,
            ..TemplateNode::default()
        },
    ];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let package = PackageInput {
        components: vec![("row", &nodes, &rules, &[])],
    };
    let mut stage = Stage::new_for_test();
    stage.create_root("div", "").unwrap();
    stage
        .load_package("bag", &crate::asset::write_package(&package))
        .unwrap();
    let row = stage.instantiate("bag", "row").unwrap();
    let link = stage.get_children(row).unwrap()[0];
    stage.request_focus(link);
    let copy = stage.clone_subtree(row).unwrap();
    let new_link = stage.get_children(copy).unwrap()[0];
    let scene = stage.scene.as_ref().unwrap();
    assert_eq!(scene.link_hrefs[&new_link], "inventory/details");
    let interaction = &scene.get(new_link).unwrap().interaction;
    assert_eq!(interaction.tabindex, Some(3));
    assert!(interaction.draggable);
    assert!(!interaction.flags.contains(NodeFlags::FOCUSED));
}

#[test]
fn deep_subtrees_clone_and_disconnect_in_child_first_order() {
    let mut stage = Stage::new_for_test();
    let root = stage.create_root("div", "").unwrap();
    let mut leaf = root;
    for _ in 0..1024 {
        let next = stage.create_node("div", "").unwrap();
        stage.append_child(leaf, next).unwrap();
        leaf = next;
    }
    let copy = stage.clone_subtree(root).unwrap();
    stage.remove_node(root);
    let retired = stage.drain_removed_nodes();
    assert_eq!(retired.first(), Some(&leaf));
    assert_eq!(retired.last(), Some(&root));
    assert_eq!(retired.len(), 1025);
    assert_eq!(stage.get_child_count(copy), Some(1));
    stage.remove_node(copy);
    assert!(stage.scene.as_ref().unwrap().nodes.is_empty());
}

#[test]
fn instantiate_multi_instance_independent() {
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &make_test_pkg_with_subtree())
        .unwrap();
    let i1 = s.instantiate("bag", "comp1").unwrap();
    let i2 = s.instantiate("bag", "comp1").unwrap();
    assert_ne!(i1, i2, "两实例不同 NodeId");
    let scene = s.scene.as_ref().unwrap();
    assert!(scene.get(i1).unwrap().parent.is_none(), "i1 孤立");
    assert!(scene.get(i2).unwrap().parent.is_none(), "i2 孤立");
    let c1 = scene.get(i1).unwrap().children[0];
    let c2 = scene.get(i2).unwrap().children[0];
    assert_ne!(c1, c2, "两实例的 child 不同");
    assert_eq!(scene.get(c1).unwrap().parent, Some(i1), "c1.parent=i1");
    assert_eq!(scene.get(c2).unwrap().parent, Some(i2), "c2.parent=i2");
}

#[test]
fn instantiate_missing_pkg_or_comp_errors() {
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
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
        href: None,
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    }];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("c1", &nodes, &rules, &[])],
    };
    s.load_package("bag", &crate::asset::write_package(&input))
        .unwrap();
    assert!(s.instantiate("nope", "c1").is_err(), "包不存在");
    assert!(s.instantiate("bag", "nope").is_err(), "组件不存在");
}

#[test]
fn instantiate_corrupt_parent_idx_returns_err_not_panic() {
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    let nodes = [
        TemplateNode {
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
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::Container,
            style: ResolvedStyle::default(),
            parent_idx: Some(2),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
    ];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("c1", &nodes, &rules, &[])],
    };
    s.load_package("bag", &crate::asset::write_package(&input))
        .unwrap();
    let result = s.instantiate("bag", "c1");
    assert!(
        result.is_err(),
        "corrupt parent_idx（前向引用）应返 Err 不能 panic，实际: {result:?}"
    );
}

#[test]
fn instantiate_without_scene_errors() {
    let mut s = Stage::new((200.0, 200.0)).unwrap();
    s.register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
        .unwrap();
    s.load_package("bag", &make_test_pkg_with_subtree())
        .unwrap();
    assert!(s.instantiate("bag", "comp1").is_err(), "无 scene → Err");
}

fn single_selector(raw: &str) -> ParsedSelector {
    let mut c = Compound {
        tag: None,
        classes: Vec::new(),
        id: None,
        combinator: Combinator::Descendant,
        pseudo_hover: false,
        pseudo_active: false,
        pseudo_disabled: false,
        pseudo_focus: false,
        pseudo_nth_child: None,
        attrs: Vec::new(),
        part: None,
    };
    let mut rest = raw;
    if let Some(end) = rest.find(['.', '#']) {
        if end > 0 {
            c.tag = Some(rest[..end].to_string());
            rest = &rest[end..];
        }
    } else if !rest.is_empty() && rest.chars().next().unwrap().is_alphabetic() {
        c.tag = Some(rest.to_string());
        rest = "";
    }
    while !rest.is_empty() {
        if rest.starts_with('.') {
            let r = &rest[1..];
            let end = r
                .find(|ch: char| !ch.is_alphanumeric() && ch != '-' && ch != '_')
                .unwrap_or(r.len());
            c.classes.push(r[..end].to_string());
            rest = &r[end..];
        } else {
            rest = &rest[1..];
        }
    }
    let id_count = c.id.is_some() as u32;
    let class_count = c.classes.len() as u32;
    let tag_count = c.tag.is_some() as u32;
    ParsedSelector {
        raw: raw.to_string(),
        compound: vec![c],
        specificity: Specificity(id_count, class_count, tag_count),
    }
}

fn class_rule(class: &str, prop: &str, val: &str) -> DynamicRule {
    DynamicRule {
        selector: single_selector(&format!(".{class}")),
        declarations: vec![Declaration {
            prop: prop.to_string(),
            value: val.to_string(),
        }],
    }
}

#[test]
fn page_root_fits_viewport_until_author_styles_override_it() {
    let nodes = [TemplateNode {
        kind: NodeKind::Container,
        ..Default::default()
    }];
    let rules = crate::style::dynamic::DynamicRuleTable {
        rules: vec![
            class_rule("panel", "width", "120px"),
            class_rule("panel", "box-sizing", "content-box"),
        ],
    };
    let bytes = crate::asset::write_package(&PackageInput {
        components: vec![("page", &nodes, &rules, &[])],
    });
    let mut stage = Stage::new_for_test();
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("ui", &bytes).unwrap();
    let page = stage.instantiate_page("ui", "page").unwrap();
    stage.append_child(root, page).unwrap();
    stage.tick_and_render();
    let style = &stage
        .scene
        .as_ref()
        .unwrap()
        .get(page)
        .unwrap()
        .style
        .taffy_style;
    assert_eq!(style.size.width, taffy::Dimension::percent(1.0));
    assert_eq!(style.size.height, taffy::Dimension::percent(1.0));
    assert_eq!(style.box_sizing, taffy::BoxSizing::BorderBox);

    stage.add_class(page, "panel").unwrap();
    stage.set_inline_override(page, "height:37px").unwrap();
    stage.tick_and_render();
    let style = &stage
        .scene
        .as_ref()
        .unwrap()
        .get(page)
        .unwrap()
        .style
        .taffy_style;
    assert_eq!(style.size.width, taffy::Dimension::length(120.0));
    assert_eq!(style.size.height, taffy::Dimension::length(37.0));
    assert_eq!(style.box_sizing, taffy::BoxSizing::ContentBox);
}

fn pkg_with_root_rule(pkg_name: &str, flex_dir_val: &str) -> (String, Vec<u8>) {
    let mut root_style = ResolvedStyle::default();
    crate::scene::dynamic::apply_css(&mut root_style, "display:flex");
    let nodes = [TemplateNode {
        kind: NodeKind::Container,
        style: root_style,
        parent_idx: None,
        classes: vec!["root".to_string()],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        href: None,
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    }];
    let rules = crate::style::dynamic::DynamicRuleTable {
        rules: vec![class_rule("root", "flex-direction", flex_dir_val)],
    };
    let input = PackageInput {
        components: vec![(pkg_name, &nodes, &rules, &[])],
    };
    (pkg_name.to_string(), crate::asset::write_package(&input))
}

#[test]
fn dynamic_rules_scoped_switch_page_no_leak() {
    let (_, home_pkg) = pkg_with_root_rule("home", "column");
    let (_, settings_pkg) = pkg_with_root_rule("settings", "row");
    let mut s = Stage::new((400.0, 400.0)).unwrap();
    s.register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
        .unwrap();
    s.load_package("home", &home_pkg).unwrap();
    s.load_package("settings", &settings_pkg).unwrap();
    let doc = s.create_root("div", "").unwrap();

    let home = s.instantiate("home", "home").unwrap();
    crate::scene::dynamic::append_child(s.scene.as_mut().unwrap(), doc, home).unwrap();
    s.tick_and_render();
    assert_eq!(
        s.scene
            .as_ref()
            .unwrap()
            .get(home)
            .unwrap()
            .style
            .taffy_style
            .flex_direction,
        FlexDirection::Column,
        "home .root 应是 column"
    );

    s.remove_node(home);
    let settings = s.instantiate("settings", "settings").unwrap();
    crate::scene::dynamic::append_child(s.scene.as_mut().unwrap(), doc, settings).unwrap();
    s.tick_and_render();

    assert_eq!(
        s.scene
            .as_ref()
            .unwrap()
            .get(settings)
            .unwrap()
            .style
            .taffy_style
            .flex_direction,
        FlexDirection::Row,
        "settings .root 应是 row（home 的 column 规则不应跨页泄漏）"
    );
}

#[test]
fn dynamic_rules_descendant_selector_not_cross_scope() {
    let mut outer_style = ResolvedStyle::default();
    crate::scene::dynamic::apply_css(&mut outer_style, "display:flex");
    let outer_nodes = [
        TemplateNode {
            kind: NodeKind::Container,
            style: outer_style.clone(),
            parent_idx: None,
            classes: vec!["outer".to_string()],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::Container,
            style: ResolvedStyle::default(),
            parent_idx: Some(0),
            classes: vec!["leaf".to_string()],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
    ];
    let outer_rules = crate::style::dynamic::DynamicRuleTable {
        rules: vec![DynamicRule {
            selector: ParsedSelector {
                raw: ".outer .leaf".to_string(),
                compound: vec![
                    {
                        let mut c = single_selector(".outer").compound.remove(0);
                        c.combinator = Combinator::Descendant;
                        c
                    },
                    single_selector(".leaf").compound.remove(0),
                ],
                specificity: Specificity(2, 0, 0),
            },
            declarations: vec![Declaration {
                prop: "background-color".to_string(),
                value: "#ff0000".to_string(),
            }],
        }],
    };
    let inner_nodes = [TemplateNode {
        kind: NodeKind::Container,
        style: ResolvedStyle::default(),
        parent_idx: None,
        classes: vec!["leaf".to_string()],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        href: None,
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    }];
    let inner_rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![
            ("outer", &outer_nodes, &outer_rules, &[]),
            ("inner", &inner_nodes, &inner_rules, &[]),
        ],
    };
    let pkg = crate::asset::write_package(&input);

    let mut s = Stage::new((400.0, 400.0)).unwrap();
    s.register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
        .unwrap();
    s.load_package("p", &pkg).unwrap();
    let doc = s.create_root("div", "").unwrap();

    let outer = s.instantiate("p", "outer").unwrap();
    crate::scene::dynamic::append_child(s.scene.as_mut().unwrap(), doc, outer).unwrap();
    let inner = s.instantiate("p", "inner").unwrap();
    let outer_leaf = s.scene.as_ref().unwrap().get(outer).unwrap().children[0];
    crate::scene::dynamic::append_child(s.scene.as_mut().unwrap(), outer_leaf, inner).unwrap();
    s.tick_and_render();

    assert_eq!(
        s.scene
            .as_ref()
            .unwrap()
            .get(outer_leaf)
            .unwrap()
            .style
            .background_color,
        Some([1.0, 0.0, 0.0, 1.0]),
        "父的 .leaf 在父作用域内 → 命中后代规则（红）"
    );
    assert_eq!(
        s.scene
            .as_ref()
            .unwrap()
            .get(inner)
            .unwrap()
            .style
            .background_color,
        None,
        "子组件的 .leaf 被作用域边界挡住 → 不命中父的后代规则（无背景）"
    );
}

#[test]
fn instantiate_reparents_dropdown_options_into_listbox() {
    use crate::asset::ControlInit;
    use crate::scene::control::{find_child_by_role_recursive, ROLE_LISTBOX};
    let nodes = [
        TemplateNode {
            kind: NodeKind::Dropdown,
            style: ResolvedStyle::default(),
            parent_idx: None,
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: Some(ControlInit::Dropdown {
                selected_index: 0,
                option_values: Vec::new(),
            }),
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::Container,
            style: ResolvedStyle::default(),
            parent_idx: Some(0),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: Some("listbox".to_string()),
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::OptionItem,
            style: ResolvedStyle::default(),
            parent_idx: Some(1),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::TextNode,
            style: ResolvedStyle::default(),
            parent_idx: Some(2),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: Some("A".to_string()),
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::OptionItem,
            style: ResolvedStyle::default(),
            parent_idx: Some(1),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::TextNode,
            style: ResolvedStyle::default(),
            parent_idx: Some(4),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: Some("B".to_string()),
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::OptionItem,
            style: ResolvedStyle::default(),
            parent_idx: Some(1),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::TextNode,
            style: ResolvedStyle::default(),
            parent_idx: Some(6),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: Some("C".to_string()),
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
    ];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let pkg = crate::asset::write_package(&PackageInput {
        components: vec![("dropdown", &nodes, &rules, &[])],
    });
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &pkg).unwrap();
    let sel = s.instantiate("bag", "dropdown").unwrap();
    let scene = s.scene.as_ref().unwrap();
    let direct_opts: Vec<_> = scene
        .get(sel)
        .unwrap()
        .children
        .iter()
        .copied()
        .filter(|&c| scene.get(c).is_some_and(|n| n.kind == NodeKind::OptionItem))
        .collect();
    assert!(
        direct_opts.is_empty(),
        "instantiate 后 combobox 无 OptionItem 直接子（全在 listbox 内）"
    );
    let popup = find_child_by_role_recursive(scene, sel, ROLE_LISTBOX).expect("listbox present");
    let popup_opts: Vec<_> = scene
        .get(popup)
        .unwrap()
        .children
        .iter()
        .copied()
        .filter(|&c| scene.get(c).is_some_and(|n| n.kind == NodeKind::OptionItem))
        .collect();
    assert_eq!(popup_opts.len(), 3, "listbox 含 3 个 option");
    assert_eq!(
        crate::scene::control::nth_option_text(scene, sel, 0).as_deref(),
        Some("A"),
        "第 0 个 option 文本 = A"
    );
    assert_eq!(
        crate::scene::control::nth_option_text(scene, sel, 1).as_deref(),
        Some("B"),
        "第 1 个 option 文本 = B"
    );
    assert_eq!(
        crate::scene::control::nth_option_text(scene, sel, 2).as_deref(),
        Some("C"),
        "第 2 个 option 文本 = C"
    );
    for &o in &popup_opts {
        assert_eq!(scene.get(o).unwrap().parent, Some(popup));
    }
}

fn make_test_pkg_with_roles() -> Vec<u8> {
    let nodes = [
        TemplateNode {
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
            href: None,
            control_init: None,
            role: Some("slider".into()),
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::Container,
            style: ResolvedStyle::default(),
            parent_idx: Some(0),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: Some("thumb".into()),
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
    ];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("comp", &nodes, &rules, &[])],
    };
    crate::asset::write_package(&input)
}

#[test]
fn instantiate_fills_roles_side_table_from_template() {
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &make_test_pkg_with_roles()).unwrap();
    let root = s.instantiate("bag", "comp").unwrap();
    let scene = s.scene.as_ref().unwrap();
    let thumb = scene.get(root).unwrap().children[0];
    assert_eq!(scene.roles.role_of(root), Some("slider"));
    assert!(
        scene.roles.slot_of(root, "thumb").is_none(),
        "root has no data-slot"
    );
    assert!(scene.roles.role_of(thumb).is_none(), "thumb has no role");
    assert!(
        scene.roles.slot_of(thumb, "thumb").is_some(),
        "thumb 的 data-slot=thumb 映射成 slots[\"thumb\"]"
    );
}

#[test]
fn remove_node_clears_roles_side_table() {
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &make_test_pkg_with_roles()).unwrap();
    let root = s.instantiate("bag", "comp").unwrap();
    let scene = s.scene.as_ref().unwrap();
    let thumb = scene.get(root).unwrap().children[0];
    assert!(scene.roles.get(root).is_some(), "root role 在表");
    assert!(scene.roles.get(thumb).is_some(), "thumb slot 在表");
    s.remove_node(root);
    let scene = s.scene.as_ref().unwrap();
    assert!(scene.roles.get(root).is_none(), "删后 root role 清了");
    assert!(scene.roles.get(thumb).is_none(), "删后 thumb slot 清了");
}

#[test]
fn instantiate_tablist_control_init_maps_to_state() {
    use crate::scene::node::ControlState;
    let pkg = make_control_pkg(
        NodeKind::TabList,
        crate::asset::ControlInit::TabList {
            selected_index: 2,
            manual: false,
        },
    );
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &pkg).unwrap();
    let id = s.instantiate("bag", "c").unwrap();
    let scene = s.scene.as_ref().unwrap();
    assert!(
        matches!(
            scene.controls.get(id),
            Some(ControlState::TabList {
                selected_index: 2,
                ..
            })
        ),
        "ControlInit::TabList{{selected_index:2}} → ControlState::TabList{{selected_index:2}}"
    );
}

#[test]
fn instantiate_copies_aria_controls_into_role_info() {
    let nodes = [TemplateNode {
        kind: NodeKind::TabList,
        style: ResolvedStyle::default(),
        parent_idx: None,
        classes: vec![],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        href: None,
        control_init: Some(crate::asset::ControlInit::TabList {
            selected_index: 0,
            manual: false,
        }),
        role: Some("tablist".to_string()),
        data_slot: None,
        attrs: vec![("aria-controls".to_string(), "panel-1".to_string())],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    }];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = crate::asset::write_package(&input);
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &pkg).unwrap();
    let id = s.instantiate("bag", "c").unwrap();
    let scene = s.scene.as_ref().unwrap();
    let info = scene.roles.get(id).expect("role=tablist → RoleInfo 入表");
    assert_eq!(
        info.attr("aria-controls"),
        Some("panel-1"),
        "instantiate 拷 TemplateNode.attrs 进 RoleInfo.attrs 仓"
    );
}

#[test]
fn attr_idrefs_resolves_labelledby_targets() {
    fn plain_container() -> TemplateNode {
        TemplateNode {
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
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        }
    }
    let label_a = TemplateNode {
        kind: NodeKind::Container,
        id_attr: Some("label-a".to_string()),
        content: Some("分类".to_string()),
        parent_idx: Some(0),
        ..plain_container()
    };
    let label_b = TemplateNode {
        kind: NodeKind::Container,
        id_attr: Some("label-b".to_string()),
        content: Some("背包".to_string()),
        parent_idx: Some(0),
        ..plain_container()
    };
    let owner = TemplateNode {
        kind: NodeKind::Container,
        role: Some("tree".to_string()),
        attrs: vec![("aria-labelledby".to_string(), "label-a label-b".to_string())],
        ..plain_container()
    };
    let nodes = [owner, label_a, label_b];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = crate::asset::write_package(&input);
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &pkg).unwrap();
    let root = s.instantiate("bag", "c").unwrap();
    let scene = s.scene.as_ref().unwrap();
    let resolved = scene.attr_idrefs(root, "aria-labelledby");
    let resolved_ids: Vec<&str> = resolved
        .iter()
        .filter_map(|&nid| scene.get(nid).and_then(|n| n.id_attr.as_deref()))
        .collect();
    assert_eq!(
        resolved_ids,
        vec!["label-a", "label-b"],
        "labelledby IDREF 列表按序解析到目标节点"
    );
    assert!(scene.attr_idrefs(resolved[1], "aria-labelledby").is_empty());
}

fn component_scope_pkg(page_rules: &[DynamicRule], scope_rules: &[DynamicRule]) -> Vec<u8> {
    let root_node = TemplateNode {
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
        href: None,
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    };
    let host = TemplateNode {
        kind: NodeKind::CustomElement,
        style: ResolvedStyle::default(),
        parent_idx: Some(0),
        classes: vec!["card-host".to_string()],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        href: None,
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: Some("game-item-card".to_string()),
        component_scope: true,
    };
    let inner = TemplateNode {
        kind: NodeKind::Container,
        style: ResolvedStyle::default(),
        parent_idx: Some(1),
        classes: vec!["gic-body".to_string()],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        href: None,
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    };
    let nodes = [root_node, host, inner];
    let page_table = crate::style::dynamic::DynamicRuleTable {
        rules: page_rules.to_vec(),
    };
    let scope_table = crate::style::dynamic::DynamicRuleTable {
        rules: scope_rules.to_vec(),
    };
    let input = PackageInput {
        components: vec![("page", &nodes, &page_table, &[])],
    };
    let scopes = [crate::asset::ComponentScopeInput {
        component: "page",
        anchor_idx: 1,
        rules: &scope_table,
    }];
    crate::asset::write_package_with_scopes(&input, &scopes)
}

fn component_scope_stage4(
    page_rules: &[DynamicRule],
    scope_rules: &[DynamicRule],
) -> (Stage, NodeId, NodeId, NodeId) {
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    let pkg = component_scope_pkg(page_rules, scope_rules);
    s.load_package("bag", &pkg).unwrap();
    let root = s.instantiate("bag", "page").unwrap();
    let host = s.scene.as_ref().unwrap().get(root).unwrap().children[0];
    let inner = s.scene.as_ref().unwrap().get(host).unwrap().children[0];
    (s, root, host, inner)
}

#[test]
fn instantiate_marks_component_host_scope_flags() {
    let (s, root, host, _) = component_scope_stage4(&[], &[]);
    let flags = s
        .scene
        .as_ref()
        .unwrap()
        .get(host)
        .unwrap()
        .interaction
        .flags;
    assert!(flags.contains(NodeFlags::SCOPE_ROOT));
    assert!(flags.contains(NodeFlags::LOOKUP_SCOPE));
    assert!(flags.contains(NodeFlags::HOST_IN_PARENT_SCOPE));
    let rf = s
        .scene
        .as_ref()
        .unwrap()
        .get(root)
        .unwrap()
        .interaction
        .flags;
    assert!(rf.contains(NodeFlags::SCOPE_ROOT));
    assert!(!rf.contains(NodeFlags::HOST_IN_PARENT_SCOPE));
}

#[test]
fn instantiate_copies_custom_tag() {
    let (s, _root, host, inner) = component_scope_stage4(&[], &[]);
    let scene = s.scene.as_ref().unwrap();
    assert_eq!(
        scene.get(host).unwrap().custom_tag.as_deref(),
        Some("game-item-card")
    );
    assert!(scene.get(inner).unwrap().custom_tag.is_none());
}

#[test]
fn component_scope_rules_anchor_to_host() {
    let (s, root, host, _) = component_scope_stage4(
        &[class_rule("card-host", "background-color", "#00ff00")],
        &[class_rule("gic-body", "background-color", "#0000ff")],
    );
    let entries = &s.scene.as_ref().unwrap().dynamic_rules.entries;
    let page_anchored = entries.iter().filter(|e| e.scope_root == root).count();
    let host_anchored = entries.iter().filter(|e| e.scope_root == host).count();
    assert_eq!(page_anchored, 1, "page rule wraps scope_root=instance root");
    assert_eq!(host_anchored, 1, "scope rule anchors scope_root=host");
}

#[test]
fn page_rules_style_host_but_scope_rules_do_not() {
    let (mut s, _root, host, _) = component_scope_stage4(
        &[class_rule("card-host", "background-color", "#00ff00")],
        &[class_rule("card-host", "background-color", "#0000ff")],
    );
    rematch_pseudo_classes(s.scene.as_mut().unwrap(), s.root_size, s.safe_insets);
    let bg = s
        .scene
        .as_ref()
        .unwrap()
        .get(host)
        .unwrap()
        .style
        .background_color;
    assert_eq!(
        bg,
        Some([0.0, 1.0, 0.0, 1.0]),
        "host styled by PAGE rule (green), not scope rule (blue)"
    );
}

#[test]
fn scope_rules_style_internals_page_rules_isolated() {
    let (mut s, _root, _host, inner) = component_scope_stage4(
        &[],
        &[class_rule("gic-body", "background-color", "#0000ff")],
    );
    rematch_pseudo_classes(s.scene.as_mut().unwrap(), s.root_size, s.safe_insets);
    let bg = s
        .scene
        .as_ref()
        .unwrap()
        .get(inner)
        .unwrap()
        .style
        .background_color;
    assert_eq!(
        bg,
        Some([0.0, 0.0, 1.0, 1.0]),
        "anchored rule styles internals"
    );

    let (mut s2, _r2, _h2, inner2) = component_scope_stage4(
        &[class_rule("gic-body", "background-color", "#ff0000")],
        &[],
    );
    rematch_pseudo_classes(s2.scene.as_mut().unwrap(), s2.root_size, s2.safe_insets);
    let bg2 = s2
        .scene
        .as_ref()
        .unwrap()
        .get(inner2)
        .unwrap()
        .style
        .background_color;
    assert_eq!(bg2, None, "page rule must NOT pierce component boundary");
}

#[test]
fn clone_subtree_preserves_component_scope() {
    let (mut s, root, host_orig, _) = component_scope_stage4(
        &[],
        &[class_rule("gic-body", "background-color", "#0000ff")],
    );
    let clone_root = s.clone_subtree(root).unwrap();
    let host_clone = s.scene.as_ref().unwrap().get(clone_root).unwrap().children[0];
    assert_ne!(host_orig, host_clone, "clone host is a distinct node");
    let flags = s
        .scene
        .as_ref()
        .unwrap()
        .get(host_clone)
        .unwrap()
        .interaction
        .flags;
    assert!(flags.contains(NodeFlags::SCOPE_ROOT));
    assert!(flags.contains(NodeFlags::HOST_IN_PARENT_SCOPE));
    assert_eq!(
        s.scene
            .as_ref()
            .unwrap()
            .get(host_clone)
            .unwrap()
            .custom_tag
            .as_deref(),
        Some("game-item-card")
    );
    let entries = &s.scene.as_ref().unwrap().dynamic_rules.entries;
    assert!(
        entries.iter().any(|e| e.scope_root == host_clone),
        "scoped rules re-anchored to clone host"
    );
    assert!(
        entries.iter().any(|e| e.scope_root == host_orig),
        "original anchored rules kept"
    );
}

#[test]
fn lookup_boundary_l3_component_scope() {
    let page_rules: Vec<DynamicRule> = vec![];
    let scope_rules: Vec<DynamicRule> = vec![];
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    let pkg = component_scope_pkg(&page_rules, &scope_rules);
    s.load_package("bag", &pkg).unwrap();
    let root = s.instantiate("bag", "page").unwrap();
    let host = s.scene.as_ref().unwrap().get(root).unwrap().children[0];
    let inner = s.scene.as_ref().unwrap().get(host).unwrap().children[0];
    s.scene.as_mut().unwrap().get_mut(host).unwrap().id_attr = Some("card".into());
    s.scene.as_mut().unwrap().get_mut(inner).unwrap().id_attr = Some("inner-badge".into());
    let scene = s.scene.as_ref().unwrap();
    assert_eq!(
        scene.find_node_by_id_in_subtree(root, "card"),
        Some(host),
        "host itself is page-visible"
    );
    assert_eq!(
        scene.find_node_by_id_in_subtree(root, "inner-badge"),
        None,
        "page-level find must NOT pierce component host"
    );
    assert_eq!(
        scene.find_node_by_id_in_subtree(host, "inner-badge"),
        Some(inner),
        "inside-scope find works"
    );
}

#[test]
fn own_scope_lookup_multi_instance_no_cross_talk() {
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    let pkg = component_scope_pkg(&[], &[]);
    s.load_package("bag", &pkg).unwrap();
    let root1 = s.instantiate("bag", "page").unwrap();
    let root2 = s.instantiate("bag", "page").unwrap();
    let inner1 = {
        let scene = s.scene.as_mut().unwrap();
        let host1 = scene.get(root1).unwrap().children[0];
        scene.get_mut(host1).unwrap().id_attr = Some("card".into());
        let i1 = scene.get(host1).unwrap().children[0];
        scene.get_mut(i1).unwrap().id_attr = Some("dup-badge".into());
        let host2 = scene.get(root2).unwrap().children[0];
        scene.get_mut(host2).unwrap().id_attr = Some("card2".into());
        let i2 = scene.get(host2).unwrap().children[0];
        scene.get_mut(i2).unwrap().id_attr = Some("dup-badge".into());
        i1
    };
    let scene = s.scene.as_ref().unwrap();
    let host2 = scene.get(root2).unwrap().children[0];
    assert_eq!(
        scene.find_node_by_id_in_own_scope(host2, "dup-badge"),
        Some(scene.get(host2).unwrap().children[0]),
        "own-scope resolution must hit the SAME instance, not global first match"
    );
    let _ = inner1;
}

#[test]
fn unload_package_removes_templates_but_not_instances() {
    let pkg = make_test_pkg_with_subtree();
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("p", &pkg).unwrap();
    let inst = s.instantiate("p", "comp1").unwrap();

    s.unload_package("p").unwrap();
    assert!(
        s.instantiate("p", "comp1").is_err(),
        "templates gone after unload"
    );
    assert!(
        s.scene.as_ref().unwrap().get(inst).is_some(),
        "live instance survives unload"
    );

    assert!(
        s.unload_package("p").is_err(),
        "double unload → Err (not loaded)"
    );

    s.load_package("p", &pkg).unwrap();
    let inst2 = s.instantiate("p", "comp1").unwrap();
    assert_ne!(inst, inst2, "reloaded package instantiates fresh nodes");
}

#[test]
fn component_scoped_rules_style_projected_children() {
    let nodes = [
        TemplateNode {
            kind: NodeKind::Container,
            style: ResolvedStyle::default(),
            parent_idx: None,
            classes: vec!["slot-cost".to_string()],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: true,
        },
        TemplateNode {
            kind: NodeKind::TextElement,
            style: ResolvedStyle::default(),
            parent_idx: Some(0),
            classes: vec!["slot-cost-row".to_string()],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: true,
            custom_tag: None,
            component_scope: false,
        },
        TemplateNode {
            kind: NodeKind::TextElement,
            style: ResolvedStyle::default(),
            parent_idx: Some(1),
            classes: vec!["qis".to_string()],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: true,
            custom_tag: None,
            component_scope: false,
        },
    ];
    let comp_rules = crate::style::dynamic::DynamicRuleTable {
        rules: vec![
            class_rule("slot-cost-row", "display", "flex"),
            class_rule("qis", "width", "10px"),
            class_rule("qis", "height", "10px"),
        ],
    };
    let scopes = [crate::asset::ComponentScopeInput {
        component: "skill-slot",
        anchor_idx: 0,
        rules: &comp_rules,
    }];
    let input = PackageInput {
        components: vec![("skill-slot", &nodes, &comp_rules, &[])],
    };
    let pkg = crate::asset::write_package_with_scopes(&input, &scopes);

    let mut s = Stage::new((400.0, 400.0)).unwrap();
    s.register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
        .unwrap();
    let doc = s.create_root("div", "").unwrap();
    s.load_package("game", &pkg).unwrap();
    let host = s.instantiate("game", "skill-slot").unwrap();
    crate::scene::dynamic::append_child(s.scene.as_mut().unwrap(), doc, host).unwrap();
    s.tick_and_render();

    let scene = s.scene.as_ref().unwrap();
    let row = scene.get(host).unwrap().children[0];
    let qis = scene.get(row).unwrap().children[0];
    assert_eq!(
        scene.get(row).unwrap().style.taffy_style.display,
        taffy::Display::Flex,
        "组件规则 .slot-cost-row{{display:flex}} 应命中投影 span"
    );
    let r = &scene.get(qis).unwrap().layout_rect;
    assert!(
        (r.w - 10.0).abs() < 0.01 && (r.h - 10.0).abs() < 0.01,
        ".qis 应是 10×10 独立盒子（width/height 规则生效），got {r:?}"
    );
}

#[test]
fn instantiate_maps_html_disabled_to_node_flag() {
    let mut btn_style = ResolvedStyle::default();
    crate::scene::dynamic::apply_css(&mut btn_style, "width:100px;height:60px");
    let nodes = [TemplateNode {
        kind: NodeKind::Button,
        style: btn_style,
        parent_idx: None,
        classes: vec![],
        id_attr: Some("dis-btn".into()),
        draggable: false,
        disabled: true,
        tabindex: None,
        content: Some("禁用按钮".into()),
        src: None,
        href: None,
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    }];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("comp1", &nodes, &rules, &[])],
    };
    let pkg = crate::asset::write_package(&input);

    let mut s = Stage::new_for_test();
    let doc = s.create_root("div", "").unwrap();
    s.load_package("p", &pkg).unwrap();
    let btn = s.instantiate("p", "comp1").unwrap();
    crate::scene::dynamic::append_child(s.scene.as_mut().unwrap(), doc, btn).unwrap();
    assert!(
        s.get_node_disabled(btn),
        "HTML disabled 属性 → 运行时 NodeFlags::DISABLED"
    );
}

#[test]
fn pkg_disabled_bit_defaults_false() {
    let nodes = [TemplateNode {
        kind: NodeKind::Button,
        style: ResolvedStyle::default(),
        parent_idx: None,
        classes: vec![],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        href: None,
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    }];
    let rules = crate::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![("comp1", &nodes, &rules, &[])],
    };
    let bytes = crate::asset::write_package(&input);
    let pkg = crate::asset::read_package(&bytes).unwrap();
    let tn = &pkg.components["comp1"].nodes[0];
    assert!(!tn.disabled, "未声明的 disabled 位读出 false");
}

#[test]
fn tablist_arrow_selection_flips_aria_selected_both_directions() {
    let tablist_style = {
        let mut st = ResolvedStyle::default();
        crate::scene::dynamic::apply_css(&mut st, "display:flex;flex-direction:row");
        st
    };
    let mk_tab = |i: usize| TemplateNode {
        kind: NodeKind::Tab,
        style: ResolvedStyle::default(),
        parent_idx: Some(0),
        classes: vec!["t".to_string()],
        id_attr: Some(format!("t{i}")),
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        href: None,
        control_init: None,
        role: Some("tab".to_string()),
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    };
    let nodes = vec![
        TemplateNode {
            kind: NodeKind::TabList,
            style: tablist_style,
            parent_idx: None,
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            content: None,
            src: None,
            href: None,
            control_init: Some(crate::asset::ControlInit::TabList {
                selected_index: 0,
                manual: false,
            }),
            role: Some("tablist".to_string()),
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        },
        mk_tab(0),
        mk_tab(1),
        mk_tab(2),
    ];
    let rules = crate::style::dynamic::DynamicRuleTable {
        rules: vec![DynamicRule {
            selector: ParsedSelector {
                raw: ".t[aria-selected=\"true\"]".to_string(),
                compound: vec![Compound {
                    tag: None,
                    id: None,
                    classes: vec!["t".to_string()],
                    combinator: Combinator::Descendant,
                    pseudo_hover: false,
                    pseudo_active: false,
                    pseudo_disabled: false,
                    pseudo_focus: false,
                    pseudo_nth_child: None,
                    attrs: vec![crate::style::dynamic::AttrSelector {
                        name: "aria-selected".to_string(),
                        op: crate::style::dynamic::AttrOp::Eq,
                        value: Some("true".to_string()),
                    }],
                    part: None,
                }],
                specificity: Specificity(0, 1, 0),
            },
            declarations: vec![Declaration {
                prop: "background-color".to_string(),
                value: "#2b4a6b".to_string(),
            }],
        }],
    };
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let mut s = Stage::new_for_test();
    s.create_root("div", "").unwrap();
    s.load_package("bag", &crate::asset::write_package(&input))
        .unwrap();
    let tl = s.instantiate("bag", "c").unwrap();
    {
        let scene = s.scene.as_mut().unwrap();
        let root = scene.roots[0];
        crate::scene::dynamic::append_child(scene, root, tl).unwrap();
    }
    s.tick_and_render();
    let (t0, t1) = {
        let scene = s.scene.as_ref().unwrap();
        let tabs = scene.get(tl).unwrap().children.to_vec();
        (tabs[0], tabs[1])
    };
    let sel_color = [43.0 / 255.0, 74.0 / 255.0, 107.0 / 255.0, 1.0];
    {
        let scene = s.scene.as_ref().unwrap();
        assert_eq!(
            scene.get(t0).unwrap().style.background_color,
            Some(sel_color),
            "初始 sel=0：t0 应被 aria-selected 规则上色"
        );
        assert_eq!(
            scene.get(t1).unwrap().style.background_color,
            None,
            "初始 t1 未选中无背景"
        );
    }
    s.request_focus(t0);
    s.tick_and_render();
    s.set_key_input(&[crate::input::KeyEvent {
        key_code: crate::input::KEY_RIGHT,
        modifiers: 0,
        is_down: true,
        pad: [0, 0],
    }]);
    s.tick_and_render();
    s.set_key_input(&[crate::input::KeyEvent {
        key_code: crate::input::KEY_RIGHT,
        modifiers: 0,
        is_down: false,
        pad: [0, 0],
    }]);
    s.tick_and_render();
    let scene = s.scene.as_ref().unwrap();
    assert_eq!(
        scene.get(t1).unwrap().style.background_color,
        Some(sel_color),
        "方向键后 t1（新选中）应上色"
    );
    assert_eq!(
        scene.get(t0).unwrap().style.background_color,
        None,
        "方向键后 t0（旧选中）必须褪色——褪色丢失 = 屏幕多 tab 同时高亮"
    );
}
