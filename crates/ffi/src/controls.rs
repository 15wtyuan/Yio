//! 控件状态接口。除单独注明的返回值外，读写成功返回 0，句柄、控件类型或参数无效返回 -1。

use yio_core::scene::node::{ControlState, EditState};
use yio_core::scene::NodeId;

use crate::{ffi_guard, StageHandle};

/// 数值限制在控件的最小值与最大值之间。滑块还按步长取整。
#[no_mangle]
pub extern "C" fn yio_stage_set_control_value(
    h: *mut StageHandle,
    node_id: u64,
    value: f32,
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
        let Some(state) = scene.controls.get(id).cloned() else {
            return -1;
        };
        let new_state = match state {
            ControlState::Progress {
                min,
                max,
                indeterminate,
                ..
            } => {
                let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
                let clamped = value.clamp(lo, hi);
                ControlState::Progress {
                    value: clamped,
                    min: lo,
                    max: hi,
                    indeterminate,
                }
            }
            ControlState::Slider {
                min,
                max,
                step,
                dragging,
                ..
            } => {
                let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
                let clamped = value.clamp(lo, hi);
                let quantized = if step > 0.0 {
                    ((clamped - lo) / step).round() * step + lo
                } else {
                    clamped
                };
                // 步长取整可能越过上界，须再次限制范围。
                let quantized = quantized.clamp(lo, hi);
                ControlState::Slider {
                    value: quantized,
                    min: lo,
                    max: hi,
                    step,
                    dragging,
                }
            }
            _ => return -1,
        };
        scene.controls.ensure(id, new_state);
        0
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_control_value(
    h: *const StageHandle,
    node_id: u64,
    out: *mut f32,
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
            Some(ControlState::Progress { value, .. } | ControlState::Slider { value, .. }) => {
                unsafe { *out = *value };
                0
            }
            _ => -1,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_set_control_checked(
    h: *mut StageHandle,
    node_id: u64,
    checked: bool,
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
        let Some(state) = scene.controls.get(id).cloned() else {
            return -1;
        };
        let new_state = match state {
            ControlState::Toggle { .. } => ControlState::Toggle { checked },
            ControlState::Radio { name, .. } => ControlState::Radio { checked, name },
            _ => return -1,
        };
        scene.controls.ensure(id, new_state);
        0
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_control_checked(
    h: *const StageHandle,
    node_id: u64,
    out: *mut bool,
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
            Some(ControlState::Toggle { checked } | ControlState::Radio { checked, .. }) => {
                unsafe { *out = *checked };
                0
            }
            _ => -1,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_set_control_max(h: *mut StageHandle, node_id: u64, max: f32) -> i32 {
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
        let Some(state) = scene.controls.get(id).cloned() else {
            return -1;
        };
        let new_state = match state {
            ControlState::Progress {
                value,
                min,
                indeterminate,
                ..
            } => {
                let max = max.max(min);
                let value = value.clamp(min, max);
                ControlState::Progress {
                    value,
                    min,
                    max,
                    indeterminate,
                }
            }
            ControlState::Slider {
                value,
                min,
                step,
                dragging,
                ..
            } => {
                let max = max.max(min);
                let clamped = value.clamp(min, max);
                let value = if step > 0.0 {
                    ((clamped - min) / step).round() * step + min
                } else {
                    clamped
                }
                .clamp(min, max);
                ControlState::Slider {
                    value,
                    min,
                    max,
                    step,
                    dragging,
                }
            }
            ControlState::NumberField {
                edit, min, step, ..
            } => {
                let max = max.max(min);
                let mut edit = edit;
                renumber_edit_value(&mut edit, min, max, step);
                ControlState::NumberField {
                    edit,
                    min,
                    max,
                    step,
                }
            }
            _ => return -1,
        };
        scene.controls.ensure(id, new_state);
        0
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_control_max(
    h: *const StageHandle,
    node_id: u64,
    out: *mut f32,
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
                ControlState::Progress { max, .. }
                | ControlState::Slider { max, .. }
                | ControlState::NumberField { max, .. },
            ) => {
                unsafe { *out = *max };
                0
            }
            _ => -1,
        }
    })
}

/// 改变边界时同步调整控件值。
#[no_mangle]
pub extern "C" fn yio_stage_set_control_min(h: *mut StageHandle, node_id: u64, min: f32) -> i32 {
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
        let Some(state) = scene.controls.get(id).cloned() else {
            return -1;
        };
        let new_state = match state {
            ControlState::Progress {
                value,
                max,
                indeterminate,
                ..
            } => {
                let min = min.min(max);
                let value = value.clamp(min, max);
                ControlState::Progress {
                    value,
                    min,
                    max,
                    indeterminate,
                }
            }
            ControlState::Slider {
                value,
                max,
                step,
                dragging,
                ..
            } => {
                let min = min.min(max);
                let value = value.clamp(min, max);
                ControlState::Slider {
                    value,
                    min,
                    max,
                    step,
                    dragging,
                }
            }
            ControlState::NumberField {
                edit, max, step, ..
            } => {
                let min = min.min(max);
                let mut edit = edit;
                renumber_edit_value(&mut edit, min, max, step);
                ControlState::NumberField {
                    edit,
                    min,
                    max,
                    step,
                }
            }
            _ => return -1,
        };
        scene.controls.ensure(id, new_state);
        0
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_control_min(
    h: *const StageHandle,
    node_id: u64,
    out: *mut f32,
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
                ControlState::Progress { min, .. }
                | ControlState::Slider { min, .. }
                | ControlState::NumberField { min, .. },
            ) => {
                unsafe { *out = *min };
                0
            }
            _ => -1,
        }
    })
}

/// 滑块和数字输入框使用此步长，0 表示连续取值。
#[no_mangle]
pub extern "C" fn yio_stage_set_control_step(h: *mut StageHandle, node_id: u64, step: f32) -> i32 {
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
        let Some(state) = scene.controls.get(id).cloned() else {
            return -1;
        };
        let new_state = match state {
            ControlState::Slider {
                value,
                min,
                max,
                dragging,
                ..
            } => {
                if !step.is_finite() || step < 0.0 {
                    return -1;
                }
                ControlState::Slider {
                    value,
                    min,
                    max,
                    step,
                    dragging,
                }
            }
            ControlState::NumberField { edit, min, max, .. } => {
                if !step.is_finite() || step < 0.0 {
                    return -1;
                }
                ControlState::NumberField {
                    edit,
                    min,
                    max,
                    step,
                }
            }
            _ => return -1,
        };
        scene.controls.ensure(id, new_state);
        0
    })
}

/// 调整边界后同步更新数值文本和光标。保留用户正在输入的非数值文本。
fn renumber_edit_value(edit: &mut EditState, min: f32, max: f32, step: f32) {
    let Ok(v) = edit.value.parse::<f32>() else {
        return;
    };
    let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
    let quantized = if step > 0.0 {
        ((v.clamp(lo, hi) - lo) / step).round() * step + lo
    } else {
        v.clamp(lo, hi)
    };
    edit.value = format_number(quantized.clamp(lo, hi));
    edit.cursor = edit.cursor.min(edit.value.len());
    edit.anchor = edit.anchor.min(edit.value.len());
}

#[no_mangle]
pub extern "C" fn yio_stage_get_control_step(
    h: *const StageHandle,
    node_id: u64,
    out: *mut f32,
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
            Some(ControlState::Slider { step, .. } | ControlState::NumberField { step, .. }) => {
                unsafe { *out = *step };
                0
            }
            _ => -1,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_control_indeterminate(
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
            Some(ControlState::Progress { indeterminate, .. }) => {
                unsafe { *out = u8::from(*indeterminate) };
                0
            }
            _ => -1,
        }
    })
}

/// 仅改变不确定进度的状态，具体表现由样式定义。
#[no_mangle]
pub extern "C" fn yio_stage_set_control_indeterminate(
    h: *mut StageHandle,
    node_id: u64,
    v: u8,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        match scene.controls.get_mut(NodeId(node_id)) {
            Some(ControlState::Progress { indeterminate, .. }) => {
                *indeterminate = v != 0;
                0
            }
            _ => -1,
        }
    })
}

/// 读取单选组名的 UTF-8 字节。缓冲区不足时返回 -2 并写入所需字节数。
#[no_mangle]
pub extern "C" fn yio_stage_get_radio_name(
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
        let name = match scene.controls.get(NodeId(node_id)) {
            Some(ControlState::Radio { name, .. }) => name.as_bytes(),
            _ => return -1,
        };
        let needed = name.len();
        unsafe { *out_len = needed };
        if needed > buf_cap {
            return -2;
        }
        if needed > 0 {
            if out.is_null() {
                return -2;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(name.as_ptr(), out, needed);
            }
        }
        0
    })
}

/// 读取选中项的 UTF-8 value，缺省时使用选项文本。节点不存在、类型不是下拉框或无选中项时返回 1，out_len 为 0。
/// 容量不足返回 -2 并写入所需字节数。舞台、场景或 out_len 为空时返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_dropdown_selected_value(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u8,
    buf_cap: usize,
    out_len: *mut usize,
) -> i32 {
    ffi_guard(-1, || {
        let value = match read_control_string(h, node_id, out, buf_cap, out_len, |scene, id| {
            yio_core::scene::control::dropdown_selected_value(scene, id)
        }) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        match value {
            Some(v) => write_out_string(&v, out, buf_cap, out_len),
            None => {
                unsafe { *out_len = 0 };
                1
            }
        }
    })
}

/// 返回选项的 value 或选项文本。容量不足时返回 -2 并写入所需字节数。
#[no_mangle]
pub extern "C" fn yio_stage_get_option_value(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u8,
    buf_cap: usize,
    out_len: *mut usize,
) -> i32 {
    ffi_guard(-1, || {
        let value = match read_control_string(h, node_id, out, buf_cap, out_len, |scene, id| {
            yio_core::scene::control::option_value(scene, id)
        }) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        match value {
            Some(v) => write_out_string(&v, out, buf_cap, out_len),
            None => -1,
        }
    })
}

/// 选中返回 1，未选中返回 0，节点无效返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_is_option_selected(h: *const StageHandle, node_id: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        match yio_core::scene::control::option_selected(scene, NodeId(node_id)) {
            Some(true) => 1,
            Some(false) => 0,
            None => -1,
        }
    })
}

/// 返回选项在所属下拉框中的零基索引，无效时返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_option_index(h: *const StageHandle, node_id: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        match yio_core::scene::control::option_index(scene, NodeId(node_id)) {
            Some((_, idx)) => idx as i32,
            None => -1,
        }
    })
}

/// 选中返回 1，未选中返回 0，节点无效返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_is_tab_selected(h: *const StageHandle, node_id: u64) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        let Some(scene) = sh.stage.scene.as_ref() else {
            return -1;
        };
        match yio_core::scene::control::tab_selected(scene, NodeId(node_id)) {
            Some(true) => 1,
            Some(false) => 0,
            None => -1,
        }
    })
}

fn read_control_string(
    h: *const StageHandle,
    node_id: u64,
    _out: *mut u8,
    _buf_cap: usize,
    out_len: *mut usize,
    f: impl Fn(&yio_core::scene::Scene, NodeId) -> Option<String>,
) -> Result<Option<String>, i32> {
    if h.is_null() || out_len.is_null() {
        return Err(-1);
    }
    let sh = unsafe { &*h };
    let Some(scene) = sh.stage.scene.as_ref() else {
        return Err(-1);
    };
    Ok(f(scene, NodeId(node_id)))
}

fn write_out_string(v: &str, out: *mut u8, buf_cap: usize, out_len: *mut usize) -> i32 {
    let bytes = v.as_bytes();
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
}

#[no_mangle]
pub extern "C" fn yio_stage_get_dropdown_selected_index(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u32,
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
            Some(ControlState::Dropdown { selected_index, .. }) => {
                unsafe { *out = *selected_index as u32 };
                0
            }
            _ => -1,
        }
    })
}

/// 显式设置的选中项优先于样式重算。
#[no_mangle]
pub extern "C" fn yio_stage_set_dropdown_selected_index(
    h: *mut StageHandle,
    node_id: u64,
    index: u32,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        if let Some(ControlState::Dropdown {
            selected_index,
            value_lock,
            ..
        }) = scene.controls.get_mut(NodeId(node_id))
        {
            *selected_index = index as usize;
            *value_lock = true;
            0
        } else {
            -1
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_tablist_selected_index(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u32,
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
            Some(ControlState::TabList { selected_index, .. }) => {
                unsafe { *out = *selected_index as u32 };
                0
            }
            _ => -1,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_set_tablist_selected_index(
    h: *mut StageHandle,
    node_id: u64,
    index: u32,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        if let Some(ControlState::TabList { selected_index, .. }) =
            scene.controls.get_mut(NodeId(node_id))
        {
            *selected_index = index as usize;
            0
        } else {
            -1
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_get_dropdown_open(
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
            Some(ControlState::Dropdown { open, .. }) => {
                unsafe { *out = if *open { 1 } else { 0 } };
                0
            }
            _ => -1,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_set_dropdown_open(h: *mut StageHandle, node_id: u64, open: u8) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        if let Some(ControlState::Dropdown { open: o, .. }) =
            scene.controls.get_mut(NodeId(node_id))
        {
            *o = open != 0;
            0
        } else {
            -1
        }
    })
}

/// 正在输入的文本无法解析为数值时返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_number_value(
    h: *const StageHandle,
    node_id: u64,
    out: *mut f32,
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
            Some(ControlState::NumberField { edit, .. }) => match edit.value.parse::<f32>() {
                Ok(v) => {
                    unsafe { *out = v };
                    0
                }
                Err(_) => -1,
            },
            _ => -1,
        }
    })
}

/// 按范围和步长调整数值，再写回数字输入框。
#[no_mangle]
pub extern "C" fn yio_stage_set_number_value(h: *mut StageHandle, node_id: u64, value: f32) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        let id = NodeId(node_id);
        let Some(state) = scene.controls.get_mut(id) else {
            return -1;
        };
        if yio_core::scene::control::set_number_value(state, value).is_none() {
            return -1;
        }
        0
    })
}

fn format_number(v: f32) -> String {
    if v.fract() == 0.0 && v.is_finite() {
        format!("{:.0}", v)
    } else {
        let s = format!("{:.6}", v);
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed.is_empty() {
            "0".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

/// 手动激活写入 1，自动激活写入 0。
#[no_mangle]
pub extern "C" fn yio_stage_get_tab_activation(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u8,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() || out.is_null() {
            return -1;
        }
        let sh = unsafe { &*h };
        match sh.stage.get_tab_activation(NodeId(node_id)) {
            Some(manual) => {
                unsafe { *out = u8::from(manual) };
                0
            }
            None => -1,
        }
    })
}

/// 手动模式由方向键移动焦点，Enter 或空格选中。
#[no_mangle]
pub extern "C" fn yio_stage_set_tab_activation(
    h: *mut StageHandle,
    node_id: u64,
    manual: bool,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        if sh.stage.set_tab_activation(NodeId(node_id), manual) {
            0
        } else {
            -1
        }
    })
}

/// 成功返回 0。没有选中项时写入 0 并返回 1，控件无效返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_tree_selected(
    h: *const StageHandle,
    node_id: u64,
    out: *mut u64,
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
            Some(ControlState::Tree { selected }) => {
                unsafe { *out = selected.map(|id| id.0).unwrap_or(0) };
                if selected.is_some() {
                    0
                } else {
                    1
                }
            }
            _ => -1,
        }
    })
}

/// 仅接受当前树中的条目。程序设置选中项时不派发选择事件。
#[no_mangle]
pub extern "C" fn yio_stage_set_tree_selected(
    h: *mut StageHandle,
    node_id: u64,
    item_id: u64,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        if !matches!(
            scene.controls.get(NodeId(node_id)),
            Some(ControlState::Tree { .. })
        ) {
            return -1;
        }
        let item = NodeId(item_id);
        let in_tree = yio_core::scene::control::tree_items_document_order(scene, NodeId(node_id))
            .contains(&item);
        if !in_tree {
            return -1;
        }
        if let Some(ControlState::Tree { selected }) = scene.controls.get_mut(NodeId(node_id)) {
            *selected = Some(item);
            0
        } else {
            -1
        }
    })
}

/// 仅分支条目有展开状态，叶节点返回 -1。
#[no_mangle]
pub extern "C" fn yio_stage_get_treeitem_expanded(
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
        let id = NodeId(node_id);
        match scene.controls.get(id) {
            Some(ControlState::TreeItem { expanded })
                if yio_core::scene::control::is_branch(scene, id) =>
            {
                unsafe { *out = *expanded as u8 };
                0
            }
            _ => -1,
        }
    })
}

/// 程序设置展开状态时不派发展开事件。
#[no_mangle]
pub extern "C" fn yio_stage_set_treeitem_expanded(
    h: *mut StageHandle,
    node_id: u64,
    expanded: u8,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        let id = NodeId(node_id);
        if !yio_core::scene::control::is_branch(scene, id) {
            return -1;
        }
        if let Some(ControlState::TreeItem { expanded: e }) = scene.controls.get_mut(id) {
            *e = expanded != 0;
            0
        } else {
            -1
        }
    })
}

/// 批量更新分支状态，不派发逐个条目的展开事件。
#[no_mangle]
pub extern "C" fn yio_stage_tree_set_all_expanded(
    h: *mut StageHandle,
    node_id: u64,
    expanded: u8,
) -> i32 {
    ffi_guard(-1, || {
        if h.is_null() {
            return -1;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return -1;
        };
        if !matches!(
            scene.controls.get(NodeId(node_id)),
            Some(ControlState::Tree { .. })
        ) {
            return -1;
        }
        for item in yio_core::scene::control::tree_items_document_order(scene, NodeId(node_id)) {
            if let Some(ControlState::TreeItem { expanded: e }) = scene.controls.get_mut(item) {
                *e = expanded != 0;
            }
        }
        0
    })
}
