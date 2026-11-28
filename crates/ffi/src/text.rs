use yio_core::scene::node::ControlState;
use yio_core::scene::NodeId;

use crate::{ffi_guard, StageHandle};

/// 替换下一次 tick 的字符输入。数组元素为已映射的 Unicode 码点，空输入清空待处理字符。
#[no_mangle]
pub extern "C" fn yio_stage_set_text_input(
    h: *mut StageHandle,
    codepoints: *const u32,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        if codepoints.is_null() || len == 0 {
            sh.stage.set_text_input(&[]);
            return 0;
        }
        let cps = unsafe { std::slice::from_raw_parts(codepoints, len) };
        sh.stage.set_text_input(cps);
        0
    })
}

/// UTF-8 预编辑文本作用于当前选区，无选区时使用光标位置。空文本取消预编辑。pos 是预编辑串内的 UTF-8 光标字节偏移。
#[no_mangle]
pub extern "C" fn yio_stage_set_composition(
    h: *mut StageHandle,
    node: u64,
    text: *const u8,
    text_len: usize,
    pos: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let s = if text.is_null() || text_len == 0 {
            String::new()
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, text_len) }) {
                Ok(s) => s.to_string(),
                Err(_) => return -1,
            }
        };
        sh.stage.set_composition(NodeId(node), &s, pos);
        0
    })
}

/// 提交预编辑后，值改变返回 1，未改变返回 0，空舞台返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_commit_composition(h: *mut StageHandle, node: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        sh.stage.commit_composition(NodeId(node)) as i32
    })
}

/// 光标矩形使用世界坐标。成功返回 0，缺少矩形或输出指针时返回 1，舞台为空时返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_cursor_rect(
    h: *const StageHandle,
    node: u64,
    out: *mut CursorRectRepr,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        if out.is_null() {
            return 1;
        }
        let sh = unsafe { &*h };
        match sh.stage.cursor_rect(NodeId(node)) {
            Some(r) => {
                unsafe {
                    *out = CursorRectRepr {
                        x: r.x,
                        y: r.y,
                        w: r.w,
                        h: r.h,
                    };
                }
                0
            }
            None => 1,
        }
    })
}

/// Caret bounds in world coordinates, in the order x, y, width, height.
#[repr(C)]
#[derive(Default, Copy, Clone, Debug)]
pub struct CursorRectRepr {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// 替换控件文本并将选区移至末尾。只读控件也接受程序设置。
#[no_mangle]
pub extern "C" fn yio_stage_set_control_text(
    h: *mut StageHandle,
    node_id: u64,
    text: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        // 即使长度为零，from_raw_parts 也要求指针非空。
        let text = if text.is_null() || len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            }
        };
        let sh = unsafe { &mut *h };
        if sh.stage.set_control_text(NodeId(node_id), text) {
            0
        } else {
            -1
        }
    })
}

/// 读取 UTF-8 字节。容量不足时返回 -2 并写入所需字节数，控件无效时返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_control_text(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u8,
    buf_cap: usize,
    out_len: *mut usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out_len.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        let value = match scene.controls.get(NodeId(node_id)) {
            Some(ControlState::TextField(e) | ControlState::TextArea(e)) => e.value.as_bytes(),
            _ => return -1,
        };
        let needed = value.len();
        unsafe { *out_len = needed };
        if needed > buf_cap {
            return -2;
        }
        if needed > 0 {
            if out.is_null() {
                return -2;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(value.as_ptr(), out, needed);
            }
        }
        0
    })
}

/// anchor 和 cursor 是 UTF-8 字节偏移，可反向选择。越界值截至末尾，落在字符内的偏移向后对齐。
#[no_mangle]
pub extern "C" fn yio_stage_set_selection(
    h: *mut StageHandle,
    node_id: u64,
    anchor: usize,
    cursor: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let scene = match sh.stage.scene.as_mut() {
            Some(s) => s,
            None => return -1,
        };
        let id = NodeId(node_id);
        if let Some(ControlState::TextField(e) | ControlState::TextArea(e)) =
            scene.controls.get_mut(id)
        {
            let len = e.value.len();
            e.anchor = clamp_char_boundary(&e.value, anchor.min(len));
            e.cursor = clamp_char_boundary(&e.value, cursor.min(len));
        } else {
            return -1;
        }
        0
    })
}

/// 返回排序后的 UTF-8 字节范围 [start, end)，空选区两端相等。
#[no_mangle]
pub extern "C" fn yio_stage_get_selection(
    h: *const StageHandle,
    node_id: u64,
    start: *mut usize,
    end: *mut usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || start.is_null() || end.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        match scene.controls.get(NodeId(node_id)) {
            Some(ControlState::TextField(e) | ControlState::TextArea(e)) => {
                let (b, c) = e.selection_range();
                unsafe {
                    *start = b;
                    *end = c;
                }
                0
            }
            _ => -1,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_set_control_placeholder(
    h: *mut StageHandle,
    node_id: u64,
    text: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let text = if text.is_null() || len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            }
        };
        let sh = unsafe { &mut *h };
        let scene = match sh.stage.scene.as_mut() {
            Some(s) => s,
            None => return -1,
        };
        let id = NodeId(node_id);
        if let Some(ControlState::TextField(e) | ControlState::TextArea(e)) =
            scene.controls.get_mut(id)
        {
            e.placeholder = text.to_string();
        } else {
            return -1;
        }
        0
    })
}

/// 读取 UTF-8 占位文本。容量不足时返回 -2 并写入所需字节数。
#[no_mangle]
pub extern "C" fn yio_stage_get_control_placeholder(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u8,
    buf_cap: usize,
    out_len: *mut usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out_len.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        let ph = match scene.controls.get(NodeId(node_id)) {
            Some(ControlState::TextField(e) | ControlState::TextArea(e)) => {
                e.placeholder.as_bytes()
            }
            _ => return -1,
        };
        let needed = ph.len();
        unsafe { *out_len = needed };
        if needed > buf_cap {
            return -2;
        }
        if needed > 0 {
            if out.is_null() {
                return -2;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(ph.as_ptr(), out, needed);
            }
        }
        0
    })
}

/// 只读限制用户编辑，程序仍可设置控件值。
#[no_mangle]
pub extern "C" fn yio_stage_set_control_readonly(
    h: *mut StageHandle,
    node_id: u64,
    readonly: bool,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let scene = match sh.stage.scene.as_mut() {
            Some(s) => s,
            None => return -1,
        };
        let id = NodeId(node_id);
        if let Some(
            ControlState::TextField(e)
            | ControlState::TextArea(e)
            | ControlState::NumberField { edit: e, .. },
        ) = scene.controls.get_mut(id)
        {
            e.readonly = readonly;
        } else {
            return -1;
        }
        0
    })
}

/// 按 Unicode 字符数限制后续输入，0 表示不限。调整上限保留现有文本。
#[no_mangle]
pub extern "C" fn yio_stage_set_control_maxlength(
    h: *mut StageHandle,
    node_id: u64,
    max_length: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let scene = match sh.stage.scene.as_mut() {
            Some(s) => s,
            None => return -1,
        };
        let id = NodeId(node_id);
        if let Some(ControlState::TextField(e) | ControlState::TextArea(e)) =
            scene.controls.get_mut(id)
        {
            e.max_length = (max_length != 0).then_some(max_length);
        } else {
            return -1;
        }
        0
    })
}

/// 返回字符数上限，0 表示不限。
#[no_mangle]
pub extern "C" fn yio_stage_get_control_maxlength(
    h: *const StageHandle,
    node_id: u64,
    out: *mut usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        match scene.controls.get(NodeId(node_id)) {
            Some(ControlState::TextField(e) | ControlState::TextArea(e)) => {
                unsafe { *out = e.max_length.unwrap_or(0) };
                0
            }
            _ => -1,
        }
    })
}

/// 落在多字节字符内部的偏移向后对齐到下一个字符边界。
fn clamp_char_boundary(s: &str, idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    let mut i = idx;
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

#[no_mangle]
pub extern "C" fn yio_stage_get_control_readonly(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u8,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        match scene.controls.get(NodeId(node_id)) {
            Some(
                ControlState::TextField(e)
                | ControlState::TextArea(e)
                | ControlState::NumberField { edit: e, .. },
            ) => {
                unsafe { *out = if e.readonly { 1 } else { 0 } };
                0
            }
            _ => -1,
        }
    })
}

/// 测量已注册字体的文本，max_width 非正时不换行。返回 0 表示成功，-1 表示无效输入，-2 表示字体未注册，-3 表示字号或宽度无效。
#[no_mangle]
pub extern "C" fn yio_stage_measure_text(
    h: *mut StageHandle,
    text: *const u8,
    text_len: usize,
    family: *const u8,
    family_len: usize,
    size_px: f32,
    max_width: f32,
    out_w: *mut f32,
    out_h: *mut f32,
    out_lines: *mut u32,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out_w.is_null() || out_h.is_null() || out_lines.is_null() {
            return -1;
        }
        let text = if text.is_null() || text_len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, text_len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            }
        };
        if family.is_null() || family_len == 0 {
            return -1;
        }
        let family =
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(family, family_len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            };
        let sh = unsafe { &*h };
        match sh.stage.measure_text(text, family, size_px, max_width) {
            Ok(m) => {
                unsafe {
                    *out_w = m.width;
                    *out_h = m.height;
                    *out_lines = m.line_count;
                }
                0
            }
            Err(yio_core::stage::MeasureTextError::UnknownFamily(_)) => -2,
            Err(yio_core::stage::MeasureTextError::InvalidParams(_)) => -3,
        }
    })
}
