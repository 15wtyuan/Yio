//! 游戏宿主使用的 C ABI。绑定生成器的输入文件列于 build.rs。

#![allow(
    clippy::not_unsafe_ptr_arg_deref,
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::unnecessary_cast,
    clippy::needless_range_loop,
    clippy::field_reassign_with_default
)]

pub mod blob;

mod animation;
mod clipboard;
mod controls;
mod event_packet;
mod events;
mod frame;
mod host;
mod list;
mod node_getters;
mod node_setters;
mod resources;
mod scroll;
mod stage;
mod style_sheet;
mod text;

// 路径稳定：crate 内测试（use crate::*）与外部消费者经根路径取全部导出面。
pub use animation::*;
pub use controls::*;
pub use events::*;
pub use frame::*;
pub use host::*;
pub use list::*;
pub use node_getters::*;
pub use node_setters::*;
pub use resources::*;
pub use scroll::*;
pub use stage::*;
pub use style_sheet::*;
pub use text::*;

use std::ffi::CString;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU32, Ordering};
use yio_core::stage::Stage;

/// FFI panic 兜底计数：guard 捕获的 panic 累计（0 = 从未）。
static FFI_PANIC_COUNT: AtomicU32 = AtomicU32::new(0);

// 宿主需要可读的错误返回值，Rust 的 panic 不能跨过 C ABI。
fn ffi_guard<R>(fallback: R, f: impl FnOnce() -> R) -> R {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(_) => {
            FFI_PANIC_COUNT.fetch_add(1, Ordering::Relaxed);
            fallback
        }
    }
}

/// 读 FFI panic 兜底累计计数（后端每帧轮询，变化即有 Rust panic 被吞）。
#[no_mangle]
pub extern "C" fn yio_ffi_panic_count() -> u32 {
    FFI_PANIC_COUNT.load(Ordering::Relaxed)
}

/// 版本字符串（C null-terminated `b"v1e\0"`）。
///
/// 返回 `*const u8`（csbindgen 映射为 C# `byte*`）；CString::as_ptr 给的是
/// `*const c_char`（i8），这里 cast 对齐签名。OnceLock 缓存，避免每次分配+泄漏。
#[no_mangle]
pub extern "C" fn yio_version() -> *const u8 {
    ffi_guard(std::ptr::null(), || {
        static VERSION: std::sync::OnceLock<CString> = std::sync::OnceLock::new();
        VERSION
            .get_or_init(|| CString::new("v1e").unwrap())
            .as_ptr() as *const u8
    })
}

/// NUL-terminated version of the released native runtime.
#[no_mangle]
pub extern "C" fn yio_release_version() -> *const u8 {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr()
}

/// opaque 句柄：Stage + 缓存的最近一帧 blob（borrow_frame 返回它的指针，下帧 reset）。
pub struct StageHandle {
    stage: Stage,
    events: std::cell::OnceCell<Vec<event_packet::EventPacket>>,
    legacy_events: std::cell::OnceCell<Vec<event_packet::LegacyEvent>>,
    frame_blob: Vec<u8>,    // borrow_frame 返回 &this[..]；tick 时被覆盖。
    dump_blob: CString,     // dump_scene 缓存（Rust 拥有）
    tree_blob: CString,     // dump_tree 缓存（Rust 拥有）
    warnings_blob: CString, // take_warnings 缓存（Rust 拥有）
    /// drain_removed_nodes 最近一次快照（Rust 拥有；指针到下次 drain 失效）。
    removed_blob: Vec<u64>,
    /// StyleSheet.Add 最近一次解析失败的消息缓存（#11；Rust 拥有，last_error 返回其指针）。
    style_err_blob: CString,
    /// 同上：失败定位（1-based 行列，diag.location 拷贝；无失败 = 0/0）。
    style_err_line: u32,
    style_err_col: u32,
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod abi_tests;
#[cfg(test)]
mod frame_determinism_tests;
#[cfg(test)]
mod test_helpers;

#[cfg(test)]
#[path = "../../../tests/font_fixtures.rs"]
mod test_fonts;
