use super::*;
use crate::event::Signal;
use crate::input::EVT_SELECTION_CHANGED;
use crate::scene::dynamic::{append_child, create_node_from_template};
use crate::scene::node::{ControlState, EditState, NodeFlags, NodeId, NodeKind, RoleInfo, Scene};
use crate::scene::text_cursor::{cursor_pixel_x, hit_byte_offset, line_byte_ranges};
use crate::style::resolved::ResolvedStyle;

fn make_control(scene: &mut Scene, kind: NodeKind) -> NodeId {
    create_node_from_template(scene, kind, ResolvedStyle::default(), None)
}

fn make_slot_child(scene: &mut Scene, parent: NodeId, slot: &str) -> NodeId {
    let id = create_node_from_template(scene, NodeKind::Container, ResolvedStyle::default(), None);
    append_child(scene, parent, id).expect("fresh child has no parent");
    scene.roles.insert(
        id,
        RoleInfo {
            role: None,
            slots: [(slot.to_string(), String::new())].into_iter().collect(),
            attrs: vec![],
        },
    );
    id
}

fn make_role_child(scene: &mut Scene, parent: NodeId, role: &str) -> NodeId {
    let id = create_node_from_template(scene, NodeKind::Container, ResolvedStyle::default(), None);
    append_child(scene, parent, id).expect("fresh child has no parent");
    scene.roles.insert(
        id,
        RoleInfo {
            role: Some(role.to_string()),
            slots: Default::default(),
            attrs: vec![],
        },
    );
    id
}

#[test]
fn find_child_by_role_matches_direct_child() {
    let mut scene = Scene::default();
    let root = make_control(&mut scene, NodeKind::Container);
    let listbox = make_role_child(&mut scene, root, ROLE_LISTBOX);
    assert_eq!(
        find_child_by_role(&scene, root, ROLE_LISTBOX),
        Some(listbox)
    );
    assert_eq!(find_child_by_role(&scene, root, "combobox"), None);
}

#[test]
fn find_child_by_slot_matches_direct_child() {
    let mut scene = Scene::default();
    let root = make_control(&mut scene, NodeKind::Container);
    let fill = make_slot_child(&mut scene, root, SLOT_FILL);
    let thumb = make_slot_child(&mut scene, root, SLOT_THUMB);
    assert_eq!(find_child_by_slot(&scene, root, SLOT_FILL), Some(fill));
    assert_eq!(find_child_by_slot(&scene, root, SLOT_THUMB), Some(thumb));
    assert_eq!(find_child_by_slot(&scene, root, SLOT_VALUE), None);
}

#[test]
fn find_child_by_role_recursive_descends_subtree() {
    let mut scene = Scene::default();
    let combobox = make_control(&mut scene, NodeKind::Container);
    let wrapper = make_control(&mut scene, NodeKind::Container);
    append_child(&mut scene, combobox, wrapper).expect("wrapper attach");
    let listbox = make_role_child(&mut scene, wrapper, ROLE_LISTBOX);
    assert_eq!(
        find_child_by_role(&scene, combobox, ROLE_LISTBOX),
        None,
        "直接子查不递归 → wrapper 挡住 listbox"
    );
    assert_eq!(
        find_child_by_role_recursive(&scene, combobox, ROLE_LISTBOX),
        Some(listbox),
        "递归查穿透 wrapper 命中 listbox"
    );
}

#[test]
fn find_child_returns_none_for_dead_parent() {
    let scene = Scene::default();
    assert_eq!(find_child_by_role(&scene, NodeId::INVALID, "x"), None);
    assert_eq!(find_child_by_slot(&scene, NodeId::INVALID, "x"), None);
    assert_eq!(
        find_child_by_role_recursive(&scene, NodeId::INVALID, "x"),
        None
    );
}

use crate::asset::ControlInit;
use taffy::prelude::Dimension;

fn make_progress(scene: &mut Scene, value: f32, max: f32) -> NodeId {
    let id = create_node_from_template(
        scene,
        NodeKind::ProgressBar,
        ResolvedStyle::default(),
        Some(ControlInit::Progress {
            value,
            min: 0.0,
            max,
            indeterminate: false,
        }),
    );
    make_slot_child(scene, id, SLOT_FILL);
    id
}

fn make_toggle(scene: &mut Scene, checked: bool) -> NodeId {
    create_node_from_template(
        scene,
        NodeKind::Toggle,
        ResolvedStyle::default(),
        Some(ControlInit::Toggle { checked }),
    )
}

fn make_slider(scene: &mut Scene, value: f32, min: f32, max: f32) -> NodeId {
    let id = create_node_from_template(
        scene,
        NodeKind::Slider,
        ResolvedStyle::default(),
        Some(ControlInit::Slider {
            value,
            min,
            max,
            step: 0.0,
        }),
    );
    make_slot_child(scene, id, SLOT_FILL);
    make_slot_child(scene, id, SLOT_THUMB);
    id
}

#[test]
fn progress_fill_width_reflects_value() {
    let mut scene = Scene::default();
    let id = make_progress(&mut scene, 70.0, 100.0);
    sync_control_visuals(&mut scene, id, 0.0);
    let fill = find_child_by_slot(&scene, id, SLOT_FILL).expect("progress has fill child");
    let w = scene
        .get(fill)
        .unwrap()
        .inline_override
        .taffy_style
        .size
        .width;
    assert_eq!(w, Dimension::percent(0.7), "70/100 → width:70%");
    use crate::style::dynamic::INLINE_WIDTH;
    assert_ne!(
        scene.get(fill).unwrap().inline_set.0 & INLINE_WIDTH,
        0,
        "width bit set in inline_set"
    );
}

#[test]
fn progress_fill_width_uses_aria_min_domain() {
    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::ProgressBar,
        ResolvedStyle::default(),
        Some(ControlInit::Progress {
            value: 75.0,
            min: 50.0,
            max: 100.0,
            indeterminate: false,
        }),
    );
    make_slot_child(&mut scene, id, SLOT_FILL);
    sync_control_visuals(&mut scene, id, 0.0);
    let fill = find_child_by_slot(&scene, id, SLOT_FILL).expect("progress has fill child");
    assert_eq!(
        scene
            .get(fill)
            .unwrap()
            .inline_override
            .taffy_style
            .size
            .width,
        Dimension::percent(0.5),
        "(75-50)/(100-50) → width:50%"
    );
}

#[test]
fn progress_fill_clamped_to_range() {
    let mut scene = Scene::default();
    let id = make_progress(&mut scene, 120.0, 100.0);
    sync_control_visuals(&mut scene, id, 0.0);
    let fill = find_child_by_slot(&scene, id, SLOT_FILL).unwrap();
    assert_eq!(
        scene
            .get(fill)
            .unwrap()
            .inline_override
            .taffy_style
            .size
            .width,
        Dimension::percent(1.0),
        "clamp to 100%"
    );
}

#[test]
fn progress_indeterminate_yields_fill_width_to_author_css() {
    let mut scene = Scene::default();
    let id = make_progress(&mut scene, 70.0, 100.0);
    sync_control_visuals(&mut scene, id, 0.0);
    let fill = find_child_by_slot(&scene, id, SLOT_FILL).unwrap();
    use crate::style::dynamic::INLINE_WIDTH;
    assert_ne!(
        scene.get(fill).unwrap().inline_set.0 & INLINE_WIDTH,
        0,
        "value 时代先写入 width（前置条件）"
    );

    if let Some(ControlState::Progress { indeterminate, .. }) = scene.controls.get_mut(id) {
        *indeterminate = true;
    }
    sync_control_visuals(&mut scene, id, 0.0);
    assert_eq!(
        scene.get(fill).unwrap().inline_set.0 & INLINE_WIDTH,
        0,
        "indeterminate 清 width bit，几何权归作者 CSS"
    );

    if let Some(ControlState::Progress { indeterminate, .. }) = scene.controls.get_mut(id) {
        *indeterminate = false;
    }
    sync_control_visuals(&mut scene, id, 0.0);
    assert_eq!(
        scene
            .get(fill)
            .unwrap()
            .inline_override
            .taffy_style
            .size
            .width,
        Dimension::percent(0.7),
        "退出 indeterminate 恢复 width:70%"
    );
}

#[test]
fn sync_toggle_is_noop_for_children() {
    let mut scene = Scene::default();
    let id = make_toggle(&mut scene, false);
    let kid = make_control(&mut scene, NodeKind::Container);
    append_child(&mut scene, id, kid).expect("kid attach");
    sync_control_visuals(&mut scene, id, 0.0);
    let n = scene.get(kid).unwrap();
    assert_eq!(
        n.inline_override.taffy_style.display,
        taffy::Display::Flex,
        "toggle sync 不改子节点 display（默认 Flex）"
    );
}

#[test]
fn sync_radio_is_noop_for_children() {
    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::RadioButton,
        ResolvedStyle::default(),
        Some(ControlInit::Radio {
            checked: false,
            name: "g".into(),
        }),
    );
    sync_control_visuals(&mut scene, id, 0.0);
    assert!(scene.get(id).unwrap().children.is_empty());
}

#[test]
fn slider_fill_width_reflects_value() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 25.0, 0.0, 100.0);
    sync_control_visuals(&mut scene, id, 0.0);
    let fill = find_child_by_slot(&scene, id, SLOT_FILL).expect("slider has fill child");
    assert_eq!(
        scene
            .get(fill)
            .unwrap()
            .inline_override
            .taffy_style
            .size
            .width,
        Dimension::percent(0.25),
        "25/100 → width:25%"
    );
}

#[test]
fn slider_thumb_positioned_by_transform() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    scene.get_mut(id).unwrap().layout_rect.w = 200.0;
    scene.get_mut(id).unwrap().layout_rect.h = 20.0;
    sync_control_visuals(&mut scene, id, 0.0);
    let thumb = find_child_by_slot(&scene, id, SLOT_THUMB).expect("slider has thumb child");
    let tr = scene.get(thumb).unwrap().user_transform;
    let slider_w = scene.get(id).unwrap().layout_rect.w;
    let expected = slider_w * 0.5;
    assert!(
        (tr.translate[0] - expected).abs() < 1e-4,
        "thumb x = slider_w({slider_w}) * pct(0.5) = {expected}, got {}",
        tr.translate[0]
    );
    assert!(
        (tr.translate[1] - 10.0).abs() < 1e-4,
        "thumb y 居中到 slider"
    );
}

#[test]
fn slider_thumb_author_positioning_zeroed() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    scene.get_mut(id).unwrap().layout_rect.w = 200.0;
    scene.get_mut(id).unwrap().layout_rect.h = 6.0;
    let thumb = find_child_by_slot(&scene, id, SLOT_THUMB).expect("slider has thumb child");
    {
        let tn = scene.get_mut(thumb).unwrap();
        let mut s = ResolvedStyle::default();
        crate::style::mapping::apply_decl(&mut s, "top", "-9px");
        crate::style::mapping::apply_decl(&mut s, "left", "62%");
        crate::style::mapping::apply_decl(&mut s, "margin-top", "-12px");
        crate::style::mapping::apply_decl(&mut s, "width", "24px");
        tn.style = s;
    }
    sync_control_visuals(&mut scene, id, 0.0);
    let tn = scene.get(thumb).unwrap();
    use taffy::style::LengthPercentageAuto;
    assert_eq!(
        tn.style.taffy_style.inset.top,
        LengthPercentageAuto::length(0.0)
    );
    assert_eq!(
        tn.style.taffy_style.inset.left,
        LengthPercentageAuto::length(0.0)
    );
    assert_eq!(
        tn.style.taffy_style.margin.top,
        LengthPercentageAuto::length(0.0)
    );
    assert_eq!(
        tn.style.taffy_style.size.width,
        taffy::style::Dimension::length(24.0)
    );
    assert!((tn.user_transform.translate[1] - 3.0).abs() < 1e-4);
}

#[test]
fn sync_control_visuals_noop_for_non_control_node() {
    let mut scene = Scene::default();
    let id = make_control(&mut scene, NodeKind::Container);
    sync_control_visuals(&mut scene, id, 0.0);
    assert!(scene.get(id).unwrap().children.is_empty());
}

fn make_dropdown_with_options(scene: &mut Scene, option_texts: &[&str], selected: u32) -> NodeId {
    let id = create_node_from_template(
        scene,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        Some(ControlInit::Dropdown {
            selected_index: selected,
            option_values: Vec::new(),
        }),
    );
    let value = make_slot_child(scene, id, SLOT_VALUE);
    let value_text_node =
        create_node_from_template(scene, NodeKind::TextNode, ResolvedStyle::default(), None);
    append_child(scene, value, value_text_node).expect("value text append");
    let listbox = make_role_child(scene, id, ROLE_LISTBOX);
    for &t in option_texts {
        let opt =
            create_node_from_template(scene, NodeKind::OptionItem, ResolvedStyle::default(), None);
        scene.text_contents.insert(opt, t.to_string());
        append_child(scene, listbox, opt).expect("option append");
    }
    reparent_options_into_popup(scene, id);
    id
}

fn value_text(scene: &Scene, select: NodeId) -> String {
    let value = find_child_by_slot(scene, select, SLOT_VALUE).expect("value slot present");
    let text_node = scene
        .get(value)
        .unwrap()
        .children
        .iter()
        .find(|&&c| scene.get(c).is_some_and(|n| n.kind == NodeKind::TextNode))
        .copied()
        .expect("value slot has a TextNode child");
    scene
        .text_contents
        .get(&text_node)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn sync_dropdown_shows_selected_option_text_in_value() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A", "B", "C"], 1);
    sync_control_visuals(&mut scene, sel, 0.0);
    assert_eq!(
        value_text(&scene, sel),
        "B",
        "value shows selected option text"
    );
}

#[test]
fn empty_dropdown_value_slot_displays_selection_and_reuses_its_text() {
    let mut scene = Scene::default();
    let select = make_dropdown_with_options(&mut scene, &["First", "Next"], 0);
    let slot = find_child_by_slot(&scene, select, SLOT_VALUE).unwrap();
    let placeholder = scene.get(slot).unwrap().children[0];
    crate::scene::dynamic::remove_child(&mut scene, slot, placeholder).unwrap();
    sync_control_visuals(&mut scene, select, 0.0);
    assert_eq!(value_text(&scene, select), "First");
    let created = scene.get(slot).unwrap().children.clone();
    if let Some(ControlState::Dropdown { selected_index, .. }) = scene.controls.get_mut(select) {
        *selected_index = 1;
    }
    sync_control_visuals(&mut scene, select, 0.0);
    assert_eq!(value_text(&scene, select), "Next");
    assert_eq!(scene.get(slot).unwrap().children, created);
}

#[test]
fn sync_dropdown_value_text_tracks_selected_index_change() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A", "B", "C"], 0);
    sync_control_visuals(&mut scene, sel, 0.0);
    assert_eq!(value_text(&scene, sel), "A");
    if let Some(ControlState::Dropdown { selected_index, .. }) = scene.controls.get_mut(sel) {
        *selected_index = 2;
    }
    sync_control_visuals(&mut scene, sel, 0.0);
    assert_eq!(value_text(&scene, sel), "C", "re-sync after index change");
}

#[test]
fn sync_dropdown_selected_index_out_of_range_yields_empty() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A", "B"], 0);
    if let Some(ControlState::Dropdown { selected_index, .. }) = scene.controls.get_mut(sel) {
        *selected_index = 99;
    }
    sync_control_visuals(&mut scene, sel, 0.0);
    assert_eq!(
        value_text(&scene, sel),
        "",
        "out-of-range index → empty value text"
    );
}

#[test]
fn sync_dropdown_option_text_from_child_text_node() {
    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        Some(ControlInit::Dropdown {
            selected_index: 0,
            option_values: Vec::new(),
        }),
    );
    let value = make_slot_child(&mut scene, id, SLOT_VALUE);
    let value_text_node = create_node_from_template(
        &mut scene,
        NodeKind::TextNode,
        ResolvedStyle::default(),
        None,
    );
    append_child(&mut scene, value, value_text_node).expect("value text append");
    let listbox = make_role_child(&mut scene, id, ROLE_LISTBOX);
    let opt = create_node_from_template(
        &mut scene,
        NodeKind::OptionItem,
        ResolvedStyle::default(),
        None,
    );
    let txt = create_node_from_template(
        &mut scene,
        NodeKind::TextNode,
        ResolvedStyle::default(),
        None,
    );
    scene.text_contents.insert(txt, "Deep".into());
    append_child(&mut scene, opt, txt).expect("text append");
    append_child(&mut scene, listbox, opt).expect("option append");
    sync_control_visuals(&mut scene, id, 0.0);
    assert_eq!(
        value_text(&scene, id),
        "Deep",
        "collects text from option subtree"
    );
}

#[test]
fn dropdown_popup_stays_below_when_fits() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A"], 0);
    let popup = find_child_by_role_recursive(&scene, sel, ROLE_LISTBOX).unwrap();
    scene.get_mut(sel).unwrap().layout_rect.h = 30.0;
    scene.get_mut(sel).unwrap().layout_rect.y = 100.0;
    scene.get_mut(popup).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 40.0,
        w: 100.0,
        h: 80.0,
    };
    if let Some(ControlState::Dropdown { open, .. }) = scene.controls.get_mut(sel) {
        *open = true;
    }
    sync_control_visuals(&mut scene, sel, 720.0);
    let t = scene.get(popup).unwrap().user_transform.translate;
    assert_eq!(
        t[1],
        100.0 + 30.0 - 40.0,
        "下方展开：ty = combo_y+sel_h-static_y"
    );
    assert!(
        !scene.get(popup).unwrap().inline_set.0 & crate::style::dynamic::INLINE_MAX_HEIGHT != 0
    );
}

#[test]
fn dropdown_popup_flips_up_near_viewport_bottom() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A"], 0);
    let popup = find_child_by_role_recursive(&scene, sel, ROLE_LISTBOX).unwrap();
    scene.get_mut(sel).unwrap().layout_rect.h = 30.0;
    scene.get_mut(sel).unwrap().layout_rect.y = 650.0;
    scene.get_mut(popup).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 40.0,
        w: 100.0,
        h: 100.0,
    };
    if let Some(ControlState::Dropdown { open, .. }) = scene.controls.get_mut(sel) {
        *open = true;
    }
    sync_control_visuals(&mut scene, sel, 720.0);
    let t = scene.get(popup).unwrap().user_transform.translate;
    assert_eq!(t[1], 650.0 - 100.0 - 40.0, "上翻：popup 底贴 select 顶");
}

#[test]
fn dropdown_popup_shrinks_when_neither_direction_fits() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A"], 0);
    let popup = find_child_by_role_recursive(&scene, sel, ROLE_LISTBOX).unwrap();
    scene.get_mut(sel).unwrap().layout_rect.h = 30.0;
    scene.get_mut(sel).unwrap().layout_rect.y = 360.0;
    scene.get_mut(popup).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 40.0,
        w: 100.0,
        h: 800.0,
    };
    if let Some(ControlState::Dropdown { open, .. }) = scene.controls.get_mut(sel) {
        *open = true;
    }
    sync_control_visuals(&mut scene, sel, 720.0);
    let n = scene.get(popup).unwrap();
    assert_eq!(n.user_transform.translate[1], -40.0, "收缩：top 贴视口顶");
    let set = n.inline_set.0;
    assert!(
        set & crate::style::dynamic::INLINE_MAX_HEIGHT != 0,
        "max-height 覆写置位"
    );
    assert!(
        set & crate::style::dynamic::INLINE_OVERFLOW_Y != 0,
        "overflow-y 覆写置位"
    );
    if let Some(ControlState::Dropdown { open, .. }) = scene.controls.get_mut(sel) {
        *open = false;
    }
    sync_control_visuals(&mut scene, sel, 720.0);
    let set = scene.get(popup).unwrap().inline_set.0;
    assert_eq!(
        set & crate::style::dynamic::INLINE_MAX_HEIGHT,
        0,
        "收起清 max-height"
    );
    assert_eq!(
        set & crate::style::dynamic::INLINE_OVERFLOW_Y,
        0,
        "收起清 overflow-y"
    );
}

#[test]
fn sync_dropdown_open_toggles_popup_display() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A"], 0);
    sync_control_visuals(&mut scene, sel, 0.0);
    let popup = find_child_by_role_recursive(&scene, sel, ROLE_LISTBOX).expect("listbox present");
    assert_eq!(
        scene
            .get(popup)
            .unwrap()
            .inline_override
            .taffy_style
            .display,
        taffy::Display::None,
        "closed → display:none"
    );
    if let Some(ControlState::Dropdown { open, .. }) = scene.controls.get_mut(sel) {
        *open = true;
    }
    sync_control_visuals(&mut scene, sel, 0.0);
    assert_eq!(
        scene
            .get(popup)
            .unwrap()
            .inline_override
            .taffy_style
            .display,
        taffy::Display::Block,
        "open → display:block"
    );
}

fn make_tab_child(scene: &mut Scene, parent: NodeId, aria_controls: &str) -> NodeId {
    let id = create_node_from_template(scene, NodeKind::Tab, ResolvedStyle::default(), None);
    append_child(scene, parent, id).expect("fresh tab has no parent");
    scene.roles.insert(
        id,
        RoleInfo {
            role: Some(ROLE_TAB.to_string()),
            slots: Default::default(),
            attrs: vec![("aria-controls".to_string(), aria_controls.to_string())],
        },
    );
    id
}

fn make_panel(scene: &mut Scene, id_str: &str) -> NodeId {
    let id = create_node_from_template(scene, NodeKind::Container, ResolvedStyle::default(), None);
    scene.get_mut(id).unwrap().id_attr = Some(id_str.to_string());
    id
}

#[test]
fn tablist_panel_display_follows_selected_index() {
    let mut scene = Scene::default();
    let tl = create_node_from_template(
        &mut scene,
        NodeKind::TabList,
        ResolvedStyle::default(),
        Some(ControlInit::TabList {
            selected_index: 0,
            manual: false,
        }),
    );
    let _t0 = make_tab_child(&mut scene, tl, "pa");
    let _t1 = make_tab_child(&mut scene, tl, "pb");
    let pa = make_panel(&mut scene, "pa");
    let pb = make_panel(&mut scene, "pb");

    sync_control_visuals(&mut scene, tl, 0.0);
    assert_eq!(
        scene.get(pa).unwrap().inline_set.0 & crate::style::dynamic::INLINE_DISPLAY,
        0,
        "selected_index=0 → pa 激活：不覆写 display（bit 清，回落作者 CSS）"
    );
    assert_eq!(
        scene.get(pb).unwrap().inline_override.taffy_style.display,
        taffy::Display::None,
        "selected_index=0 → pb 非激活 hidden"
    );

    if let Some(ControlState::TabList { selected_index, .. }) = scene.controls.get_mut(tl) {
        *selected_index = 1;
    }
    sync_control_visuals(&mut scene, tl, 0.0);
    assert_eq!(
        scene.get(pa).unwrap().inline_override.taffy_style.display,
        taffy::Display::None,
        "selected_index=1 → pa 非激活 hidden"
    );
    assert_eq!(
        scene.get(pb).unwrap().inline_set.0 & crate::style::dynamic::INLINE_DISPLAY,
        0,
        "selected_index=1 → pb 激活：不覆写 display（bit 清，回落作者 CSS）"
    );
}

#[test]
fn tablist_r1_missing_aria_controls_and_missing_panel_skip_cleanly() {
    let mut scene = Scene::default();
    let tl = create_node_from_template(
        &mut scene,
        NodeKind::TabList,
        ResolvedStyle::default(),
        Some(ControlInit::TabList {
            selected_index: 0,
            manual: false,
        }),
    );
    let _t_no_controls = make_role_child(&mut scene, tl, ROLE_TAB);
    let _t_ghost = make_tab_child(&mut scene, tl, "ghost");
    let _t_ok = make_tab_child(&mut scene, tl, "ok");
    let ok = make_panel(&mut scene, "ok");

    sync_control_visuals(&mut scene, tl, 0.0);
    assert_eq!(
        scene.get(ok).unwrap().inline_override.taffy_style.display,
        taffy::Display::None,
        "合法非激活 panel 仍切 none（前两个 tab 的 R1 跳过不影响它）"
    );
}

fn tablist_click_scene(num_tabs: usize, selected_index: usize) -> (Scene, NodeId, Vec<NodeId>) {
    let mut s = Scene::default();
    let tl = create_node_from_template(
        &mut s,
        NodeKind::TabList,
        ResolvedStyle::default(),
        Some(ControlInit::TabList {
            manual: false,
            selected_index: selected_index as u32,
        }),
    );
    let mut tab_ids = Vec::new();
    for i in 0..num_tabs {
        let tab = make_tab_child(&mut s, tl, &format!("p{i}"));
        s.get_mut(tab).unwrap().layout_rect = Rect {
            x: (i as f32) * 80.0,
            y: 0.0,
            w: 80.0,
            h: 30.0,
        };
        tab_ids.push(tab);
    }
    (s, tl, tab_ids)
}

#[test]
fn click_tab_sets_selected_index_and_emits() {
    let (mut s, tl, _tabs) = tablist_click_scene(2, 0);
    let events = on_pointer_down(&mut s, tl, [100.0, 15.0]);
    assert!(
        matches!(
            s.controls.get(tl),
            Some(ControlState::TabList {
                selected_index: 1,
                ..
            })
        ),
        "点 tab1 → selected_index=1"
    );
    assert!(
        events.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED
            && e.target.0 == tl.0
            && e.signal == Signal::Selection(1)),
        "发 SelectionChanged@tablist，payload touch_id=新 index 1"
    );
}

#[test]
fn click_active_tab_emits_no_event() {
    let (mut s, tl, _tabs) = tablist_click_scene(2, 0);
    let events = on_pointer_down(&mut s, tl, [40.0, 15.0]);
    assert!(
        matches!(
            s.controls.get(tl),
            Some(ControlState::TabList {
                selected_index: 0,
                ..
            })
        ),
        "点已激活 tab0 → selected_index 不变（仍 0）"
    );
    assert!(
        !events.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED),
        "点已激活 tab → 不发 SelectionChanged（changed-guard）"
    );
}

#[test]
fn click_tablist_padding_noop() {
    let (mut s, tl, _tabs) = tablist_click_scene(2, 0);
    let events = on_pointer_down(&mut s, tl, [300.0, 40.0]);
    assert!(
        matches!(
            s.controls.get(tl),
            Some(ControlState::TabList {
                selected_index: 0,
                ..
            })
        ),
        "点 tablist padding → selected_index 不变"
    );
    assert!(
        !events.iter().any(|e| e.kind() == EVT_SELECTION_CHANGED),
        "点 padding → 不发事件"
    );
}

fn direct_option_children(scene: &Scene, select: NodeId) -> Vec<NodeId> {
    scene
        .get(select)
        .map(|n| n.children.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|&cid| {
            scene
                .get(cid)
                .is_some_and(|c| c.kind == NodeKind::OptionItem)
        })
        .collect()
}

fn popup_option_children(scene: &Scene, select: NodeId) -> Vec<NodeId> {
    let popup = find_child_by_role_recursive(scene, select, ROLE_LISTBOX).expect("listbox present");
    scene
        .get(popup)
        .map(|n| n.children.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|&cid| {
            scene
                .get(cid)
                .is_some_and(|c| c.kind == NodeKind::OptionItem)
        })
        .collect()
}

#[test]
fn reparent_moves_options_from_combobox_into_listbox() {
    let mut scene = Scene::default();
    let sel = create_node_from_template(
        &mut scene,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        Some(ControlInit::Dropdown {
            selected_index: 0,
            option_values: Vec::new(),
        }),
    );
    let listbox = make_role_child(&mut scene, sel, ROLE_LISTBOX);
    let mut opts = vec![];
    for t in ["A", "B", "C"] {
        let opt = create_node_from_template(
            &mut scene,
            NodeKind::OptionItem,
            ResolvedStyle::default(),
            None,
        );
        scene.text_contents.insert(opt, t.into());
        append_child(&mut scene, sel, opt).unwrap();
        opts.push(opt);
    }
    assert_eq!(direct_option_children(&scene, sel), opts);
    assert!(scene.get(listbox).unwrap().children.is_empty());
    reparent_options_into_popup(&mut scene, sel);
    assert!(
        direct_option_children(&scene, sel).is_empty(),
        "combobox 不再含 OptionItem 直接子"
    );
    assert_eq!(
        popup_option_children(&scene, sel),
        opts,
        "option 移进 listbox 且保序"
    );
    for &opt in &opts {
        assert_eq!(scene.get(opt).unwrap().parent, Some(listbox));
    }
}

#[test]
fn reparent_preserves_option_order() {
    let mut scene = Scene::default();
    let sel = create_node_from_template(
        &mut scene,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        Some(ControlInit::Dropdown {
            selected_index: 0,
            option_values: Vec::new(),
        }),
    );
    make_role_child(&mut scene, sel, ROLE_LISTBOX);
    let texts = ["alpha", "beta", "gamma", "delta", "epsilon"];
    for t in texts {
        let opt = create_node_from_template(
            &mut scene,
            NodeKind::OptionItem,
            ResolvedStyle::default(),
            None,
        );
        scene.text_contents.insert(opt, t.into());
        append_child(&mut scene, sel, opt).unwrap();
    }
    reparent_options_into_popup(&mut scene, sel);
    let popup_kids = popup_option_children(&scene, sel);
    assert_eq!(popup_kids.len(), texts.len());
    for (i, &opt) in popup_kids.iter().enumerate() {
        assert_eq!(
            scene.text_contents.get(&opt).map(|s| s.as_str()),
            Some(texts[i]),
            "第 {i} 个 option 须是 `{}`（声明顺序），顺序乱了",
            texts[i]
        );
    }
}

#[test]
fn reparent_is_idempotent() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A", "B"], 0);
    let after_first = popup_option_children(&scene, sel);
    reparent_options_into_popup(&mut scene, sel);
    reparent_options_into_popup(&mut scene, sel);
    assert_eq!(
        popup_option_children(&scene, sel),
        after_first,
        "幂等：重复 reparent 不改 popup 内容"
    );
}

#[test]
fn reparent_no_listbox_is_noop() {
    let mut scene = Scene::default();
    let sel = create_node_from_template(
        &mut scene,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        None,
    );
    let opt = create_node_from_template(
        &mut scene,
        NodeKind::OptionItem,
        ResolvedStyle::default(),
        None,
    );
    append_child(&mut scene, sel, opt).unwrap();
    reparent_options_into_popup(&mut scene, sel);
    assert_eq!(
        direct_option_children(&scene, sel),
        vec![opt],
        "无 listbox → option 留在 combobox（不误移）"
    );
}

#[test]
fn nth_option_text_reads_options_from_popup() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A", "B", "C"], 2);
    assert_eq!(nth_option_text(&scene, sel, 0).as_deref(), Some("A"));
    assert_eq!(nth_option_text(&scene, sel, 1).as_deref(), Some("B"));
    assert_eq!(nth_option_text(&scene, sel, 2).as_deref(), Some("C"));
    assert!(nth_option_text(&scene, sel, 3).is_none());
}

#[test]
fn nth_option_text_returns_none_when_options_are_select_direct_children() {
    let mut scene = Scene::default();
    let sel = create_node_from_template(
        &mut scene,
        NodeKind::Dropdown,
        ResolvedStyle::default(),
        Some(ControlInit::Dropdown {
            selected_index: 0,
            option_values: Vec::new(),
        }),
    );
    let opt = create_node_from_template(
        &mut scene,
        NodeKind::OptionItem,
        ResolvedStyle::default(),
        None,
    );
    scene.text_contents.insert(opt, "A".into());
    append_child(&mut scene, sel, opt).unwrap();
    assert!(
        nth_option_text(&scene, sel, 0).is_none(),
        "option 不在 popup 里 → nth_option_text 返 None（严格扫 popup）"
    );
}

#[test]
fn option_value_and_selected_derive_from_parent_state() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["English", "中文", "日本語"], 2);
    if let Some(ControlState::Dropdown { option_values, .. }) = scene.controls.get_mut(sel) {
        *option_values = vec![Some("en".into()), None, Some("ja".into())];
    }
    let opts: Vec<NodeId> = find_child_by_role_recursive(&scene, sel, ROLE_LISTBOX)
        .and_then(|lb| scene.get(lb).map(|n| n.children.clone()))
        .unwrap_or_default()
        .into_iter()
        .filter(|&c| scene.get(c).is_some_and(|n| n.kind == NodeKind::OptionItem))
        .collect();
    assert_eq!(opts.len(), 3);

    assert_eq!(dropdown_selected_value(&scene, sel).as_deref(), Some("ja"));
    assert_eq!(option_value(&scene, opts[0]).as_deref(), Some("en"));
    assert_eq!(
        option_value(&scene, opts[1]).as_deref(),
        Some("中文"),
        "absent value → falls back to option text"
    );
    assert_eq!(option_selected(&scene, opts[0]), Some(false));
    assert_eq!(option_selected(&scene, opts[2]), Some(true));

    assert!(dropdown_selected_value(&scene, opts[0]).is_none());
    assert!(option_value(&scene, sel).is_none());
    assert!(option_selected(&scene, sel).is_none());
}

#[test]
fn dropdown_selected_value_falls_back_to_text_without_values() {
    let mut scene = Scene::default();
    let sel = make_dropdown_with_options(&mut scene, &["A", "B"], 1);
    assert_eq!(dropdown_selected_value(&scene, sel).as_deref(), Some("B"));
}

#[test]
fn fallback_option_values_collapse_only_html_ascii_whitespace() {
    let mut scene = Scene::default();
    let select = make_dropdown_with_options(&mut scene, &["\n  Team\t A\u{00a0}B \r\n", "X"], 0);
    let options = dropdown_option_list(&scene, select);
    assert_eq!(
        dropdown_selected_value(&scene, select).as_deref(),
        Some("Team A\u{00a0}B")
    );
    assert_eq!(
        option_value(&scene, options[0].0).as_deref(),
        Some("Team A\u{00a0}B")
    );
    if let Some(ControlState::Dropdown { option_values, .. }) = scene.controls.get_mut(select) {
        *option_values = vec![Some("  explicit  ".into())];
    }
    assert_eq!(
        dropdown_selected_value(&scene, select).as_deref(),
        Some("  explicit  ")
    );
}

#[test]
fn tab_selected_derives_from_parent_tablist() {
    let mut scene = Scene::default();
    let tl = create_node_from_template(
        &mut scene,
        NodeKind::TabList,
        ResolvedStyle::default(),
        Some(ControlInit::TabList {
            selected_index: 1,
            manual: false,
        }),
    );
    let t0 = make_role_child(&mut scene, tl, ROLE_TAB);
    let t1 = make_role_child(&mut scene, tl, ROLE_TAB);
    assert_eq!(tab_selected(&scene, t0), Some(false));
    assert_eq!(tab_selected(&scene, t1), Some(true));
    if let Some(ControlState::TabList { selected_index, .. }) = scene.controls.get_mut(tl) {
        *selected_index = 0;
    }
    assert_eq!(tab_selected(&scene, t0), Some(true));
    assert_eq!(tab_selected(&scene, t1), Some(false));
    assert!(tab_selected(&scene, tl).is_none());
}

use crate::scene::node::Rect;

fn make_radio(scene: &mut Scene, name: &str, checked: bool) -> NodeId {
    create_node_from_template(
        scene,
        NodeKind::RadioButton,
        ResolvedStyle::default(),
        Some(ControlInit::Radio {
            checked,
            name: name.into(),
        }),
    )
}

fn set_slider_rect(scene: &mut Scene, slider: NodeId, x: f32, y: f32, w: f32, h: f32) {
    scene.get_mut(slider).unwrap().layout_rect = Rect { x, y, w, h };
}

#[test]
fn toggle_click_flips_checked() {
    let mut scene = Scene::default();
    let id = make_toggle(&mut scene, false);
    let events = on_pointer_down(&mut scene, id, [0.0, 0.0]);
    assert!(!events.is_empty(), "toggle down is handled");
    assert!(matches!(
        scene.controls.get(id),
        Some(ControlState::Toggle { checked: true })
    ));
}

#[test]
fn toggle_click_flips_back_to_unchecked() {
    let mut scene = Scene::default();
    let id = make_toggle(&mut scene, true);
    on_pointer_down(&mut scene, id, [0.0, 0.0]);
    assert!(matches!(
        scene.controls.get(id),
        Some(ControlState::Toggle { checked: false })
    ));
}

#[test]
fn radio_click_mutually_exclusive() {
    let mut scene = Scene::default();
    let a = make_radio(&mut scene, "g", false);
    let b = make_radio(&mut scene, "g", false);
    on_pointer_down(&mut scene, a, [0.0, 0.0]);
    assert!(matches!(
        scene.controls.get(a),
        Some(ControlState::Radio { checked: true, .. })
    ));
    on_pointer_down(&mut scene, b, [0.0, 0.0]);
    assert!(matches!(
        scene.controls.get(a),
        Some(ControlState::Radio { checked: false, .. })
    ));
    assert!(matches!(
        scene.controls.get(b),
        Some(ControlState::Radio { checked: true, .. })
    ));
}

#[test]
fn radio_different_names_are_independent() {
    let mut scene = Scene::default();
    let a = make_radio(&mut scene, "g1", false);
    let b = make_radio(&mut scene, "g2", false);
    on_pointer_down(&mut scene, a, [0.0, 0.0]);
    on_pointer_down(&mut scene, b, [0.0, 0.0]);
    assert!(matches!(
        scene.controls.get(a),
        Some(ControlState::Radio { checked: true, .. })
    ));
    assert!(matches!(
        scene.controls.get(b),
        Some(ControlState::Radio { checked: true, .. })
    ));
}

#[test]
fn slider_drag_changes_value() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    set_slider_rect(&mut scene, id, 0.0, 0.0, 200.0, 20.0);
    on_pointer_down(&mut scene, id, [100.0, 10.0]);
    on_pointer_move(&mut scene, id, [150.0, 10.0], true);
    let v = match scene.controls.get(id) {
        Some(ControlState::Slider { value, .. }) => *value,
        _ => 0.0,
    };
    assert!((v - 75.0).abs() < 1.0, "expected ~75, got {v}");
}

#[test]
fn slider_value_step_quantized() {
    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::Slider,
        ResolvedStyle::default(),
        Some(ControlInit::Slider {
            value: 50.0,
            min: 0.0,
            max: 100.0,
            step: 10.0,
        }),
    );
    set_slider_rect(&mut scene, id, 0.0, 0.0, 100.0, 20.0);
    on_pointer_down(&mut scene, id, [73.0, 10.0]);
    let v = match scene.controls.get(id) {
        Some(ControlState::Slider { value, .. }) => *value,
        _ => 0.0,
    };
    assert!((v - 70.0).abs() < 0.01, "expected 70 (step=10), got {v}");
}

#[test]
fn slider_down_sets_dragging_up_clears() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    set_slider_rect(&mut scene, id, 0.0, 0.0, 200.0, 20.0);
    assert!(matches!(
        scene.controls.get(id),
        Some(ControlState::Slider {
            dragging: false,
            ..
        })
    ));
    on_pointer_down(&mut scene, id, [100.0, 10.0]);
    assert!(matches!(
        scene.controls.get(id),
        Some(ControlState::Slider { dragging: true, .. })
    ));
    on_pointer_up(&mut scene, id);
    assert!(matches!(
        scene.controls.get(id),
        Some(ControlState::Slider {
            dragging: false,
            ..
        })
    ));
}

#[test]
fn slider_move_ignored_when_not_dragging() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    set_slider_rect(&mut scene, id, 0.0, 0.0, 200.0, 20.0);
    on_pointer_move(&mut scene, id, [150.0, 10.0], true);
    let v = match scene.controls.get(id) {
        Some(ControlState::Slider { value, .. }) => *value,
        _ => 0.0,
    };
    assert!(
        (v - 50.0).abs() < 0.01,
        "value unchanged without down, got {v}"
    );
}

#[test]
fn slider_value_clamped_to_range() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    set_slider_rect(&mut scene, id, 0.0, 0.0, 100.0, 20.0);
    on_pointer_down(&mut scene, id, [-50.0, 10.0]);
    let v = match scene.controls.get(id) {
        Some(ControlState::Slider { value, .. }) => *value,
        _ => 0.0,
    };
    assert!((v - 0.0).abs() < 0.01, "clamped to min, got {v}");
}

#[test]
fn on_pointer_down_noop_for_non_control() {
    let mut scene = Scene::default();
    let id = make_control(&mut scene, NodeKind::Container);
    assert!(
        on_pointer_down(&mut scene, id, [0.0, 0.0]).is_empty(),
        "non-control produces no events"
    );
}

#[test]
fn malformed_slider_min_gt_max_does_not_panic_on_interaction() {
    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::Slider,
        ResolvedStyle::default(),
        Some(ControlInit::Slider {
            value: 50.0,
            min: 100.0,
            max: 0.0,
            step: 1.0,
        }),
    );
    set_slider_rect(&mut scene, id, 0.0, 0.0, 100.0, 20.0);
    let _ = on_pointer_down(&mut scene, id, [50.0, 10.0]);
    let _ = on_pointer_move(&mut scene, id, [80.0, 10.0], true);
    let _ = on_pointer_up(&mut scene, id);
    assert!(
        matches!(scene.controls.get(id), Some(ControlState::Slider { min, max, .. }) if min <= max),
        "sanitize 保证 min<=max"
    );
}

#[test]
fn malformed_progress_negative_max_sanitized() {
    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::ProgressBar,
        ResolvedStyle::default(),
        Some(ControlInit::Progress {
            value: 30.0,
            min: -10.0,
            max: -5.0,
            indeterminate: false,
        }),
    );
    sync_control_visuals(&mut scene, id, 0.0);
    match scene.controls.get(id) {
        Some(ControlState::Progress {
            value, min, max, ..
        }) => {
            assert!(*max >= *min, "max sanitized to >=min, got {min}..{max}");
            assert!((value - -5.0).abs() < 1e-6, "value clamped into [-10,-5]");
        }
        _ => panic!("progress state exists"),
    }
}

#[test]
fn find_control_at_walks_to_ancestor() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    let thumb = find_child_by_slot(&scene, id, SLOT_THUMB).expect("slider has thumb");
    assert_eq!(find_control_at(&scene, Some(thumb)), Some(id));
    assert_eq!(find_control_at(&scene, Some(id)), Some(id));
    assert_eq!(find_control_at(&scene, None), None);
}

#[test]
fn find_control_at_skips_non_control_chain() {
    let mut scene = Scene::default();
    let id = make_control(&mut scene, NodeKind::Container);
    assert_eq!(find_control_at(&scene, Some(id)), None);
}

#[test]
fn occupies_gesture_only_for_slider() {
    let mut scene = Scene::default();
    let slider = make_slider(&mut scene, 0.0, 0.0, 100.0);
    let toggle = make_toggle(&mut scene, false);
    let radio = make_radio(&mut scene, "g", false);
    let progress = make_progress(&mut scene, 0.0, 100.0);
    assert!(occupies_gesture(&scene, slider, true));
    assert!(!occupies_gesture(&scene, toggle, true));
    assert!(!occupies_gesture(&scene, radio, true));
    assert!(!occupies_gesture(&scene, progress, true));
}

#[test]
fn occupies_gesture_false_for_disabled_slider() {
    let mut scene = Scene::default();
    let slider = make_slider(&mut scene, 0.0, 0.0, 100.0);
    assert!(
        occupies_gesture(&scene, slider, true),
        "enabled slider 占据手势"
    );
    scene
        .get_mut(slider)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    assert!(
        !occupies_gesture(&scene, slider, true),
        "disabled slider 不占据手势（不抑制 scroll）"
    );
}

use crate::input::{EVT_CHANGE_COMMITTED, EVT_CHECKED_CHANGED, EVT_VALUE_CHANGED};

#[test]
fn toggle_click_emits_checked_changed() {
    let mut scene = Scene::default();
    let id = make_toggle(&mut scene, false);
    let events = on_pointer_down(&mut scene, id, [0.0, 0.0]);
    let hits: Vec<_> = events
        .iter()
        .filter(|e| e.kind() == EVT_CHECKED_CHANGED && e.target.0 == id.0)
        .collect();
    assert_eq!(hits.len(), 1, "exactly one CheckedChanged for the toggle");
    assert_eq!(hits[0].signal, Signal::Checked(true));
}

#[test]
fn toggle_uncheck_emits_false_payload() {
    let mut scene = Scene::default();
    let id = make_toggle(&mut scene, true);
    let events = on_pointer_down(&mut scene, id, [0.0, 0.0]);
    let hit = events
        .iter()
        .find(|e| e.kind() == EVT_CHECKED_CHANGED && e.target.0 == id.0)
        .expect("emits CheckedChanged");
    assert_eq!(hit.signal, Signal::Checked(false));
}

#[test]
fn radio_click_emits_checked_changed() {
    let mut scene = Scene::default();
    let a = make_radio(&mut scene, "g", false);
    let events = on_pointer_down(&mut scene, a, [0.0, 0.0]);
    let hits: Vec<_> = events
        .iter()
        .filter(|e| e.kind() == EVT_CHECKED_CHANGED && e.target.0 == a.0)
        .collect();
    assert_eq!(
        hits.len(),
        1,
        "exactly one CheckedChanged for selected radio"
    );
    assert_eq!(hits[0].signal, Signal::Checked(true));
}

#[test]
fn slider_drag_emits_value_changed() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    set_slider_rect(&mut scene, id, 0.0, 0.0, 200.0, 20.0);
    let _ = on_pointer_down(&mut scene, id, [100.0, 10.0]);
    let events = on_pointer_move(&mut scene, id, [150.0, 10.0], true);
    let hit = events
        .iter()
        .find(|e| e.kind() == EVT_VALUE_CHANGED && e.target.0 == id.0)
        .expect("emits ValueChanged on drag");
    assert!(matches!(hit.signal, Signal::ValueChanged(v) if (v - 75.0).abs() < 1.0));
}

#[test]
fn slider_no_spurious_value_changed_on_no_change() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    set_slider_rect(&mut scene, id, 0.0, 0.0, 200.0, 20.0);
    let events = on_pointer_down(&mut scene, id, [100.0, 10.0]);
    assert!(
        events.iter().all(|e| e.kind() != EVT_VALUE_CHANGED),
        "no ValueChanged when value unchanged"
    );
}

#[test]
fn slider_up_emits_change_committed() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    set_slider_rect(&mut scene, id, 0.0, 0.0, 200.0, 20.0);
    let _ = on_pointer_down(&mut scene, id, [100.0, 10.0]);
    let _ = on_pointer_move(&mut scene, id, [160.0, 10.0], true);
    let events = on_pointer_up(&mut scene, id);
    let hit = events
        .iter()
        .find(|e| e.kind() == EVT_CHANGE_COMMITTED && e.target.0 == id.0)
        .expect("emits ChangeCommitted on up after drag");
    assert!(matches!(hit.signal, Signal::ValueCommitted(v) if (v - 80.0).abs() < 1.0));
}

#[test]
fn slider_up_without_drag_emits_nothing() {
    let mut scene = Scene::default();
    let id = make_slider(&mut scene, 50.0, 0.0, 100.0);
    let events = on_pointer_up(&mut scene, id);
    assert!(
        events.iter().all(|e| e.kind() != EVT_CHANGE_COMMITTED),
        "no ChangeCommitted without a drag"
    );
}

fn make_scene_with_textfield(text: &str) -> (Scene, NodeId) {
    let font_data = crate::test_fonts::DEJAVU.to_vec();
    let mut fonts = crate::text::layout::FontTable::new();
    fonts.register("DejaVu", font_data, true).unwrap();

    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::TextField,
        ResolvedStyle::default(),
        Some(crate::asset::ControlInit::TextField(
            crate::asset::EditInit {
                value: text.to_string(),
                placeholder: String::new(),
                max_length: None,
                readonly: false,
            },
        )),
    );
    scene.get_mut(id).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 10.0,
        w: 200.0,
        h: 30.0,
    };

    scene.get_mut(id).unwrap().style.white_space = crate::style::resolved::WhiteSpace::Nowrap;
    let style = scene.get(id).unwrap().style.clone();
    let stack = fonts.stack_for(style.font_family.as_deref());
    let off_left = crate::render::resolve_lp(style.taffy_style.border.left)
        + crate::render::resolve_lp(style.taffy_style.padding.left);
    let off_right = crate::render::resolve_lp(style.taffy_style.border.right)
        + crate::render::resolve_lp(style.taffy_style.padding.right);
    let lr = scene.get(id).unwrap().layout_rect;
    let content_w = (lr.w - off_left - off_right).max(0.0);
    let layout = crate::text::layout::measure_text(
        text,
        style.font_size,
        style.effective_line_height(),
        style.letter_spacing,
        style.text_align,
        crate::style::resolved::control_wrap_control(&style),
        Some(content_w),
        &stack,
        style.color,
        crate::text::rich::weight_from_font_weight(style.font_weight),
    );
    scene.text_layouts[id.index()] = Some(layout);
    (scene, id)
}

fn make_scene_with_textarea(text: &str) -> (Scene, NodeId) {
    let font_data = crate::test_fonts::DEJAVU.to_vec();
    let mut fonts = crate::text::layout::FontTable::new();
    fonts.register("DejaVu", font_data, true).unwrap();

    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::TextArea,
        ResolvedStyle::default(),
        Some(crate::asset::ControlInit::TextArea(
            crate::asset::EditInit {
                value: text.to_string(),
                placeholder: String::new(),
                max_length: None,
                readonly: false,
            },
        )),
    );
    scene.get_mut(id).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 10.0,
        w: 200.0,
        h: 90.0,
    };
    let style = scene.get(id).unwrap().style.clone();
    let stack = fonts.stack_for(style.font_family.as_deref());
    let layout = crate::text::layout::measure_text(
        text,
        style.font_size,
        style.effective_line_height(),
        style.letter_spacing,
        style.text_align,
        crate::style::resolved::control_wrap_control(&style),
        Some(200.0),
        &stack,
        style.color,
        crate::text::rich::weight_from_font_weight(style.font_weight),
    );
    scene.text_layouts[id.index()] = Some(layout);
    (scene, id)
}

#[test]
fn move_word_browser_semantics() {
    let mut e = EditState::from_init("hello world, again".into(), String::new(), 0, false);
    e.cursor = 0;
    e.anchor = 0;
    move_word(&mut e, true, false);
    assert_eq!(e.cursor, 5, "词尾后");
    move_word(&mut e, true, false);
    assert_eq!(e.cursor, 11, "跳过空格到下一词尾");
    move_word(&mut e, true, false);
    assert_eq!(e.cursor, 18, "跳过逗号+空格到句尾");
    move_word(&mut e, false, false);
    assert_eq!(e.cursor, 13, "backward 落词首");
    move_word(&mut e, false, false);
    assert_eq!(e.cursor, 6, "上一词首");
    move_word(&mut e, false, false);
    assert_eq!(e.cursor, 0, "到串首");
    move_word(&mut e, false, false);
    assert_eq!(e.cursor, 0, "越首 no-op");

    e.cursor = 0;
    e.anchor = 0;
    move_word(&mut e, true, true);
    assert_eq!((e.anchor, e.cursor), (0, 5));

    let mut c = EditState::from_init("你好 abc".into(), String::new(), 0, false);
    c.cursor = 0;
    c.anchor = 0;
    move_word(&mut c, true, false);
    assert_eq!(c.cursor, 6, "「你好」整段 6 字节");
    move_word(&mut c, true, false);
    assert_eq!(c.cursor, 10, "跳空格到 abc 尾");
    move_word(&mut c, false, false);
    assert_eq!(c.cursor, 7, "abc 词首");
    move_word(&mut c, false, false);
    assert_eq!(c.cursor, 0, "回到「你好」段首");
}

#[test]
fn delete_word_forward_and_backward() {
    let mut e = EditState::from_init("hello world, again".into(), String::new(), 0, false);
    e.cursor = 18;
    assert!(delete_word(&mut e, true), "删 again");
    assert_eq!(&e.value, "hello world, ");
    assert_eq!((e.cursor, e.anchor), (13, 13));
    assert!(delete_word(&mut e, true), "连分隔带词删 world");
    assert_eq!(&e.value, "hello ");
    assert_eq!(e.cursor, 6);

    let mut e2 = EditState::from_init("hello world".into(), String::new(), 0, false);
    e2.cursor = 0;
    e2.anchor = 0;
    assert!(delete_word(&mut e2, false), "删 hello");
    assert_eq!(&e2.value, " world");
    assert_eq!(e2.cursor, 0);
    assert!(!delete_word(&mut e2, true), "串首无前词");
    e2.cursor = 0;
    e2.anchor = e2.value.len();
    assert!(delete_word(&mut e2, true));
    assert_eq!(&e2.value, "");
}

#[test]
fn textarea_vertical_nav_visual_lines_with_sticky_x() {
    let (scene, id) = make_scene_with_textarea("aaaaa\nbe\naaa");
    let ctx = text_nav_context(&scene, id).expect("layout cached");
    let mut e = EditState::from_init("aaaaa\nbe\naaa".into(), String::new(), 0, false);
    e.cursor = 5;

    move_vertical(&mut e, &ctx, true, false);
    assert_eq!(e.cursor, 8, "行 1 尾（be 后）；ideal(5×a宽) 超行宽钳到行尾");
    let ideal_after_first = e.ideal_cursor_x;
    assert!(ideal_after_first > 0.0);

    move_vertical(&mut e, &ctx, true, false);
    assert_eq!(e.cursor, 12, "行 2 尾（aaa 后）；sticky x 仍是宽行列位");
    assert_eq!(
        e.ideal_cursor_x, ideal_after_first,
        "连续 Down 复用同一 ideal（阶梯防漂移）"
    );

    move_vertical(&mut e, &ctx, true, false);
    assert_eq!(e.cursor, 12, "越底行 no-op");

    move_vertical(&mut e, &ctx, false, false);
    assert_eq!(e.cursor, 8, "回行 1 尾（sticky 仍宽行）");

    move_cursor(&mut e, NodeKind::TextArea, false, false);
    assert!(!e.ideal_cursor_valid);
    line_home_end(&mut e, &ctx, true, false);
    move_vertical(&mut e, &ctx, true, false);
    assert_eq!(e.cursor, 9, "ideal 重算为 0 → 行 2 首");
}

#[test]
fn textarea_home_end_line_level() {
    let (scene, id) = make_scene_with_textarea("aaaaa\nbe\naaa");
    let ctx = text_nav_context(&scene, id).expect("layout cached");
    let mut e = EditState::from_init("aaaaa\nbe\naaa".into(), String::new(), 0, false);
    e.cursor = 7;

    line_home_end(&mut e, &ctx, true, false);
    assert_eq!((e.cursor, e.anchor), (6, 6), "行 1 首");
    line_home_end(&mut e, &ctx, false, false);
    assert_eq!(e.cursor, 8, "行 1 尾（\\n 前，非 9）");

    e.cursor = 7;
    e.anchor = 7;
    line_home_end(&mut e, &ctx, true, true);
    assert_eq!((e.anchor, e.cursor), (7, 6));
}

#[test]
fn textarea_nav_maps_cursor_through_masked_display() {
    let (mut scene, id) = make_scene_with_textarea("••\n••");
    scene.get_mut(id).unwrap().style.text_security =
        Some(crate::style::resolved::TextSecurity::Disc);
    if let Some(ControlState::TextArea(e)) = scene.controls.get_mut(id) {
        e.value = "ab\ncd".into();
        e.cursor = 4;
    }
    let ctx = text_nav_context(&scene, id).expect("layout cached");
    assert_eq!(ctx.display, "••\n••", "display = 掩码串");

    let mut e = EditState::from_init("ab\ncd".into(), String::new(), 0, false);
    e.cursor = 4;
    line_home_end(&mut e, &ctx, true, false);
    assert_eq!(
        e.cursor, 3,
        "掩码下 Home 落行 1 首（value↔display 按字符数映射）"
    );

    let mut e2 = EditState::from_init("ab\ncd".into(), String::new(), 0, false);
    e2.cursor = 4;
    move_vertical(&mut e2, &ctx, true, false);
    assert_eq!(
        e2.cursor, 4,
        "掩码下末行 Down no-op（行判定用 value 侧位置）"
    );
}

#[test]
fn on_pointer_move_text_drag_gated_by_disabled() {
    let (mut scene, id) = make_scene_with_textfield("hello world");
    scene
        .get_mut(id)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        e.cursor = 0;
        e.anchor = 0;
    }
    let events = on_pointer_move(&mut scene, id, [11.0 + 190.0, 10.0 + 1.0], true);
    assert!(events.is_empty(), "disabled 文本臂不产事件");
    if let Some(ControlState::TextField(e)) = scene.controls.get(id) {
        assert_eq!(
            (e.cursor, e.anchor),
            (0, 0),
            "disabled 拖选不推 cursor/anchor"
        );
    } else {
        panic!("not TextField");
    }
}

#[test]
fn text_drag_extends_selection_anchor_kept() {
    let (mut scene, id) = make_scene_with_textfield("hello world");
    on_text_pointer_down(&mut scene, id, 11.0 + 1.0, 10.0 + 1.0);
    let (a0, c0) = match scene.controls.get(id) {
        Some(ControlState::TextField(e)) => (e.anchor, e.cursor),
        _ => panic!("not TextField"),
    };
    assert_eq!(a0, c0, "down 折叠");
    on_text_pointer_drag(&mut scene, id, 11.0 + 190.0, 10.0 + 1.0);
    if let Some(ControlState::TextField(e)) = scene.controls.get(id) {
        assert_eq!(e.anchor, a0, "拖拽不动 anchor");
        assert_eq!(e.cursor, "hello world".len(), "cursor 拖到串尾");
    } else {
        panic!("not TextField");
    }
}

#[test]
fn occupies_gesture_text_mouse_only() {
    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::TextArea,
        ResolvedStyle::default(),
        Some(crate::asset::ControlInit::TextArea(
            crate::asset::EditInit {
                value: String::new(),
                placeholder: String::new(),
                max_length: None,
                readonly: false,
            },
        )),
    );
    assert!(occupies_gesture(&scene, id, true), "鼠标拖=选区，占手势");
    assert!(!occupies_gesture(&scene, id, false), "触摸拖让位 pan，不占");
    scene
        .get_mut(id)
        .unwrap()
        .interaction
        .flags
        .insert(NodeFlags::DISABLED);
    assert!(!occupies_gesture(&scene, id, true), "disabled 不拦截指针");
}

#[test]
fn on_pointer_move_text_drag_gated_by_mouse() {
    let (mut scene, id) = make_scene_with_textfield("hello world");
    scene.roots.push(id);
    crate::scene::transform::compute_world_transforms(&mut scene);
    on_pointer_down(&mut scene, id, [11.0, 11.0]);
    on_pointer_move(&mut scene, id, [200.0, 11.0], false);
    let after_touch = match scene.controls.get(id) {
        Some(ControlState::TextField(e)) => e.cursor,
        _ => panic!("not TextField"),
    };
    on_pointer_move(&mut scene, id, [200.0, 11.0], true);
    if let Some(ControlState::TextField(e)) = scene.controls.get(id) {
        assert!(
            e.cursor >= after_touch,
            "鼠标拖推进 cursor（{after_touch} → {}）",
            e.cursor
        );
        assert_eq!(e.cursor, "hello world".len());
    } else {
        panic!("not TextField");
    }
}

#[test]
fn sync_edit_view_follows_cursor_beyond_content() {
    let long = "hello world, this is a long line of text";
    let (mut scene, id) = make_scene_with_textfield(long);
    sync_edit_view(&mut scene);
    if let Some(ControlState::TextField(e)) = scene.controls.get(id) {
        let layout = scene.text_layouts[id.index()].as_ref().unwrap();
        let ranges = line_byte_ranges(layout, long);
        let (cx, _) = cursor_pixel_x(layout, &ranges, e.cursor);
        let content_w = scene.get(id).unwrap().layout_rect.w;
        let text_w = layout.lines[0].width;
        assert!(text_w > content_w, "fixture must overflow: text_w={text_w}");
        assert!(
            e.view_x > 0.0,
            "cursor at end must scroll, view_x={}",
            e.view_x
        );
        assert!(
            cx >= e.view_x && cx <= e.view_x + content_w,
            "caret x {cx} must stay in view [{}, {}]",
            e.view_x,
            e.view_x + content_w
        );
        assert!(
            e.view_x <= text_w - content_w + 0.5,
            "view_x must clamp to max scroll"
        );
    } else {
        panic!("not TextField");
    }
}

#[test]
fn textarea_pointer_maps_through_scrolled_transformed_parent() {
    let value = "Long first line\nEnd";
    let (mut scene, id) = make_scene_with_textarea(value);
    let parent =
        crate::scene::dynamic::create_root(&mut scene, "div", "overflow-y:scroll").unwrap();
    append_child(&mut scene, parent, id).unwrap();
    scene.get_mut(parent).unwrap().style.transform = crate::transform::from_scale(1.5, 1.5).into();
    scene.get_mut(id).unwrap().layout_rect.y = 160.0;
    scene.scroll.ensure(parent).scroll_pos = (0.0, 130.0);
    crate::scene::transform::compute_world_transforms(&mut scene);

    let second = &scene.text_layouts[id.index()].as_ref().unwrap().lines[1];
    let y = second.y + second.height * 0.5;
    let matrix = scene.world_transforms[id.index()];
    let (x_end, y_end) = crate::transform::apply_point(&matrix, 150.0, y);
    on_pointer_down(&mut scene, id, [x_end, y_end]);
    let Some(ControlState::TextArea(edit)) = scene.controls.get(id) else {
        panic!()
    };
    assert_eq!((edit.anchor, edit.cursor), (value.len(), value.len()));

    let (x_start, y_start) = crate::transform::apply_point(&matrix, 0.0, y);
    on_pointer_move(&mut scene, id, [x_start, y_start], true);
    let Some(ControlState::TextArea(edit)) = scene.controls.get(id) else {
        panic!()
    };
    assert_eq!(
        (edit.anchor, edit.cursor),
        (value.len(), "Long first line\n".len())
    );
}

#[test]
fn textarea_scroll_tracks_the_last_empty_line_and_pointer_hits_the_visible_line() {
    let value = "One\nTwo\nThree\n";
    let (mut scene, id) = make_scene_with_textarea(value);
    let layout = scene.text_layouts[id.index()].as_ref().unwrap();
    let height = layout.lines.last().unwrap().height;
    scene.get_mut(id).unwrap().layout_rect.h = height;
    sync_edit_view(&mut scene);
    let Some(ControlState::TextArea(edit)) = scene.controls.get(id) else {
        panic!()
    };
    assert_eq!(edit.view_y, 0.0);
    scene.focused_node = Some(id);
    sync_edit_view(&mut scene);
    let Some(ControlState::TextArea(edit)) = scene.controls.get(id) else {
        panic!()
    };
    assert!((edit.view_y - 3.0 * height).abs() < 0.01);
    on_text_pointer_down(&mut scene, id, 0.0, height / 2.0);
    let Some(ControlState::TextArea(edit)) = scene.controls.get_mut(id) else {
        panic!()
    };
    assert_eq!(edit.cursor, value.len());
    edit.cursor = 0;
    sync_edit_view(&mut scene);
    let Some(ControlState::TextArea(edit)) = scene.controls.get(id) else {
        panic!()
    };
    assert_eq!(edit.view_y, 0.0);
}

#[test]
fn sync_edit_view_zero_when_content_fits() {
    let (mut scene, id) = make_scene_with_textfield("hi");
    sync_edit_view(&mut scene);
    if let Some(ControlState::TextField(e)) = scene.controls.get(id) {
        assert_eq!(e.view_x, 0.0);
    } else {
        panic!("not TextField");
    }
}

#[test]
fn sync_edit_view_scrolls_back_to_start() {
    let long = "hello world, this is a long line of text";
    let (mut scene, id) = make_scene_with_textfield(long);
    sync_edit_view(&mut scene);
    let vx_before = match scene.controls.get(id) {
        Some(ControlState::TextField(e)) => e.view_x,
        _ => panic!("not TextField"),
    };
    assert!(vx_before > 0.0);
    if let Some(ControlState::TextField(e)) = scene.controls.get_mut(id) {
        e.cursor = 0;
    }
    sync_edit_view(&mut scene);
    let vx_after = match scene.controls.get(id) {
        Some(ControlState::TextField(e)) => e.view_x,
        _ => panic!("not TextField"),
    };
    assert_eq!(vx_after, 0.0, "cursor at start must scroll back to 0");
}

#[test]
fn textfield_click_sets_cursor() {
    let (mut scene, id) = make_scene_with_textfield("hello");
    on_text_pointer_down(&mut scene, id, 20.0, 5.0);
    if let Some(ControlState::TextField(e)) = scene.controls.get(id) {
        assert!(
            e.cursor >= 1 && e.cursor <= 3,
            "cursor near char 2 (byte range 1..=3), got {}",
            e.cursor
        );
        assert_eq!(e.anchor, e.cursor, "anchor equals cursor (no selection)");
        assert!(e.cursor_visible, "cursor_visible true after click");
    } else {
        panic!("not TextField");
    }
}

#[test]
fn textfield_click_noop_without_layout_cache() {
    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::TextField,
        ResolvedStyle::default(),
        Some(crate::asset::ControlInit::TextField(
            crate::asset::EditInit {
                value: "hello".into(),
                placeholder: String::new(),
                max_length: None,
                readonly: false,
            },
        )),
    );
    on_text_pointer_down(&mut scene, id, 20.0, 5.0);
    if let Some(ControlState::TextField(e)) = scene.controls.get(id) {
        assert_eq!(e.cursor, 5, "cursor stays at end (initial value)");
    } else {
        panic!("not TextField");
    }
}

#[test]
fn advance_cursor_blink_flips_visibility() {
    let (mut scene, id) = make_scene_with_textfield("hi");
    scene.focused_node = Some(id);
    assert!(get_cursor_visible(&scene, id));
    advance_cursor_blink(&mut scene, 0.3);
    assert!(get_cursor_visible(&scene, id));
    advance_cursor_blink(&mut scene, 0.5);
    assert!(!get_cursor_visible(&scene, id));
    advance_cursor_blink(&mut scene, 0.7);
    assert!(get_cursor_visible(&scene, id));
}

#[test]
fn advance_cursor_blink_hides_when_not_focused() {
    let (mut scene, id) = make_scene_with_textfield("hi");
    scene.focused_node = None;
    advance_cursor_blink(&mut scene, 1.0);
    assert!(!get_cursor_visible(&scene, id));
}

fn get_cursor_visible(scene: &Scene, id: NodeId) -> bool {
    match scene.controls.get(id) {
        Some(ControlState::TextField(e)) => e.cursor_visible,
        _ => panic!("not TextField"),
    }
}

fn get_cursor(scene: &Scene, id: NodeId) -> usize {
    match scene.controls.get(id) {
        Some(ControlState::TextField(e)) => e.cursor,
        _ => panic!("not TextField"),
    }
}

fn make_scene_with_textfield_inset(text: &str) -> (Scene, NodeId) {
    let font_data = crate::test_fonts::DEJAVU.to_vec();
    let mut fonts = crate::text::layout::FontTable::new();
    fonts.register("DejaVu", font_data, true).unwrap();

    let mut scene = Scene::default();
    let id = create_node_from_template(
        &mut scene,
        NodeKind::TextField,
        ResolvedStyle::default(),
        Some(crate::asset::ControlInit::TextField(
            crate::asset::EditInit {
                value: text.to_string(),
                placeholder: String::new(),
                max_length: None,
                readonly: false,
            },
        )),
    );
    scene.get_mut(id).unwrap().style.taffy_style.border = taffy::geometry::Rect {
        left: taffy::style::LengthPercentage::length(2.0),
        right: taffy::style::LengthPercentage::length(0.0),
        top: taffy::style::LengthPercentage::length(1.0),
        bottom: taffy::style::LengthPercentage::length(0.0),
    };
    scene.get_mut(id).unwrap().style.taffy_style.padding = taffy::geometry::Rect {
        left: taffy::style::LengthPercentage::length(4.0),
        right: taffy::style::LengthPercentage::length(0.0),
        top: taffy::style::LengthPercentage::length(3.0),
        bottom: taffy::style::LengthPercentage::length(0.0),
    };
    scene.get_mut(id).unwrap().layout_rect = Rect {
        x: 10.0,
        y: 20.0,
        w: 200.0,
        h: 30.0,
    };

    let style = scene.get(id).unwrap().style.clone();
    let stack = fonts.stack_for(style.font_family.as_deref());
    let off_left = crate::render::resolve_lp(style.taffy_style.border.left)
        + crate::render::resolve_lp(style.taffy_style.padding.left);
    let off_right = crate::render::resolve_lp(style.taffy_style.border.right)
        + crate::render::resolve_lp(style.taffy_style.padding.right);
    let lr = scene.get(id).unwrap().layout_rect;
    let content_w = (lr.w - off_left - off_right).max(0.0);
    let layout = crate::text::layout::measure_text(
        text,
        style.font_size,
        style.effective_line_height(),
        style.letter_spacing,
        style.text_align,
        crate::style::resolved::control_wrap_control(&style),
        Some(content_w),
        &stack,
        style.color,
        crate::text::rich::weight_from_font_weight(style.font_weight),
    );
    scene.text_layouts[id.index()] = Some(layout);
    (scene, id)
}

#[test]
fn on_pointer_down_converts_world_to_content_local() {
    let (mut scene, id) = make_scene_with_textfield_inset("hello");
    scene.roots.push(id);
    crate::scene::transform::compute_world_transforms(&mut scene);

    let layout = scene.text_layouts[id.index()]
        .as_ref()
        .expect("layout cached")
        .clone();
    assert!(!layout.lines.is_empty(), "hello 至少一行");
    let first_line = &layout.lines[0];
    let mut pen = 0.0f32;
    let mut mid = None;
    'scan: for run in &first_line.runs {
        for g in &run.glyphs {
            let m = pen + g.advance / 2.0;
            if m >= 6.0 {
                mid = Some(m);
                break 'scan;
            }
            pen += g.advance;
        }
    }
    let mid = mid.expect("hello 有中点 >= 6 的 glyph");

    let target_x = mid - 3.0;
    let target_y = 5.0;

    // 用内容盒的局部坐标求参考值，再与经过世界坐标转换的点击比较。
    let expected = {
        let (mut ref_scene, ref_id) = make_scene_with_textfield_inset("hello");
        on_text_pointer_down(&mut ref_scene, ref_id, target_x, target_y);
        get_cursor(&ref_scene, ref_id)
    };

    let world_x = 10.0 + 2.0 + 4.0 + target_x;
    let world_y = 20.0 + 1.0 + 3.0 + target_y;
    on_pointer_down(&mut scene, id, [world_x, world_y]);

    assert_eq!(
        get_cursor(&scene, id),
        expected,
        "on_pointer_down 将命中位置换算到内容盒"
    );

    let insensitive = {
        let (mut ref2, rid2) = make_scene_with_textfield_inset("hello");
        on_text_pointer_down(&mut ref2, rid2, target_x + 6.0, target_y);
        get_cursor(&ref2, rid2)
    };
    assert_ne!(
        insensitive, expected,
        "[target, target+6] 跨 glyph 中点：减法错误会翻转 offset（测试非退化）"
    );
}

#[test]
fn on_text_pointer_down_clamps_cursor_to_value_len_when_layout_exceeds_value() {
    let (mut scene, id) = make_scene_with_textfield_inset("");
    {
        let style = scene.get(id).unwrap().style.clone();
        let font_data = crate::test_fonts::DEJAVU.to_vec();
        let mut fonts = crate::text::layout::FontTable::new();
        fonts.register("DejaVu", font_data, true).unwrap();
        let stack = fonts.stack_for(style.font_family.as_deref());
        let lr = scene.get(id).unwrap().layout_rect;
        let off_left = crate::render::resolve_lp(style.taffy_style.border.left)
            + crate::render::resolve_lp(style.taffy_style.padding.left);
        let off_right = crate::render::resolve_lp(style.taffy_style.border.right)
            + crate::render::resolve_lp(style.taffy_style.padding.right);
        let content_w = (lr.w - off_left - off_right).max(0.0);
        let layout = crate::text::layout::measure_text(
            "abcd",
            style.font_size,
            style.effective_line_height(),
            style.letter_spacing,
            style.text_align,
            crate::style::resolved::control_wrap_control(&style),
            Some(content_w),
            &stack,
            style.color,
            crate::text::rich::weight_from_font_weight(style.font_weight),
        );
        scene.text_layouts[id.index()] = Some(layout);
    }
    // 点击点须越过占位文字的首字，才能检验显示偏移被限制在空值的字节范围内。
    {
        let layout = scene.text_layouts[id.index()].as_ref().unwrap();
        let value = "";
        let ranges = line_byte_ranges(layout, value);
        let raw = hit_byte_offset(layout, &ranges, 50.0, 5.0);
        assert!(
            raw > 0,
            "前置条件：raw offset={raw} 须 > value.len()=0，否则测试未真正触发 clamp"
        );
    }
    on_text_pointer_down(&mut scene, id, 50.0, 5.0);
    let cursor = get_cursor(&scene, id);
    assert_eq!(
        cursor, 0,
        "value 空 → cursor 须钳到 value.len()=0（不越界），实际 cursor={cursor}"
    );
}

#[test]
fn insert_at_cursor() {
    let mut e = EditState::from_init("ac".into(), "".into(), 0, false);
    e.cursor = 1;
    e.anchor = 1;
    insert_text(&mut e, NodeKind::TextField, "b");
    assert_eq!(e.value, "abc");
    assert_eq!(e.cursor, 2);
}

#[test]
fn insert_replaces_selection() {
    let mut e = EditState::from_init("hello".into(), "".into(), 0, false);
    e.anchor = 1;
    e.cursor = 4;
    insert_text(&mut e, NodeKind::TextField, "X");
    assert_eq!(e.value, "hXo");
    assert_eq!(e.cursor, 2);
}

#[test]
fn backspace_deletes_left() {
    let mut e = EditState::from_init("abc".into(), "".into(), 0, false);
    e.cursor = 2;
    e.anchor = 2;
    delete_char(&mut e, NodeKind::TextField, true);
    assert_eq!(e.value, "ac");
    assert_eq!(e.cursor, 1);
}

#[test]
fn sanitize_strips_newline_single_line() {
    let mut e = EditState::from_init("a\nb".into(), "".into(), 0, false);
    sanitize_value(&mut e, NodeKind::TextField);
    assert_eq!(e.value, "ab");
    let mut e2 = EditState::from_init("a\nb".into(), "".into(), 0, false);
    sanitize_value(&mut e2, NodeKind::TextArea);
    assert_eq!(e2.value, "a\nb");
}

#[test]
fn utf8_boundary_clamp() {
    // 两个汉字各占三个 UTF-8 字节，偏移 3 是第二个字的起点。
    let mut e = EditState::from_init("你好".into(), "".into(), 0, false);
    e.cursor = 3;
    move_cursor(&mut e, NodeKind::TextField, true, false);
    assert_eq!(e.cursor, 6);
}

#[test]
fn edits_limit_the_replacement_to_whole_utf16_scalars() {
    let mut e = EditState::from_init("".into(), "".into(), 2, false);
    assert!(insert_text(&mut e, NodeKind::TextField, "😀X"));
    assert_eq!(e.value, "😀");
    assert!(!insert_text(&mut e, NodeKind::TextField, "x"));
    e.anchor = 0;
    assert!(insert_text(&mut e, NodeKind::TextField, "A😀"));
    assert_eq!(e.value, "A");
    e.max_length = Some(0);
    e.anchor = 0;
    assert!(!insert_text(&mut e, NodeKind::TextField, "新"));
    assert_eq!(e.value, "A");
    assert!(delete_selection(&mut e));
}

#[test]
fn max_length_truncates() {
    let mut e = EditState::from_init("ab".into(), "".into(), 2, false);
    e.cursor = 2;
    e.anchor = 2;
    insert_text(&mut e, NodeKind::TextField, "c");
    assert_eq!(e.value, "ab");
}

#[test]
fn insert_over_max_after_selection_rejects_cleanly() {
    let mut e = EditState::from_init("hello".into(), "".into(), 2, false);
    e.anchor = 1;
    e.cursor = 4;
    assert!(!insert_text(&mut e, NodeKind::TextField, "XYZ"));
    assert_eq!(e.value, "hello");
    assert_eq!(e.anchor, 1);
    assert_eq!(e.cursor, 4);
}

#[test]
fn display_value_range_normal_field_matches_raw_comp_pos() {
    let mut e = EditState::from_init("ab".into(), "".into(), 0, false);
    set_composition(&mut e, "ni", 1);
    let (display, range) = display_value(&e);
    assert_eq!(display, "anib");
    let (start, end) = range.expect("composition range present");
    assert_eq!(&display[start..end], "ni");
}

#[test]
fn display_value_no_composition_returns_none() {
    let e = EditState::from_init("ab".into(), "".into(), 0, false);
    let (display, range) = display_value(&e);
    assert_eq!(display, "ab");
    assert!(range.is_none());
}

#[test]
fn display_value_masked_replaces_chars_keeps_count() {
    let e = EditState::from_init("ab密码".into(), "".into(), 0, false);
    let (masked, range) = display_value_masked(&e, Some('●'));
    assert_eq!(masked, "●●●●");
    assert_eq!(masked.chars().count(), "ab密码".chars().count());
    assert!(range.is_none());
}

#[test]
fn display_value_masked_none_passthrough() {
    let e = EditState::from_init("ab".into(), "".into(), 0, false);
    let (display, _) = display_value_masked(&e, None);
    assert_eq!(display, "ab");
}

#[test]
fn display_value_masked_composition_range_remap() {
    let mut e = EditState::from_init("ab".into(), "".into(), 0, false);
    set_composition(&mut e, "ni", 1);
    let (masked, range) = display_value_masked(&e, Some('●'));
    assert_eq!(masked, "●●●●");
    let (start, end) = range.expect("composition range present");
    assert_eq!(&masked[start..end], "●●");
}

#[test]
fn mask_byte_conversions_roundtrip() {
    let value = "ab密码";
    let (display, _) = display_value_masked(
        &EditState::from_init(value.into(), "".into(), 0, false),
        Some('●'),
    );
    for off in [0, 1, 2, 5, 8, value.len()] {
        let d = value_to_display_byte(value, &display, off);
        let back = display_to_value_byte(&display, value, d);
        assert_eq!(back, off, "off {off} roundtrip");
    }
    assert_eq!(value_to_display_byte(value, &display, 2), 6);
    assert_eq!(value_to_display_byte(value, &display, 5), 9);
}

#[test]
fn set_composition_empty_clears_composition() {
    let mut e = EditState::from_init("ab".into(), "".into(), 0, false);
    set_composition(&mut e, "ni", 1);
    assert!(e.composition.is_some());
    set_composition(&mut e, "", 1);
    assert!(e.composition.is_none(), "empty text clears composition");
    let (_display, range) = display_value(&e);
    assert!(range.is_none());
}

#[derive(Default)]
struct MemoryClipboard(std::cell::RefCell<String>);

impl Clipboard for MemoryClipboard {
    fn read(&self) -> String {
        self.0.borrow().clone()
    }
    fn write(&self, text: &str) {
        self.0.replace(text.into());
    }
}

#[test]
fn selected_text_returns_selection() {
    let mut e = EditState::from_init("hello".into(), "".into(), 0, false);
    e.anchor = 0;
    e.cursor = 3;
    assert_eq!(selected_text(&e), "hel");
}

#[test]
fn selected_text_empty_when_no_selection() {
    let e = EditState::from_init("hello".into(), "".into(), 0, false);
    assert_eq!(selected_text(&e), "");
}

#[test]
fn copy_selection_fills_clipboard() {
    let clipboard = MemoryClipboard::default();
    let mut e = EditState::from_init("hello".into(), "".into(), 0, false);
    e.anchor = 0;
    e.cursor = 3;
    let s = copy_selection(&e, &clipboard);
    assert_eq!(s, "hel");
    assert_eq!(clipboard.read(), "hel");
    assert_eq!(e.value, "hello", "copy does not mutate value");
}

#[test]
fn cut_selection_copies_and_deletes() {
    let clipboard = MemoryClipboard::default();
    let mut e = EditState::from_init("hello".into(), "".into(), 0, false);
    e.anchor = 1;
    e.cursor = 4;
    assert!(cut_selection(&mut e, &clipboard));
    assert_eq!(e.value, "ho", "selection removed");
    assert_eq!(clipboard.read(), "ell", "clipboard filled with cut text");
    assert_eq!(e.cursor, 1, "cursor at selection start after cut");
}

#[test]
fn cut_selection_noop_without_selection() {
    let clipboard = MemoryClipboard::default();
    let mut e = EditState::from_init("abc".into(), "".into(), 0, false);
    clipboard.write("already copied");
    assert!(!cut_selection(&mut e, &clipboard));
    assert_eq!(clipboard.read(), "already copied");
    assert_eq!(e.value, "abc");
}

#[test]
fn cut_selection_readonly_copies_but_does_not_delete() {
    let clipboard = MemoryClipboard::default();
    let mut e = EditState::from_init("hello".into(), "".into(), 0, true);
    e.anchor = 1;
    e.cursor = 4;
    assert!(
        !cut_selection(&mut e, &clipboard),
        "readonly cut returns false (no mutation)"
    );
    assert_eq!(e.value, "hello", "readonly value untouched");
    assert_eq!(e.anchor, 1, "selection anchor intact");
    assert_eq!(e.cursor, 4, "selection cursor intact");
    assert_eq!(clipboard.read(), "ell", "copy still happened");
}

#[test]
fn paste_inserts_clipboard_at_cursor() {
    let clipboard = MemoryClipboard::default();
    clipboard.write("hi");
    let mut e = EditState::from_init("XY".into(), "".into(), 0, false);
    assert!(paste(&mut e, NodeKind::TextField, &clipboard));
    assert_eq!(e.value, "XYhi");
}

#[test]
fn paste_replaces_selection() {
    let clipboard = MemoryClipboard::default();
    clipboard.write("QQ");
    let mut e = EditState::from_init("hello".into(), "".into(), 0, false);
    e.anchor = 1;
    e.cursor = 4;
    assert!(paste(&mut e, NodeKind::TextField, &clipboard));
    assert_eq!(e.value, "hQQo", "selection replaced with clipboard");
}

#[test]
fn cut_then_paste_roundtrip() {
    let clipboard = MemoryClipboard::default();
    let mut e = EditState::from_init("hello".into(), "".into(), 0, false);
    e.anchor = 1;
    e.cursor = 4;
    assert!(cut_selection(&mut e, &clipboard));
    assert_eq!(e.value, "ho");
    assert!(paste(&mut e, NodeKind::TextField, &clipboard));
    assert_eq!(
        e.value, "hello",
        "paste at the cut gap reinserts text in place"
    );
    assert_eq!(e.cursor, 4, "cursor advanced past pasted text");
}

#[test]
fn paste_filters_non_numeric_for_number_field() {
    let clipboard = MemoryClipboard::default();
    clipboard.write("1a2");
    let mut e = EditState::from_init("".into(), "".into(), 0, false);
    assert!(paste(&mut e, NodeKind::NumberField, &clipboard));
    assert_eq!(e.value, "12", "paste 滤掉 'a' 仅留数字语法字符");
}

#[test]
fn unavailable_clipboard_yields_no_input() {
    NoClipboard.write("ignored");
    assert_eq!(NoClipboard.read(), "");
    let mut edit = EditState::from_init("game".into(), String::new(), 0, false);
    assert!(!paste(&mut edit, NodeKind::TextField, &NoClipboard));
    assert_eq!(edit.value, "game");
}

#[test]
fn preedit_and_commit_replace_the_same_unicode_selection() {
    let mut edit = EditState::from_init("a你好b".into(), String::new(), 4, false);
    edit.cursor = 1;
    edit.anchor = 7;
    set_composition(&mut edit, "ni", 1);
    assert_eq!(edit.value, "a你好b");
    assert_eq!(display_value(&edit), ("anib".into(), Some((1, 3))));
    set_composition(&mut edit, "你", 1);
    assert!(commit_composition(&mut edit, NodeKind::TextField));
    assert_eq!((&*edit.value, edit.cursor, edit.anchor), ("a你b", 4, 4));
}

#[test]
fn rejected_preedit_leaves_selection_available_for_correction() {
    let mut edit = EditState::from_init("1好".into(), String::new(), 2, false);
    edit.cursor = 1;
    edit.anchor = 4;
    set_composition(&mut edit, "😀", 1);
    assert!(!commit_composition(&mut edit, NodeKind::TextField));
    assert_eq!((&*edit.value, edit.cursor, edit.anchor), ("1好", 1, 4));
    assert!(edit.composition.is_none());
    edit.readonly = true;
    assert!(!delete_selection(&mut edit));
    assert_eq!(edit.value, "1好");
}

#[test]
fn left_collapses_a_forward_selection_at_its_first_character() {
    let mut edit = EditState::from_init("a你好b".into(), String::new(), 0, false);
    edit.anchor = 1;
    edit.cursor = 7;
    move_cursor(&mut edit, NodeKind::TextField, false, false);
    assert_eq!((edit.cursor, edit.anchor), (1, 1));
}
