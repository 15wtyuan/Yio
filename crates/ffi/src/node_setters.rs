use yio_core::scene::{dynamic, NodeId};
use yio_core::transform::NodeTransform;

use crate::{ffi_guard, StageHandle};

#[no_mangle]
pub extern "C" fn yio_stage_set_node_disabled(h: *mut StageHandle, node_id: u64, disabled: bool) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.set_node_disabled(NodeId(node_id), disabled);
    })
}

/// 禁用节点自身的命中，子节点仍可参与命中测试。
#[no_mangle]
pub extern "C" fn yio_stage_set_node_touchable(h: *mut StageHandle, node_id: u64, touchable: bool) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.set_node_touchable(NodeId(node_id), touchable);
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_set_node_draggable(h: *mut StageHandle, node_id: u64, draggable: bool) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.set_node_draggable(NodeId(node_id), draggable);
    })
}

/// true 对应 tabindex 0，false 对应 -1。
#[no_mangle]
pub extern "C" fn yio_stage_set_node_focusable(h: *mut StageHandle, node_id: u64, focusable: bool) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.set_node_focusable(NodeId(node_id), focusable);
    })
}

/// 非零键用于跨帧复用虚拟列表行。
#[no_mangle]
pub extern "C" fn yio_stage_set_reuse_key(h: *mut StageHandle, node_id: u64, key: u32) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let handle = unsafe { &mut *h };
        handle.stage.set_reuse_key(NodeId(node_id), key);
    })
}

/// 复制子树并返回尚未挂载的根节点 ID，失败返回 u64::MAX。
#[no_mangle]
pub extern "C" fn yio_stage_clone_subtree(h: *mut StageHandle, src: u64) -> u64 {
    ffi_guard(u64::MAX, || {
        const ERR: u64 = u64::MAX;
        if h.is_null() {
            return ERR;
        }
        let sh = unsafe { &mut *h };
        match sh.stage.clone_subtree(NodeId(src)) {
            Ok(id) => id.0,
            Err(_) => ERR,
        }
    })
}

/// 创建场景根，kind 和 css 为 UTF-8。失败返回 u64::MAX。
#[no_mangle]
pub extern "C" fn yio_stage_create_root(
    h: *mut StageHandle,
    kind: *const u8,
    kind_len: usize,
    css: *const u8,
    css_len: usize,
) -> u64 {
    ffi_guard(u64::MAX, || {
        const FAIL: u64 = u64::MAX;
        if h.is_null() {
            return FAIL;
        }
        let sh = unsafe { &mut *h };
        let kind = if kind.is_null() || kind_len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(kind, kind_len) }) {
                Ok(s) => s,
                Err(_) => return FAIL,
            }
        };
        let css = if css.is_null() || css_len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(css, css_len) }) {
                Ok(s) => s,
                Err(_) => return FAIL,
            }
        };
        match sh.stage.create_root(kind, css) {
            Ok(id) => id.0,
            Err(_) => FAIL,
        }
    })
}

/// 新节点尚无父级，失败返回 u64::MAX。
#[no_mangle]
pub extern "C" fn yio_stage_create_node(
    h: *mut StageHandle,
    kind: *const u8,
    kind_len: usize,
    css: *const u8,
    css_len: usize,
) -> u64 {
    ffi_guard(u64::MAX, || {
        const FAIL: u64 = u64::MAX;
        if h.is_null() {
            return FAIL;
        }
        let sh = unsafe { &mut *h };
        let kind = if kind.is_null() || kind_len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(kind, kind_len) }) {
                Ok(s) => s,
                Err(_) => return FAIL,
            }
        };
        let css = if css.is_null() || css_len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(css, css_len) }) {
                Ok(s) => s,
                Err(_) => return FAIL,
            }
        };
        match sh.stage.create_node(kind, css) {
            Ok(id) => id.0,
            Err(_) => FAIL,
        }
    })
}

/// 要挂载的子节点须先从原父级摘下。
#[no_mangle]
pub extern "C" fn yio_stage_append_child(h: *mut StageHandle, parent: u64, child: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        sh.stage
            .append_child(NodeId(parent), NodeId(child))
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

/// ref_id 为 u64::MAX 时追加到末尾。
#[no_mangle]
pub extern "C" fn yio_stage_insert_before(
    h: *mut StageHandle,
    parent: u64,
    child: u64,
    ref_id: u64,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        sh.stage
            .insert_before(NodeId(parent), NodeId(child), NodeId(ref_id))
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

/// 摘下子节点后可以重新挂载，节点 ID 仍然有效。
#[no_mangle]
pub extern "C" fn yio_stage_remove_child(h: *mut StageHandle, parent: u64, child: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        sh.stage
            .remove_child(NodeId(parent), NodeId(child))
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

/// 销毁节点及其后代后返回 0。句柄为空、场景缺失或节点 ID 无效（含重复移除）时也返回 0。
#[no_mangle]
pub extern "C" fn yio_stage_remove_node(h: *mut StageHandle, node: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return 0;
        }
        let sh = unsafe { &mut *h };
        sh.stage.remove_node(NodeId(node));
        0
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_set_text(
    h: *mut StageHandle,
    node: u64,
    text: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let text = if text.is_null() || len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(text, len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            }
        };
        sh.stage
            .set_text(NodeId(node), text)
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

/// 重新启动子树中由 CSS 声明的动画，保留程序启动的播放。
#[no_mangle]
pub extern "C" fn yio_stage_restart_animations(h: *mut StageHandle, node_id: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        match sh.stage.restart_animations(NodeId(node_id)) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_set_src(
    h: *mut StageHandle,
    node: u64,
    src: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let src = if src.is_null() || len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(src, len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            }
        };
        sh.stage.set_src(NodeId(node), src).map(|_| 0).unwrap_or(-1)
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_set_image_texture(h: *mut StageHandle, node: u64, slot: u64) -> i32 {
    ffi_guard(-1, || {
        let Some(scene) = (unsafe { h.as_mut() }).and_then(|h| h.stage.scene.as_mut()) else {
            return -1;
        };
        dynamic::set_image_texture(scene, NodeId(node), slot).map_or(-1, |()| 0)
    })
}

/// Managed setters check a declaration before exposing it through their per-frame write cache.
#[no_mangle]
pub extern "C" fn yio_validate_inline_override(css: *const u8, len: usize) -> i32 {
    ffi_guard(-1, || {
        if css.is_null() || len == 0 {
            return -1;
        }
        let Ok(css) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(css, len) }) else {
            return -1;
        };
        if dynamic::validate_inline_override(css).is_ok() {
            0
        } else {
            -1
        }
    })
}

/// 行内覆盖的优先级高于规则表。
#[no_mangle]
pub extern "C" fn yio_stage_set_inline_override(
    h: *mut StageHandle,
    node: u64,
    css: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let css = if css.is_null() || len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(css, len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            }
        };
        sh.stage
            .set_inline_override(NodeId(node), css)
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

/// 移除该属性的行内覆盖，使级联值重新生效。
#[no_mangle]
pub extern "C" fn yio_stage_unset_inline_override(
    h: *mut StageHandle,
    node: u64,
    prop: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let prop = if prop.is_null() || len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(prop, len) }) {
                Ok(s) => s,
                Err(_) => return -1,
            }
        };
        sh.stage
            .unset_inline_override(NodeId(node), prop)
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_add_class(
    h: *mut StageHandle,
    node: u64,
    name: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let name = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, len) }) {
            Ok(s) => s,
            Err(_) => return -1,
        };
        sh.stage
            .add_class(NodeId(node), name)
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_remove_class(
    h: *mut StageHandle,
    node: u64,
    name: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let name = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, len) }) {
            Ok(s) => s,
            Err(_) => return -1,
        };
        sh.stage
            .remove_class(NodeId(node), name)
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_replace_class(
    h: *mut StageHandle,
    node: u64,
    old: *const u8,
    old_len: usize,
    new: *const u8,
    new_len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || old.is_null() || new.is_null() {
            return -1;
        }
        let old = std::str::from_utf8(unsafe { std::slice::from_raw_parts(old, old_len) });
        let new = std::str::from_utf8(unsafe { std::slice::from_raw_parts(new, new_len) });
        let (Ok(old), Ok(new)) = (old, new) else {
            return -1;
        };
        unsafe { &mut *h }
            .stage
            .replace_class(NodeId(node), old, new)
            .map(|_| 0)
            .unwrap_or(-1)
    })
}

/// 已存在返回 1，缺少类名返回 0，句柄或节点无效返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_has_class(
    h: *const StageHandle,
    node: u64,
    name: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let name = match std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, len) }) {
            Ok(s) => s,
            Err(_) => return -1,
        };
        match sh.stage.has_class(NodeId(node), name) {
            Some(true) => 1,
            Some(false) => 0,
            None => -1,
        }
    })
}

/// 更新节点的绘制变换，不重新计算布局。
#[no_mangle]
pub extern "C" fn yio_stage_set_transform(
    h: *mut StageHandle,
    node_id: u64,
    tx: f32,
    ty: f32,
    sx: f32,
    sy: f32,
    rot: f32,
    ox: f32,
    oy: f32,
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
        let t = NodeTransform {
            translate: [tx, ty],
            scale: [sx, sy],
            rotation: rot,
            origin: [ox, oy],
        };
        match dynamic::set_user_transform(scene, NodeId(node_id), t) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// 控制本节点绘制行的可见性，布局和交互仍然有效。
#[no_mangle]
pub extern "C" fn yio_stage_set_node_visible(
    h: *mut StageHandle,
    node_id: u64,
    visible: u8,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let node = yio_core::scene::node::NodeId(node_id);
        match sh.stage.set_node_render_hidden(node, visible == 0) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// 子树顶点相对于挂载根。slot 为 0 时恢复屏幕空间绘制。
#[no_mangle]
pub extern "C" fn yio_stage_set_node_mount(h: *mut StageHandle, node_id: u64, slot: u32) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let node = yio_core::scene::node::NodeId(node_id);
        match sh.stage.set_node_mount(node, slot) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}
