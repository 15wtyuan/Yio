use crate::{ffi_guard, StageHandle};
use yio_core::scene::node::NodeId;

/// 成功时写入规则组 ID 并返回 0。CSS 解析错误返回 1，可用 last_error 查询位置。输入或场景无效返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_style_sheet_add(
    h: *mut StageHandle,
    css: *const u8,
    css_len: usize,
    out_set_id: *mut u64,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || css.is_null() || out_set_id.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let css = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(css, css_len) }) {
            Ok(s) => s,
            Err(_) => return -1,
        };
        match yio_fence::css_rules::parse_runtime_css(css) {
            Ok(rules) => match sh.stage.style_sheet_add_rules(rules) {
                Ok(id) => {
                    unsafe { *out_set_id = id };
                    0
                }
                Err(_) => -1,
            },
            Err(diag) => {
                sh.style_err_blob = std::ffi::CString::new(format!(
                    "StyleSheet.Add: {} ({})",
                    diag.message, diag.location.file
                ))
                .unwrap_or_else(|_| std::ffi::CString::new("StyleSheet.Add: parse error").unwrap());
                sh.style_err_line = diag.location.line as u32;
                sh.style_err_col = diag.location.column as u32;
                1
            }
        }
    })
}

/// 删除指定规则组，无效 ID 返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_style_sheet_remove(h: *mut StageHandle, set_id: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        match sh.stage.style_sheet_remove(set_id) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// 清空运行时添加的规则，保留来自包的规则。
#[no_mangle]
pub extern "C" fn yio_stage_style_sheet_clear(h: *mut StageHandle) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        sh.stage.style_sheet_clear().map(|_| 0).unwrap_or(-1)
    })
}

/// 最近一次解析错误的 UTF-8 消息以 NUL 结尾，由舞台持有，直到下次解析错误或舞台销毁。
/// 行列从 1 起算，输出指针可为空。尚无解析错误时，消息为空字符串，行列均为 0。
#[no_mangle]
pub extern "C" fn yio_stage_style_sheet_last_error(
    h: *mut StageHandle,
    out_line: *mut u32,
    out_col: *mut u32,
) -> *const u8 {
    ffi_guard(std::ptr::null(), || {
        if h.is_null() {
            return std::ptr::null();
        }
        let sh = unsafe { &mut *h };
        if !out_line.is_null() {
            unsafe { *out_line = sh.style_err_line };
        }
        if !out_col.is_null() {
            unsafe { *out_col = sh.style_err_col };
        }
        sh.style_err_blob.as_ptr() as *const u8
    })
}

/// 名称和值为 UTF-8，自定义属性名以两个连字符开头。
#[no_mangle]
pub extern "C" fn yio_stage_node_set_var(
    h: *mut StageHandle,
    node: u64,
    name: *const u8,
    name_len: usize,
    value: *const u8,
    value_len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || name.is_null() || value.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let name = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, name_len) })
        {
            Ok(s) => s,
            Err(_) => return -1,
        };
        let value =
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(value, value_len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            };
        sh.stage
            .node_set_var(NodeId(node), name, value)
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

/// 移除该节点的变量覆盖，恢复级联值。
#[no_mangle]
pub extern "C" fn yio_stage_node_remove_var(
    h: *mut StageHandle,
    node: u64,
    name: *const u8,
    name_len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || name.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let name = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, name_len) })
        {
            Ok(s) => s,
            Err(_) => return -1,
        };
        sh.stage
            .node_remove_var(NodeId(node), name)
            .map(|_| 0)
            .unwrap_or(-1)
    })
}
