use yio_core::scene::animation::{
    player_key_as_u64, player_key_from_u64, register_on_key, PlayerPlayState,
};
use yio_core::scene::NodeId;
use yio_core::style::resolved::BoxShadow;
use yio_core::tween::{ease_from_ffi, prop_value_size, TweenData, TweenProp, TweenSpec};

use crate::{ffi_guard, StageHandle};

/// repeat 是首次播放后的重复次数。yoyo 非零时，奇数次重复反向播放。
#[repr(C)]
pub struct YioTweenSpec {
    pub prop: u32,
    pub ease_kind: u32,
    pub ease_params: [f32; 4],
    pub duration: f32,
    pub delay: f32,
    pub tag: u32,
    pub repeat: u32,
    pub yoyo: u8,
}

const _: () = assert!(std::mem::size_of::<YioTweenSpec>() == 44);

/// start 和 end 各指向所选通道的完整分量。平移和缩放为 [x, y]，Transform 为 [tx, ty, sx, sy, 旋转弧度]。
/// 颜色为 [r, g, b, a]，宽高为 [数值, LenDomain 单位码]，两端单位须相同。透明度、旋转弧度和 flex-grow 各取一个数。阴影使用 yio_stage_tween_shadow。
#[no_mangle]
pub extern "C" fn yio_stage_tween_spec(
    h: *mut StageHandle,
    node_id: u64,
    spec: *const YioTweenSpec,
    start: *const f32,
    end: *const f32,
) {
    ffi_guard((), || {
        if h.is_null() || spec.is_null() || start.is_null() || end.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        let spec = unsafe { &*spec };
        let Some(prop) = TweenProp::try_from(spec.prop) else {
            return;
        };
        let Some(ease) = ease_from_ffi(spec.ease_kind, spec.ease_params) else {
            return;
        };
        let sz = prop_value_size(prop) as usize;
        if sz == 0 {
            return;
        }
        let st = unsafe { std::slice::from_raw_parts(start, sz) };
        let en = unsafe { std::slice::from_raw_parts(end, sz) };
        let mut s = [0.0f32; 8];
        let mut e = [0.0f32; 8];
        s[..sz].copy_from_slice(st);
        e[..sz].copy_from_slice(en);
        // 两端长度单位一致时才可插值。
        if matches!(prop, TweenProp::Width | TweenProp::Height) {
            let (a, b) = (s[1] as i32, e[1] as i32);
            if a != b || yio_core::scene::LenDomain::try_from_code(a as u32).is_none() {
                return;
            }
        }
        sh.stage.tween(
            NodeId(node_id),
            TweenSpec {
                prop,
                start: s,
                end: e,
                ease,
                delay: spec.delay,
                duration: spec.duration,
                tag: spec.tag,
                repeat: spec.repeat,
                yoyo: spec.yoyo != 0,
                data: None,
            },
        );
    })
}

/// 两端各需 1 至 12 层，任一端为 0 层时跳过本次补间。每层为 9 个浮点数，依次是偏移 x/y、扩展、模糊、RGBA 和内阴影标志。
#[no_mangle]
pub extern "C" fn yio_stage_tween_shadow(
    h: *mut StageHandle,
    node_id: u64,
    spec: *const YioTweenSpec,
    start: *const f32,
    start_layers: u32,
    end: *const f32,
    end_layers: u32,
) {
    ffi_guard((), || {
        if h.is_null() || spec.is_null() || start.is_null() || end.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        let spec = unsafe { &*spec };
        if TweenProp::try_from(spec.prop) != Some(TweenProp::BoxShadow) {
            return;
        }
        let Some(ease) = ease_from_ffi(spec.ease_kind, spec.ease_params) else {
            return;
        };
        const MAX_LAYERS: usize = 12;
        if start_layers as usize > MAX_LAYERS || end_layers as usize > MAX_LAYERS {
            return;
        }
        let unpack = |ptr: *const f32, n: u32| -> Option<Vec<BoxShadow>> {
            if n == 0 {
                return None;
            }
            let raw = unsafe { std::slice::from_raw_parts(ptr, n as usize * 9) };
            let (layers, _) = raw.as_chunks::<9>();
            Some(
                layers
                    .iter()
                    .map(|c| BoxShadow {
                        ox: c[0],
                        oy: c[1],
                        spread: c[2],
                        blur: c[3],
                        color: [c[4], c[5], c[6], c[7]],
                        inset: c[8] != 0.0,
                    })
                    .collect(),
            )
        };
        let (Some(start_list), Some(end_list)) =
            (unpack(start, start_layers), unpack(end, end_layers))
        else {
            return;
        };
        sh.stage.tween(
            NodeId(node_id),
            TweenSpec {
                prop: TweenProp::BoxShadow,
                start: [0.0; 8],
                end: [0.0; 8],
                ease,
                delay: spec.delay,
                duration: spec.duration,
                tag: spec.tag,
                repeat: spec.repeat,
                yoyo: spec.yoyo != 0,
                data: Some(Box::new(TweenData::BoxShadow {
                    start: start_list,
                    end: end_list,
                })),
            },
        );
    })
}

/// 停止该通道的补间并保留当前覆盖值。
#[no_mangle]
pub extern "C" fn yio_stage_kill_tween(h: *mut StageHandle, node_id: u64, prop: u32) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        if let Some(prop) = yio_core::tween::TweenProp::try_from(prop) {
            sh.stage.kill_tween(NodeId(node_id), prop);
        }
    })
}

/// 清除此节点的动画覆盖，恢复 CSS 值。
#[no_mangle]
pub extern "C" fn yio_stage_clear_anim(h: *mut StageHandle, node_id: u64) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        sh.stage.clear_anim(NodeId(node_id));
    })
}

/// 清除指定属性的动画覆盖，恢复 CSS 值。
#[no_mangle]
pub extern "C" fn yio_stage_clear_anim_prop(h: *mut StageHandle, node_id: u64, prop: u32) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        if let Some(prop) = yio_core::tween::TweenProp::try_from(prop) {
            sh.stage.clear_anim_prop(NodeId(node_id), prop);
        }
    })
}

/// 播放已注册的关键帧动画。返回本次播放的句柄，0 表示失败。
#[no_mangle]
pub extern "C" fn yio_stage_play_animation(
    h: *mut StageHandle,
    node: u64,
    name: *const u8,
    name_len: usize,
) -> u64 {
    ffi_guard(u64::MAX, || {
        const INVALID: u64 = 0;
        if h.is_null() {
            return INVALID;
        }
        let sh = unsafe { &mut *h };
        let name = if name.is_null() || name_len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, name_len) }) {
                Ok(s) => s,
                Err(_) => return INVALID,
            }
        };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return INVALID;
        };
        match yio_core::scene::animation::play_programmatic(scene, NodeId(node), name) {
            Some(k) => player_key_as_u64(k),
            None => INVALID,
        }
    })
}

/// duration_s 以秒计，非正值或 NaN 使用默认时长 1 秒。
#[no_mangle]
pub extern "C" fn yio_stage_play_animation_dur(
    h: *mut StageHandle,
    node: u64,
    name: *const u8,
    name_len: usize,
    duration_s: f32,
) -> u64 {
    ffi_guard(u64::MAX, || {
        const INVALID: u64 = 0;
        if h.is_null() {
            return INVALID;
        }
        let sh = unsafe { &mut *h };
        let name = if name.is_null() || name_len == 0 {
            ""
        } else {
            match std::str::from_utf8(unsafe { std::slice::from_raw_parts(name, name_len) }) {
                Ok(s) => s,
                Err(_) => return INVALID,
            }
        };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return INVALID;
        };
        match yio_core::scene::animation::play_programmatic_with_duration(
            scene,
            NodeId(node),
            name,
            duration_s,
        ) {
            Some(k) => player_key_as_u64(k),
            None => INVALID,
        }
    })
}

#[no_mangle]
pub extern "C" fn yio_stage_pause_animation(h: *mut StageHandle, key: u64) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return;
        };
        if let Some(p) = scene.players.get_mut(player_key_from_u64(key)) {
            if p.play_state == PlayerPlayState::Playing {
                p.play_state = PlayerPlayState::Paused;
            }
        }
    })
}

/// 仅恢复已暂停的播放。
#[no_mangle]
pub extern "C" fn yio_stage_resume_animation(h: *mut StageHandle, key: u64) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return;
        };
        if let Some(p) = scene.players.get_mut(player_key_from_u64(key)) {
            if p.play_state == PlayerPlayState::Paused {
                p.play_state = PlayerPlayState::Playing;
            }
        }
    })
}

/// 停止后句柄不可恢复。
#[no_mangle]
pub extern "C" fn yio_stage_stop_animation(h: *mut StageHandle, key: u64) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return;
        };
        if let Some(p) = scene.players.get_mut(player_key_from_u64(key)) {
            p.play_state = PlayerPlayState::Stopped;
        }
    })
}

/// 返回含延迟的时间轴秒数，失效句柄返回 0。
#[no_mangle]
pub extern "C" fn yio_stage_get_animation_time(h: *const StageHandle, key: u64) -> f32 {
    ffi_guard(f32::NAN, || {
        if h.is_null() {
            return 0.0;
        }
        let sh = unsafe { &*h };
        match &sh.stage.scene {
            Some(scene) => scene
                .players
                .get(player_key_from_u64(key))
                .map(|p| p.elapsed)
                .unwrap_or(0.0),
            None => 0.0,
        }
    })
}

/// 设置时间轴位置（秒），下一帧采样。
#[no_mangle]
pub extern "C" fn yio_stage_set_animation_time(h: *mut StageHandle, key: u64, time: f32) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return;
        };
        if let Some(p) = scene.players.get_mut(player_key_from_u64(key)) {
            p.seek(time);
        }
    })
}

/// 0 为播放中，1 为暂停，2 为完成，255 为已停止或句柄失效。
#[no_mangle]
pub extern "C" fn yio_stage_get_animation_state(h: *const StageHandle, key: u64) -> u8 {
    ffi_guard(u8::MAX, || {
        const INVALID: u8 = 255;
        if h.is_null() {
            return INVALID;
        }
        let sh = unsafe { &*h };
        match &sh.stage.scene {
            Some(scene) => match scene.players.get(player_key_from_u64(key)) {
                Some(p) => match p.play_state {
                    PlayerPlayState::Playing => 0,
                    PlayerPlayState::Paused => 1,
                    PlayerPlayState::Completed => 2,
                    PlayerPlayState::Stopped => INVALID,
                },
                None => INVALID,
            },
            None => INVALID,
        }
    })
}

/// 注册 0 至 1 的进度阈值。跨过阈值时向宿主发送关键帧事件。
#[no_mangle]
pub extern "C" fn yio_stage_animation_on_key(h: *mut StageHandle, key: u64, pct: f32) {
    ffi_guard((), || {
        if h.is_null() {
            return;
        }
        let sh = unsafe { &mut *h };
        let Some(scene) = sh.stage.scene.as_mut() else {
            return;
        };
        register_on_key(scene, player_key_from_u64(key), pct);
    })
}
