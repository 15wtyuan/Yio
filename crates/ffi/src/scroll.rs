use yio_core::scene::NodeId;

use crate::{ffi_guard, StageHandle};

/// animated 非零时平滑滚动。目标以设计像素计。
#[no_mangle]
pub extern "C" fn yio_stage_set_scroll_pos(
    h: *mut StageHandle,
    node_id: u64,
    x: f32,
    y: f32,
    animated: u8,
) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let handle = unsafe { &mut *h };
        handle
            .stage
            .set_scroll_pos(NodeId(node_id), x, y, animated != 0);
    })
}

/// 覆盖滚动容器的内容尺寸，供虚拟列表表示尚未实例化的行。
#[no_mangle]
pub extern "C" fn yio_stage_set_content_size(
    h: *mut StageHandle,
    node_id: u64,
    w: f32,
    height: f32,
) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let handle = unsafe { &mut *h };
        handle.stage.set_content_size(NodeId(node_id), w, height);
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_clear_content_size_override(h: *mut StageHandle, node_id: u64) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let handle = unsafe { &mut *h };
        handle.stage.clear_content_size_override(NodeId(node_id));
    })
}

/// 无对应滚动容器时写入零坐标。
#[no_mangle]
pub extern "C" fn yio_stage_get_scroll_pos(
    h: *const StageHandle,
    node_id: u64,
    out_x: *mut f32,
    out_y: *mut f32,
) {
    ffi_guard((), || {
        let (x, y) = if h.is_null() {
            (0.0, 0.0)
        } else {
            let sh = unsafe { &*h };
            sh.stage
                .get_scroll_pos(NodeId(node_id))
                .unwrap_or((0.0, 0.0))
        };
        if !out_x.is_null() {
            unsafe {
                *out_x = x;
            }
        }
        if !out_y.is_null() {
            unsafe {
                *out_y = y;
            }
        }
    })
}

/// 无吸附页时写入 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_page_index(
    h: *const StageHandle,
    node_id: u64,
    out_index: *mut i32,
) {
    ffi_guard((), || {
        let idx = if h.is_null() {
            -1
        } else {
            let sh = unsafe { &*h };
            sh.stage.get_page_index(NodeId(node_id)).unwrap_or(-1)
        };
        if !out_index.is_null() {
            unsafe {
                *out_index = idx;
            }
        }
    })
}

/// 页码限定在有效吸附点范围内，非零 animated 表示平滑滚动。
#[no_mangle]
pub extern "C" fn yio_stage_scroll_to_page(
    h: *mut StageHandle,
    node_id: u64,
    index: i32,
    animated: u8,
) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let handle = unsafe { &mut *h };
        handle
            .stage
            .scroll_to_page(NodeId(node_id), index, animated != 0);
    })
}
