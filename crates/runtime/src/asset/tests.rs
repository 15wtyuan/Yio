use super::*;
use crate::style::dynamic::{
    Combinator, Compound, Declaration, DynamicRule, ParsedSelector, Specificity,
};

fn tn(kind: NodeKind) -> TemplateNode {
    TemplateNode {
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
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    }
}

fn empty_rules() -> DynamicRuleTable {
    DynamicRuleTable { rules: vec![] }
}

#[test]
#[should_panic(expected = "string table overflow")]
fn write_package_panics_when_string_table_exhausted() {
    // 字符串索引 0xffff 表示空值，实际字符串不能占用这个编号。
    let mut nodes = vec![tn(NodeKind::Container)];
    for i in 0..65536u32 {
        nodes.push(TemplateNode {
            kind: NodeKind::TextNode,
            content: Some(i.to_string()),
            src: None,
            href: None,
            style: ResolvedStyle::default(),
            parent_idx: Some(0),
            classes: vec![],
            id_attr: None,
            draggable: false,
            disabled: false,
            tabindex: None,
            control_init: None,
            role: None,
            data_slot: None,
            attrs: vec![],
            rich_text_block: false,
            custom_tag: None,
            component_scope: false,
        });
    }
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", nodes.as_slice(), &rules, &[])],
    };
    let _ = write_package(&input);
}

#[test]
fn write_read_multi_component_roundtrip() {
    let mut tn_root = tn(NodeKind::Container);
    tn_root.id_attr = Some("r".into());
    let mut tn_child = tn(NodeKind::TextNode);
    tn_child.content = Some("hi".into());
    tn_child.parent_idx = Some(0);
    let comp1_nodes = vec![tn_root, tn_child];
    let comp2_nodes = vec![tn(NodeKind::Container)];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![
            ("comp1", comp1_nodes.as_slice(), &rules, &[]),
            ("comp2", comp2_nodes.as_slice(), &rules, &[]),
        ],
    };
    let bytes = write_package(&input);
    let pkg = read_package(&bytes).expect("read ok");
    assert_eq!(pkg.components.len(), 2);
    assert_eq!(pkg.components["comp1"].nodes.len(), 2);
    assert!(
        pkg.components["comp1"].nodes[1].parent_idx == Some(0),
        "child parent=root"
    );
}

#[test]
fn old_version_pkg_rejected() {
    let mut old = vec![];
    old.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    old.extend_from_slice(&(MIN_VERSION - 1).to_le_bytes());
    assert!(matches!(read_package(&old), Err(PkgError::TooOld(_))));
}

#[test]
fn v19_pkg_rejected_after_schema_drop() {
    let mut v19 = vec![];
    v19.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    v19.extend_from_slice(&19u32.to_le_bytes());
    let err = read_package(&v19);
    assert!(
        matches!(err, Err(PkgError::TooOld(19))),
        "v19 pkg must be rejected as TooOld after v20 bump, got {err:?}"
    );
}

#[test]
fn read_rejects_bad_magic() {
    let mut bad = vec![0u8; 20];
    bad[0..4].copy_from_slice(&0x0D0EA0CFu32.to_le_bytes());
    assert!(matches!(read_package(&bad), Err(PkgError::BadMagic)));
}

#[test]
fn read_rejects_too_new_version() {
    let nodes = [tn(NodeKind::Container)];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let mut bytes = write_package(&input);
    bytes[4..8].copy_from_slice(&(MAX_VERSION + 1).to_le_bytes());
    assert!(matches!(read_package(&bytes), Err(PkgError::TooNew(_))));
}

#[test]
fn header_is_20_bytes_no_root_size() {
    let nodes = [tn(NodeKind::Container)];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let bytes = write_package(&input);
    let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    assert_eq!(magic, PKG_MAGIC);
    let ver = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    assert_eq!(ver, PKG_FORMAT_VERSION);
    let comp_count = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    assert_eq!(comp_count, 1);
    let sc = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    assert_eq!(sc, 1, "string_count 应在 offset 16（20B header）");
}

#[test]
fn multi_component_parent_idx_is_component_local() {
    let mut root_a = tn(NodeKind::Container);
    root_a.id_attr = Some("a".into());
    let mut child_a = tn(NodeKind::TextNode);
    child_a.content = Some("ca".into());
    child_a.parent_idx = Some(0);
    let mut root_b = tn(NodeKind::Container);
    root_b.id_attr = Some("b".into());
    let mut child_b = tn(NodeKind::TextNode);
    child_b.content = Some("cb".into());
    child_b.parent_idx = Some(0);
    let comp_a = [root_a, child_a];
    let comp_b = [root_b, child_b];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("a", &comp_a, &rules, &[]), ("b", &comp_b, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).unwrap();
    assert_eq!(pkg.components["a"].nodes[1].parent_idx, Some(0));
    assert_eq!(pkg.components["b"].nodes[1].parent_idx, Some(0));
    assert_eq!(pkg.components["a"].nodes[0].parent_idx, None);
    assert_eq!(pkg.components["b"].nodes[0].parent_idx, None);
}

#[test]
fn all_node_kinds_roundtrip() {
    let mut img = tn(NodeKind::Image);
    img.src = Some("icons/a.png".into());
    img.parent_idx = Some(0);
    let mut txt = tn(NodeKind::TextNode);
    txt.content = Some("hello".into());
    txt.parent_idx = Some(0);
    let nodes = [tn(NodeKind::Container), tn(NodeKind::Button), img, txt];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).unwrap();
    let ns = &pkg.components["c"].nodes;
    assert!(matches!(ns[0].kind, NodeKind::Container));
    assert!(matches!(ns[1].kind, NodeKind::Button));
    assert!(matches!(ns[2].kind, NodeKind::Image) && ns[2].src.as_deref() == Some("icons/a.png"));
    assert!(matches!(ns[3].kind, NodeKind::TextNode) && ns[3].content.as_deref() == Some("hello"));
}

#[test]
fn classes_id_attr_draggable_tabindex_roundtrip() {
    let mut root = tn(NodeKind::Container);
    root.classes = vec!["a".into(), "b".into()];
    root.id_attr = Some("x".into());
    let mut btn = tn(NodeKind::Button);
    btn.parent_idx = Some(0);
    btn.draggable = true;
    btn.tabindex = Some(3);
    let nodes = [root, btn];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).unwrap();
    let ns = &pkg.components["c"].nodes;
    assert_eq!(ns[0].classes, vec!["a".to_string(), "b".to_string()]);
    assert_eq!(ns[0].id_attr.as_deref(), Some("x"));
    assert!(!ns[0].draggable);
    assert_eq!(ns[0].tabindex, None);
    assert!(ns[1].draggable, "btn draggable=true round-trip");
    assert_eq!(ns[1].tabindex, Some(3));
}

#[test]
fn style_blob_roundtrips_baked_resolved_style() {
    let mut n = tn(NodeKind::Container);
    n.style.background_color = Some([1.0, 0.0, 0.0, 1.0]);
    let nodes = [n];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).unwrap();
    let n2 = &pkg.components["c"].nodes[0];
    assert_eq!(n2.style.background_color, Some([1.0, 0.0, 0.0, 1.0]));
}

#[test]
fn stringtable_dedups_across_components() {
    let mut n1 = tn(NodeKind::TextNode);
    n1.content = Some("dup".into());
    n1.id_attr = Some("c1".into());
    let mut n2 = tn(NodeKind::TextNode);
    n2.content = Some("dup".into());
    n2.id_attr = Some("c2".into());
    let c1_nodes = [n1];
    let c2_nodes = [n2];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![
            ("c1", &c1_nodes, &rules, &[]),
            ("c2", &c2_nodes, &rules, &[]),
        ],
    };
    let bytes = write_package(&input);
    let sc = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    assert_eq!(sc, 3, "重复 content 应跨组件去重");
    let pkg = read_package(&bytes).unwrap();
    assert!(
        matches!(pkg.components["c1"].nodes[0].kind, NodeKind::TextNode)
            && pkg.components["c1"].nodes[0].content.as_deref() == Some("dup")
    );
    assert!(
        matches!(pkg.components["c2"].nodes[0].kind, NodeKind::TextNode)
            && pkg.components["c2"].nodes[0].content.as_deref() == Some("dup")
    );
}

#[test]
fn empty_package_roundtrips() {
    let rules = empty_rules();
    let input = PackageInput { components: vec![] };
    let _ = &rules;
    let pkg = read_package(&write_package(&input)).unwrap();
    assert_eq!(pkg.components.len(), 0);
    assert_eq!(pkg.name, "");
}

fn comp_table_offset(bytes: &[u8]) -> usize {
    assert!(bytes.len() >= 20);
    let string_count = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
    let mut off = 20usize;
    for _ in 0..string_count {
        let len = u16::from_le_bytes(bytes[off..off + 2].try_into().unwrap()) as usize;
        off += 2 + len;
    }
    off
}

fn two_comp_pkg_bytes() -> Vec<u8> {
    let mut root_a = tn(NodeKind::Container);
    root_a.id_attr = Some("a".into());
    let mut child_a = tn(NodeKind::TextNode);
    child_a.content = Some("ca".into());
    child_a.parent_idx = Some(0);
    let comp_a = [root_a, child_a];
    let comp_b = [tn(NodeKind::Container)];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("a", &comp_a, &rules, &[]), ("b", &comp_b, &rules, &[])],
    };
    write_package(&input)
}

#[test]
fn read_rejects_oob_component_slice() {
    let mut bytes = two_comp_pkg_bytes();
    let ct_off = comp_table_offset(&bytes);
    bytes[ct_off + 2..ct_off + 6].copy_from_slice(&2u32.to_le_bytes());
    let err = read_package(&bytes).expect_err("oob slice should error");
    assert!(
        matches!(err, PkgError::Truncated("comp_node_slice")),
        "expected Truncated(\"comp_node_slice\"), got {err:?}"
    );
}

#[test]
fn read_rejects_cross_component_parent() {
    let bytes = two_comp_pkg_bytes();
    let ct_off = comp_table_offset(&bytes);
    let nodeblock_off = ct_off + 2 * 14;
    // 样式数据长度可变，先按包中的长度找到后面的字段。
    let style_len_0 = u32::from_le_bytes(
        bytes[nodeblock_off + 5..nodeblock_off + 9]
            .try_into()
            .unwrap(),
    ) as usize;
    let class_count_0 = u16::from_le_bytes(
        bytes[nodeblock_off + 9 + style_len_0 + 4..nodeblock_off + 11 + style_len_0 + 4]
            .try_into()
            .unwrap(),
    ) as usize;
    let node0_size = 22 + 2 + style_len_0 + 2 * class_count_0 + 5 + 6 + 2;
    let node1_off = nodeblock_off + node0_size;
    let style_len_1 =
        u32::from_le_bytes(bytes[node1_off + 5..node1_off + 9].try_into().unwrap()) as usize;
    let class_count_1 = u16::from_le_bytes(
        bytes[node1_off + 9 + style_len_1 + 4..node1_off + 11 + style_len_1 + 4]
            .try_into()
            .unwrap(),
    ) as usize;
    let node1_size = 22 + 2 + style_len_1 + 2 * class_count_1 + 5 + 6 + 2;
    let node2_off = nodeblock_off + node0_size + node1_size;
    let mut patched = bytes.clone();
    patched[node2_off..node2_off + 4].copy_from_slice(&0i32.to_le_bytes());
    let err = read_package(&patched).expect_err("cross-comp parent should error");
    assert!(
        matches!(err, PkgError::Truncated("cross_comp_parent")),
        "expected Truncated(\"cross_comp_parent\"), got {err:?}"
    );
}

#[test]
fn read_rejects_duplicate_component_name() {
    let mut bytes = two_comp_pkg_bytes();
    let ct_off = comp_table_offset(&bytes);
    let name_idx_0 = u16::from_le_bytes(bytes[ct_off..ct_off + 2].try_into().unwrap());
    bytes[ct_off + 14..ct_off + 16].copy_from_slice(&name_idx_0.to_le_bytes());
    let err = read_package(&bytes).expect_err("dup component name should error");
    assert!(
        matches!(err, PkgError::DupComponent(_)),
        "expected DupComponent(_), got {err:?}"
    );
}

#[test]
fn read_rejects_unknown_kind_tag() {
    let nodes = [tn(NodeKind::Container)];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let bytes = write_package(&input);

    let nodeblock_off = comp_table_offset(&bytes) + 14;
    let kind_tag_off = nodeblock_off + 4;

    let mut patched_valid = bytes.clone();
    patched_valid[kind_tag_off] = NodeKind::Button as u8;
    let pkg = read_package(&patched_valid).expect("valid kind_tag must still read");
    assert_eq!(
        pkg.components["c"].nodes[0].kind,
        NodeKind::Button,
        "kind_tag offset sanity: patching to Button must read back Button"
    );

    let mut patched_bad = bytes.clone();
    patched_bad[kind_tag_off] = 24;
    let err = read_package(&patched_bad).expect_err("unknown kind_tag must error");
    assert!(
        matches!(err, PkgError::BadKind(24)),
        "expected BadKind(24), got {err:?}"
    );

    let mut patched_ff = bytes.clone();
    patched_ff[kind_tag_off] = 0xFF;
    let err = read_package(&patched_ff).expect_err("0xFF kind_tag must error");
    assert!(
        matches!(err, PkgError::BadKind(0xFF)),
        "expected BadKind(0xFF), got {err:?}"
    );
}

#[test]
#[should_panic(expected = "nodes[0] must be root")]
fn write_rejects_non_root_nodes_zero() {
    let mut root = tn(NodeKind::Container);
    root.parent_idx = Some(0);
    let nodes = [root];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let _ = write_package(&input);
}

#[test]
fn template_node_content_src_roundtrip_via_pkg() {
    let mut text = tn(NodeKind::TextNode);
    text.content = Some("hello world".into());
    let img = TemplateNode {
        kind: NodeKind::Image,
        style: ResolvedStyle::default(),
        parent_idx: Some(0),
        classes: vec![],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: Some("icon.png".into()),
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        href: None,
        component_scope: false,
    };
    let nodes = [text, img];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let buf = write_package(&input);
    let pkg = read_package(&buf).unwrap();
    let read_nodes = &pkg.components["c"].nodes;
    assert_eq!(read_nodes[0].kind, NodeKind::TextNode);
    assert_eq!(
        read_nodes[0].content.as_deref(),
        Some("hello world"),
        "TextNode content must survive pkg roundtrip"
    );
    assert_eq!(read_nodes[1].kind, NodeKind::Image);
    assert_eq!(
        read_nodes[1].src.as_deref(),
        Some("icon.png"),
        "Image src must survive pkg roundtrip"
    );
}

#[test]
fn v18_nontrivial_nodekinds_roundtrip() {
    let all_kinds = [
        NodeKind::TextNode,
        NodeKind::TextElement,
        NodeKind::TextField,
        NodeKind::NumberField,
        NodeKind::Slider,
        NodeKind::Toggle,
        NodeKind::RadioButton,
        NodeKind::TextArea,
        NodeKind::Dropdown,
        NodeKind::OptionItem,
        NodeKind::ProgressBar,
        NodeKind::ListView,
        NodeKind::ListItem,
        NodeKind::Slot,
        NodeKind::CustomElement,
    ];
    for &k in &all_kinds {
        let one = TemplateNode {
            kind: k,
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
        let empty_rules = DynamicRuleTable { rules: vec![] };
        let input = PackageInput {
            components: vec![("c", std::slice::from_ref(&one), &empty_rules, &[])],
        };
        let bytes = write_package(&input);
        let pkg = read_package(&bytes).unwrap();
        let comp = pkg.components.get("c").unwrap();
        assert_eq!(
            comp.nodes[0].kind, k,
            "kind {k:?} collapsed after roundtrip"
        );
    }
}

#[test]
fn pkg_v24_control_init_roundtrip() {
    let init = Some(ControlInit::Progress {
        value: 70.0,
        min: 0.0,
        max: 100.0,
        indeterminate: false,
    });
    let bytes = bincode::serialize(&init).expect("Option<ControlInit> serializable");
    let back: Option<ControlInit> =
        bincode::deserialize(&bytes).expect("Option<ControlInit> deserializable");
    assert_eq!(back, init);
}

#[test]
fn pkg_v24_control_init_roundtrip_via_pkg() {
    let mut node = tn(NodeKind::ProgressBar);
    node.control_init = Some(ControlInit::Progress {
        value: 70.0,
        min: 0.0,
        max: 100.0,
        indeterminate: false,
    });
    let nodes = [node];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    let back = &pkg.components["c"].nodes[0];
    assert_eq!(
        back.control_init,
        Some(ControlInit::Progress {
            value: 70.0,
            min: 0.0,
            max: 100.0,
            indeterminate: false,
        })
    );
}

#[test]
fn pkg_v24_rejects_v23() {
    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&23u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(23))),
        "v23 pkg must be rejected as TooOld after v24 bump, got {err:?}"
    );
}

#[test]
fn pkg_v25_edit_init_roundtrip() {
    let init = ControlInit::TextField(EditInit {
        value: "hi".into(),
        placeholder: "name".into(),
        max_length: 20,
        readonly: false,
    });
    let bytes = bincode::serialize(&init).expect("ControlInit::TextField serializable");
    let back: ControlInit =
        bincode::deserialize(&bytes).expect("ControlInit::TextField deserializable");
    assert_eq!(init, back);

    let ta = ControlInit::TextArea(EditInit {
        value: "line1\nline2".into(),
        placeholder: "enter text".into(),
        max_length: 0,
        readonly: true,
    });
    let bytes = bincode::serialize(&ta).expect("ControlInit::TextArea serializable");
    let back: ControlInit = bincode::deserialize(&bytes).expect("deserializable");
    assert_eq!(ta, back);
}

#[test]
fn pkg_v25_rejects_v24() {
    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&24u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(24))),
        "v24 pkg must be rejected as TooOld after v25 bump, got {err:?}"
    );
}

#[test]
fn pkg_v26_dropdown_init_roundtrip() {
    let init = ControlInit::Dropdown {
        selected_index: 1,
        option_values: Vec::new(),
    };
    let bytes = bincode::serialize(&init).expect("ControlInit::Dropdown serializable");
    let back: ControlInit =
        bincode::deserialize(&bytes).expect("ControlInit::Dropdown deserializable");
    assert_eq!(init, back);
}

#[test]
fn pkg_v26_number_field_init_roundtrip() {
    let init = ControlInit::NumberField {
        edit: EditInit {
            value: "50".into(),
            placeholder: "0".into(),
            max_length: 10,
            readonly: false,
        },
        min: 0.0,
        max: 100.0,
        step: 1.0,
    };
    let bytes = bincode::serialize(&init).expect("ControlInit::NumberField serializable");
    let back: ControlInit =
        bincode::deserialize(&bytes).expect("ControlInit::NumberField deserializable");
    assert_eq!(init, back);
}

#[test]
fn pkg_v26_dropdown_init_via_pkg() {
    let mut node = tn(NodeKind::Dropdown);
    node.control_init = Some(ControlInit::Dropdown {
        selected_index: 1,
        option_values: Vec::new(),
    });
    let nodes = [node];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    let back = &pkg.components["c"].nodes[0];
    assert_eq!(
        back.control_init,
        Some(ControlInit::Dropdown {
            selected_index: 1,
            option_values: Vec::new()
        })
    );
}

#[test]
fn pkg_v26_number_field_init_via_pkg() {
    let mut node = tn(NodeKind::NumberField);
    node.control_init = Some(ControlInit::NumberField {
        edit: EditInit {
            value: "50".into(),
            placeholder: "0".into(),
            max_length: 10,
            readonly: false,
        },
        min: 0.0,
        max: 100.0,
        step: 1.0,
    });
    let nodes = [node];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    let back = &pkg.components["c"].nodes[0];
    assert_eq!(
        back.control_init,
        Some(ControlInit::NumberField {
            edit: EditInit {
                value: "50".into(),
                placeholder: "0".into(),
                max_length: 10,
                readonly: false,
            },
            min: 0.0,
            max: 100.0,
            step: 1.0,
        })
    );
}

#[test]
fn pkg_v27_rejects_v26() {
    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&26u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(26))),
        "v26 pkg must be rejected as TooOld after v27 bump, got {err:?}"
    );
}

#[test]
fn pkg_v29_roundtrip_with_aria_controls() {
    assert_eq!(
        PKG_FORMAT_VERSION, 59,
        "pkg format version must be 59 for scroll-snap declarations (#59 ResolvedStyle +scroll_snap_type/scroll_snap_align); previously 58 Ikat→Yio rename (disk magic LPKG→YPKG)"
    );
    let mut node = tn(NodeKind::Container);
    node.role = Some("tab".into());
    node.data_slot = Some("thumb".into());
    node.attrs = vec![
        ("aria-controls".into(), "panel-audio".into()),
        ("aria-labelledby".into(), "tab-label".into()),
    ];
    let nodes = [node];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    let back = &pkg.components["c"].nodes[0];
    assert_eq!(back.role.as_deref(), Some("tab"));
    assert_eq!(back.data_slot.as_deref(), Some("thumb"));
    assert_eq!(
        back.attrs,
        vec![
            ("aria-controls".to_string(), "panel-audio".to_string()),
            ("aria-labelledby".to_string(), "tab-label".to_string()),
        ]
    );
}

#[test]
fn pkg_v29_roundtrip_without_strings_defaults_none() {
    let node = tn(NodeKind::Container);
    let nodes = [node];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    let back = &pkg.components["c"].nodes[0];
    assert!(back.role.is_none(), "no role attr → None after roundtrip");
    assert!(
        back.data_slot.is_none(),
        "no data-slot attr → None after roundtrip"
    );
    assert!(
        back.attrs.is_empty(),
        "no whitelisted attr → empty attrs store after roundtrip"
    );
}

#[test]
fn pkg_v29_rejects_v28() {
    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&28u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(28))),
        "v28 pkg must be rejected as TooOld after v29 bump, got {err:?}"
    );
}

#[test]
fn pkg_v30_keyframes_and_animation_roundtrip_via_pkg() {
    assert_eq!(
        PKG_FORMAT_VERSION, 59,
        "pkg format version must be 59 for scroll-snap declarations (#59 ResolvedStyle +scroll_snap_type/scroll_snap_align); previously 58 Ikat→Yio rename (disk magic LPKG→YPKG)"
    );
    use crate::scene::animation::{
        AnimatableProps, KeyframeStop, KeyframeStopSelector, KeyframesRule, TransformAnim,
    };
    use crate::style::resolved::{
        AnimationDirection, AnimationFillMode, AnimationPlayState, AnimationSpec,
    };
    let mut node = tn(NodeKind::Container);
    node.style.animation = vec![AnimationSpec {
        name: "fadeIn".into(),
        duration: 0.5,
        delay: 0.1,
        iteration_count: None,
        direction: AnimationDirection::AlternateReverse,
        fill_mode: AnimationFillMode::Both,
        timing_function: crate::tween::Ease::Step { start: true },
        play_state: AnimationPlayState::Running,
    }];
    let kf = [KeyframesRule {
        name: "fadeIn".into(),
        stops: vec![
            KeyframeStop {
                selector: KeyframeStopSelector::From,
                props: AnimatableProps {
                    opacity: Some(0.0),
                    ..Default::default()
                },
                timing: None,
                hook: None,
            },
            KeyframeStop {
                selector: KeyframeStopSelector::Percent(50),
                props: AnimatableProps {
                    transform: Some(TransformAnim {
                        translate: Some([
                            crate::transform::LenPct { px: 10.0, pct: 0.0 },
                            crate::transform::LenPct { px: 20.0, pct: 0.0 },
                        ]),
                        scale: None,
                        rotate: Some(0.5),
                    }),
                    bg_color: Some([1.0, 0.0, 0.0, 1.0]),
                    ..Default::default()
                },
                timing: Some(crate::tween::Ease::CubicBezier {
                    x1: 0.25,
                    y1: 0.1,
                    x2: 0.25,
                    y2: 1.0,
                }),
                hook: Some("done".into()),
            },
            KeyframeStop {
                selector: KeyframeStopSelector::To,
                props: AnimatableProps {
                    opacity: Some(1.0),
                    text_color: Some([0.0, 1.0, 0.0, 1.0]),
                    ..Default::default()
                },
                timing: None,
                hook: None,
            },
        ],
    }];
    let nodes = [node];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &kf)],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    let ct = &pkg.components["c"];
    assert_eq!(ct.keyframes[0].stops[1].hook.as_deref(), Some("done"));
    assert_eq!(
        ct.nodes[0].style.animation[0].fill_mode,
        AnimationFillMode::Both
    );
    assert_eq!(ct.nodes[0].style.animation[0].iteration_count, None);
    assert_eq!(ct.keyframes[0], kf[0], "keyframes rule full roundtrip");
    assert_eq!(
        ct.nodes[0].style.animation[0], nodes[0].style.animation[0],
        "animation spec full roundtrip"
    );
}

#[test]
fn pkg_v31_rejects_v30() {
    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&30u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(30))),
        "v30 pkg must be rejected as TooOld after v31 bump, got {err:?}"
    );
}

#[test]
fn box_shadow_vec_roundtrips_v32() {
    use crate::style::resolved::BoxShadow;
    let mut s = ResolvedStyle::default();
    s.box_shadow = vec![BoxShadow {
        ox: 1.0,
        oy: 2.0,
        spread: 3.0,
        blur: 4.0,
        color: [0.1, 0.2, 0.3, 0.4],
        inset: true,
    }];
    let bytes = bincode::serialize(&s).expect("ResolvedStyle serializable");
    let back: ResolvedStyle = bincode::deserialize(&bytes).expect("ResolvedStyle deserializable");
    assert_eq!(back.box_shadow.len(), 1);
    assert!(back.box_shadow[0].inset);
    assert_eq!(back.box_shadow[0].blur, 4.0);
}

#[test]
fn pkg_v32_rejects_v31() {
    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&31u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(31))),
        "v31 pkg must be rejected as TooOld after v32 bump, got {err:?}"
    );
}

#[test]
fn pkg_v46_roundtrip_preserves_link_href() {
    assert_eq!(
        PKG_FORMAT_VERSION, 59,
        "pkg format version must be 59 for scroll-snap declarations (#59 ResolvedStyle +scroll_snap_type/scroll_snap_align); previously 58 Ikat→Yio rename (disk magic LPKG→YPKG)"
    );
    let mut root = tn(NodeKind::Container);
    root.rich_text_block = true;
    let mut link = tn(NodeKind::Link);
    link.href = Some("open-shop".into());
    link.parent_idx = Some(0);
    let mut plain = tn(NodeKind::Container);
    plain.parent_idx = Some(0);
    let nodes = [root, link, plain];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    let ns = &pkg.components["c"].nodes;
    assert_eq!(
        ns[1].href.as_deref(),
        Some("open-shop"),
        "Link 节点 href 往返保真"
    );
    assert_eq!(ns[1].kind, NodeKind::Link, "kind 判别值 21 往返保真");
    assert!(
        ns[0].href.is_none() && ns[2].href.is_none(),
        "非 Link 无 href"
    );

    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&45u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(45))),
        "v45 pkg must be rejected as TooOld after v46 bump, got {err:?}"
    );
}

#[test]
fn pkg_v33_roundtrip_preserves_rich_text_block() {
    let mut root = tn(NodeKind::Container);
    root.rich_text_block = true;
    let mut child = tn(NodeKind::TextNode);
    child.content = Some("hi".into());
    child.parent_idx = Some(0);
    let nodes = [root, child];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    let ns = &pkg.components["c"].nodes;
    assert!(
        ns[0].rich_text_block,
        "root rich_text_block=true must survive roundtrip"
    );
    assert!(
        !ns[1].rich_text_block,
        "child rich_text_block=false must survive roundtrip"
    );
}

#[test]
fn pkg_v33_rejects_v32() {
    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&32u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(32))),
        "v32 pkg must be rejected as TooOld after v33 bump, got {err:?}"
    );
}

#[test]
fn pkg_v34_roundtrip_preserves_gradient() {
    assert_eq!(
        PKG_FORMAT_VERSION, 59,
        "pkg format version must be 59 for scroll-snap declarations (#59 ResolvedStyle +scroll_snap_type/scroll_snap_align); previously 58 Ikat→Yio rename (disk magic LPKG→YPKG)"
    );
    use crate::style::resolved::{GradCoord, Gradient, GradientStop, RadialExtent};
    let mut root = tn(NodeKind::Container);
    root.style.background_gradient = Some(Gradient::Radial {
        extent: RadialExtent::Explicit(Some(1100.0), Some(560.0)),
        shape: crate::style::resolved::RadialShape::Ellipse,
        center: [GradCoord::Pct(0.82), GradCoord::Pct(-0.12)],
        stops: vec![
            GradientStop {
                color: [0.373, 0.706, 0.831, 0.1],
                pos: 0.0,
            },
            GradientStop {
                color: [0.0; 4],
                pos: 0.6,
            },
        ],
    });
    let mut child = tn(NodeKind::Container);
    child.style.background_gradient = Some(Gradient::Linear {
        angle_deg: 137.0,
        stops: vec![
            GradientStop {
                color: [1.0, 0.0, 0.0, 1.0],
                pos: 0.0,
            },
            GradientStop {
                color: [0.0, 1.0, 0.0, 0.5],
                pos: 0.25,
            },
            GradientStop {
                color: [0.0, 0.0, 1.0, 1.0],
                pos: 1.0,
            },
        ],
    });
    child.parent_idx = Some(0);
    let nodes = [root, child];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    let ns = &pkg.components["c"].nodes;
    assert_eq!(
        ns[0].style.background_gradient, nodes[0].style.background_gradient,
        "radial（home 光晕原句参数）round-trip 保真"
    );
    assert_eq!(
        ns[1].style.background_gradient, nodes[1].style.background_gradient,
        "linear 多 stop + 任意角度 round-trip 保真"
    );
}

#[test]
fn pkg_v34_rejects_v33() {
    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&33u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(33))),
        "v33 pkg must be rejected as TooOld after v34 bump, got {err:?}"
    );
}

fn v35_class_rule(class: &str, prop: &str, val: &str) -> DynamicRule {
    DynamicRule {
        selector: ParsedSelector {
            raw: format!(".{class}"),
            compound: vec![Compound {
                tag: None,
                classes: vec![class.to_string()],
                id: None,
                combinator: Combinator::Descendant,
                pseudo_hover: false,
                pseudo_active: false,
                pseudo_disabled: false,
                pseudo_focus: false,
                pseudo_nth_child: None,
                attrs: vec![],
                part: None,
            }],
            specificity: Specificity(0, 1, 0),
        },
        declarations: vec![Declaration {
            prop: prop.to_string(),
            value: val.to_string(),
        }],
    }
}

#[test]
fn pkg_v35_roundtrip_custom_tag_and_scopes() {
    let root = tn(NodeKind::Container);
    let mut host = tn(NodeKind::CustomElement);
    host.parent_idx = Some(0);
    host.custom_tag = Some("game-item-card".into());
    host.component_scope = true;
    let mut inner = tn(NodeKind::Container);
    inner.parent_idx = Some(1);
    inner.classes = vec!["gic-body".into()];
    let nodes = [root, host, inner];
    let empty = empty_rules();
    let scope_rules = DynamicRuleTable {
        rules: vec![v35_class_rule("gic-body", "background-color", "#ff0000")],
    };
    let scope = ComponentScopeInput {
        component: "page",
        anchor_idx: 1,
        rules: &scope_rules,
    };
    let input = PackageInput {
        components: vec![("page", &nodes, &empty, &[])],
    };
    let pkg =
        read_package(&write_package_with_scopes(&input, &[scope])).expect("roundtrip read ok");
    let ct = &pkg.components["page"];
    let back_host = &ct.nodes[1];
    assert_eq!(back_host.kind, NodeKind::CustomElement);
    assert_eq!(back_host.custom_tag.as_deref(), Some("game-item-card"));
    assert!(
        back_host.component_scope,
        "host component_scope bit survives"
    );
    assert_eq!(ct.component_scopes.len(), 1);
    let (anchor, rules) = &ct.component_scopes[0];
    assert_eq!(*anchor, 1, "scope anchor idx roundtrips");
    assert_eq!(rules.rules.len(), 1);
    assert_eq!(rules.rules[0].selector.raw, ".gic-body");
}

#[test]
fn pkg_v35_no_scopes_reads_empty() {
    let node = tn(NodeKind::Container);
    let nodes = [node];
    let rules = empty_rules();
    let input = PackageInput {
        components: vec![("c", &nodes, &rules, &[])],
    };
    let pkg = read_package(&write_package(&input)).expect("roundtrip read ok");
    assert!(
        pkg.components["c"].component_scopes.is_empty(),
        "no scopes written → empty vec read back"
    );
}

#[test]
fn pkg_v35_multi_scope_layout() {
    let n0 = tn(NodeKind::Container);
    let mut n1 = tn(NodeKind::CustomElement);
    n1.parent_idx = Some(0);
    n1.component_scope = true;
    let mut n2 = tn(NodeKind::CustomElement);
    n2.parent_idx = Some(0);
    n2.component_scope = true;
    let m0 = tn(NodeKind::Container);
    let page_nodes = [n0, n1, n2];
    let other_nodes = [m0];
    let empty = empty_rules();
    let input = PackageInput {
        components: vec![
            ("page", &page_nodes, &empty, &[]),
            ("other", &other_nodes, &empty, &[]),
        ],
    };
    let scopes = [
        ComponentScopeInput {
            component: "page",
            anchor_idx: 1,
            rules: &empty,
        },
        ComponentScopeInput {
            component: "page",
            anchor_idx: 2,
            rules: &empty,
        },
    ];
    let pkg = read_package(&write_package_with_scopes(&input, &scopes)).expect("roundtrip read ok");
    let page = &pkg.components["page"];
    assert_eq!(page.component_scopes.len(), 2);
    assert_eq!(page.component_scopes[0].0, 1);
    assert_eq!(page.component_scopes[1].0, 2);
    assert!(pkg.components["other"].component_scopes.is_empty());
}

#[test]
fn pkg_v35_rejects_v34() {
    let mut bad = vec![];
    bad.extend_from_slice(&PKG_MAGIC.to_le_bytes());
    bad.extend_from_slice(&34u32.to_le_bytes());
    let err = read_package(&bad);
    assert!(
        matches!(err, Err(PkgError::TooOld(34))),
        "v34 pkg must be rejected as TooOld after v35 bump, got {err:?}"
    );
}

#[test]
fn min_version_tracks_current() {
    assert_eq!(
        MIN_VERSION, PKG_FORMAT_VERSION,
        "format bump 忘拍 MIN_VERSION：旧布局包会漏过版本门炸成 malformed"
    );
    assert_eq!(MAX_VERSION, PKG_FORMAT_VERSION);
}

#[test]
fn directory_counts_and_leftover_bytes_are_checked_before_publication() {
    let mut bytes = two_comp_pkg_bytes();
    bytes.extend_from_slice(&[1, 2]);
    assert!(matches!(
        read_package(&bytes),
        Err(PkgError::UnexpectedData(_))
    ));
    bytes[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(read_package(&bytes), Err(PkgError::Truncated(_))));
}

#[test]
fn encoding_reports_unrepresentable_text() {
    let mut entry = tn(NodeKind::TextNode);
    entry.content = Some("a".repeat(1 << 16));
    let rules = empty_rules();
    let nodes = [entry];
    let input = PackageInput {
        components: vec![("title", &nodes, &rules, &[])],
    };
    assert!(matches!(
        try_write_package(&input, &[]),
        Err(PkgError::Limit("string exceeds 65535 bytes"))
    ));
}
