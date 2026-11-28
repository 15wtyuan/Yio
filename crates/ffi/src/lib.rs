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

/// 各入口累计截获的 panic 次数，可供宿主监测。
#[no_mangle]
pub extern "C" fn yio_ffi_panic_count() -> u32 {
    FFI_PANIC_COUNT.load(Ordering::Relaxed)
}

/// 返回进程生命周期内有效的 NUL 结尾 ABI 版本字符串。
#[no_mangle]
pub extern "C" fn yio_version() -> *const u8 {
    ffi_guard(std::ptr::null(), || {
        static VERSION: std::sync::OnceLock<CString> = std::sync::OnceLock::new();
        VERSION
            .get_or_init(|| CString::new("v1e").unwrap())
            .as_ptr() as *const u8
    })
}

/// 返回 NUL 结尾的软件包版本，指针在进程生命周期内有效。
#[no_mangle]
pub extern "C" fn yio_release_version() -> *const u8 {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr()
}

/// 舞台持有各借用接口的输出缓冲区，调用方不得释放这些指针。
pub struct StageHandle {
    stage: Stage,
    events: std::cell::OnceCell<Vec<event_packet::EventPacket>>,
    legacy_events: std::cell::OnceCell<Vec<event_packet::LegacyEvent>>,
    frame_blob: Vec<u8>,
    dump_blob: CString,
    tree_blob: CString,
    warnings_blob: CString,
    removed_blob: Vec<u64>,
    style_err_blob: CString,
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
