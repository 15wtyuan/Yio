mod frame;
mod runtime;

use godot::prelude::*;
use std::ffi::c_char;

struct YioExtension;

// A live page can ask for an atlas long after load_page. The compiler only retires
// its on-disk generation after every reader has released this shared lock.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct YioPageLease {
    file: Option<std::fs::File>,
}

#[godot_api]
impl YioPageLease {
    #[func]
    fn acquire(&mut self, path: GString) -> bool {
        let Ok(file) = std::fs::File::open(path.to_string()) else {
            return false;
        };
        if file.try_lock_shared().is_err() {
            return false;
        }
        self.file = Some(file);
        true
    }
}

#[gdextension]
unsafe impl ExtensionLibrary for YioExtension {}

#[unsafe(no_mangle)]
pub extern "C" fn yio_release_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn yio_pkg_format_version() -> u32 {
    yio_runtime::asset::PKG_FORMAT_VERSION
}
