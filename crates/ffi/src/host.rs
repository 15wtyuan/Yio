use std::cell::RefCell;
use std::rc::Rc;

use yio_core::host::ResourceHost;
use yio_core::stage::{LoadPkgError, Stage};

use crate::{ffi_guard, StageHandle};

/// 舞台持有共享资源的引用。释放宿主句柄后，已绑定的舞台仍可使用资源。
pub struct HostHandle {
    host: Rc<RefCell<ResourceHost>>,
}

#[no_mangle]
pub extern "C" fn yio_host_new() -> *mut HostHandle {
    ffi_guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(HostHandle {
            host: Rc::new(RefCell::new(ResourceHost::new())),
        }))
    })
}

/// 可传空句柄。最后一个宿主或舞台引用释放后，资源随之回收。
#[no_mangle]
pub extern "C" fn yio_host_free(h: *mut HostHandle) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        unsafe {
            drop(Box::from_raw(h));
        }
    })
}

/// 创建与宿主共用字体、包及图集的舞台。失败返回空指针。
#[no_mangle]
pub extern "C" fn yio_stage_new_bound(h: *mut HostHandle, w: f32, hgt: f32) -> *mut StageHandle {
    ffi_guard(std::ptr::null_mut(), || {
        if h.is_null() {
            return std::ptr::null_mut();
        }
        let host = unsafe { (*h).host.clone() };
        let stage = match Stage::new_bound(host, (w, hgt)) {
            Ok(s) => s,
            Err(_) => return std::ptr::null_mut(),
        };
        Box::into_raw(Box::new(StageHandle {
            stage,
            events: Default::default(),
            legacy_events: Default::default(),
            frame_blob: Vec::new(),
            dump_blob: std::ffi::CString::new("").unwrap(),
            tree_blob: std::ffi::CString::new("").unwrap(),
            warnings_blob: std::ffi::CString::new("").unwrap(),
            removed_blob: Vec::new(),
            style_err_blob: std::ffi::CString::new("").unwrap(),
            style_err_line: 0,
            style_err_col: 0,
        }))
    })
}

/// 非零 is_default 将字体设为宿主的默认字体。返回 0 表示成功，-1 表示失败。
#[no_mangle]
pub extern "C" fn yio_host_register_font(
    h: *mut HostHandle,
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
        let host = unsafe { (*h).host.clone() };
        let family =
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(family, family_len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            };
        let bytes = unsafe { std::slice::from_raw_parts(bytes, bytes_len) }.to_vec();
        let mut host = host.borrow_mut();
        match host.register_font(family, bytes, is_default != 0) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// 用换行分隔 UTF-8 字体族名，空列表清除回退链。
#[no_mangle]
pub extern "C" fn yio_host_set_fallback_families(
    h: *mut HostHandle,
    text: *const u8,
    text_len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let host = unsafe { (*h).host.clone() };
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
        let mut host = host.borrow_mut();
        host.bump_generation();
        host.fonts.set_fallback_families(&families);
        0
    })
}

/// 返回 0 表示成功，1 表示包格式太旧，2 表示太新，-1 表示其他错误。
#[no_mangle]
pub extern "C" fn yio_host_load_package(
    h: *mut HostHandle,
    name: *const u8,
    name_len: usize,
    bytes: *const u8,
    bytes_len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || name.is_null() || bytes.is_null() {
            return -1;
        }
        let host = unsafe { (*h).host.clone() };
        let name = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, name_len) })
        {
            Ok(s) => s,
            Err(_) => return -1,
        };
        let bytes = unsafe { std::slice::from_raw_parts(bytes, bytes_len) };
        let mut host = host.borrow_mut();
        host.bump_generation();
        match yio_core::host::load_package_into(&mut host, name, bytes) {
            Ok(()) => 0,
            Err(LoadPkgError::TooOld { .. }) => 1,
            Err(LoadPkgError::TooNew { .. }) => 2,
            Err(_) => -1,
        }
    })
}

/// paths 是 count 个以 NUL 结束的 UTF-8 路径，宽和高按相同下标对应。
#[no_mangle]
pub extern "C" fn yio_host_set_image_sizes(
    h: *mut HostHandle,
    paths_ptr: *const *const std::os::raw::c_char,
    ws: *const u32,
    hs: *const u32,
    count: usize,
) {
    ffi_guard((), || {
        if h.is_null() || paths_ptr.is_null() || ws.is_null() || hs.is_null() || count == 0 {
            return;
        }
        let host = unsafe { (*h).host.clone() };
        let paths = unsafe { std::slice::from_raw_parts(paths_ptr, count) };
        let ws = unsafe { std::slice::from_raw_parts(ws, count) };
        let hs = unsafe { std::slice::from_raw_parts(hs, count) };
        let mut sizes: Vec<(String, u32, u32)> = Vec::with_capacity(count);
        for i in 0..count {
            if paths[i].is_null() {
                continue;
            }
            let cstr = unsafe { std::ffi::CStr::from_ptr(paths[i]) };
            if let Ok(s) = cstr.to_str() {
                sizes.push((s.to_string(), ws[i], hs[i]));
            }
        }
        let mut host = host.borrow_mut();
        host.bump_generation();
        for (path, w, hgt) in sizes {
            host.image_sizes.insert(path, (w, hgt));
        }
    })
}

/// 返回实际写入的页号数。结果等于容量时请扩大缓冲区重读。
#[no_mangle]
pub extern "C" fn yio_host_font_atlas_dirty_pages(
    h: *const HostHandle,
    out: *mut u32,
    max: usize,
) -> usize {
    ffi_guard(usize::MAX, || {
        if h.is_null() || out.is_null() {
            return 0;
        }
        let host = unsafe { (*h).host.clone() };
        let buf = unsafe { std::slice::from_raw_parts_mut(out, max) };
        let n = {
            let host = host.borrow();
            let dirty = host.glyph_atlas.dirty_pages();
            let n = dirty.len().min(buf.len());
            buf[..n].copy_from_slice(&dirty[..n]);
            n
        };
        n
    })
}

/// 传零容量查询 R8 像素的字节数。缓冲区足够时写入像素和尺寸，无此页返回 0。
#[no_mangle]
pub extern "C" fn yio_host_font_atlas_page(
    h: *const HostHandle,
    page: u32,
    out_w: *mut u32,
    out_h: *mut u32,
    out_buf: *mut u8,
    buf_len: usize,
) -> usize {
    ffi_guard(usize::MAX, || {
        if h.is_null() {
            return 0;
        }
        let host = unsafe { (*h).host.clone() };
        let needed = {
            let host = host.borrow();
            let (_, pw, ph) = host.glyph_atlas.page_bytes(page);
            (pw * ph) as usize
        };
        if buf_len < needed {
            return needed;
        }
        if needed == 0 {
            return 0;
        }
        if out_buf.is_null() {
            return 0;
        }
        let buf = unsafe { std::slice::from_raw_parts_mut(out_buf, buf_len) };
        let (w, hgt) = {
            let host = host.borrow();
            let (bytes, pw, ph) = host.glyph_atlas.page_bytes(page);
            buf[..needed].copy_from_slice(bytes);
            (pw, ph)
        };
        if !out_w.is_null() {
            unsafe {
                *out_w = w;
            }
        }
        if !out_h.is_null() {
            unsafe {
                *out_h = hgt;
            }
        }
        needed
    })
}

/// 仅在宿主的脏页全部上传后调用。
#[no_mangle]
pub extern "C" fn yio_host_font_atlas_clear_dirty(h: *mut HostHandle) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let host = unsafe { (*h).host.clone() };
        host.borrow_mut().glyph_atlas.clear_dirty();
    })
}
