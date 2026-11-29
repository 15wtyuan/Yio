//! 节点查询。字符串输出使用 UTF-8 字节，容量不足时返回 -2，out_len 给出所需字节数。

use yio_core::scene::NodeId;
use yio_core::style::computed::ComputedNodeStyle;
use yio_core::style::resolved::TextAlign;
use yio_core::transform;

use crate::{ffi_guard, StageHandle};

/// 节点的 tabindex 为非负数时写入 1。
#[no_mangle]
pub extern "C" fn yio_stage_get_node_focusable(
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
        match scene.get(NodeId(node_id)) {
            Some(n) => {
                unsafe { *out = u8::from(matches!(n.interaction.tabindex, Some(t) if t >= 0)) };
                0
            }
            None => -1,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_node_touchable(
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
        match scene.get(NodeId(node_id)) {
            Some(n) => {
                unsafe { *out = u8::from(n.interaction.touchable) };
                0
            }
            None => -1,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_node_draggable(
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
        match scene.get(NodeId(node_id)) {
            Some(n) => {
                unsafe { *out = u8::from(n.interaction.draggable) };
                0
            }
            None => -1,
        }
    })
}

/// 返回查找边界标志。组件实例及列表行各自形成独立的后代查找范围。
#[no_mangle]
pub extern "C" fn yio_node_is_lookup_scope(h: *const StageHandle, node_id: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        match scene.get(NodeId(node_id)) {
            Some(n) => i32::from(
                n.interaction
                    .flags
                    .contains(yio_core::scene::node::NodeFlags::LOOKUP_SCOPE),
            ),
            None => -1,
        }
    })
}

/// 读取自定义元素在源页面中的标签名。
#[no_mangle]
pub extern "C" fn yio_stage_get_custom_tag(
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
        let Some(tag) = scene
            .get(NodeId(node_id))
            .and_then(|n| n.custom_tag.as_deref())
            .filter(|tag| tag.contains('-'))
        else {
            return -1;
        };
        let bytes = tag.as_bytes();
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

/// 没有父节点或节点无效时返回 u64::MAX。
#[no_mangle]
pub extern "C" fn yio_node_parent(h: *const StageHandle, node_id: u64) -> u64 {
    ffi_guard(u64::MAX, || {
        const ROOT_SENTINEL: u64 = u64::MAX;
        if h.is_null() {
            return ROOT_SENTINEL;
        }
        let sh = unsafe { &*h };
        match &sh.stage.scene {
            Some(scene) => {
                // 节点 ID 包含代际，须用完整 ID 查找，以免读到已复用的槽位。
                match scene.get(NodeId(node_id)) {
                    Some(n) => n.parent.map(|p| p.0).unwrap_or(ROOT_SENTINEL),
                    None => ROOT_SENTINEL,
                }
            }
            None => ROOT_SENTINEL,
        }
    })
}

/// 未找到指定 HTML id 时返回 u64::MAX。
#[no_mangle]
pub extern "C" fn yio_stage_find_node_by_id(
    h: *const StageHandle,
    id: *const u8,
    id_len: usize,
) -> u64 {
    ffi_guard(u64::MAX, || {
        const NOT_FOUND: u64 = u64::MAX;
        if h.is_null() || id.is_null() {
            return NOT_FOUND;
        }
        let sh = unsafe { &*h };
        let bytes = unsafe { std::slice::from_raw_parts(id, id_len) };
        let id_str = match std::str::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => return NOT_FOUND,
        };
        match sh.stage.find_node_by_id(id_str) {
            Some(nid) => nid.0,
            None => NOT_FOUND,
        }
    })
}

/// 从 root 的直接子节点开始，按文档顺序返回首个匹配的后代。未命中返回 u64::MAX。
#[no_mangle]
pub extern "C" fn yio_stage_find_node_by_id_in_subtree(
    h: *const StageHandle,
    root: u64,
    id: *const u8,
    id_len: usize,
) -> u64 {
    ffi_guard(u64::MAX, || {
        const NOT_FOUND: u64 = u64::MAX;
        if h.is_null() || id.is_null() {
            return NOT_FOUND;
        }
        let sh = unsafe { &*h };
        let bytes = unsafe { std::slice::from_raw_parts(id, id_len) };
        let id_str = match std::str::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => return NOT_FOUND,
        };
        match sh.stage.find_node_by_id_in_subtree(NodeId(root), id_str) {
            Some(nid) => nid.0,
            None => NOT_FOUND,
        }
    })
}

/// 缺少布局时输出零矩形。
#[no_mangle]
pub extern "C" fn yio_stage_get_node_layout_rect(
    h: *const StageHandle,
    node_id: u64,
    out_x: *mut f32,
    out_y: *mut f32,
    out_w: *mut f32,
    out_h: *mut f32,
) {
    ffi_guard((), || {
        let r = if h.is_null() {
            None
        } else {
            let sh = unsafe { &*h };
            sh.stage.get_node_layout_rect(NodeId(node_id))
        };
        let (x, y, w, hh) = r
            .map(|r| (r.x, r.y, r.w, r.h))
            .unwrap_or((0.0, 0.0, 0.0, 0.0));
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
        if !out_w.is_null() {
            unsafe {
                *out_w = w;
            }
        }
        if !out_h.is_null() {
            unsafe {
                *out_h = hh;
            }
        }
    })
}

/// 按 a、b、c、d、tx、ty 顺序写入二维仿射矩阵，节点无效时输出单位矩阵。
#[no_mangle]
pub extern "C" fn yio_stage_get_node_world_matrix(
    h: *const StageHandle,
    node_id: u64,
    out_a: *mut f32,
    out_b: *mut f32,
    out_c: *mut f32,
    out_d: *mut f32,
    out_tx: *mut f32,
    out_ty: *mut f32,
) {
    ffi_guard((), || {
        let m = if h.is_null() {
            None
        } else {
            let sh = unsafe { &*h };
            sh.stage.get_node_world_matrix(NodeId(node_id))
        }
        .unwrap_or(transform::IDENTITY);
        if !out_a.is_null() {
            unsafe {
                *out_a = m[0];
            }
        }
        if !out_b.is_null() {
            unsafe {
                *out_b = m[1];
            }
        }
        if !out_c.is_null() {
            unsafe {
                *out_c = m[2];
            }
        }
        if !out_d.is_null() {
            unsafe {
                *out_d = m[3];
            }
        }
        if !out_tx.is_null() {
            unsafe {
                *out_tx = m[4];
            }
        }
        if !out_ty.is_null() {
            unsafe {
                *out_ty = m[5];
            }
        }
    })
}

/// 写入网格合批前的排序键，节点无效时写入 0。
#[no_mangle]
pub extern "C" fn yio_stage_get_node_sort_key(h: *const StageHandle, node_id: u64, out: *mut u32) {
    ffi_guard((), || {
        let sk = if h.is_null() {
            None
        } else {
            let sh = unsafe { &*h };
            sh.stage.get_node_sort_key(NodeId(node_id))
        }
        .unwrap_or(0);
        if !out.is_null() {
            unsafe {
                *out = sk;
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_node_visible(h: *const StageHandle, node_id: u64, out: *mut u8) {
    ffi_guard((), || {
        let vis = if h.is_null() {
            false
        } else {
            let sh = unsafe { &*h };
            sh.stage.get_node_visible(NodeId(node_id))
        };
        if !out.is_null() {
            unsafe {
                *out = if vis { 1 } else { 0 };
            }
        }
    })
}

/// 固定的 C 布局。可选颜色用单独的存在标志区分透明色和缺省值。
#[repr(C)]
#[derive(Default, Copy, Clone, Debug)]
pub struct ComputedNodeStyleRepr {
    pub display_mode: u8,
    pub flex_direction: u8,
    pub overflow_x: u8,
    pub overflow_y: u8,
    pub color: [f32; 4],
    pub bg_present: u8,
    pub background_color: [f32; 4],
    pub opacity: f32,
    pub border_present: u8,
    pub border_color: [f32; 4],
    pub font_size: f32,
    pub font_weight: u16,
    pub text_align: u8,
    pub line_height: f32,
    pub letter_spacing: f32,
}

impl ComputedNodeStyleRepr {
    fn from_computed(c: &ComputedNodeStyle) -> Self {
        let (bg_present, background_color) = match c.background_color {
            Some(col) => (1, col),
            None => (0, [0.0; 4]),
        };
        let (border_present, border_color) = match c.border_color {
            Some(col) => (1, col),
            None => (0, [0.0; 4]),
        };
        Self {
            display_mode: c.display_mode as u8,
            flex_direction: match c.flex_direction {
                taffy::FlexDirection::Row => 0,
                taffy::FlexDirection::Column => 1,
                taffy::FlexDirection::RowReverse => 2,
                taffy::FlexDirection::ColumnReverse => 3,
            },
            overflow_x: c.overflow_x as u8,
            overflow_y: c.overflow_y as u8,
            color: c.color,
            bg_present,
            background_color,
            opacity: c.opacity,
            border_present,
            border_color,
            font_size: c.font_size,
            font_weight: c.font_weight,
            text_align: match c.text_align {
                TextAlign::Left => 0,
                TextAlign::Center => 1,
                TextAlign::Right => 2,
            },
            line_height: c.line_height,
            letter_spacing: c.letter_spacing,
        }
    }
}

/// 成功时写入节点类型的稳定数值，失败返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_node_kind(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u8,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return 1;
        }
        let sh = unsafe { &*h };
        match sh.stage.get_node_kind(NodeId(node_id)) {
            Some(k) => {
                if out.is_null() {
                    return 1;
                }
                unsafe { *out = k as u8 };
                0
            }
            None => 1,
        }
    })
}

/// 无 id 时写入零长度并返回 0。
#[no_mangle]
pub extern "C" fn yio_stage_get_node_id_attr(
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
            unsafe { *out_len = 0 };
            return -1;
        };
        let Some(node) = scene.get(NodeId(node_id)) else {
            unsafe { *out_len = 0 };
            return -1;
        };
        let value = node.id_attr.as_deref().map(str::as_bytes).unwrap_or(&[]);
        let needed = value.len();
        unsafe { *out_len = needed };
        if needed > buf_cap {
            return -2;
        }
        if needed > 0 {
            if out.is_null() {
                return -2;
            }
            unsafe { std::ptr::copy_nonoverlapping(value.as_ptr(), out, needed) };
        }
        0
    })
}

/// 返回节点当前的文本，包括从页面包加载的初始值。
#[no_mangle]
pub extern "C" fn yio_stage_get_node_text(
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
            unsafe { *out_len = 0 };
            return -1;
        };
        let id = NodeId(node_id);
        if scene.get(id).is_none() {
            unsafe { *out_len = 0 };
            return -1;
        }
        let value = scene
            .text_contents
            .get(&id)
            .map(String::as_str)
            .unwrap_or("");
        let needed = value.len();
        unsafe { *out_len = needed };
        if needed > buf_cap {
            return -2;
        }
        if needed > 0 {
            if out.is_null() {
                return -2;
            }
            unsafe { std::ptr::copy_nonoverlapping(value.as_ptr(), out, needed) };
        }
        0
    })
}

/// 返回工作区内的图片路径，未设置时长度为 0。
#[no_mangle]
pub extern "C" fn yio_stage_get_src(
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
            unsafe { *out_len = 0 };
            return -1;
        };
        let id = NodeId(node_id);
        if scene.get(id).is_none() {
            unsafe { *out_len = 0 };
            return -1;
        }
        let value = scene.image_srcs.get(&id).map(String::as_str).unwrap_or("");
        let needed = value.len();
        unsafe { *out_len = needed };
        if needed > buf_cap {
            return -2;
        }
        if needed > 0 {
            if out.is_null() {
                return -2;
            }
            unsafe { std::ptr::copy_nonoverlapping(value.as_ptr(), out, needed) };
        }
        0
    })
}

/// 返回链接目标的原始 UTF-8 字节。没有目标返回 1，节点无效返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_link_href(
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
            unsafe { *out_len = 0 };
            return -1;
        };
        let Some(node) = scene.get(NodeId(node_id)) else {
            unsafe { *out_len = 0 };
            return -1;
        };
        if node.kind != yio_core::scene::NodeKind::Link {
            unsafe { *out_len = 0 };
            return 1;
        }
        let Some(href) = scene.link_hrefs.get(&NodeId(node_id)) else {
            unsafe { *out_len = 0 };
            return 1;
        };
        let value = href.as_bytes();
        let needed = value.len();
        unsafe { *out_len = needed };
        if needed > buf_cap {
            return -2;
        }
        if needed > 0 {
            if out.is_null() {
                return -2;
            }
            unsafe { std::ptr::copy_nonoverlapping(value.as_ptr(), out, needed) };
        }
        0
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_node_opacity(
    h: *const StageHandle,
    node_id: u64,
    out: *mut f32,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out.is_null() {
            return 1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return 1;
        };
        match scene.get(NodeId(node_id)) {
            Some(n) => {
                unsafe { *out = n.style.opacity };
                0
            }
            None => 1,
        }
    })
}

/// 返回以空格分隔的类名，空列表的长度为 0。
#[no_mangle]
pub extern "C" fn yio_stage_get_node_classes(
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
            unsafe { *out_len = 0 };
            return -1;
        };
        let Some(node) = scene.get(NodeId(node_id)) else {
            unsafe { *out_len = 0 };
            return -1;
        };
        let joined = node.classes.join(" ");
        let value = joined.as_bytes();
        let needed = value.len();
        unsafe { *out_len = needed };
        if needed > buf_cap {
            return -2;
        }
        if needed > 0 {
            if out.is_null() {
                return -2;
            }
            unsafe { std::ptr::copy_nonoverlapping(value.as_ptr(), out, needed) };
        }
        0
    })
}

/// 写出最近一次样式计算的结果。
#[no_mangle]
pub extern "C" fn yio_stage_get_node_computed_style(
    h: *const StageHandle,
    node_id: u64,
    out: *mut ComputedNodeStyleRepr,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return 1;
        }
        let sh = unsafe { &*h };
        match sh.stage.get_node_computed_style(NodeId(node_id)) {
            Some(c) => {
                if out.is_null() {
                    return 1;
                }
                unsafe { *out = ComputedNodeStyleRepr::from_computed(&c) };
                0
            }
            None => 1,
        }
    })
}

/// 返回直接子节点数，节点无效时返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_child_count(h: *const StageHandle, node: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        match sh.stage.get_child_count(NodeId(node)) {
            Some(c) => c as i32,
            None => -1,
        }
    })
}

/// 返回写入的节点数。-1 表示节点或句柄无效，容量不足时返回 -(所需数量 + 2)。
#[no_mangle]
pub extern "C" fn yio_stage_get_children(
    h: *const StageHandle,
    node: u64,
    out: *mut u64,
    cap: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        match sh.stage.get_children(NodeId(node)) {
            None => -1,
            Some(kids) => {
                if kids.len() > cap {
                    return -(kids.len() as i32 + 2);
                }
                if !out.is_null() {
                    for (i, k) in kids.iter().enumerate() {
                        unsafe {
                            *out.add(i) = k.0;
                        }
                    }
                }
                kids.len() as i32
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_node_disabled(h: *const StageHandle, node_id: u64, out: *mut u8) {
    ffi_guard((), || {
        let disabled = if h.is_null() {
            false
        } else {
            let sh = unsafe { &*h };
            sh.stage.get_node_disabled(NodeId(node_id))
        };
        if !out.is_null() {
            unsafe {
                *out = if disabled { 1 } else { 0 };
            }
        }
    })
}

/// 取走已销毁的节点 ID，子节点先于父节点。缓冲区属于舞台，下次读取或舞台释放后失效。
#[no_mangle]
pub extern "C" fn yio_stage_drain_removed_nodes(
    h: *mut StageHandle,
    out_len: *mut usize,
) -> *const u64 {
    ffi_guard(std::ptr::null(), || {
        if h.is_null() || out_len.is_null() {
            return std::ptr::null();
        }
        let sh = unsafe { &mut *h };
        let removed = sh.stage.drain_removed_nodes();
        if removed.is_empty() {
            sh.removed_blob = Vec::new();
            unsafe { *out_len = 0 };
            return std::ptr::null();
        }
        sh.removed_blob = removed.into_iter().map(|id| id.0).collect();
        unsafe { *out_len = sh.removed_blob.len() };
        sh.removed_blob.as_ptr()
    })
}
