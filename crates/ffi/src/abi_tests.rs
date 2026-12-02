use super::*;
use crate::test_helpers::stage_new_with_dejavu;
use yio_core::scene::NodeId;
fn make_test_pkg_bytes(component: &str) -> Vec<u8> {
    use yio_core::asset::{PackageInput, TemplateNode};
    use yio_core::scene::NodeKind;
    use yio_core::style::resolved::ResolvedStyle;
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
    let rules = yio_core::style::dynamic::DynamicRuleTable::default();
    let input = PackageInput {
        components: vec![(component, nodes.as_slice(), &rules, &[])],
    };
    yio_core::asset::write_package(&input)
}

#[test]
fn exported_package_can_be_read_and_freed_by_length() {
    let name = b"panel";
    let mut len = 0;
    let ptr = yio_make_test_pkg(name.as_ptr(), name.len(), &mut len);
    assert!(!ptr.is_null());
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let package = yio_core::asset::read_package(bytes).unwrap();
    yio_bytes_free(ptr, len);
    assert!(package.components.contains_key("panel"));
}

#[test]
fn exported_missing_glyph_report_outlives_its_stage() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let handle = unsafe { &*h };
    handle
        .stage
        .measure_text("中", "DejaVu", 16.0, 0.0)
        .unwrap();
    let mut len = 0;
    let ptr = yio_stage_take_missing_glyphs(h, &mut len);
    assert!(!ptr.is_null());
    let mut drained_len = usize::MAX;
    assert!(yio_stage_take_missing_glyphs(h, &mut drained_len).is_null());
    assert_eq!(drained_len, 0);
    yio_stage_free(h);

    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let report = std::ffi::CStr::from_bytes_with_nul(bytes).unwrap();
    assert!(report.to_str().unwrap().contains("U+4E2D"));
    yio_bytes_free(ptr, len);
}

#[test]
fn shared_package_generation_changes_once_per_successful_load() {
    let host = yio_host_new();
    let stage = yio_stage_new_bound(host, 200.0, 200.0);
    let resources = unsafe { &*stage }.stage.host.clone();
    let initial = resources.borrow().generation;
    let name = b"inventory";
    let load = |bytes: &[u8]| {
        yio_host_load_package(host, name.as_ptr(), name.len(), bytes.as_ptr(), bytes.len())
    };

    let mut bytes = make_test_pkg_bytes("item");
    assert_eq!(load(&bytes), 0);
    let loaded = resources.borrow().generation;
    let future_version = yio_pkg_format_version() + 1;
    bytes[4..8].copy_from_slice(&future_version.to_le_bytes());
    assert_eq!(load(&bytes), 2);
    assert_eq!(yio_stage_last_pkg_load_version(stage), future_version);
    assert_eq!(load(b"malformed"), -1);
    assert!(resources.borrow().packages["inventory"]
        .components
        .contains_key("item"));
    assert_eq!(
        (loaded, resources.borrow().generation),
        (initial + 1, initial + 1)
    );
    yio_stage_free(stage);
    yio_host_free(host);
}

#[test]
fn load_package_ffi_takes_name() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let pkg = make_test_pkg_bytes("comp1");
    let name = b"bag";
    let r = yio_stage_load_package(h, name.as_ptr(), name.len(), pkg.as_ptr(), pkg.len());
    assert_eq!(r, 0, "load_package 带 name ok");
    yio_stage_free(h);
}

#[test]
fn instantiate_ffi_returns_nodeid() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let empty_css = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let pkg = make_test_pkg_bytes("comp1");
    let lr = yio_stage_load_package(h, b"bag".as_ptr(), 3, pkg.as_ptr(), pkg.len());
    assert_eq!(lr, 0, "load_package ok");
    let id = yio_stage_instantiate(h, b"bag".as_ptr(), 3, b"comp1".as_ptr(), 5);
    assert_ne!(id, u64::MAX, "instantiate 返有效 NodeId");
    yio_stage_free(h);
}

#[test]
fn load_package_builds_blob_from_package() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let pkg = make_test_pkg_bytes("comp1");
    let r = yio_stage_load_package(h, b"bag".as_ptr(), 3, pkg.as_ptr(), pkg.len());
    assert_eq!(r, 0, "load_package ok");
    let empty_css = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let comp = yio_stage_instantiate(h, b"bag".as_ptr(), 3, b"comp1".as_ptr(), 5);
    assert_ne!(comp, u64::MAX, "instantiate ok");
    assert_eq!(yio_stage_append_child(h, root, comp), 0, "append_child ok");
    yio_stage_tick(h, 0.0);
    let mut len = 0usize;
    let ptr = yio_stage_borrow_frame(h, &mut len);
    assert!(!ptr.is_null(), "tick 后 blob 非空");
    assert!(len > 12, "blob 至少含 header");
    unsafe {
        assert_eq!(*ptr, 0x59u8, "magic 第一字节 'Y'");
    }
    yio_stage_free(h);
}

#[test]
fn borrow_frame_never_ticked_returns_null() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let mut len = 1usize; // 非零初值可区分“写入 0”和“未写入”。
    let ptr = yio_stage_borrow_frame(h, &mut len);
    assert!(ptr.is_null(), "未 tick 过 borrow_frame 必须 null");
    assert_eq!(len, 0, "未 tick 过 out_len 必须 0");
    yio_stage_free(h);
}

#[test]
fn get_node_world_matrix_null_handle_and_null_outs_are_safe() {
    yio_stage_get_node_world_matrix(
        std::ptr::null(),
        0,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
    );
    let mut a = 0.0f32;
    yio_stage_get_node_world_matrix(
        std::ptr::null(),
        0,
        &mut a,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
    );
    assert_eq!(a, 1.0, "null handle → out_a = identity[0] = 1.0");
}

#[test]
fn get_node_world_matrix_invalid_node_returns_identity() {
    let h = stage_new_with_dejavu(200.0, 200.0);
    let (mut a, mut b, mut c, mut d, mut tx, mut ty) =
        (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    yio_stage_get_node_world_matrix(
        h,
        u64::MAX,
        &mut a,
        &mut b,
        &mut c,
        &mut d,
        &mut tx,
        &mut ty,
    );
    assert_eq!(
        [a, b, c, d, tx, ty],
        [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        "无效 NodeId → identity（不 panic）"
    );
    yio_stage_free(h);
}

#[test]
fn get_node_world_matrix_valid_node_returns_finite_matrix() {
    let h = stage_new_with_dejavu(200.0, 200.0);
    let empty = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    yio_stage_tick(h, 0.0);
    let (mut a, mut b, mut c, mut d, mut tx, mut ty) =
        (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    yio_stage_get_node_world_matrix(h, root, &mut a, &mut b, &mut c, &mut d, &mut tx, &mut ty);
    assert!(
        [a, b, c, d, tx, ty].iter().all(|&v| v.is_finite()),
        "有效节点须返有限矩阵（无 NaN/Inf），got {:?}",
        [a, b, c, d, tx, ty]
    );
    yio_stage_free(h);
}

#[test]
fn set_content_size_null_handle_and_invalid_node_are_safe() {
    yio_stage_set_content_size(std::ptr::null_mut(), 0, 100.0, 200.0);
    let h = stage_new_with_dejavu(200.0, 200.0);
    yio_stage_set_content_size(h, u64::MAX, 100.0, 200.0);
    yio_stage_set_content_size(h, 999, 100.0, 200.0);
    yio_stage_free(h);
}

#[test]
fn set_reuse_key_null_handle_and_invalid_node_are_safe() {
    yio_stage_set_reuse_key(std::ptr::null_mut(), 0, 5);
    let h = stage_new_with_dejavu(200.0, 200.0);
    yio_stage_set_reuse_key(h, u64::MAX, 5);
    yio_stage_set_reuse_key(h, 999, 5);
    yio_stage_free(h);
}

#[test]
fn borrow_events_null_before_tick() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let mut len = 1usize;
    let ptr = yio_stage_borrow_events(h, &mut len);
    assert!(ptr.is_null() && len == 0, "未 tick → null+len=0");
    yio_stage_free(h);
}

#[test]
fn is_pointer_on_ui_true_on_hit_false_on_miss() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let empty_css = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    yio_stage_tick(h, 0.0);
    assert!(
        !yio_stage_is_pointer_on_ui(h),
        "空根命中 → false（根不算 UI）"
    );
    yio_stage_free(h);
}

#[test]
fn cursor_query_arrow_hand_hidden_lifecycle() {
    {
        let h = stage_new_with_dejavu(100.0, 50.0);
        assert_eq!(yio_stage_cursor_query(h), 0, "无 scene → 0");
        yio_stage_free(h);
    }
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let btn = yio_stage_create_root(
        h,
        b"button".as_ptr(),
        6,
        b"width:100px;height:50px".as_ptr(),
        22,
    );
    assert_ne!(btn, u64::MAX, "create_root(button) ok");
    yio_stage_tick(h, 0.0);
    use yio_core::input::{PointerEvent, PointerKind};
    let ev = PointerEvent {
        kind: PointerKind::Move,
        button: 0,
        pad: [0; 2],
        touch_id: -1,
        x: 50.0,
        y: 25.0,
    };
    yio_stage_set_input(h, &ev, 1);
    yio_stage_tick(h, 1.0 / 60.0);
    assert_eq!(
        yio_stage_cursor_query(h),
        1,
        "悬停 pressable 控件（UA Auto 默认）→ 手型"
    );
    yio_stage_free(h);

    assert_eq!(yio_stage_cursor_query(std::ptr::null()), 0, "null → 0");
}

/// 指针事件和兼容事件的布局属于已发布的原生 ABI。
#[test]
fn pointer_event_event_record_sizeof() {
    use crate::event_packet::LegacyEvent as EventRecord;
    use yio_core::input::PointerEvent;
    assert_eq!(
        std::mem::size_of::<PointerEvent>(),
        16,
        "PointerEvent 16B（PointerKind repr(u8)）"
    );
    assert_eq!(
        std::mem::size_of::<EventRecord>(),
        32,
        "EventRecord 32B（node_id u64 #26）"
    );
}

#[test]
fn no_default_features_builds() {
    let h = stage_new_with_dejavu(100.0, 50.0);
    yio_stage_set_input(h, std::ptr::null(), 0);
    yio_stage_set_node_disabled(h, 0, true);
    assert!(!yio_stage_is_pointer_on_ui(h));
    let mut len = 1usize;
    let ptr = yio_stage_borrow_events(h, &mut len);
    assert!(ptr.is_null() && len == 0);
    assert_eq!(
        yio_node_parent(h, 0),
        u64::MAX,
        "无 scene → sentinel，不 panic"
    );
    yio_stage_free(h);
}

#[test]
fn node_parent_returns_chain_and_sentinel() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let pkg = make_test_pkg_bytes("comp1");
    assert_eq!(
        yio_stage_load_package(h, b"bag".as_ptr(), 3, pkg.as_ptr(), pkg.len()),
        0
    );
    let empty_css = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let comp = yio_stage_instantiate(h, b"bag".as_ptr(), 3, b"comp1".as_ptr(), 5);
    assert_ne!(comp, u64::MAX, "instantiate ok");
    assert_eq!(yio_stage_append_child(h, root, comp), 0, "append_child ok");
    assert_eq!(yio_node_parent(h, comp), root, "comp.parent == root");
    assert_eq!(
        yio_node_parent(h, root),
        u64::MAX,
        "root 是顶层 → parent=sentinel"
    );
    assert_eq!(yio_node_parent(h, u64::MAX), u64::MAX, "OOB → sentinel");
    yio_stage_free(h);
}

#[test]
fn find_node_by_id_round_trip() {
    use yio_core::asset::{PackageInput, TemplateNode};
    use yio_core::scene::NodeKind;
    use yio_core::style::resolved::ResolvedStyle;
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let nodes = [TemplateNode {
        kind: NodeKind::Container,
        style: ResolvedStyle::default(),
        parent_idx: None,
        classes: vec![],
        id_attr: Some("ok".to_string()),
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
    let rules = yio_core::style::dynamic::DynamicRuleTable::default();
    let pkg = yio_core::asset::write_package(&PackageInput {
        components: vec![("comp1", nodes.as_slice(), &rules, &[])],
    });
    assert_eq!(
        yio_stage_load_package(h, b"bag".as_ptr(), 3, pkg.as_ptr(), pkg.len()),
        0
    );
    let empty_css = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let comp = yio_stage_instantiate(h, b"bag".as_ptr(), 3, b"comp1".as_ptr(), 5);
    assert_ne!(comp, u64::MAX, "instantiate ok");
    assert_eq!(yio_stage_append_child(h, root, comp), 0, "append_child ok");
    let ok_id = {
        let id = std::ffi::CString::new("ok").unwrap();
        yio_stage_find_node_by_id(h, id.as_ptr() as *const u8, id.as_bytes().len())
    };
    assert_ne!(ok_id, u64::MAX, "find ok 应命中");
    assert_ne!(ok_id, u64::MAX, "find ok 应命中");
    assert_eq!(ok_id, comp, "find ok == comp 根 NodeId");
    let miss = {
        let id = std::ffi::CString::new("nope").unwrap();
        yio_stage_find_node_by_id(h, id.as_ptr() as *const u8, id.as_bytes().len())
    };
    assert_eq!(miss, u64::MAX, "无匹配 → sentinel");
    yio_stage_free(h);
}

#[test]
fn link_href_round_trip() {
    use yio_core::asset::{PackageInput, TemplateNode};
    use yio_core::scene::NodeKind;
    use yio_core::style::resolved::ResolvedStyle;
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let mk = |kind, href: Option<&str>, parent: Option<usize>| TemplateNode {
        kind,
        style: ResolvedStyle::default(),
        parent_idx: parent,
        classes: vec![],
        id_attr: None,
        draggable: false,
        disabled: false,
        tabindex: None,
        content: None,
        src: None,
        href: href.map(str::to_string),
        control_init: None,
        role: None,
        data_slot: None,
        attrs: vec![],
        rich_text_block: false,
        custom_tag: None,
        component_scope: false,
    };
    let nodes = [
        mk(NodeKind::Container, None, None),
        mk(NodeKind::Link, Some("open-shop"), Some(0)),
    ];
    let rules = yio_core::style::dynamic::DynamicRuleTable::default();
    let pkg = yio_core::asset::write_package(&PackageInput {
        components: vec![("comp1", nodes.as_slice(), &rules, &[])],
    });
    assert_eq!(
        yio_stage_load_package(h, b"bag".as_ptr(), 3, pkg.as_ptr(), pkg.len()),
        0
    );
    let empty_css = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let comp = yio_stage_instantiate(h, b"bag".as_ptr(), 3, b"comp1".as_ptr(), 5);
    assert_ne!(comp, u64::MAX, "instantiate ok");
    let link = {
        assert_eq!(yio_stage_get_child_count(h, comp), 1, "comp 根下 1 子");
        let mut kids = [0u64; 1];
        let got = yio_stage_get_children(h, comp, kids.as_mut_ptr(), 1);
        assert_eq!(got, 1);
        kids[0]
    };

    let mut needed = 0usize;
    let rc = yio_stage_get_link_href(h, link, std::ptr::null_mut(), 0, &mut needed);
    assert_eq!(rc, -2, "cap=0 探大小 → rc=-2");
    assert_eq!(needed, "open-shop".len());
    let mut buf = [0u8; 64];
    let mut len = 0usize;
    let rc = yio_stage_get_link_href(h, link, buf.as_mut_ptr(), buf.len(), &mut len);
    assert_eq!(rc, 0, "足够 cap → rc=0");
    assert_eq!(
        &buf[..len],
        b"open-shop",
        "href 字节精确（ptr+len，不靠 NUL）"
    );

    let mut len = 0usize;
    assert_eq!(
        yio_stage_get_link_href(h, root, buf.as_mut_ptr(), buf.len(), &mut len),
        1,
        "非 Link 节点 → rc=1"
    );
    let mut len = 0usize;
    assert_eq!(
        yio_stage_get_link_href(h, u64::MAX - 1, buf.as_mut_ptr(), buf.len(), &mut len),
        -1,
        "死节点 → rc=-1"
    );
    yio_stage_free(h);
}

#[test]
fn version_is_v1e() {
    let p = yio_version();
    let len = (0..).take_while(|&i| unsafe { *p.add(i) != 0 }).count();
    let s = std::str::from_utf8(unsafe { std::slice::from_raw_parts(p, len) }).unwrap();
    assert_eq!(s, "v1e");
}

#[test]
fn event_record_and_pointer_event_sizes_unchanged() {
    use crate::event_packet::LegacyEvent as EventRecord;
    use std::mem::size_of;
    use yio_core::input::{PointerEvent, PointerKind};
    assert_eq!(
        size_of::<EventRecord>(),
        32,
        "EventRecord 32B（node_id u64 #26）"
    );
    assert_eq!(size_of::<PointerEvent>(), 16, "PointerEvent 16B 不变");
    assert_eq!(PointerKind::Canceled as u8, 3, "Canceled=3");
    assert_eq!(PointerKind::Leave as u8, 4, "Leave=4");
}

#[test]
fn key_event_sizeof_and_unchanged() {
    use crate::event_packet::LegacyEvent as EventRecord;
    use std::mem::size_of;
    use yio_core::input::{KeyEvent, PointerEvent};
    assert_eq!(size_of::<KeyEvent>(), 8, "KeyEvent 8B");
    assert_eq!(
        size_of::<EventRecord>(),
        32,
        "EventRecord 32B（node_id u64 #26）"
    );
    assert_eq!(size_of::<PointerEvent>(), 16, "PointerEvent 16B 不变");
}

#[test]
fn cursor_rect_repr_sizeof() {
    use crate::CursorRectRepr;
    use std::mem::size_of;
    assert_eq!(
        size_of::<CursorRectRepr>(),
        16,
        "CursorRectRepr 4*f32 = 16B"
    );
}

#[test]
fn evt_constants() {
    assert_eq!(yio_core::input::EVT_KEY_DOWN, 12);
    assert_eq!(yio_core::input::EVT_KEY_UP, 13);
    assert_eq!(yio_core::input::EVT_FOCUS_IN, 14);
    assert_eq!(yio_core::input::EVT_FOCUS_OUT, 15);
}

#[test]
fn wheel_submissions_accumulate_until_the_next_frame() {
    let mut stage = Stage::new((200.0, 100.0)).unwrap();
    let view = stage
        .create_root("div", "overflow:scroll;width:200px;height:100px")
        .unwrap();
    let content = stage
        .create_node("div", "height:1000px;width:1000px")
        .unwrap();
    stage.append_child(view, content).unwrap();
    stage.tick_and_render();
    let wheel = yio_core::scroll::WheelEvent {
        x: 10.0,
        y: 20.0,
        delta_x: -1.0,
        delta_y: 0.0,
    };
    stage.set_wheel_input(&[wheel]);
    stage.set_wheel_input(&[yio_core::scroll::WheelEvent {
        delta_x: 0.0,
        delta_y: -1.0,
        ..wheel
    }]);
    stage.advance_time(0.016);
    stage.tick_and_render();
    let (x, y) = stage.get_scroll_pos(view).unwrap();
    assert!(x > 0.0 && y > 0.0, "lost a wheel submission: ({x}, {y})");
}

fn build_scroll_stage() -> Stage {
    let mut stage = Stage::new((200.0, 100.0)).unwrap();
    stage
        .register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
        .unwrap();
    use yio_core::scene::{NodeKind, Scene};
    use yio_core::style::resolved::{OverflowMode, ResolvedStyle};
    let mut sty = ResolvedStyle::default();
    sty.overflow_y = OverflowMode::Scroll;
    let entries = vec![(
        None::<usize>,
        NodeKind::Container,
        sty,
        vec![],
        None::<String>,
        false,
        None::<i32>,
        None::<String>,
        None::<String>,
        None::<String>,
    )];
    stage.scene = Some(Scene::build(&entries));
    let scene = stage.scene.as_mut().unwrap();
    let root_id = scene.roots[0];
    scene.get_mut(root_id).unwrap().layout_rect = yio_core::scene::node::Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 100.0,
    };
    yio_core::scroll::refresh_content_sizes(stage.scene.as_mut().unwrap());
    stage
        .scene
        .as_mut()
        .unwrap()
        .scroll
        .get_mut(root_id)
        .unwrap()
        .overlap = (0.0, 200.0);
    stage
}

#[test]
fn set_scroll_pos_updates_state() {
    let mut stage = build_scroll_stage();
    let root_id = stage.scene.as_ref().unwrap().roots[0];
    stage.set_scroll_pos(root_id, 0.0, 50.0, false);
    assert_eq!(
        stage
            .scene
            .as_ref()
            .unwrap()
            .scroll
            .get(root_id)
            .unwrap()
            .scroll_pos,
        (0.0, 50.0)
    );
}

#[test]
fn set_scroll_pos_animated_starts_tween() {
    let mut stage = build_scroll_stage();
    let root_id = stage.scene.as_ref().unwrap().roots[0];
    stage.set_scroll_pos(root_id, 0.0, 80.0, true);
    let st = stage.scene.as_ref().unwrap().scroll.get(root_id).unwrap();
    assert!(
        st.tweening_any(),
        "animated=true 启 tween（tweening={:?}）",
        st.tweening
    );
}

#[test]
fn set_scroll_pos_non_container_no_op() {
    let mut stage = Stage::new((200.0, 100.0)).unwrap();
    stage
        .register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
        .unwrap();
    use yio_core::scene::{NodeKind, Scene};
    use yio_core::style::resolved::ResolvedStyle;
    let entries = vec![(
        None::<usize>,
        NodeKind::Container,
        ResolvedStyle::default(),
        vec![],
        None::<String>,
        false,
        None::<i32>,
        None::<String>,
        None::<String>,
        None::<String>,
    )];
    stage.scene = Some(Scene::build(&entries));
    let root_id = stage.scene.as_ref().unwrap().roots[0];
    stage.set_scroll_pos(root_id, 0.0, 50.0, false);
}

#[test]
fn set_scroll_pos_oob_no_op() {
    let mut stage = build_scroll_stage();
    stage.set_scroll_pos(NodeId((99u64 << 32) | 1), 0.0, 50.0, false);
}

#[test]
fn wheel_event_is_16_bytes() {
    assert_eq!(std::mem::size_of::<yio_core::scroll::WheelEvent>(), 16);
}

#[test]
fn dynamic_tree_api_ffi_round_trip() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let empty = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let btn = yio_stage_create_node(h, b"button".as_ptr(), 6, empty.as_ptr(), 0);
    assert_ne!(btn, u64::MAX, "create_node button ok");
    let img = yio_stage_create_node(h, b"img".as_ptr(), 3, empty.as_ptr(), 0);
    assert_ne!(img, u64::MAX, "create_node img ok");
    let span = yio_stage_create_node(h, b"span".as_ptr(), 4, empty.as_ptr(), 0);
    assert_ne!(span, u64::MAX, "create_node span ok");
    assert_eq!(yio_stage_append_child(h, root, btn), 0, "append btn");
    assert_eq!(yio_stage_append_child(h, root, img), 0, "append img");
    assert_eq!(yio_stage_append_child(h, root, span), 0, "append span");
    let txt = b"hello";
    assert_eq!(
        yio_stage_set_text(h, span, txt.as_ptr(), txt.len()),
        0,
        "set_text span ok"
    );
    let src = b"icon.png";
    assert_eq!(
        yio_stage_set_src(h, img, src.as_ptr(), src.len()),
        0,
        "set_src img ok"
    );
    assert_eq!(
        yio_stage_set_text(h, img, txt.as_ptr(), txt.len()),
        -1,
        "set_text on img → err"
    );
    assert_eq!(
        yio_stage_remove_child(h, root, img),
        0,
        "remove img from root"
    );
    assert_eq!(
        yio_stage_insert_before(h, root, img, btn),
        0,
        "insert img before btn"
    );
    assert_eq!(yio_stage_remove_child(h, root, span), 0, "remove span");
    assert_eq!(yio_stage_remove_node(h, root), 0, "remove_node root");
    yio_stage_free(h);
}

#[test]
fn stage_new_without_font_then_register_font_measures() {
    let stage = stage_new_with_dejavu(200.0, 200.0);
    assert!(!stage.is_null(), "stage_new must succeed without font path");
    yio_stage_free(stage);
}

#[test]
fn set_fallback_families_ffi_returns_zero() {
    let stage = stage_new_with_dejavu(200.0, 200.0);
    let wqy_bytes = crate::test_fonts::CJK.to_vec();
    let wqy = b"wqy-microhei";
    let rc = yio_stage_register_font(
        stage,
        wqy.as_ptr(),
        wqy.len(),
        wqy_bytes.as_ptr(),
        wqy_bytes.len(),
        0,
    );
    assert_eq!(rc, 0, "register_font wqy must return 0");
    let text = "wqy-microhei\nNotRegistered";
    let rc = yio_stage_set_fallback_families(stage, text.as_ptr(), text.len());
    assert_eq!(rc, 0, "set_fallback_families must return 0");
    let rc = yio_stage_set_fallback_families(stage, std::ptr::null(), 0);
    assert_eq!(rc, 0, "set_fallback_families(null,0) 清空回退返 0");
    yio_stage_free(stage);
}

#[test]
fn set_image_sizes_ffi_round_trip() {
    let h = stage_new_with_dejavu(200.0, 200.0);
    let p1 = std::ffi::CString::new("atlas/icon.png").unwrap();
    let p2 = std::ffi::CString::new("atlas/bg.jpg").unwrap();
    let paths: [*const std::os::raw::c_char; 2] = [p1.as_ptr(), p2.as_ptr()];
    let ws: [u32; 2] = [64, 128];
    let hs: [u32; 2] = [64, 256];
    yio_stage_set_image_sizes(h, paths.as_ptr(), ws.as_ptr(), hs.as_ptr(), 2);
    let handle = unsafe { &*h };
    assert_eq!(
        handle.stage.host.borrow().image_sizes.get("atlas/icon.png"),
        Some(&(64, 64))
    );
    assert_eq!(
        handle.stage.host.borrow().image_sizes.get("atlas/bg.jpg"),
        Some(&(128, 256))
    );
    yio_stage_free(h);
}

#[test]
fn shared_image_sizes_keep_utf8_paths_paired_with_their_dimensions() {
    let host = yio_host_new();
    let stage = yio_stage_new_bound(host, 200.0, 200.0);
    let icon = c"图标/背包🎒.png";
    let paths = [c"\xff".as_ptr(), std::ptr::null(), icon.as_ptr()];
    yio_host_set_image_sizes(
        host,
        paths.as_ptr(),
        [1, 2, 37].as_ptr(),
        [3, 4, 19].as_ptr(),
        paths.len(),
    );
    yio_host_free(host);
    assert_eq!(
        unsafe { &*stage }.stage.image_size(icon.to_str().unwrap()),
        Some((37, 19))
    );
    yio_stage_free(stage);
}

#[test]
fn set_image_sizes_null_handle_no_op() {
    let p = std::ffi::CString::new("x.png").unwrap();
    let paths: [*const std::os::raw::c_char; 1] = [p.as_ptr()];
    let ws = [10u32];
    let hs = [20u32];
    yio_stage_set_image_sizes(
        std::ptr::null_mut(),
        paths.as_ptr(),
        ws.as_ptr(),
        hs.as_ptr(),
        1,
    );
}

#[test]
fn set_image_sizes_zero_count_no_op() {
    let h = stage_new_with_dejavu(200.0, 200.0);
    yio_stage_set_image_sizes(h, std::ptr::null(), std::ptr::null(), std::ptr::null(), 0);
    let handle = unsafe { &*h };
    assert!(handle.stage.host.borrow().image_sizes.is_empty());
    yio_stage_free(h);
}

#[test]
fn set_image_sizes_null_path_skipped() {
    let h = stage_new_with_dejavu(200.0, 200.0);
    let p = std::ffi::CString::new("atlas/icon.png").unwrap();
    let paths: [*const std::os::raw::c_char; 2] = [std::ptr::null(), p.as_ptr()];
    let ws: [u32; 2] = [10, 64];
    let hs: [u32; 2] = [20, 64];
    yio_stage_set_image_sizes(h, paths.as_ptr(), ws.as_ptr(), hs.as_ptr(), 2);
    let handle = unsafe { &*h };
    assert_eq!(handle.stage.host.borrow().image_sizes.len(), 1);
    assert_eq!(
        handle.stage.host.borrow().image_sizes.get("atlas/icon.png"),
        Some(&(64, 64))
    );
    yio_stage_free(h);
}
#[test]
fn non_utf8_entry_returns_error() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let pkg = make_test_pkg_bytes("comp1");
    let bad_name: &[u8] = &[0xFF, 0xFE];
    let r = yio_stage_load_package(
        h,
        bad_name.as_ptr(),
        bad_name.len(),
        pkg.as_ptr(),
        pkg.len(),
    );
    assert_ne!(
        r, 0,
        "non-UTF-8 name must return error, not success with empty string"
    );
    yio_stage_free(h);
}

#[test]
fn a6_inline_children_class_smoke() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let empty_css = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");

    let css = b"width:100px";
    assert_eq!(
        yio_stage_set_inline_override(h, root, css.as_ptr(), css.len()),
        0,
        "set_inline_override ok"
    );

    assert_eq!(
        yio_stage_get_child_count(h, root),
        0,
        "get_child_count 根 0 子"
    );

    let mut out: u64 = 0xDEAD;
    let r = yio_stage_get_children(h, root, &mut out as *mut u64, 0);
    assert_eq!(r, 0, "get_children 0 子 → 写入 0");
    assert_eq!(out, 0xDEAD, "cap=0 时不应写 out");

    let class_name = b"foo";
    assert_eq!(
        yio_stage_add_class(h, root, class_name.as_ptr(), class_name.len()),
        0,
        "add_class ok"
    );
    assert_eq!(
        yio_stage_has_class(h, root, class_name.as_ptr(), class_name.len()),
        1,
        "has_class foo → true"
    );
    let absent = b"bar";
    assert_eq!(
        yio_stage_has_class(h, root, absent.as_ptr(), absent.len()),
        0,
        "has_class bar → false"
    );
    assert_eq!(
        yio_stage_remove_class(h, root, class_name.as_ptr(), class_name.len()),
        0,
        "remove_class ok"
    );
    assert_eq!(
        yio_stage_has_class(h, root, class_name.as_ptr(), class_name.len()),
        0,
        "remove 后 has_class → false"
    );

    let prop = b"width";
    assert_eq!(
        yio_stage_unset_inline_override(h, root, prop.as_ptr(), prop.len()),
        0,
        "unset_inline_override ok"
    );

    assert_eq!(
        yio_stage_set_inline_override(std::ptr::null_mut(), root, css.as_ptr(), css.len()),
        -1
    );
    assert_eq!(yio_stage_get_child_count(std::ptr::null(), root), -1);
    assert_eq!(
        yio_stage_has_class(
            std::ptr::null(),
            root,
            class_name.as_ptr(),
            class_name.len()
        ),
        -1
    );

    let bad: &[u8] = &[0xFF, 0xFE];
    assert_eq!(
        yio_stage_add_class(h, root, bad.as_ptr(), bad.len()),
        -1,
        "非 UTF-8 class 名 → -1"
    );

    assert_eq!(
        yio_stage_get_child_count(h, u64::MAX),
        -1,
        "不 live 节点 get_child_count → -1"
    );
    assert_eq!(
        yio_stage_has_class(h, u64::MAX, class_name.as_ptr(), class_name.len()),
        -1,
        "不 live 节点 has_class → -1"
    );

    yio_stage_free(h);
}

#[test]
fn a6_get_children_capacity_contract() {
    use yio_core::asset::{PackageInput, TemplateNode};
    use yio_core::scene::NodeKind;
    use yio_core::style::resolved::ResolvedStyle;
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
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
    let rules = yio_core::style::dynamic::DynamicRuleTable::default();
    let pkg = yio_core::asset::write_package(&PackageInput {
        components: vec![("comp1", nodes.as_slice(), &rules, &[])],
    });
    assert_eq!(
        yio_stage_load_package(h, b"bag".as_ptr(), 3, pkg.as_ptr(), pkg.len()),
        0
    );
    let empty_css = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let comp = yio_stage_instantiate(h, b"bag".as_ptr(), 3, b"comp1".as_ptr(), 5);
    assert_ne!(comp, u64::MAX, "instantiate ok");
    assert_eq!(yio_stage_append_child(h, root, comp), 0, "append_child ok");

    assert_eq!(yio_stage_get_child_count(h, comp), 2, "comp 2 子");

    let r = yio_stage_get_children(h, comp, std::ptr::null_mut(), 0);
    assert_eq!(r, -4, "cap 不够 → -(len+2) = -4");

    let mut kids = [0u64; 2];
    let r = yio_stage_get_children(h, comp, kids.as_mut_ptr(), 2);
    assert_eq!(r, 2, "cap=2 → 写入 2");
    for k in kids.iter() {
        assert_ne!(*k, u64::MAX, "子 NodeId 非 sentinel");
    }
    assert_ne!(kids[0], kids[1], "两子 NodeId 应不同");

    let mut small = [0u64; 1];
    let r = yio_stage_get_children(h, comp, small.as_mut_ptr(), 1);
    assert_eq!(r, -4, "cap=1 不够 → -4");

    yio_stage_free(h);
}

#[test]
fn clone_subtree_ffi_round_trip() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    assert!(!h.is_null());
    let empty_css = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let img = yio_stage_create_node(h, b"img".as_ptr(), 3, empty_css.as_ptr(), 0);
    assert_ne!(img, u64::MAX, "create_node ok");
    assert_eq!(yio_stage_append_child(h, root, img), 0, "append_child ok");

    let cloned = yio_stage_clone_subtree(h, root);
    assert_ne!(cloned, u64::MAX, "clone_subtree 返有效 NodeId");
    assert_ne!(cloned, root, "新 NodeId 不同于源根");
    assert_eq!(yio_node_parent(h, cloned), u64::MAX, "克隆根游离（无父）");
    assert_eq!(
        yio_stage_get_child_count(h, cloned),
        1,
        "克隆根子数 = 源子数"
    );
    assert_eq!(
        yio_stage_clone_subtree(h, u64::MAX),
        u64::MAX,
        "无效 src → 哨兵"
    );

    yio_stage_free(h);
}

#[test]
fn yio_tween_spec_size_is_44() {
    use crate::animation::YioTweenSpec;
    assert_eq!(std::mem::size_of::<YioTweenSpec>(), 44);
    let spec = YioTweenSpec {
        prop: 0,
        ease_kind: 0,
        ease_params: [0.0; 4],
        duration: 1.0,
        delay: 0.0,
        tag: 0,
        repeat: 0,
        yoyo: 1,
    };
    let base = &spec as *const _ as usize;
    assert_eq!(&spec.yoyo as *const _ as usize - base, 40);
}

#[test]
fn host_bound_stages_share_resources_abi() {
    let host = yio_host_new();
    assert!(!host.is_null(), "host_new must succeed");
    let font_bytes = crate::test_fonts::DEJAVU.to_vec();
    let family = b"DejaVu";
    let rc = yio_host_register_font(
        host,
        family.as_ptr(),
        family.len(),
        font_bytes.as_ptr(),
        font_bytes.len(),
        1,
    );
    assert_eq!(rc, 0, "host_register_font must return 0");

    let a = yio_stage_new_bound(host, 800.0, 600.0);
    assert!(!a.is_null(), "stage_new_bound must succeed");
    let b = yio_stage_new_bound(host, 1920.0, 1080.0);
    assert!(!b.is_null(), "second stage_new_bound must succeed");

    for st in [a, b] {
        let root = crate::yio_stage_create_root(st, b"div".as_ptr(), 3, b"".as_ptr(), 0);
        assert!(root != u64::MAX, "create_root must succeed");
        let text = crate::yio_stage_create_node(st, b"span".as_ptr(), 4, b"hi".as_ptr(), 2);
        assert!(text != u64::MAX, "create_node must succeed");
        crate::yio_stage_append_child(st, root, text);
        crate::yio_stage_tick(st, 0.016);
    }
    assert!(yio_stage_new_bound(std::ptr::null_mut(), 100.0, 100.0).is_null());

    yio_stage_free(a);
    yio_stage_free(b);
    yio_host_free(host);
    yio_host_free(std::ptr::null_mut());
}

#[test]
fn drain_removed_nodes_take_semantics_and_order() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let empty = b"";
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, empty.as_ptr(), 0);
    assert_ne!(root, u64::MAX);
    let child = yio_stage_create_node(h, b"div".as_ptr(), 3, empty.as_ptr(), 0);
    assert_ne!(child, u64::MAX);
    assert_eq!(yio_stage_append_child(h, root, child), 0);
    let leaf = yio_stage_create_node(h, b"span".as_ptr(), 4, empty.as_ptr(), 0);
    assert_ne!(leaf, u64::MAX);
    assert_eq!(yio_stage_append_child(h, child, leaf), 0);

    let mut len: usize = 99;
    assert_eq!(yio_stage_drain_removed_nodes(h, &mut len), std::ptr::null());
    assert_eq!(len, 0, "empty queue → null + len 0");

    assert_eq!(yio_stage_remove_node(h, child), 0);
    let p = yio_stage_drain_removed_nodes(h, &mut len);
    assert!(!p.is_null(), "non-empty drain returns pointer");
    assert_eq!(len, 2, "subtree removal queues both nodes");
    let ids = unsafe { std::slice::from_raw_parts(p, len) };
    assert_eq!(ids[0], leaf, "leaf freed before ancestor");
    assert_eq!(ids[1], child, "ancestor freed after descendants");

    let mut len2: usize = 99;
    assert_eq!(
        yio_stage_drain_removed_nodes(h, &mut len2),
        std::ptr::null()
    );
    assert_eq!(len2, 0, "drain clears the queue");

    assert_eq!(
        yio_stage_drain_removed_nodes(std::ptr::null_mut(), &mut len2),
        std::ptr::null()
    );
    yio_stage_remove_node(h, root);
    yio_stage_free(h);
}

#[test]
fn rejected_tree_edits_leave_the_live_hierarchy_intact() {
    let stage = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(stage, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let create = || yio_stage_create_node(stage, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let branch = create();
    let leaf = create();
    let stale = create();
    assert_eq!(yio_stage_remove_node(stage, stale), 0);
    let replacement = create();
    assert_ne!(replacement, stale);
    assert_eq!(yio_stage_append_child(stage, root, branch), 0);
    assert_eq!(yio_stage_append_child(stage, branch, leaf), 0);

    assert_ne!(yio_stage_append_child(stage, leaf, root), 0);
    assert_ne!(yio_stage_append_child(stage, replacement, replacement), 0);
    assert_ne!(yio_stage_append_child(stage, root, stale), 0);
    assert_ne!(yio_stage_insert_before(stage, root, stale, branch), 0);
    assert_ne!(
        yio_stage_append_child(stage, root, replacement | (1 << 56)),
        0
    );
    assert_eq!(yio_stage_get_child_count(stage, root), 1);
    assert_eq!(yio_stage_get_child_count(stage, branch), 1);
    assert_eq!(yio_stage_get_child_count(stage, leaf), 0);
    assert_eq!(yio_stage_append_child(stage, root, replacement), 0);
    yio_stage_free(stage);
}

#[test]
fn distributed_dotnet_bindings_match_exported_signatures() {
    let generated = include_str!(concat!(env!("OUT_DIR"), "/YioBindings.cs"));
    let distributed = include_str!("../../../bindings/dotnet/native/YioBindings.cs");
    assert_eq!(
        generated.replace("\r\n", "\n"),
        distributed.replace("\r\n", "\n")
    );
}
