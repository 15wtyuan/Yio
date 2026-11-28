use std::ffi::CString;

use crate::{blob, ffi_guard, StageHandle};

/// dt 以秒计。推进舞台后，上一帧借出的绘制数据和事件失效。
#[no_mangle]
pub extern "C" fn yio_stage_tick(h: *mut StageHandle, dt: f32) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.events.take();
        sh.legacy_events.take();
        sh.stage.advance_time(dt);
        let frame = sh
            .stage
            .tick_with_clipboard(&crate::clipboard::HostClipboard);
        let empty;
        let scene = match sh.stage.scene.as_ref() {
            Some(s) => s,
            None => {
                empty = yio_core::scene::node::Scene::default();
                &empty
            }
        };
        sh.frame_blob = blob::build_blob(&frame, scene);
    })
}

/// 借用最近一帧的字节直到下次 tick 或舞台释放。无可用帧时返回空指针和长度 0。
#[no_mangle]
pub extern "C" fn yio_stage_borrow_frame(h: *mut StageHandle, out_len: *mut usize) -> *const u8 {
    ffi_guard(std::ptr::null(), || {
        if h.is_null() {
            if !out_len.is_null() {
                unsafe { *out_len = 0 };
            }
            return std::ptr::null();
        }
        let sh = unsafe { &*h };
        if sh.frame_blob.is_empty() {
            if !out_len.is_null() {
                unsafe { *out_len = 0 };
            }
            return std::ptr::null();
        }
        if !out_len.is_null() {
            unsafe { *out_len = sh.frame_blob.len() };
        }
        sh.frame_blob.as_ptr()
    })
}

/// 返回舞台持有的 UTF-8 JSON，长度包含结尾 NUL。下次 dump_scene 或舞台释放后指针失效。
#[no_mangle]
pub extern "C" fn yio_stage_dump_scene(h: *mut StageHandle, out_len: *mut usize) -> *const u8 {
    ffi_guard(std::ptr::null(), || {
        if h.is_null() || out_len.is_null() {
            return std::ptr::null();
        }
        let handle = unsafe { &mut *h };
        let json = match &handle.stage.scene {
            Some(scene) => yio_core::dump::dump_scene_json(scene),
            None => String::from("[]"),
        };
        handle.dump_blob = CString::new(json).unwrap_or_else(|_| CString::new("[]").unwrap());
        let bytes = handle.dump_blob.as_bytes_with_nul();
        unsafe {
            *out_len = bytes.len();
        }
        handle.dump_blob.as_ptr() as *const u8
    })
}

/// 取走按换行分隔的 UTF-8 警告。空队列返回空指针和长度 0。下次读取或舞台释放后指针失效。
#[no_mangle]
pub extern "C" fn yio_stage_take_warnings(h: *mut StageHandle, out_len: *mut usize) -> *const u8 {
    ffi_guard(std::ptr::null(), || {
        if h.is_null() || out_len.is_null() {
            return std::ptr::null();
        }
        let handle = unsafe { &mut *h };
        let warnings = match handle.stage.scene.as_mut() {
            Some(scene) => std::mem::take(&mut scene.warnings),
            None => Vec::new(),
        };
        if warnings.is_empty() {
            handle.warnings_blob = CString::new("").unwrap();
            unsafe { *out_len = 0 };
            return std::ptr::null();
        }
        // 逐条截断内嵌 NUL，避免一条警告使整批日志丢失。
        let sanitized: Vec<String> = warnings
            .iter()
            .map(|w| w.split('\0').next().unwrap_or_default().to_string())
            .collect();
        handle.warnings_blob = CString::new(sanitized.join("\n")).unwrap();
        let bytes = handle.warnings_blob.as_bytes_with_nul();
        unsafe { *out_len = bytes.len() };
        handle.warnings_blob.as_ptr() as *const u8
    })
}

/// 生成一个测试组件包。成功返回的缓冲区须用 yio_bytes_free 释放。
#[no_mangle]
pub extern "C" fn yio_make_test_pkg(
    comp: *const u8,
    comp_len: usize,
    out_len: *mut usize,
) -> *mut u8 {
    ffi_guard(std::ptr::null_mut(), || {
        use yio_core::asset::{write_package, PackageInput, TemplateNode};
        use yio_core::scene::NodeKind;
        use yio_core::style::resolved::ResolvedStyle;
        if comp.is_null() || out_len.is_null() {
            return std::ptr::null_mut();
        }
        let comp_name =
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(comp, comp_len) }) {
                Ok(s) => s,
                Err(_) => return std::ptr::null_mut(),
            };
        if comp_name.is_empty() {
            return std::ptr::null_mut();
        }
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
                id_attr: Some("badge".to_string()),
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
        let pkg = write_package(&PackageInput {
            components: vec![(comp_name, nodes.as_slice(), &rules, &[])],
        });
        export_bytes(pkg, unsafe { &mut *out_len })
    })
}

/// 取走缺字记录。长度含结尾 NUL，调用方须用 yio_bytes_free 释放。没有新记录时返回空指针。
#[no_mangle]
pub extern "C" fn yio_stage_take_missing_glyphs(
    h: *mut StageHandle,
    out_len: *mut usize,
) -> *mut u8 {
    ffi_guard(std::ptr::null_mut(), || {
        if h.is_null() || out_len.is_null() {
            return std::ptr::null_mut();
        }
        let sh = unsafe { &mut *h };
        let reports = sh.stage.take_missing_glyph_reports();
        if reports.is_empty() {
            unsafe { *out_len = 0 };
            return std::ptr::null_mut();
        }
        let mut s = reports.join("\n");
        s.push('\0');
        export_bytes(s.into_bytes(), unsafe { &mut *out_len })
    })
}

fn export_bytes(bytes: Vec<u8>, out_len: &mut usize) -> *mut u8 {
    // ABI 只传递长度，释放时须能用它还原分配布局。
    let bytes = bytes.into_boxed_slice();
    *out_len = bytes.len();
    Box::into_raw(bytes) as *mut u8
}

/// 仅释放 yio_make_test_pkg 或 yio_stage_take_missing_glyphs 移交给调用方的缓冲区。
/// 传入原始指针及对应的 out_len，每个缓冲区只能释放一次。
#[no_mangle]
pub extern "C" fn yio_bytes_free(ptr: *mut u8, len: usize) {
    ffi_guard((), || {
        if !ptr.is_null() {
            let bytes = std::ptr::slice_from_raw_parts_mut(ptr, len);
            unsafe { drop(Box::from_raw(bytes)) };
        }
    })
}

/// 按 id 或 class 子串筛选子树，空筛选返回全树。返回值含结尾 NUL，借用至下次 dump_tree 或舞台释放。
#[no_mangle]
pub extern "C" fn yio_stage_dump_tree(
    h: *mut StageHandle,
    filter: *const u8,
    filter_len: usize,
    out_len: *mut usize,
) -> *const u8 {
    ffi_guard(std::ptr::null(), || {
        if h.is_null() || out_len.is_null() {
            return std::ptr::null();
        }
        let handle = unsafe { &mut *h };
        let filter = if filter.is_null() || filter_len == 0 {
            None
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(filter, filter_len) }) {
                Ok(s) => Some(s),
                Err(_) => return std::ptr::null(),
            }
        };
        let tree = match &handle.stage.scene {
            Some(scene) => yio_core::dump::dump_scene_tree(scene, filter),
            None => String::from("(no scene)"),
        };
        handle.tree_blob = CString::new(tree).unwrap_or_else(|_| CString::new("").unwrap());
        let bytes = handle.tree_blob.as_bytes_with_nul();
        unsafe { *out_len = bytes.len() };
        handle.tree_blob.as_ptr() as *const u8
    })
}
