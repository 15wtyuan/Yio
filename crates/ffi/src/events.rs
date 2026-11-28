use crate::event_packet::{EventPacket, LegacyEvent};
use yio_core::event::EventName;
use yio_core::input::{KeyEvent, PointerEvent};
use yio_core::scene::NodeId;

use crate::{ffi_guard, StageHandle};

/// 替换下一次 tick 使用的指针事件。空指针或零长度会清空待处理事件。
#[no_mangle]
pub extern "C" fn yio_stage_set_input(
    h: *mut StageHandle,
    events: *const PointerEvent,
    len: usize,
) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        if events.is_null() || len == 0 {
            sh.stage.set_input(&[]);
            return;
        }
        let evs = unsafe { std::slice::from_raw_parts(events, len) };
        sh.stage.set_input(evs);
    })
}

fn borrowed<T>(items: &[T], out_len: *mut usize) -> *const T {
    if !out_len.is_null() {
        unsafe { *out_len = items.len() };
    }
    if items.is_empty() {
        std::ptr::null()
    } else {
        items.as_ptr()
    }
}

/// out_len 是事件数。返回的记录借用自舞台，在下一帧 tick 或舞台销毁时失效。
#[no_mangle]
pub extern "C" fn yio_stage_borrow_ui_events(
    h: *const StageHandle,
    out_len: *mut usize,
) -> *const EventPacket {
    ffi_guard(std::ptr::null(), || {
        let Some(sh) = (unsafe { h.as_ref() }) else {
            return borrowed(&[], out_len);
        };
        let events = sh.events.get_or_init(|| {
            sh.stage
                .last_events()
                .iter()
                .map(EventPacket::from)
                .collect()
        });
        borrowed(events, out_len)
    })
}

/// out_len 是旧格式事件的记录数。返回的记录在下一帧 tick 或舞台销毁时失效。
#[no_mangle]
pub extern "C" fn yio_stage_borrow_events(h: *const StageHandle, out_len: *mut usize) -> *const u8 {
    ffi_guard(std::ptr::null(), || {
        let Some(sh) = (unsafe { h.as_ref() }) else {
            return borrowed(&[], out_len);
        };
        let events = sh.legacy_events.get_or_init(|| {
            sh.stage
                .last_events()
                .iter()
                .map(LegacyEvent::from)
                .collect()
        });
        borrowed(events, out_len).cast()
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_event_string(
    h: *const StageHandle,
    idx: u32,
    out: *mut u8,
    buf_cap: usize,
    out_len: *mut usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out_len.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let scene = match sh.stage.scene.as_ref() {
            Some(s) => s,
            None => {
                unsafe { *out_len = 0 };
                return -1;
            }
        };
        let s = match scene.event_strs.get(EventName(idx)) {
            Some(s) => s,
            None => {
                unsafe { *out_len = 0 };
                return -1;
            }
        };
        let bytes = s.as_bytes();
        let needed = bytes.len();
        unsafe { *out_len = needed };
        if needed > buf_cap {
            return -2;
        }
        if needed > 0 {
            if out.is_null() {
                return -2;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, needed);
            }
        }
        0
    })
}

/// 任一活跃指针命中非根节点时返回 true。
#[no_mangle]
pub extern "C" fn yio_stage_is_pointer_on_ui(h: *const StageHandle) -> bool {
    ffi_guard(false, || {
        if h.is_null() {
            return false;
        }
        let sh = unsafe { &*h };
        sh.stage.is_pointer_on_ui()
    })
}

/// 主鼠标指针的样式编码：0 为箭头，1 为手型，2 为隐藏。
#[no_mangle]
pub extern "C" fn yio_stage_cursor_query(h: *const StageHandle) -> u32 {
    ffi_guard(0, || {
        if h.is_null() {
            return 0;
        }
        let sh = unsafe { &*h };
        sh.stage.cursor_intent().as_u32()
    })
}

/// 捕获节点在指针移出后仍会收到指定触点的移动和抬起事件。
#[no_mangle]
pub extern "C" fn yio_stage_add_touch_monitor(h: *mut StageHandle, touch_id: i32, node_id: u64) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.add_touch_monitor(touch_id, NodeId(node_id));
    })
}

/// 从所有触点的捕获列表移除节点。
#[no_mangle]
pub extern "C" fn yio_stage_remove_touch_monitor(h: *mut StageHandle, node_id: u64) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.remove_touch_monitor(NodeId(node_id));
    })
}

/// 取消本次按下产生的点击。touch_id 为 -1 时表示鼠标。
#[no_mangle]
pub extern "C" fn yio_stage_cancel_click(h: *mut StageHandle, touch_id: i32) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.cancel_click(touch_id);
    })
}

/// 替换下一次 tick 的键盘事件。空输入清空待处理按键。
#[no_mangle]
pub extern "C" fn yio_stage_set_key_input(h: *mut StageHandle, keys: *const KeyEvent, len: usize) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        if keys.is_null() || len == 0 {
            sh.stage.set_key_input(&[]);
            return;
        }
        let ks = unsafe { std::slice::from_raw_parts(keys, len) };
        sh.stage.set_key_input(ks);
    })
}

/// Clipboard callbacks run on the host UI thread. A read buffer is valid until the next read.
#[no_mangle]
pub extern "C" fn yio_register_clipboard(
    set_fn: Option<unsafe extern "C" fn(*const u8, usize) -> i32>,
    get_fn: Option<unsafe extern "C" fn(*mut *mut u8, *mut usize) -> i32>,
) {
    crate::clipboard::register(set_fn, get_fn);
}

/// 滚轮事件累加至下一次 tick，空输入保留已排队事件。
#[no_mangle]
pub extern "C" fn yio_stage_set_wheel_input(
    h: *mut StageHandle,
    events: *const yio_core::scroll::WheelEvent,
    len: usize,
) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        if events.is_null() || len == 0 {
            return;
        }
        let evs = unsafe { std::slice::from_raw_parts(events, len) };
        sh.stage.set_wheel_input(evs);
    })
}

/// 焦点变更在下一次 tick 应用。可以聚焦从 Tab 顺序中排除的节点。
#[no_mangle]
pub extern "C" fn yio_stage_request_focus(h: *mut StageHandle, node_id: u64) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.request_focus(NodeId(node_id));
    })
}

/// 无焦点时返回 u64::MAX。
#[no_mangle]
pub extern "C" fn yio_stage_focused_node(h: *const StageHandle) -> u64 {
    ffi_guard(u64::MAX, || {
        const NONE: u64 = u64::MAX;
        if h.is_null() {
            return NONE;
        }
        let sh = unsafe { &*h };
        match &sh.stage.scene {
            Some(scene) => scene.focused_node.map(|n| n.0).unwrap_or(NONE),
            None => NONE,
        }
    })
}

/// Returns the active modal for a null target (u64::MAX), or the modal ancestor delimiting a target's input route.
#[no_mangle]
pub extern "C" fn yio_stage_modal_scope(h: *const StageHandle, target: u64) -> u64 {
    ffi_guard(u64::MAX, || {
        let Some(scene) = (unsafe { h.as_ref() }).and_then(|h| h.stage.scene.as_ref()) else {
            return u64::MAX;
        };
        let root = if target == u64::MAX {
            yio_core::scene::dialog::active(scene)
        } else {
            yio_core::scene::dialog::modal_ancestor(scene, NodeId(target))
        };
        root.map_or(u64::MAX, |id| id.0)
    })
}

/// 下一次 tick 清除焦点并派发失焦事件。
#[no_mangle]
pub extern "C" fn yio_stage_blur(h: *mut StageHandle) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        sh.stage.blur();
        0
    })
}

/// 以世界坐标命中最上层可交互节点。返回 0 并写入节点 ID 表示命中，1 表示未命中，-1 表示参数无效。
#[no_mangle]
pub extern "C" fn yio_stage_hit_test(
    h: *const StageHandle,
    x: f32,
    y: f32,
    out_node: *mut u64,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out_node.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        match yio_core::hit::hit_test(scene, (x, y)) {
            Some(id) => {
                // 合成滚动条的命中结果须映射回业务可访问的容器 ID。
                unsafe { *out_node = id.0 & 0x00FF_FFFF_FFFF_FFFF };
                0
            }
            None => 1,
        }
    })
}

/// 在富文本容器的局部坐标中命中内联元素。仅在命中时写入源节点 ID。
#[no_mangle]
pub extern "C" fn yio_hit_test_rich(
    h: *const StageHandle,
    node_id: u64,
    x: f32,
    y: f32,
    out_source: *mut u64,
) -> bool {
    ffi_guard(false, || {
        if h.is_null() {
            return false;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return false;
        };
        match yio_core::text::hit_test::hit_test_rich(scene, NodeId(node_id), (x, y)) {
            Some(src) => {
                if !out_source.is_null() {
                    unsafe {
                        *out_source = src.0;
                    }
                }
                true
            }
            None => false,
        }
    })
}
