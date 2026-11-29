use super::*;
use crate::event_packet::LegacyEvent as EventRecord;
use crate::test_helpers::stage_new_with_dejavu;
use std::ffi::CStr;
use yio_core::scene::node::{ControlState, EditState, NodeKind};
use yio_core::scene::NodeId;
use yio_core::style::resolved::DisplayMode;

fn make_progress_stage(value: f32, max: f32) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene.controls.ensure(
        NodeId(root),
        ControlState::Progress {
            value,
            min: 0.0,
            max,
            indeterminate: false,
        },
    );
    (h, root)
}

fn make_slider_stage(value: f32, min: f32, max: f32, step: f32) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene.controls.ensure(
        NodeId(root),
        ControlState::Slider {
            value,
            min,
            max,
            step,
            dragging: false,
        },
    );
    (h, root)
}

fn make_toggle_stage(checked: bool) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene
        .controls
        .ensure(NodeId(root), ControlState::Toggle { checked });
    (h, root)
}

#[test]
fn version_returns_c_string() {
    unsafe {
        let s = CStr::from_ptr(yio_version() as *const i8);
        assert_eq!(s.to_str().unwrap(), "v1e");
    }
}

#[test]
fn ffi_get_node_kind_div_and_invalid() {
    let h = stage_new_with_dejavu(100.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let mut kind: u8 = 255;
    let rc = yio_stage_get_node_kind(h, root, &mut kind);
    assert_eq!(rc, 0, "div kind rc");
    assert_eq!(kind, NodeKind::Container as u8, "div == Container(0)");
    let rc_bad = yio_stage_get_node_kind(h, u64::MAX, &mut kind);
    assert_ne!(
        rc_bad, 0,
        "invalid node must not return 0 (collides with Container)"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_get_node_computed_style_div() {
    let h = stage_new_with_dejavu(100.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let mut repr = ComputedNodeStyleRepr::default();
    let rc = yio_stage_get_node_computed_style(h, root, &mut repr);
    assert_eq!(rc, 0, "computed style rc");
    assert_eq!(repr.opacity, 1.0);
    assert_eq!(repr.display_mode, DisplayMode::Block as u8);
    let rc_bad = yio_stage_get_node_computed_style(h, u64::MAX, &mut repr);
    assert_ne!(rc_bad, 0);
    yio_stage_free(h);
}

#[test]
fn computed_style_repr_is_aligned_pod() {
    let sz = std::mem::size_of::<ComputedNodeStyleRepr>();
    assert!(
        sz > 0 && sz.is_multiple_of(4),
        "repr(C) POD must be 4-byte aligned: got {sz}"
    );
}

#[test]
fn ffi_null_out_is_error() {
    let h = stage_new_with_dejavu(100.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let rc = yio_stage_get_node_kind(h, root, std::ptr::null_mut());
    assert_ne!(
        rc, 0,
        "get_node_kind: null out + existing node must not return 0"
    );
    let rc_c = yio_stage_get_node_computed_style(h, root, std::ptr::null_mut());
    assert_ne!(
        rc_c, 0,
        "get_node_computed_style: null out + existing node must not return 0"
    );
    yio_stage_free(h);
}

#[test]
fn create_root_null_css_does_not_ub() {
    let h = stage_new_with_dejavu(100.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, std::ptr::null(), 0);
    assert_ne!(
        root,
        u64::MAX,
        "create_root with null css must succeed (treated as empty css)"
    );
    yio_stage_free(h);
}

#[test]
fn create_node_null_css_does_not_ub() {
    let h = stage_new_with_dejavu(100.0, 100.0);
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, std::ptr::null(), 0);
    assert_ne!(
        node,
        u64::MAX,
        "create_node with null css must succeed (treated as empty css)"
    );
    yio_stage_free(h);
}

#[test]
fn set_inline_override_null_css_does_not_ub() {
    let h = stage_new_with_dejavu(100.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let rc = yio_stage_set_inline_override(h, root, std::ptr::null(), 0);
    assert_eq!(
        rc, 0,
        "set_inline_override with null css must succeed (treated as empty css)"
    );
    yio_stage_free(h);
}

#[test]
fn set_text_null_does_not_ub() {
    let h = stage_new_with_dejavu(100.0, 100.0);
    let text = yio_stage_create_node(h, b"span".as_ptr(), 4, std::ptr::null(), 0);
    assert_ne!(text, u64::MAX, "create span ok");
    let rc = yio_stage_set_text(h, text, std::ptr::null(), 0);
    assert_eq!(
        rc, 0,
        "set_text with null text must succeed (treated as empty content)"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_set_get_control_value_progress() {
    let (h, node) = make_progress_stage(70.0, 100.0);
    let rc = yio_stage_set_control_value(h, node, 90.0);
    assert_eq!(rc, 0, "set_control_value(90) rc");
    let mut out = 0.0f32;
    let rc = yio_stage_get_control_value(h, node, &mut out);
    assert_eq!(rc, 0, "get_control_value rc");
    assert!((out - 90.0).abs() < 0.001, "value == 90, got {out}");
    let rc = yio_stage_set_control_value(h, node, 150.0);
    assert_eq!(rc, 0, "set_control_value(150) rc");
    let rc = yio_stage_get_control_value(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!(
        (out - 100.0).abs() < 0.001,
        "150 clamped to max 100, got {out}"
    );
    let rc = yio_stage_set_control_value(h, node, -10.0);
    assert_eq!(rc, 0);
    let rc = yio_stage_get_control_value(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!((out - 0.0).abs() < 0.001, "-10 clamped to 0, got {out}");
    yio_stage_free(h);
}

#[test]
fn ffi_set_get_control_value_slider() {
    let (h, node) = make_slider_stage(50.0, 0.0, 100.0, 5.0);
    let rc = yio_stage_set_control_value(h, node, 83.0);
    assert_eq!(rc, 0, "set_control_value(83) rc");
    let mut out = 0.0f32;
    let rc = yio_stage_get_control_value(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!(
        (out - 85.0).abs() < 0.001,
        "83 quantized to 85 (step=5), got {out}"
    );
    let rc = yio_stage_set_control_value(h, node, 200.0);
    assert_eq!(rc, 0);
    let rc = yio_stage_get_control_value(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!(
        (out - 100.0).abs() < 0.001,
        "200 clamped to max 100, got {out}"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_control_value_non_value_control_err() {
    let (h, node) = make_toggle_stage(false);
    let rc = yio_stage_set_control_value(h, node, 50.0);
    assert_eq!(rc, -1, "Toggle set_control_value → -1");
    let mut out = -1.0f32;
    let rc = yio_stage_get_control_value(h, node, &mut out);
    assert_eq!(rc, -1, "Toggle get_control_value → -1");
    yio_stage_free(h);
}

#[test]
fn ffi_get_control_value_null_out_err() {
    let (h, node) = make_progress_stage(50.0, 100.0);
    let rc = yio_stage_get_control_value(h, node, std::ptr::null_mut());
    assert_ne!(rc, 0, "null out must not return 0");
    yio_stage_free(h);
}

#[test]
fn ffi_set_get_control_checked_toggle() {
    let (h, node) = make_toggle_stage(false);
    let rc = yio_stage_set_control_checked(h, node, true);
    assert_eq!(rc, 0, "set_control_checked(true) rc");
    let mut out = false;
    let rc = yio_stage_get_control_checked(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!(out, "checked == true");
    let rc = yio_stage_set_control_checked(h, node, false);
    assert_eq!(rc, 0);
    let rc = yio_stage_get_control_checked(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!(!out, "checked == false");
    yio_stage_free(h);
}

#[test]
fn ffi_set_control_checked_non_check_control_err() {
    let (h, node) = make_progress_stage(50.0, 100.0);
    let rc = yio_stage_set_control_checked(h, node, true);
    assert_eq!(rc, -1, "Progress set_control_checked → -1");
    let mut out = true;
    let rc = yio_stage_get_control_checked(h, node, &mut out);
    assert_eq!(rc, -1, "Progress get_control_checked → -1");
    yio_stage_free(h);
}

#[test]
fn ffi_set_get_control_max_progress() {
    let (h, node) = make_progress_stage(50.0, 100.0);
    let rc = yio_stage_set_control_max(h, node, 200.0);
    assert_eq!(rc, 0, "set_control_max(200) rc");
    let mut out = 0.0f32;
    let rc = yio_stage_get_control_max(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!((out - 200.0).abs() < 0.001, "max == 200, got {out}");
    yio_stage_free(h);
}

#[test]
fn ffi_set_get_control_min_step_slider() {
    let (h, node) = make_slider_stage(50.0, 0.0, 100.0, 0.0);
    let rc = yio_stage_set_control_min(h, node, 10.0);
    assert_eq!(rc, 0, "set_control_min(10) rc");
    let mut out = 0.0f32;
    let rc = yio_stage_get_control_min(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!((out - 10.0).abs() < 0.001, "min == 10, got {out}");

    let rc = yio_stage_set_control_step(h, node, 2.0);
    assert_eq!(rc, 0, "set_control_step(2) rc");
    let rc = yio_stage_get_control_step(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!((out - 2.0).abs() < 0.001, "step == 2, got {out}");
    yio_stage_free(h);
}

#[test]
fn ffi_control_min_step_progress_err() {
    let (h, node) = make_progress_stage(50.0, 100.0);
    assert_eq!(yio_stage_set_control_min(h, node, 10.0), 0);
    assert_eq!(yio_stage_set_control_step(h, node, 2.0), -1);
    let mut out = 99.0f32;
    assert_eq!(yio_stage_get_control_min(h, node, &mut out), 0);
    assert_eq!(out, 10.0);
    assert_eq!(yio_stage_get_control_step(h, node, &mut out), -1);
    yio_stage_free(h);
}

#[test]
fn ffi_set_transform_translates_user_transform() {
    let h = stage_new_with_dejavu(200.0, 200.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let rc = yio_stage_set_transform(h, root, 50.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0);
    assert_eq!(rc, 0, "set_transform rc");
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    let node_ref = scene.get(NodeId(root)).expect("node live");
    assert_eq!(node_ref.user_transform.translate, [50.0, 0.0]);
    assert_eq!(node_ref.user_transform.scale, [1.0, 1.0]);
    yio_stage_free(h);
}

#[test]
fn ffi_set_transform_stores_origin() {
    let h = stage_new_with_dejavu(200.0, 200.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let rc = yio_stage_set_transform(h, root, 10.0, 0.0, 1.0, 1.0, 0.0, 5.0, 5.0);
    assert_eq!(rc, 0, "set_transform rc");
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    let node_ref = scene.get(NodeId(root)).expect("node live");
    assert_eq!(node_ref.user_transform.origin, [5.0, 5.0]);
    assert_eq!(node_ref.user_transform.translate, [10.0, 0.0]);
    yio_stage_free(h);
}

#[test]
fn ffi_set_transform_invalid_node_err() {
    let h = stage_new_with_dejavu(200.0, 200.0);
    let rc = yio_stage_set_transform(h, u64::MAX, 10.0, 10.0, 1.0, 1.0, 0.0, 0.0, 0.0);
    assert_eq!(rc, -1, "invalid node set_transform → -1");
    yio_stage_free(h);
}

#[test]
fn ffi_set_control_max_negative_does_not_panic() {
    let (h, node) = make_progress_stage(50.0, 100.0);
    let rc = yio_stage_set_control_max(h, node, -5.0);
    assert_eq!(rc, 0, "set_control_max(-5) on Progress → rc=0 (guard to 0)");
    let mut out = -999.0f32;
    let rc = yio_stage_get_control_max(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!(out >= 0.0, "max guard to ≥0, got {out}");
    let mut v = -999.0f32;
    let rc = yio_stage_get_control_value(h, node, &mut v);
    assert_eq!(rc, 0);
    assert!(v >= 0.0 && v <= out, "value clamp into [0,max], got {v}");
    yio_stage_free(h);
}

#[test]
fn ffi_set_control_value_slider_quantize_respects_max() {
    let (h, node) = make_slider_stage(0.0, 0.0, 100.0, 6.0);
    let rc = yio_stage_set_control_value(h, node, 100.0);
    assert_eq!(rc, 0);
    let mut out = 0.0f32;
    let rc = yio_stage_get_control_value(h, node, &mut out);
    assert_eq!(rc, 0);
    assert!(
        out <= 100.0,
        "quantized value must not exceed max 100, got {out}"
    );
    assert!(
        out >= 0.0,
        "quantized value must not go below min 0, got {out}"
    );
    yio_stage_free(h);
}

fn make_stage_with_focused_textfield(value: &str) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let tf = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(tf, u64::MAX, "create textfield node ok");
    yio_stage_append_child(h, root, tf);
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene.controls.ensure(
        NodeId(tf),
        ControlState::TextField(EditState::from_init(value.into(), String::new(), 0, false)),
    );
    scene.focused_node = Some(NodeId(tf));
    (h, tf)
}

fn textfield_value(h: *mut StageHandle, node: u64) -> String {
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    match scene.controls.get(NodeId(node)) {
        Some(ControlState::TextField(e)) => e.value.clone(),
        _ => panic!("node {node} is not a TextField"),
    }
}

#[test]
fn ffi_text_input_inserts_into_focused_textfield() {
    let (h, tf) = make_stage_with_focused_textfield("ab");
    let cps = [b'b' as u32, b'c' as u32];
    assert_eq!(
        yio_stage_set_text_input(h, cps.as_ptr(), 2),
        0,
        "set_text_input rc"
    );
    yio_stage_tick(h, 0.0);
    assert_eq!(textfield_value(h, tf), "abbc");
    yio_stage_free(h);
}

#[test]
fn ffi_text_input_chinese_into_focused_textfield() {
    let (h, tf) = make_stage_with_focused_textfield("");
    let cps = ['你' as u32, '好' as u32];
    assert_eq!(
        yio_stage_set_text_input(h, cps.as_ptr(), 2),
        0,
        "set_text_input 中文 rc"
    );
    yio_stage_tick(h, 0.0);
    assert_eq!(textfield_value(h, tf), "你好");
    yio_stage_free(h);
}

#[test]
fn ffi_set_text_input_null_is_noop() {
    let (h, tf) = make_stage_with_focused_textfield("ab");
    let rc = yio_stage_set_text_input(h, std::ptr::null(), 0);
    assert_eq!(rc, 0, "null/len=0 must return 0 (no-op)");
    yio_stage_tick(h, 0.0);
    assert_eq!(textfield_value(h, tf), "ab");
    yio_stage_free(h);
}

#[test]
fn ffi_set_text_input_null_handle_err() {
    let rc = yio_stage_set_text_input(std::ptr::null_mut(), std::ptr::null(), 0);
    assert_eq!(rc, -1, "null handle must return -1");
}

fn textfield_text_width(h: *const StageHandle, node: u64) -> Option<f32> {
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    if !matches!(
        scene.controls.get(NodeId(node)),
        Some(ControlState::TextField(_) | ControlState::TextArea(_))
    ) {
        return None;
    }
    scene
        .text_layouts
        .get(NodeId(node).index())
        .and_then(|l| l.as_ref().map(|l| l.text_width))
}

#[test]
fn composition_spliced_into_display() {
    let (h, tf) = make_stage_with_focused_textfield("ab");
    yio_stage_tick(h, 0.0);
    let baseline = textfield_text_width(h, tf).expect("baseline layout measured");
    assert!(baseline > 0.0, "non-empty value must measure > 0");

    let s = b"ni";
    let rc = yio_stage_set_composition(h, tf, s.as_ptr(), s.len(), 2);
    assert_eq!(rc, 0, "set_composition rc");
    yio_stage_tick(h, 0.0);
    let with_comp = textfield_text_width(h, tf).expect("composition layout measured");
    assert!(
        with_comp > baseline,
        "composition spliced in: width {with_comp} must exceed baseline {baseline} (abni > ab)"
    );
    yio_stage_free(h);
}

#[test]
fn commit_composition_appends_to_value() {
    let (h, tf) = make_stage_with_focused_textfield("ab");
    let s = b"ni";
    assert_eq!(
        yio_stage_set_composition(h, tf, s.as_ptr(), s.len(), 2),
        0,
        "set_composition rc"
    );
    assert_eq!(
        yio_stage_commit_composition(h, tf),
        1,
        "commit returns 1 (changed) when a composition was pending"
    );
    yio_stage_tick(h, 0.0);
    assert_eq!(textfield_value(h, tf), "abni");
    yio_stage_free(h);
}

#[test]
fn commit_composition_noop_when_none() {
    let (h, tf) = make_stage_with_focused_textfield("ab");
    assert_eq!(
        yio_stage_commit_composition(h, tf),
        0,
        "commit without composition returns 0 (no change)"
    );
    yio_stage_tick(h, 0.0);
    assert_eq!(textfield_value(h, tf), "ab");
    yio_stage_free(h);
}

#[test]
fn get_cursor_rect_returns_finite_rect() {
    let (h, tf) = make_stage_with_focused_textfield("hello");
    yio_stage_tick(h, 0.0);
    let mut rect = CursorRectRepr::default();
    let rc = yio_stage_get_cursor_rect(h, tf, &mut rect);
    assert_eq!(rc, 0, "get_cursor_rect rc");
    assert!(rect.x.is_finite(), "cursor rect x finite");
    assert!(rect.y.is_finite(), "cursor rect y finite");
    assert!(rect.h > 0.0, "cursor rect h = line height > 0");
    yio_stage_free(h);
}

#[test]
fn get_cursor_rect_pure_translation_no_double_count() {
    let (h, tf) = make_stage_with_focused_textfield("hello");
    yio_stage_tick(h, 0.0);
    let n_id = NodeId(tf);
    {
        let sh = unsafe { &mut *h };
        let scene = sh.stage.scene.as_mut().expect("scene built");
        scene.get_mut(n_id).expect("node").layout_rect.x = 500.0;
        scene.world_transforms[n_id.index()] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    }
    let mut rect = CursorRectRepr::default();
    let rc = yio_stage_get_cursor_rect(h, tf, &mut rect);
    assert_eq!(rc, 0, "get_cursor_rect rc");
    assert!(
        rect.x < 100.0,
        "纯平移 wm[4]=0 时 cursor_rect.x 不应含 layout_rect.x（双重 bug），实际 rect.x={}",
        rect.x
    );
    yio_stage_free(h);
}

#[test]
fn composition_ffi_null_handle_err() {
    let rc = yio_stage_set_composition(std::ptr::null_mut(), 0, b"x".as_ptr(), 1, 0);
    assert_eq!(rc, -1, "null handle set_composition -> -1");
    assert_eq!(
        yio_stage_commit_composition(std::ptr::null_mut(), 0),
        -1,
        "null handle commit -> -1"
    );
    assert_eq!(
        yio_stage_get_cursor_rect(std::ptr::null_mut(), 0, std::ptr::null_mut()),
        -1,
        "null handle get_cursor_rect -> -1"
    );
}

use std::sync::Mutex;
use yio_core::input::{KeyEvent, EVT_VALUE_CHANGED, MOD_CTRL};

/// 剪贴板回调是进程级设置，测试须串行注册。
static CLIP_FFI_TEST_LOCK: Mutex<()> = Mutex::new(());

static FFI_TEST_CLIP: Mutex<String> = Mutex::new(String::new());

/// 回调返回的缓冲区须存活至下一次读取。
static FFI_TEST_GET_BYTES: Mutex<Vec<u8>> = Mutex::new(Vec::new());

unsafe extern "C" fn ffi_test_set(ptr: *const u8, len: usize) -> i32 {
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    *FFI_TEST_CLIP.lock().unwrap() = String::from_utf8_lossy(bytes).into_owned();
    0
}

unsafe extern "C" fn ffi_test_get(out: *mut *mut u8, out_len: *mut usize) -> i32 {
    let mut buffer = FFI_TEST_GET_BYTES.lock().unwrap();
    buffer.clear();
    buffer.extend_from_slice(FFI_TEST_CLIP.lock().unwrap().as_bytes());
    unsafe {
        *out = buffer.as_mut_ptr();
        *out_len = buffer.len();
    }
    0
}

/// 持锁期间保持这组回调和测试剪贴板一致。
fn ffi_clip_setup() -> std::sync::MutexGuard<'static, ()> {
    let g = CLIP_FFI_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    *FFI_TEST_CLIP.lock().unwrap() = String::new();
    yio_register_clipboard(Some(ffi_test_set), Some(ffi_test_get));
    g
}

fn make_stage_with_focused_textfield_selection(
    value: &str,
    selection: Option<(usize, usize)>,
) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let tf = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(tf, u64::MAX, "create textfield node ok");
    yio_stage_append_child(h, root, tf);
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    let mut e = EditState::from_init(value.into(), String::new(), 0, false);
    if let Some((anchor, cursor)) = selection {
        e.anchor = anchor;
        e.cursor = cursor;
    }
    scene
        .controls
        .ensure(NodeId(tf), ControlState::TextField(e));
    if let Some(n) = scene.get_mut(NodeId(tf)) {
        n.kind = NodeKind::TextField;
    }
    scene.focused_node = Some(NodeId(tf));
    (h, tf)
}

fn send_keydown_tick(h: *mut StageHandle, key_code: u32, modifiers: u8) {
    let ke = KeyEvent {
        key_code,
        modifiers,
        is_down: true,
        pad: [0, 0],
    };
    yio_stage_set_key_input(h, &ke, 1);
    yio_stage_tick(h, 0.0);
}

fn drain_events(h: *const StageHandle) -> Vec<EventRecord> {
    let mut len = 0usize;
    let ptr = yio_stage_borrow_events(h, &mut len);
    if ptr.is_null() || len == 0 {
        return Vec::new();
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr as *const EventRecord, len) };
    slice.to_vec()
}

#[test]
fn ffi_ctrl_c_copies_selection() {
    let _g = ffi_clip_setup();
    let (h, tf) = make_stage_with_focused_textfield_selection("hello", Some((0, 3)));
    send_keydown_tick(h, yio_core::input::KEY_C, MOD_CTRL);
    assert_eq!(
        textfield_value(h, tf),
        "hello",
        "copy does not change value"
    );
    assert_eq!(*FFI_TEST_CLIP.lock().unwrap(), "hel", "clipboard filled");
    let events = drain_events(h);
    assert!(
        events.iter().all(|e| e.event_type != EVT_VALUE_CHANGED),
        "Ctrl+C emits no ValueChanged"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_ctrl_x_cuts_and_emits_value_changed() {
    let _g = ffi_clip_setup();
    let (h, tf) = make_stage_with_focused_textfield_selection("hello", Some((1, 4)));
    send_keydown_tick(h, yio_core::input::KEY_X, MOD_CTRL);
    assert_eq!(textfield_value(h, tf), "ho", "selection removed by cut");
    assert_eq!(
        *FFI_TEST_CLIP.lock().unwrap(),
        "ell",
        "clipboard has cut text"
    );
    let events = drain_events(h);
    assert!(
        events
            .iter()
            .any(|e| e.event_type == EVT_VALUE_CHANGED && e.node_id == tf),
        "Ctrl+X emits ValueChanged when value changes"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_cut_preserves_the_selection_when_the_host_cannot_write() {
    unsafe extern "C" fn unavailable(_: *const u8, _: usize) -> i32 {
        -1
    }
    let _guard = ffi_clip_setup();
    for callback in [
        Some(unavailable as unsafe extern "C" fn(*const u8, usize) -> i32),
        None,
    ] {
        yio_register_clipboard(callback, Some(ffi_test_get));
        let (stage, field) = make_stage_with_focused_textfield_selection("A中B", Some((1, 4)));
        let selection = textfield_selection(stage, field);
        send_keydown_tick(stage, yio_core::input::KEY_X, MOD_CTRL);
        assert_eq!(textfield_value(stage, field), "A中B");
        assert_eq!(textfield_selection(stage, field), selection);
        assert!(!drain_events(stage)
            .iter()
            .any(|e| e.event_type == EVT_VALUE_CHANGED));
        yio_stage_free(stage);
    }
    yio_register_clipboard(Some(ffi_test_set), Some(ffi_test_get));
}

#[test]
fn ffi_ctrl_v_pastes_and_emits_value_changed() {
    let _g = ffi_clip_setup();
    *FFI_TEST_CLIP.lock().unwrap() = "hi".into();
    let (h, tf) = make_stage_with_focused_textfield_selection("XY", None);
    send_keydown_tick(h, yio_core::input::KEY_V, MOD_CTRL);
    assert_eq!(textfield_value(h, tf), "XYhi", "clipboard pasted at cursor");
    let events = drain_events(h);
    assert!(
        events
            .iter()
            .any(|e| e.event_type == EVT_VALUE_CHANGED && e.node_id == tf),
        "Ctrl+V emits ValueChanged when value changes"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_ctrl_a_then_ctrl_c_copies_all() {
    let _g = ffi_clip_setup();
    let (h, tf) = make_stage_with_focused_textfield_selection("hello", None);
    send_keydown_tick(h, yio_core::input::KEY_A, MOD_CTRL);
    send_keydown_tick(h, yio_core::input::KEY_C, MOD_CTRL);
    assert_eq!(textfield_value(h, tf), "hello", "value unchanged");
    assert_eq!(
        *FFI_TEST_CLIP.lock().unwrap(),
        "hello",
        "whole value copied"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_ctrl_v_noop_when_clipboard_unregistered() {
    let _g = CLIP_FFI_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    yio_register_clipboard(None, None);
    let (h, tf) = make_stage_with_focused_textfield_selection("XY", None);
    send_keydown_tick(h, yio_core::input::KEY_V, MOD_CTRL);
    assert_eq!(
        textfield_value(h, tf),
        "XY",
        "paste no-op without clipboard registration"
    );
    yio_stage_free(h);
    yio_register_clipboard(Some(ffi_test_set), Some(ffi_test_get));
}

#[test]
fn ffi_clipboard_global_left_registered() {
    let _g = CLIP_FFI_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    yio_register_clipboard(Some(ffi_test_set), Some(ffi_test_get));
}

fn textfield_selection(h: *mut StageHandle, node: u64) -> (usize, usize) {
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    match scene.controls.get(NodeId(node)) {
        Some(ControlState::TextField(e)) => (e.cursor, e.anchor),
        _ => panic!("node {node} is not a TextField"),
    }
}

#[test]
fn ffi_set_get_control_text_round_trip() {
    let (h, tf) = make_stage_with_focused_textfield("old");
    let new = b"new";
    assert_eq!(
        yio_stage_set_control_text(h, tf, new.as_ptr(), new.len()),
        0,
        "set_control_text rc"
    );
    assert_eq!(textfield_selection(h, tf), (3, 3), "cursor moved to end");
    yio_stage_tick(h, 0.0);
    assert_eq!(textfield_value(h, tf), "new", "value replaced");

    let mut buf = [0u8; 16];
    let mut len = 0usize;
    assert_eq!(
        yio_stage_get_control_text(h, tf, buf.as_mut_ptr(), buf.len(), &mut len),
        0,
        "get_control_text rc (buf enough)"
    );
    assert_eq!(len, 3, "written len = value byte len");
    assert_eq!(&buf[..len], b"new", "round-trip value bytes");
    yio_stage_free(h);
}

#[test]
fn ffi_get_control_text_buf_too_small_returns_needed() {
    let (h, tf) = make_stage_with_focused_textfield("hello");
    let mut buf = [0u8; 2];
    let mut len = 0usize;
    let rc = yio_stage_get_control_text(h, tf, buf.as_mut_ptr(), buf.len(), &mut len);
    assert_eq!(rc, -2, "buf too small returns -2");
    assert_eq!(len, 5, "len reports needed size (b\"hello\" = 5)");
    yio_stage_free(h);
}

#[test]
fn ffi_set_control_text_emits_value_changed() {
    let (h, tf) = make_stage_with_focused_textfield("old");
    let new = b"new";
    assert_eq!(
        yio_stage_set_control_text(h, tf, new.as_ptr(), new.len()),
        0
    );
    yio_stage_tick(h, 0.0);
    let events = drain_events(h);
    assert!(
        events
            .iter()
            .any(|e| e.event_type == EVT_VALUE_CHANGED && e.node_id == tf),
        "set_control_text emits ValueChanged on next tick"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_set_selection() {
    let (h, tf) = make_stage_with_focused_textfield("hello");
    assert_eq!(yio_stage_set_selection(h, tf, 1, 3), 0, "set_selection rc");
    assert_eq!(textfield_selection(h, tf), (3, 1), "cursor=3 anchor=1");
    yio_stage_free(h);
}

#[test]
fn ffi_get_selection() {
    let (h, tf) = make_stage_with_focused_textfield("hello");
    assert_eq!(yio_stage_set_selection(h, tf, 4, 1), 0);
    let mut start = 0usize;
    let mut end = 0usize;
    assert_eq!(yio_stage_get_selection(h, tf, &mut start, &mut end), 0);
    assert_eq!(
        (start, end),
        (1, 4),
        "get_selection normalizes to [min,max]"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_set_get_control_placeholder() {
    let (h, tf) = make_stage_with_focused_textfield("");
    let ph = b"type here";
    assert_eq!(
        yio_stage_set_control_placeholder(h, tf, ph.as_ptr(), ph.len()),
        0,
        "set_control_placeholder rc"
    );
    yio_stage_tick(h, 0.0);
    let mut buf = [0u8; 16];
    let mut len = 0usize;
    assert_eq!(
        yio_stage_get_control_placeholder(h, tf, buf.as_mut_ptr(), buf.len(), &mut len),
        0
    );
    assert_eq!(&buf[..len], b"type here", "placeholder round-trip");
    yio_stage_free(h);
}

#[test]
fn ffi_set_control_readonly() {
    let (h, tf) = make_stage_with_focused_textfield("ab");
    assert_eq!(
        yio_stage_set_control_readonly(h, tf, true),
        0,
        "set readonly"
    );
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    match scene.controls.get(NodeId(tf)) {
        Some(ControlState::TextField(e)) => assert!(e.readonly, "readonly set true"),
        _ => panic!("not a textfield"),
    }
    yio_stage_free(h);
}

#[test]
fn ffi_set_control_readonly_numberfield() {
    let (h, n) = make_number_stage("5", 0.0, 10.0, 1.0);
    let rc = yio_stage_set_control_readonly(h, n, true);
    assert_eq!(rc, 0, "set readonly on NumberField returns 0");
    let mut out: u8 = 9;
    let rc = yio_stage_get_control_readonly(h, n, &mut out);
    assert_eq!(rc, 0, "get readonly rc");
    assert_eq!(out, 1, "readonly read back as 1");
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    match scene.controls.get(NodeId(n)) {
        Some(ControlState::NumberField { edit, .. }) => {
            assert!(edit.readonly, "NumberField.edit.readonly is true");
        }
        _ => panic!("ControlState variant changed (expected NumberField)"),
    }
    yio_stage_free(h);

    let (h, s) = make_slider_stage(50.0, 0.0, 100.0, 1.0);
    assert_eq!(
        yio_stage_set_control_readonly(h, s, true),
        -1,
        "non-text control returns -1"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_set_control_maxlength() {
    let (h, tf) = make_stage_with_focused_textfield("ab");
    assert_eq!(
        yio_stage_set_control_maxlength(h, tf, 5),
        0,
        "set maxlength=5"
    );
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    match scene.controls.get(NodeId(tf)) {
        Some(ControlState::TextField(e)) => assert_eq!(e.max_length, Some(5)),
        _ => panic!("not a textfield"),
    }
    yio_stage_free(h);
}

#[test]
fn ffi_set_control_text_non_text_control_err() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_eq!(
        yio_stage_set_control_text(h, root, b"x".as_ptr(), 1),
        -1,
        "non-text-control node returns -1"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_control_text_null_handle_err() {
    assert_eq!(
        yio_stage_set_control_text(std::ptr::null_mut(), 0, b"x".as_ptr(), 1),
        -1
    );
    let mut len = 0usize;
    assert_eq!(
        yio_stage_get_control_text(std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut len),
        -1
    );
}

fn make_stage_with_textarea(value: &str) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let ta = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(ta, u64::MAX, "create textarea node ok");
    yio_stage_append_child(h, root, ta);
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene.controls.ensure(
        NodeId(ta),
        ControlState::TextArea(EditState::from_init(value.into(), String::new(), 0, false)),
    );
    if let Some(n) = scene.get_mut(NodeId(ta)) {
        n.kind = NodeKind::TextArea;
    }
    (h, ta)
}

#[test]
fn ffi_set_control_text_preserves_textarea_variant() {
    let (h, ta) = make_stage_with_textarea("old");
    assert_eq!(
        yio_stage_set_control_text(h, ta, b"new".as_ptr(), 3),
        0,
        "set_control_text rc"
    );
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    match scene.controls.get(NodeId(ta)) {
        Some(ControlState::TextArea(e)) => {
            assert_eq!(e.value, "new", "value replaced");
            assert_eq!(e.cursor, 3, "cursor at end");
            assert_eq!(e.anchor, 3, "anchor at end");
        }
        Some(ControlState::TextField(_)) => {
            panic!("TextArea node rewritten to TextField ControlState by set_control_text");
        }
        _ => panic!("node {ta} lost its control state"),
    }
    yio_stage_free(h);
}

#[test]
fn ffi_set_selection_preserves_textarea_variant() {
    let (h, ta) = make_stage_with_textarea("hello");
    assert_eq!(yio_stage_set_selection(h, ta, 1, 3), 0, "set_selection rc");
    let sh = unsafe { &*h };
    let scene = sh.stage.scene.as_ref().expect("scene built");
    match scene.controls.get(NodeId(ta)) {
        Some(ControlState::TextArea(e)) => {
            assert_eq!((e.cursor, e.anchor), (3, 1), "selection set");
        }
        Some(ControlState::TextField(_)) => {
            panic!("TextArea node rewritten to TextField ControlState by set_selection");
        }
        _ => panic!("node {ta} lost its control state"),
    }
    yio_stage_free(h);
}

fn make_dropdown_stage(selected: usize, open: bool) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(node, u64::MAX, "create dropdown node ok");
    yio_stage_append_child(h, root, node);
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene.controls.ensure(
        NodeId(node),
        ControlState::Dropdown {
            selected_index: selected,
            open,
            open_selected_index: if open { Some(selected) } else { None },
            value_lock: false,
            option_values: Vec::new(),
        },
    );
    if let Some(n) = scene.get_mut(NodeId(node)) {
        n.kind = NodeKind::Dropdown;
    }
    (h, node)
}

fn make_tablist_stage(selected: usize) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(node, u64::MAX, "create tablist node ok");
    yio_stage_append_child(h, root, node);
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene.controls.ensure(
        NodeId(node),
        ControlState::TabList {
            selected_index: selected,
            manual_activation: false,
        },
    );
    if let Some(n) = scene.get_mut(NodeId(node)) {
        n.kind = NodeKind::TabList;
    }
    (h, node)
}

fn make_number_stage(value: &str, min: f32, max: f32, step: f32) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(node, u64::MAX, "create number node ok");
    yio_stage_append_child(h, root, node);
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    let edit = EditState::from_init(value.into(), String::new(), 0, false);
    scene.controls.ensure(
        NodeId(node),
        ControlState::NumberField {
            edit,
            min,
            max,
            step,
        },
    );
    if let Some(n) = scene.get_mut(NodeId(node)) {
        n.kind = NodeKind::NumberField;
    }
    (h, node)
}

#[test]
fn ffi_number_editor_supplies_virtual_keyboard_state() {
    let (h, node) = make_number_stage("", -10.0, 10.0, 1.0);
    let mut len = usize::MAX;
    assert_eq!(
        yio_stage_get_control_text(h, node, std::ptr::null_mut(), 0, &mut len),
        0
    );
    assert_eq!(len, 0);

    let scene = unsafe { &mut *h }.stage.scene.as_mut().unwrap();
    let Some(ControlState::NumberField { edit, .. }) = scene.controls.get_mut(NodeId(node)) else {
        panic!("expected a number editor");
    };
    edit.value = "-.".into();
    edit.anchor = 2;
    edit.cursor = 1;
    edit.max_length = Some(3);

    let mut raw = [0; 2];
    assert_eq!(
        yio_stage_get_control_text(h, node, raw.as_mut_ptr(), raw.len(), &mut len),
        0
    );
    assert_eq!(&raw[..len], b"-.");
    let (mut start, mut end, mut limit) = (0, 0, 0);
    assert_eq!(yio_stage_get_selection(h, node, &mut start, &mut end), 0);
    assert_eq!(yio_stage_get_control_maxlength(h, node, &mut limit), 0);
    assert_eq!((start, end, limit), (1, 2, 3));
    yio_stage_free(h);
}

fn make_readonly_textfield_stage(readonly: bool) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(node, u64::MAX, "create textfield node ok");
    yio_stage_append_child(h, root, node);
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene.controls.ensure(
        NodeId(node),
        ControlState::TextField(EditState::from_init(
            "ab".into(),
            String::new(),
            0,
            readonly,
        )),
    );
    if let Some(n) = scene.get_mut(NodeId(node)) {
        n.kind = NodeKind::TextField;
    }
    (h, node)
}

#[test]
fn ffi_get_node_disabled_reads_flag() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let mut out: u8 = 9;
    yio_stage_get_node_disabled(h, root, &mut out);
    assert_eq!(out, 0, "default not disabled");
    yio_stage_set_node_disabled(h, root, true);
    let mut out: u8 = 9;
    yio_stage_get_node_disabled(h, root, &mut out);
    assert_eq!(out, 1, "disabled flag read back");
    let mut out: u8 = 9;
    yio_stage_get_node_disabled(h, u64::MAX, &mut out);
    assert_eq!(out, 0, "invalid node → 0");
    yio_stage_free(h);
}

#[test]
fn ffi_get_control_readonly_text_and_number() {
    let (h, tf) = make_readonly_textfield_stage(true);
    let mut out: u8 = 9;
    let rc = yio_stage_get_control_readonly(h, tf, &mut out);
    assert_eq!(rc, 0, "textfield rc");
    assert_eq!(out, 1, "textfield readonly=true");
    yio_stage_free(h);

    let (h, n) = make_number_stage("5", 0.0, 10.0, 1.0);
    {
        let sh = unsafe { &mut *h };
        let scene = sh.stage.scene.as_mut().expect("scene built");
        if let Some(ControlState::NumberField { edit, .. }) = scene.controls.get_mut(NodeId(n)) {
            edit.readonly = true;
        }
    }
    let mut out: u8 = 9;
    let rc = yio_stage_get_control_readonly(h, n, &mut out);
    assert_eq!(rc, 0, "numberfield rc");
    assert_eq!(out, 1, "numberfield readonly=true");
    yio_stage_free(h);

    let (h, s) = make_slider_stage(50.0, 0.0, 100.0, 1.0);
    let mut out: u8 = 9;
    let rc = yio_stage_get_control_readonly(h, s, &mut out);
    assert_eq!(rc, -1, "slider get_control_readonly → -1");
    yio_stage_free(h);
}

#[test]
fn blur_releases_the_focused_node_on_the_next_tick() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"button".as_ptr(), 6, b"".as_ptr(), 0);
    yio_stage_request_focus(h, root);
    yio_stage_tick(h, 0.016);
    assert_eq!(yio_stage_focused_node(h), root);
    assert_eq!(yio_stage_blur(h), 0);
    assert_eq!(yio_stage_focused_node(h), root);
    yio_stage_tick(h, 0.016);
    assert_eq!(yio_stage_focused_node(h), u64::MAX);
    yio_stage_free(h);
}

#[test]
fn ffi_dropdown_selected_index_roundtrip() {
    let (h, dd) = make_dropdown_stage(1, false);
    let mut idx: u32 = 99;
    let rc = yio_stage_get_dropdown_selected_index(h, dd, &mut idx);
    assert_eq!(rc, 0, "get rc");
    assert_eq!(idx, 1, "initial selected_index");
    let rc = yio_stage_set_dropdown_selected_index(h, dd, 3);
    assert_eq!(rc, 0, "set rc");
    {
        let sh = unsafe { &*h };
        let scene = sh.stage.scene.as_ref().expect("scene built");
        match scene.controls.get(NodeId(dd)) {
            Some(ControlState::Dropdown {
                selected_index,
                value_lock,
                ..
            }) => {
                assert_eq!(*selected_index, 3, "selected_index updated");
                assert!(*value_lock, "value_lock set to prevent feedback loop");
            }
            _ => panic!("dropdown state lost"),
        }
    }
    let mut idx: u32 = 99;
    let rc = yio_stage_get_dropdown_selected_index(h, dd, &mut idx);
    assert_eq!(rc, 0);
    assert_eq!(idx, 3, "read back updated index");
    let (h2, s) = make_slider_stage(50.0, 0.0, 100.0, 1.0);
    let mut idx: u32 = 0;
    assert_eq!(yio_stage_get_dropdown_selected_index(h2, s, &mut idx), -1);
    assert_eq!(yio_stage_set_dropdown_selected_index(h2, s, 0), -1);
    yio_stage_free(h);
    yio_stage_free(h2);
}

#[test]
fn ffi_dropdown_open_roundtrip() {
    let (h, dd) = make_dropdown_stage(0, false);
    let mut open: u8 = 9;
    let rc = yio_stage_get_dropdown_open(h, dd, &mut open);
    assert_eq!(rc, 0, "get rc");
    assert_eq!(open, 0, "initial closed");
    let rc = yio_stage_set_dropdown_open(h, dd, 1);
    assert_eq!(rc, 0, "set rc");
    let mut open: u8 = 9;
    let rc = yio_stage_get_dropdown_open(h, dd, &mut open);
    assert_eq!(rc, 0);
    assert_eq!(open, 1, "open after set");
    let (h2, t) = make_toggle_stage(false);
    let mut open: u8 = 0;
    assert_eq!(yio_stage_get_dropdown_open(h2, t, &mut open), -1);
    assert_eq!(yio_stage_set_dropdown_open(h2, t, 1), -1);
    yio_stage_free(h);
    yio_stage_free(h2);
}

#[test]
fn ffi_tablist_selected_index_roundtrip() {
    let (h, tl) = make_tablist_stage(0);
    let mut idx: u32 = 99;
    let rc = yio_stage_get_tablist_selected_index(h, tl, &mut idx);
    assert_eq!(rc, 0, "get rc");
    assert_eq!(idx, 0, "initial selected_index");
    let rc = yio_stage_set_tablist_selected_index(h, tl, 2);
    assert_eq!(rc, 0, "set rc");
    let mut idx: u32 = 99;
    let rc = yio_stage_get_tablist_selected_index(h, tl, &mut idx);
    assert_eq!(rc, 0);
    assert_eq!(idx, 2, "read back updated index");
    let (h2, s) = make_slider_stage(50.0, 0.0, 100.0, 1.0);
    let mut idx: u32 = 0;
    assert_eq!(yio_stage_get_tablist_selected_index(h2, s, &mut idx), -1);
    assert_eq!(yio_stage_set_tablist_selected_index(h2, s, 0), -1);
    yio_stage_free(h);
    yio_stage_free(h2);
}

#[test]
fn ffi_number_value_clamp_and_quantize() {
    let (h, n) = make_number_stage("5", 0.0, 10.0, 2.0);
    let rc = yio_stage_set_number_value(h, n, 7.0);
    assert_eq!(rc, 0, "set rc");
    let mut out = -1.0f32;
    let rc = yio_stage_get_number_value(h, n, &mut out);
    assert_eq!(rc, 0, "get rc");
    assert!(
        (out - 8.0).abs() < 0.001,
        "7 quantized to 8 (step=2), got {out}"
    );
    {
        let sh = unsafe { &*h };
        let scene = sh.stage.scene.as_ref().expect("scene built");
        match scene.controls.get(NodeId(n)) {
            Some(ControlState::NumberField { edit, .. }) => {
                assert_eq!(
                    edit.value, "8",
                    "EditState.value rewritten to formatted number"
                );
            }
            _ => panic!("numberfield state lost"),
        }
    }
    let rc = yio_stage_set_number_value(h, n, 15.0);
    assert_eq!(rc, 0);
    let mut out = -1.0f32;
    let rc = yio_stage_get_number_value(h, n, &mut out);
    assert_eq!(rc, 0);
    assert!(
        (out - 10.0).abs() < 0.001,
        "15 clamped to max 10, got {out}"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_number_value_non_number_control_err() {
    let (h, s) = make_slider_stage(50.0, 0.0, 100.0, 1.0);
    let mut out = -1.0f32;
    assert_eq!(
        yio_stage_get_number_value(h, s, &mut out),
        -1,
        "get on slider"
    );
    assert_eq!(yio_stage_set_number_value(h, s, 5.0), -1, "set on slider");
    yio_stage_free(h);
}

#[test]
fn ffi_get_control_min_max_step_number_field() {
    let (h, n) = make_number_stage("5", 0.0, 10.0, 2.0);

    let mut out = -999.0f32;
    let rc = yio_stage_get_control_max(h, n, &mut out);
    assert_eq!(rc, 0, "get_control_max rc");
    assert!((out - 10.0).abs() < 0.001, "max == 10, got {out}");

    let mut out = -999.0f32;
    let rc = yio_stage_get_control_min(h, n, &mut out);
    assert_eq!(rc, 0, "get_control_min rc");
    assert!((out - 0.0).abs() < 0.001, "min == 0, got {out}");

    let mut out = -999.0f32;
    let rc = yio_stage_get_control_step(h, n, &mut out);
    assert_eq!(rc, 0, "get_control_step rc");
    assert!((out - 2.0).abs() < 0.001, "step == 2, got {out}");
    yio_stage_free(h);
}

fn make_anim_stage() -> (*mut StageHandle, u64) {
    use yio_core::scene::animation::{
        AnimatableProps, KeyframeStop, KeyframeStopSelector, KeyframesRule,
    };
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene.keyframes.insert(
        "fadeIn".into(),
        KeyframesRule {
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
                    selector: KeyframeStopSelector::To,
                    props: AnimatableProps {
                        opacity: Some(1.0),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
            ],
        },
    );
    (h, root)
}

#[test]
fn ffi_play_animation_creates_programmatic_player() {
    let (h, root) = make_anim_stage();
    let key = yio_stage_play_animation(h, root, b"fadeIn".as_ptr(), 6);
    assert_ne!(key, 0, "play returns valid PlayerKey");
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().unwrap();
    let p = scene
        .players
        .get(yio_core::scene::animation::player_key_from_u64(key))
        .expect("player inserted");
    assert!(p.programmatic, "node.Play 建的 player 必须 programmatic");
    assert_eq!(p.spec.name, "fadeIn");
    assert_eq!(p.spec.duration, 1.0, "Play 默认时长 1s");
    assert_eq!(p.node, yio_core::scene::NodeId(root));
    let a = scene
        .anim
        .get(yio_core::scene::NodeId(root))
        .expect("first frame written");
    assert_eq!(a.opacity, Some(0.0), "first frame opacity");
    assert_eq!(
        yio_stage_get_animation_state(h, key),
        0,
        "state == Playing(0)"
    );
    assert_eq!(
        yio_stage_play_animation(h, root, b"nope".as_ptr(), 4),
        0,
        "unknown name"
    );
    assert_eq!(
        yio_stage_play_animation(h, u64::MAX, b"fadeIn".as_ptr(), 6),
        0,
        "invalid node"
    );
    assert_eq!(
        yio_stage_play_animation(h, root, std::ptr::null(), 0),
        0,
        "null name"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_pause_resume_animation_state() {
    let (h, root) = make_anim_stage();
    let key = yio_stage_play_animation(h, root, b"fadeIn".as_ptr(), 6);
    assert_ne!(key, 0);
    yio_stage_pause_animation(h, key);
    assert_eq!(yio_stage_get_animation_state(h, key), 1, "paused");
    yio_stage_pause_animation(h, key);
    assert_eq!(yio_stage_get_animation_state(h, key), 1);
    yio_stage_resume_animation(h, key);
    assert_eq!(yio_stage_get_animation_state(h, key), 0, "resumed");
    yio_stage_pause_animation(h, 0);
    yio_stage_resume_animation(h, 0xDEAD_BEEF);
    yio_stage_free(h);
}

#[test]
fn ffi_set_get_animation_time_roundtrip() {
    let (h, root) = make_anim_stage();
    let key = yio_stage_play_animation(h, root, b"fadeIn".as_ptr(), 6);
    assert_ne!(key, 0);
    assert_eq!(
        yio_stage_get_animation_time(h, key),
        0.0,
        "fresh player time 0"
    );
    yio_stage_set_animation_time(h, key, 0.25);
    assert_eq!(yio_stage_get_animation_time(h, key), 0.25, "seek roundtrip");
    assert_eq!(
        yio_stage_get_animation_time(h, 0),
        0.0,
        "invalid key time 0"
    );
    yio_stage_set_animation_time(h, 0xDEAD_BEEF, 0.5);
    yio_stage_free(h);
}

#[test]
fn ffi_stop_animation_is_terminal() {
    let (h, root) = make_anim_stage();
    let key = yio_stage_play_animation(h, root, b"fadeIn".as_ptr(), 6);
    assert_ne!(key, 0);
    yio_stage_stop_animation(h, key);
    assert_eq!(
        yio_stage_get_animation_state(h, key),
        255,
        "stopped == invalid(255)"
    );
    yio_stage_resume_animation(h, key);
    assert_eq!(yio_stage_get_animation_state(h, key), 255);
    yio_stage_tick(h, 1.0 / 60.0);
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().unwrap();
    assert_eq!(
        scene.players.len(),
        0,
        "stopped player recycled by update_all"
    );
    assert_eq!(
        scene
            .anim
            .get(yio_core::scene::NodeId(root))
            .map(|a| a.opacity),
        None,
        "channels cleared"
    );
    assert_eq!(yio_stage_get_animation_time(h, key), 0.0, "dead key time 0");
    yio_stage_free(h);
}

#[test]
fn ffi_animation_state_completed_after_duration() {
    let (h, root) = make_anim_stage();
    let key = yio_stage_play_animation(h, root, b"fadeIn".as_ptr(), 6);
    assert_ne!(key, 0);
    yio_stage_tick(h, 1.1);
    assert_eq!(yio_stage_get_animation_state(h, key), 2, "completed");
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().unwrap();
    assert_eq!(scene.players.len(), 1, "fill both Completed player 保留");
    assert_eq!(
        scene
            .anim
            .get(yio_core::scene::NodeId(root))
            .map(|a| a.opacity),
        Some(Some(1.0))
    );
    yio_stage_free(h);
}

#[test]
fn ffi_animation_on_key_registers_dedup() {
    let (h, root) = make_anim_stage();
    let key = yio_stage_play_animation(h, root, b"fadeIn".as_ptr(), 6);
    assert_ne!(key, 0);
    yio_stage_animation_on_key(h, key, 0.5);
    yio_stage_animation_on_key(h, key, 0.5);
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().unwrap();
    let p = scene
        .players
        .get(yio_core::scene::animation::player_key_from_u64(key))
        .unwrap();
    assert_eq!(p.on_key_percents, vec![0.5], "registered once (dedup)");
    yio_stage_animation_on_key(h, 0, 0.5);
    yio_stage_free(h);
}

#[test]
fn ffi_get_event_string_reads_animation_name() {
    let (h, root) = make_anim_stage();
    let key = yio_stage_play_animation(h, root, b"fadeIn".as_ptr(), 6);
    assert_ne!(key, 0);
    yio_stage_tick(h, 0.016);
    let evs = drain_events(h);
    let start = evs
        .iter()
        .find(|e| e.event_type == 18)
        .expect("START emitted on first tick");
    let idx =
        start.click_count as u32 | ((start.pad[0] as u32) << 8) | ((start.pad[1] as u32) << 16);
    let mut needed = 0usize;
    let rc = yio_stage_get_event_string(h, idx, std::ptr::null_mut(), 0, &mut needed);
    assert_eq!(rc, -2, "probe returns -2");
    assert_eq!(needed, b"fadeIn".len(), "probe reports needed len");
    let mut buf = vec![0u8; needed];
    let rc = yio_stage_get_event_string(h, idx, buf.as_mut_ptr(), buf.len(), &mut needed);
    assert_eq!(rc, 0, "read ok");
    assert_eq!(&buf[..needed], b"fadeIn", "string round-trip");
    let mut n = 0usize;
    let rc = yio_stage_get_event_string(h, u32::MAX, std::ptr::null_mut(), 0, &mut n);
    assert_eq!(rc, -1, "out-of-range index");
    assert_eq!(n, 0);
    let rc = yio_stage_get_event_string(std::ptr::null(), idx, std::ptr::null_mut(), 0, &mut n);
    assert_eq!(rc, -1, "null handle");
    let rc = yio_stage_get_event_string(h, idx, std::ptr::null_mut(), 0, std::ptr::null_mut());
    assert_eq!(rc, -1, "null out_len");
    yio_stage_free(h);
}

fn make_radio_stage(name: &str) -> (*mut StageHandle, u64) {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX, "create_root ok");
    let sh = unsafe { &mut *h };
    let scene = sh.stage.scene.as_mut().expect("scene built");
    scene.controls.ensure(
        NodeId(root),
        ControlState::Radio {
            checked: false,
            name: name.into(),
        },
    );
    (h, root)
}

#[test]
fn ffi_set_control_bounds_numberfield() {
    let (h, n) = make_number_stage("5", 0.0, 10.0, 2.0);
    assert_eq!(yio_stage_set_control_max(h, n, 4.0), 0);
    let mut out = -999.0f32;
    assert_eq!(yio_stage_get_number_value(h, n, &mut out), 0);
    assert!(
        (out - 4.0).abs() < 0.001,
        "value re-clamped into [0,4], got {out}"
    );
    assert_eq!(yio_stage_set_control_max(h, n, -1.0), 0);
    assert_eq!(yio_stage_get_control_max(h, n, &mut out), 0);
    assert!((out - 0.0).abs() < 0.001, "max guard to min 0, got {out}");
    assert_eq!(yio_stage_set_control_max(h, n, 10.0), 0);
    assert_eq!(yio_stage_set_control_min(h, n, 3.0), 0);
    assert_eq!(yio_stage_get_control_min(h, n, &mut out), 0);
    assert!((out - 3.0).abs() < 0.001, "min stored");
    assert_eq!(yio_stage_set_control_step(h, n, 1.0), 0);
    assert_eq!(yio_stage_get_control_step(h, n, &mut out), 0);
    assert!((out - 1.0).abs() < 0.001, "step stored");
    assert_eq!(yio_stage_set_control_step(h, n, -2.0), -1);
    assert_eq!(yio_stage_set_control_step(h, n, f32::NAN), -1);
    let sh = unsafe { &mut *h };
    if let Some(ControlState::NumberField { edit, .. }) =
        sh.stage.scene.as_mut().unwrap().controls.get_mut(NodeId(n))
    {
        edit.value = "abc".into();
    }
    assert_eq!(yio_stage_set_control_max(h, n, 8.0), 0);
    let mut buf = [0u8; 16];
    let mut len = 0usize;
    assert_eq!(
        yio_stage_get_control_text(h, n, buf.as_mut_ptr(), 16, &mut len),
        0
    );
    assert_eq!(&buf[..len], b"abc");
    let sh = unsafe { &mut *h };
    match sh.stage.scene.as_ref().unwrap().controls.get(NodeId(n)) {
        Some(ControlState::NumberField { edit, max, .. }) => {
            assert_eq!(edit.value, "abc", "非数值文本不被动");
            assert!((*max - 8.0).abs() < 0.001, "max 仍生效");
        }
        _ => panic!("numberfield state lost"),
    }
    yio_stage_free(h);
}

#[test]
fn ffi_number_bounds_keep_valid_values_and_in_progress_edits() {
    for (initial, step) in [("5", 1.0), ("5", 0.1), ("5.00", 0.1), ("5e", 0.1)] {
        let (h, node) = make_number_stage(initial, f32::MIN, f32::MAX, 0.0);
        assert_eq!(yio_stage_set_control_step(h, node, step), 0);
        assert_eq!(yio_stage_set_control_max(h, node, 100.0), 0);
        assert_eq!(yio_stage_set_control_min(h, node, 0.0), 0);
        let mut bytes = [0; 32];
        let mut len = 0;
        assert_eq!(
            yio_stage_get_control_text(h, node, bytes.as_mut_ptr(), bytes.len(), &mut len),
            0
        );
        assert_eq!(&bytes[..len], initial.as_bytes());
        yio_stage_free(h);
    }

    let (h, node) = make_number_stage("5.2", f32::MIN, f32::MAX, 0.1);
    assert_eq!(yio_stage_set_control_min(h, node, 5.05), 0);
    let mut value = 0.0;
    assert_eq!(yio_stage_get_number_value(h, node, &mut value), 0);
    assert_eq!(value, 5.25);
    yio_stage_free(h);
}

#[test]
fn ffi_progress_indeterminate_roundtrip() {
    let (h, p) = make_progress_stage(40.0, 100.0);
    let mut b = 2u8;
    assert_eq!(yio_stage_get_control_indeterminate(h, p, &mut b), 0);
    assert_eq!(b, 0, "初始 determinate");
    assert_eq!(yio_stage_set_control_indeterminate(h, p, 1), 0);
    assert_eq!(yio_stage_get_control_indeterminate(h, p, &mut b), 0);
    assert_eq!(b, 1, "set true → get true");
    assert_eq!(yio_stage_set_control_indeterminate(h, p, 0), 0);
    assert_eq!(yio_stage_get_control_indeterminate(h, p, &mut b), 0);
    assert_eq!(b, 0, "set false → get false");
    let mut v = -1.0f32;
    assert_eq!(yio_stage_get_control_value(h, p, &mut v), 0);
    assert!((v - 40.0).abs() < 0.001);
    let (h2, s) = make_slider_stage(50.0, 0.0, 100.0, 1.0);
    assert_eq!(yio_stage_set_control_indeterminate(h2, s, 1), -1);
    assert_eq!(yio_stage_get_control_indeterminate(h2, s, &mut b), -1);
    yio_stage_free(h);
    yio_stage_free(h2);
}

#[test]
fn ffi_get_radio_name() {
    let (h, r) = make_radio_stage("difficulty");
    let mut needed = 0usize;
    assert_eq!(
        yio_stage_get_radio_name(h, r, std::ptr::null_mut(), 0, &mut needed),
        -2
    );
    assert_eq!(needed, 10, "name len bytes");
    let mut buf = vec![0u8; needed];
    let mut written = 0usize;
    assert_eq!(
        yio_stage_get_radio_name(h, r, buf.as_mut_ptr(), buf.len(), &mut written),
        0
    );
    assert_eq!(&buf[..written], b"difficulty");
    let mut cap_buf = vec![0u8; 10];
    let mut n2 = 0usize;
    assert_eq!(
        yio_stage_get_radio_name(h, r, cap_buf.as_mut_ptr(), 10, &mut n2),
        0
    );
    assert_eq!(n2, 10);
    let (h2, r2) = make_radio_stage("");
    let mut n3 = 99usize;
    assert_eq!(
        yio_stage_get_radio_name(h2, r2, std::ptr::null_mut(), 0, &mut n3),
        0,
        "空串 rc=0（cap 0 >= needed 0）"
    );
    assert_eq!(n3, 0);
    let (h3, s) = make_slider_stage(50.0, 0.0, 100.0, 1.0);
    let mut n4 = 0usize;
    assert_eq!(
        yio_stage_get_radio_name(h3, s, std::ptr::null_mut(), 0, &mut n4),
        -1
    );
    yio_stage_free(h);
    yio_stage_free(h2);
    yio_stage_free(h3);
}

#[test]
fn ffi_stage_hit_test_basic() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(node, u64::MAX);
    yio_stage_append_child(h, root, node);
    {
        let sh = unsafe { &mut *h };
        let scene = sh.stage.scene.as_mut().expect("scene built");
        let r = scene.get_mut(NodeId(root)).unwrap();
        r.layout_rect = yio_core::scene::node::Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 100.0,
        };
        let c = scene.get_mut(NodeId(node)).unwrap();
        c.layout_rect = yio_core::scene::node::Rect {
            x: 10.0,
            y: 10.0,
            w: 50.0,
            h: 50.0,
        };
        yio_core::scene::transform::compute_world_transforms(scene);
    }
    let mut out = u64::MAX;
    assert_eq!(yio_stage_hit_test(h, 20.0, 20.0, &mut out), 0);
    assert_eq!(out, node, "子节点区域命中子");
    assert_eq!(yio_stage_hit_test(h, 150.0, 90.0, &mut out), 1);
    assert_eq!(yio_stage_hit_test(h, 500.0, 500.0, &mut out), 1);
    assert_eq!(yio_stage_hit_test(h, 20.0, 20.0, std::ptr::null_mut()), -1);
    assert_eq!(
        yio_stage_hit_test(std::ptr::null(), 20.0, 20.0, std::ptr::null_mut()),
        -1
    );
    yio_stage_free(h);
}

#[test]
fn ffi_node_touchable_roundtrip_and_hit() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(node, u64::MAX);
    yio_stage_append_child(h, root, node);
    {
        let sh = unsafe { &mut *h };
        let scene = sh.stage.scene.as_mut().expect("scene built");
        let r = scene.get_mut(NodeId(root)).unwrap();
        r.layout_rect = yio_core::scene::node::Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 100.0,
        };
        let c = scene.get_mut(NodeId(node)).unwrap();
        c.layout_rect = yio_core::scene::node::Rect {
            x: 10.0,
            y: 10.0,
            w: 50.0,
            h: 50.0,
        };
        yio_core::scene::transform::compute_world_transforms(scene);
    }
    let mut b = 9u8;
    assert_eq!(yio_stage_get_node_touchable(h, node, &mut b), 0);
    assert_eq!(b, 1, "default touchable");
    let mut out = u64::MAX;
    assert_eq!(yio_stage_hit_test(h, 20.0, 20.0, &mut out), 0);
    assert_eq!(out, node);
    yio_stage_set_node_touchable(h, node, false);
    assert_eq!(yio_stage_get_node_touchable(h, node, &mut b), 0);
    assert_eq!(b, 0, "untouchable now");
    assert_eq!(yio_stage_hit_test(h, 20.0, 20.0, &mut out), 1);
    assert_eq!(out, node, "no hit（rc=1）不写 out——保留上次命中值");
    yio_stage_set_node_touchable(h, node, true);
    assert_eq!(yio_stage_hit_test(h, 20.0, 20.0, &mut out), 0);
    assert_eq!(out, node, "touchable restored");
    let mut n2 = 0u8;
    assert_eq!(yio_stage_get_node_touchable(h, u64::MAX, &mut n2), -1);
    assert_eq!(
        yio_stage_get_node_touchable(h, node, std::ptr::null_mut()),
        -1
    );
    yio_stage_free(h);
}

#[test]
fn ffi_node_draggable_roundtrip() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(node, u64::MAX);
    yio_stage_append_child(h, root, node);
    let mut b = 9u8;
    assert_eq!(yio_stage_get_node_draggable(h, node, &mut b), 0);
    assert_eq!(b, 0, "default not draggable");
    yio_stage_set_node_draggable(h, node, true);
    assert_eq!(yio_stage_get_node_draggable(h, node, &mut b), 0);
    assert_eq!(b, 1, "draggable now");
    yio_stage_set_node_draggable(h, node, false);
    assert_eq!(yio_stage_get_node_draggable(h, node, &mut b), 0);
    assert_eq!(b, 0, "drag disabled again");
    let mut n2 = 0u8;
    assert_eq!(yio_stage_get_node_draggable(h, u64::MAX, &mut n2), -1);
    assert_eq!(
        yio_stage_get_node_draggable(h, node, std::ptr::null_mut()),
        -1
    );
    yio_stage_set_node_draggable(std::ptr::null_mut(), node, true);
    yio_stage_free(h);
}

#[test]
fn ffi_tab_activation_roundtrip() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let tl = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(tl, u64::MAX);
    yio_stage_append_child(h, root, tl);
    {
        let sh = unsafe { &mut *h };
        let scene = sh.stage.scene.as_mut().expect("scene built");
        scene.controls.ensure(
            NodeId(tl),
            yio_core::scene::node::ControlState::TabList {
                selected_index: 0,
                manual_activation: false,
            },
        );
    }
    let mut b = 9u8;
    assert_eq!(yio_stage_get_tab_activation(h, tl, &mut b), 0);
    assert_eq!(b, 0, "default automatic");
    yio_stage_set_tab_activation(h, tl, true);
    assert_eq!(yio_stage_get_tab_activation(h, tl, &mut b), 0);
    assert_eq!(b, 1, "manual now");
    let mut n2 = 0u8;
    assert_eq!(yio_stage_get_tab_activation(h, root, &mut n2), -1);
    assert_eq!(yio_stage_set_tab_activation(h, root, true), -1);
    yio_stage_free(h);
}

#[test]
fn ffi_get_custom_tag_two_call() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    yio_stage_append_child(h, root, node);
    {
        let sh = unsafe { &mut *h };
        let scene = sh.stage.scene.as_mut().expect("scene built");
        scene.get_mut(NodeId(node)).unwrap().custom_tag = Some("game-item-card".into());
    }
    let mut needed = 0usize;
    assert_eq!(
        yio_stage_get_custom_tag(h, node, std::ptr::null_mut(), 0, &mut needed),
        -2
    );
    assert_eq!(needed, "game-item-card".len());
    let mut buf = vec![0u8; needed];
    assert_eq!(
        yio_stage_get_custom_tag(h, node, buf.as_mut_ptr(), buf.len(), &mut needed),
        0
    );
    assert_eq!(buf, b"game-item-card");
    let mut n2 = 0usize;
    assert_eq!(
        yio_stage_get_custom_tag(h, root, std::ptr::null_mut(), 0, &mut n2),
        -1
    );
    assert_eq!(
        yio_stage_get_custom_tag(h, u64::MAX, std::ptr::null_mut(), 0, &mut n2),
        -1
    );
    yio_stage_free(h);
}

#[test]
fn ffi_node_is_lookup_scope() {
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    let node = yio_stage_create_node(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    yio_stage_append_child(h, root, node);
    assert_eq!(
        yio_node_is_lookup_scope(h, root),
        1,
        "scene root is lookup scope"
    );
    assert_eq!(yio_node_is_lookup_scope(h, node), 0, "plain node is not");
    assert_eq!(yio_node_is_lookup_scope(h, u64::MAX), -1, "oob node -> -1");
    assert_eq!(
        yio_node_is_lookup_scope(std::ptr::null(), root),
        -1,
        "null handle -> -1"
    );
    yio_stage_free(h);
}

#[test]
fn ffi_guard_swallows_panic_returns_fallback_and_counts() {
    use std::sync::atomic::Ordering;
    crate::FFI_PANIC_COUNT.store(0, Ordering::Relaxed);
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let out = ffi_guard(7i32, || panic!("guard probe"));
    std::panic::set_hook(prev);
    assert_eq!(out, 7, "panic -> fallback sentinel");
    assert_eq!(yio_ffi_panic_count(), 1, "panic counted once");
    assert_eq!(ffi_guard(9i32, || 9), 9, "happy path passes through");
    assert_eq!(yio_ffi_panic_count(), 1, "happy path not counted");
    crate::FFI_PANIC_COUNT.store(0, Ordering::Relaxed);
}

#[test]
fn stage_tween_spec_end_to_end_with_repeat_and_bezier() {
    use crate::animation::YioTweenSpec;
    let h = stage_new_with_dejavu(200.0, 100.0);
    let root = yio_stage_create_root(h, b"div".as_ptr(), 3, b"".as_ptr(), 0);
    assert_ne!(root, u64::MAX);

    let start = [0.0f32];
    let end = [1.0f32];
    let spec = YioTweenSpec {
        prop: 0,       // Opacity
        ease_kind: 12, // CubicBezier
        ease_params: [0.25, 0.1, 0.25, 1.0],
        duration: 1.0,
        delay: 0.0,
        tag: 7,
        repeat: 2,
        yoyo: 1,
    };
    crate::yio_stage_tween_spec(h, root, &spec, start.as_ptr(), end.as_ptr());
    {
        let sh = unsafe { &mut *h };
        assert!(sh.stage.scene.is_some());
    }
    yio_stage_tick(h, 3.0);
    let evs = drain_events(h);
    let found = evs.iter().any(|e| e.event_type == 16 && e.touch_id == 7);
    assert!(found, "3 轮跑满产 complete（tag=7）");

    let bad = YioTweenSpec {
        prop: 0,
        ease_kind: 999,
        ease_params: [0.0; 4],
        duration: 1.0,
        delay: 0.0,
        tag: 0,
        repeat: 0,
        yoyo: 0,
    };
    crate::yio_stage_tween_spec(h, root, &bad, start.as_ptr(), end.as_ptr());
    crate::yio_stage_tween_spec(h, root, std::ptr::null(), start.as_ptr(), end.as_ptr());

    yio_stage_free(h);
}

#[test]
fn ime_replacement_is_published_once_to_both_event_readers() {
    let (stage, field) = make_stage_with_focused_textfield_selection("a你好b", Some((1, 7)));
    let commit = "好";
    assert_eq!(
        yio_stage_set_composition(stage, field, commit.as_ptr(), commit.len(), 0),
        0
    );
    assert_eq!(yio_stage_commit_composition(stage, field), 1);
    assert_eq!(textfield_value(stage, field), "a好b");
    yio_stage_tick(stage, 0.0);
    let mut count = 0;
    let first = yio_stage_borrow_ui_events(stage, &mut count);
    assert!(!first.is_null());
    let typed = unsafe { std::slice::from_raw_parts(first, count) };
    assert_eq!(
        typed
            .iter()
            .filter(|e| e.target == field && e.kind == u32::from(EVT_VALUE_CHANGED))
            .count(),
        1
    );
    assert_eq!(
        drain_events(stage)
            .iter()
            .filter(|e| e.node_id == field && e.event_type == EVT_VALUE_CHANGED)
            .count(),
        1
    );
    assert_eq!(yio_stage_borrow_ui_events(stage, &mut count), first);
    yio_stage_tick(stage, 0.0);
    let legacy = drain_events(stage);
    let next = yio_stage_borrow_ui_events(stage, &mut count);
    assert_eq!(count, legacy.len());
    assert!(legacy.iter().all(|e| e.event_type != EVT_VALUE_CHANGED));
    if count != 0 {
        let typed = unsafe { std::slice::from_raw_parts(next, count) };
        assert!(typed
            .iter()
            .zip(legacy)
            .all(|(a, b)| a.kind == u32::from(b.event_type) && a.target == b.node_id));
    } else {
        assert!(next.is_null());
    }
    yio_stage_free(stage);
}
