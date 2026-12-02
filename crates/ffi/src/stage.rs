use std::ffi::CString;

use yio_core::stage::Stage;

use crate::{ffi_guard, StageHandle};

/// 创建独立舞台。句柄由调用方用 yio_stage_free 释放。
#[no_mangle]
pub extern "C" fn yio_stage_new(w: f32, h: f32) -> *mut StageHandle {
    ffi_guard(std::ptr::null_mut(), || {
        let stage = match Stage::new((w, h)) {
            Ok(s) => s,
            Err(_) => return std::ptr::null_mut(),
        };
        Box::into_raw(Box::new(StageHandle {
            stage,
            events: Default::default(),
            legacy_events: Default::default(),
            frame_blob: Vec::new(),
            dump_blob: CString::new("").unwrap(),
            tree_blob: CString::new("").unwrap(),
            warnings_blob: CString::new("").unwrap(),
            removed_blob: Vec::new(),
            style_err_blob: CString::new("").unwrap(),
            style_err_line: 0,
            style_err_col: 0,
        }))
    })
}

/// 新尺寸以设计像素计，下次布局生效。无效尺寸返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_set_root_size(h: *mut StageHandle, w: f32, hgt: f32) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        match sh.stage.set_root_size(w, hgt) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// mode 取 0（留黑边）、1（适配宽度）或 2（适配高度）。安全区为空时使用全屏。无效 mode 或空输出返回 -1。
#[no_mangle]
pub extern "C" fn yio_compute_adaptation(
    design_w: f32,
    design_h: f32,
    screen_w: f32,
    screen_h: f32,
    safe_x: f32,
    safe_y: f32,
    safe_w: f32,
    safe_h: f32,
    mode: u32,
    out: *mut yio_core::adapt::AdaptResult,
) -> i32 {
    ffi_guard(-1, || {
        if out.is_null() {
            return -1;
        }
        let Some(mode) = yio_core::adapt::AdaptMode::from_u32(mode) else {
            return -1;
        };
        let r = yio_core::adapt::compute(
            (design_w, design_h),
            (screen_w, screen_h),
            (safe_x, safe_y, safe_w, safe_h),
            mode,
        );
        unsafe { *out = r };
        0
    })
}

/// 安全区和适配偏移均使用左上原点的屏幕像素。CSS 安全区内边距换算为设计像素。
#[no_mangle]
pub extern "C" fn yio_stage_set_safe_area(
    h: *mut StageHandle,
    scale: f32,
    adapt_off_x: f32,
    adapt_off_y: f32,
    safe_x: f32,
    safe_y: f32,
    safe_w: f32,
    safe_h: f32,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        if !scale.is_finite() || scale <= 0.0 {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let (root_w, root_h) = sh.stage.root_size;
        let clamp = |v: f32| v.max(0.0) / scale;
        let insets = [
            clamp(safe_y - adapt_off_y),
            clamp((adapt_off_x + root_w * scale) - (safe_x + safe_w)),
            clamp((adapt_off_y + root_h * scale) - (safe_y + safe_h)),
            clamp(safe_x - adapt_off_x),
        ];
        match sh.stage.set_safe_insets(insets) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// family 为 UTF-8，bytes 为字体数据。非零 is_default 将该字体设为默认字体。无效输入返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_register_font(
    h: *mut StageHandle,
    family: *const u8,
    family_len: usize,
    bytes: *const u8,
    bytes_len: usize,
    is_default: u8,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || family.is_null() || bytes.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let family =
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(family, family_len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            };
        let bytes = unsafe { std::slice::from_raw_parts(bytes, bytes_len) }.to_vec();
        match sh.stage.register_font(family, bytes, is_default != 0) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// 按换行分隔字体族，顺序决定缺字回退次序。空输入清除回退链，未注册的字体族会跳过。
#[no_mangle]
pub extern "C" fn yio_stage_set_fallback_families(
    h: *mut StageHandle,
    text: *const u8,
    text_len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let families: Vec<String> = if text.is_null() || text_len == 0 {
            Vec::new()
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, text_len) }) {
                Ok(s) => s
                    .split('\n')
                    .map(|f| f.trim().to_string())
                    .filter(|f| !f.is_empty())
                    .collect(),
                Err(_) => return -1,
            }
        };
        sh.stage.set_fallback_families(&families);
        0
    })
}

/// 释放舞台及其借出的缓冲区。可以传空句柄。
#[no_mangle]
pub extern "C" fn yio_stage_free(h: *mut StageHandle) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        unsafe {
            drop(Box::from_raw(h));
        }
    })
}

/// 二进制包按 UTF-8 名称注册。返回 0 表示成功，1 表示格式太旧，2 表示格式太新，-1 表示输入无效。
#[no_mangle]
pub extern "C" fn yio_stage_load_package(
    h: *mut StageHandle,
    name: *const u8,
    name_len: usize,
    bytes: *const u8,
    bytes_len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || name.is_null() || bytes.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let name = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, name_len) })
        {
            Ok(s) => s,
            Err(_) => return -1,
        };
        let bytes = unsafe { std::slice::from_raw_parts(bytes, bytes_len) };
        match sh.stage.load_package(name, bytes) {
            Ok(()) => 0,
            Err(yio_core::stage::LoadPkgError::TooOld { .. }) => 1,
            Err(yio_core::stage::LoadPkgError::TooNew { .. }) => 2,
            Err(_) => -1,
        }
    })
}

/// 最近一次加载失败的包格式版本，0 表示该错误与版本无关。
#[no_mangle]
pub extern "C" fn yio_stage_last_pkg_load_version(h: *const StageHandle) -> u32 {
    ffi_guard(0, || {
        if h.is_null() {
            return 0;
        }
        unsafe { (*h).stage.last_pkg_load_version() }
    })
}

#[no_mangle]
pub extern "C" fn yio_pkg_format_version() -> u32 {
    yio_core::asset::PKG_FORMAT_VERSION
}

/// 卸载模板后，已创建的节点和舞台共享的字体、图集仍可使用。
#[no_mangle]
pub extern "C" fn yio_stage_unload_package(
    h: *mut StageHandle,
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
        match sh.stage.unload_package(name) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// 在已有场景中实例化组件，成功返回根节点 ID，失败返回 u64::MAX。
#[no_mangle]
pub extern "C" fn yio_stage_instantiate(
    h: *mut StageHandle,
    pkg: *const u8,
    pkg_len: usize,
    comp: *const u8,
    comp_len: usize,
) -> u64 {
    instantiate(h, pkg, pkg_len, comp, comp_len, false)
}

/// 实例化带视口默认尺寸的页面；嵌入的组件继续使用自身布局。
#[no_mangle]
pub extern "C" fn yio_stage_instantiate_page(
    h: *mut StageHandle,
    pkg: *const u8,
    pkg_len: usize,
    comp: *const u8,
    comp_len: usize,
) -> u64 {
    instantiate(h, pkg, pkg_len, comp, comp_len, true)
}

fn instantiate(
    h: *mut StageHandle,
    pkg: *const u8,
    pkg_len: usize,
    comp: *const u8,
    comp_len: usize,
    page: bool,
) -> u64 {
    ffi_guard(u64::MAX, || {
        const INVALID: u64 = u64::MAX;
        if h.is_null() || pkg.is_null() || comp.is_null() {
            return INVALID;
        }
        let sh = unsafe { &mut *h };
        let pkg = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(pkg, pkg_len) }) {
            Ok(s) => s,
            Err(_) => return INVALID,
        };
        let comp = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(comp, comp_len) })
        {
            Ok(s) => s,
            Err(_) => return INVALID,
        };
        let instance = if page {
            sh.stage.instantiate_page(pkg, comp)
        } else {
            sh.stage.instantiate(pkg, comp)
        };
        instance.map_or(INVALID, |id| id.0)
    })
}

/// 保留的 ABI 入口。舞台与共享资源宿主各自管理生命周期。
#[no_mangle]
pub extern "C" fn yio_shutdown() {}
