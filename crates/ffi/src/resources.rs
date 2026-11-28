use crate::{ffi_guard, StageHandle};

/// paths 指向 count 个以 NUL 结束的 UTF-8 路径，宽和高按同一下标对应。
#[no_mangle]
pub extern "C" fn yio_stage_set_image_sizes(
    h: *mut StageHandle,
    paths_ptr: *const *const std::os::raw::c_char,
    ws: *const u32,
    hs: *const u32,
    count: usize,
) {
    ffi_guard((), || {
        let Some(handle) = (unsafe { h.as_mut() }) else {
            return;
        };
        if let Some(sizes) = unsafe { read_image_sizes(paths_ptr, ws, hs, count) } {
            handle.stage.set_image_sizes(&sizes);
        }
    })
}

// Both resource APIs accept count parallel entries. Each non-null path must be NUL terminated.
pub(super) unsafe fn read_image_sizes(
    paths: *const *const std::os::raw::c_char,
    widths: *const u32,
    heights: *const u32,
    count: usize,
) -> Option<Vec<(String, u32, u32)>> {
    if count == 0 || paths.is_null() || widths.is_null() || heights.is_null() {
        return None;
    }
    let paths = unsafe { std::slice::from_raw_parts(paths, count) };
    let widths = unsafe { std::slice::from_raw_parts(widths, count) };
    let heights = unsafe { std::slice::from_raw_parts(heights, count) };
    let mut sizes = Vec::with_capacity(count);
    for (index, &path) in paths.iter().enumerate() {
        if path.is_null() {
            continue;
        }
        if let Ok(path) = unsafe { std::ffi::CStr::from_ptr(path) }.to_str() {
            sizes.push((path.to_owned(), widths[index], heights[index]));
        }
    }
    Some(sizes)
}

/// 返回实际写入的页号数。若恰好填满缓冲区，请扩容重读。
#[no_mangle]
pub extern "C" fn yio_stage_font_atlas_dirty_pages(
    h: *const StageHandle,
    out: *mut u32,
    max: usize,
) -> usize {
    ffi_guard(usize::MAX, || {
        if h.is_null() || out.is_null() {
            return 0;
        }
        let sh = unsafe { &*h };
        let buf = unsafe { std::slice::from_raw_parts_mut(out, max) };
        sh.stage.font_atlas_dirty_pages(buf)
    })
}

/// 传零容量查询 R8 像素的字节数。只有成功复制时才写入宽高，无此页返回 0。
#[no_mangle]
pub extern "C" fn yio_stage_font_atlas_page(
    h: *const StageHandle,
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
        let sh = unsafe { &*h };
        let (mut w, mut hgt) = (0u32, 0u32);
        let needed = sh.stage.font_atlas_page(page, &mut w, &mut hgt, &mut []);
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
        let n = sh.stage.font_atlas_page(page, &mut w, &mut hgt, buf);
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
        n
    })
}

/// 确认本次所有脏页皆已上传后清空标记。
#[no_mangle]
pub extern "C" fn yio_stage_font_atlas_clear_dirty(h: *mut StageHandle) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.font_atlas_clear_dirty();
    })
}
