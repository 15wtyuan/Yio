use yio_core::scene::NodeId;

use crate::{ffi_guard, StageHandle};

/// 首次设置项数会进入虚拟列表模式。有多个候选模板时，须先指定模板或选择器。
#[no_mangle]
pub extern "C" fn yio_list_set_item_count(h: *mut StageHandle, node: u64, count: i32) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let ul = NodeId(node);
        let needs_enter = sh
            .stage
            .scene
            .as_ref()
            .map(|s| s.lists.get(ul).is_none())
            .unwrap_or(true);
        if needs_enter {
            if let Some(scene) = sh.stage.scene.as_ref() {
                if yio_core::list::check_multi_template_selection(scene, ul).is_err() {
                    return -2;
                }
            }
            let ordinal = sh.stage.next_list_ordinal;
            sh.stage.next_list_ordinal = sh.stage.next_list_ordinal.wrapping_add(1);
            if yio_core::list::enter_data_driven(&mut sh.stage, ul, ordinal).is_err() {
                return -1;
            }
        }
        yio_core::list::set_item_count(&mut sh.stage, ul, count.max(0) as usize);
        0
    })
}

/// 设置默认模板的源节点。
#[no_mangle]
pub extern "C" fn yio_list_set_template(h: *mut StageHandle, node: u64, template_node: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        match yio_core::list::set_list_template(scene, NodeId(node), NodeId(template_node)) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// 从 start 开始按项指定模板源节点。进入虚拟列表模式前提交的选择会暂存。
#[no_mangle]
pub extern "C" fn yio_list_set_item_templates(
    h: *mut StageHandle,
    node: u64,
    start: i32,
    src_ids: *const u64,
    len: i32,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || start < 0 || len < 0 {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        let len = len as usize;
        if len == 0 {
            // 空列表也要记录选择器已设置，首次进入数据模式时会检查它。
            if scene.lists.get(NodeId(node)).is_none() {
                scene.pending_lists.entry(NodeId(node)).or_default().has_map = true;
            }
            return 0;
        }
        if src_ids.is_null() {
            return -1;
        }
        let ids: Vec<NodeId> = unsafe { std::slice::from_raw_parts(src_ids, len) }
            .iter()
            .copied()
            .map(NodeId)
            .collect();
        match yio_core::list::set_item_templates(scene, NodeId(node), start as usize, &ids) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// out_nodes 和 out_indices 按相同下标配对，out_len 为写入数。超出容量的绑定会留给下次调用。
#[no_mangle]
pub extern "C" fn yio_list_take_pending_binds(
    h: *mut StageHandle,
    out_nodes: *mut u64,
    out_indices: *mut i32,
    cap: u32,
    out_len: *mut u32,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out_nodes.is_null() || out_indices.is_null() || out_len.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let uls: Vec<NodeId> = sh
            .stage
            .scene
            .as_ref()
            .map(|s| s.lists.0.keys().copied().collect())
            .unwrap_or_default();
        let cap = cap as usize;
        let mut all: Vec<(u64, i32)> = Vec::with_capacity(cap);
        let Some(scene) = sh.stage.scene.as_mut() else {
            unsafe {
                *out_len = 0;
            }
            return 0;
        };
        for ul in uls {
            if all.len() >= cap {
                break;
            }
            let binds = yio_core::list::drain_pending_binds_bounded(scene, ul, cap - all.len());
            for (n, idx) in binds {
                all.push((n.0, idx as i32));
            }
        }
        let n = all.len();
        unsafe {
            for (i, (node, idx)) in all.iter().take(n).enumerate() {
                *out_nodes.add(i) = *node;
                *out_indices.add(i) = *idx;
            }
            *out_len = n as u32;
        }
        0
    })
}

/// 立即更新可见行，随后由调用方取走并处理待绑定项。
#[no_mangle]
pub extern "C" fn yio_list_drain_now(h: *mut StageHandle, node: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        yio_core::list::drain_now(&mut sh.stage, NodeId(node));
        0
    })
}

const NOTIFY_INSERTED: u8 = 0;
const NOTIFY_REMOVED: u8 = 1;
const NOTIFY_MOVED: u8 = 2;

/// 仅将区间内当前可见的行加入重新绑定队列。
#[no_mangle]
pub extern "C" fn yio_list_refresh(h: *mut StageHandle, node: u64, start: i32, count: i32) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || start < 0 || count < 0 {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        match yio_core::list::refresh_items(scene, NodeId(node), start as usize, count as usize) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// op 为 0 或 1 时在 a 处插入或移除 b 项。op 为 2 时把 a 项移到 b。
#[no_mangle]
pub extern "C" fn yio_list_notify(h: *mut StageHandle, node: u64, op: u8, a: i32, b: i32) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || a < 0 || b < 0 {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        let ul = NodeId(node);
        let res = match op {
            NOTIFY_INSERTED => yio_core::list::notify_inserted(scene, ul, a as usize, b as usize),
            NOTIFY_REMOVED => yio_core::list::notify_removed(scene, ul, a as usize, b as usize),
            NOTIFY_MOVED => yio_core::list::notify_moved(scene, ul, a as usize, b as usize),
            _ => return -1,
        };
        match res {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// behavior 为 0 时立即滚动，为 1 时平滑滚动。索引越界返回 -1。
#[no_mangle]
pub extern "C" fn yio_list_scroll_to(
    h: *mut StageHandle,
    node: u64,
    index: i32,
    behavior: u8,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || index < 0 {
            return -1;
        }
        let sh = unsafe { &mut *h };
        match yio_core::list::scroll_to_item(&mut sh.stage, NodeId(node), index as usize, behavior)
        {
            Ok(()) => 0,
            Err(_) => -1,
        }
    })
}

/// Set the class applied to visible rows during removal. Empty disables exit animation.
#[no_mangle]
pub extern "C" fn yio_list_set_exit_class(
    h: *mut StageHandle,
    node: u64,
    name: *const u8,
    len: usize,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || (len != 0 && name.is_null()) {
            return -1;
        }
        let Some(scene) = (unsafe { &mut *h }).stage.scene.as_mut() else {
            return -1;
        };
        let id = NodeId(node);
        if scene
            .get(id)
            .is_none_or(|n| n.kind != yio_core::scene::NodeKind::ListView)
        {
            return -1;
        }
        if len == 0 {
            scene.exit_classes.remove(&id);
            return 0;
        }
        let Ok(name) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, len) }) else {
            return -1;
        };
        if name.chars().any(char::is_whitespace) {
            return -1;
        }
        scene.exit_classes.insert(id, name.to_owned());
        0
    })
}
