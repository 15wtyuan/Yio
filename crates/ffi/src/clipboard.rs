use std::sync::Mutex;
use yio_core::scene::control::Clipboard;

type Write = unsafe extern "C" fn(*const u8, usize) -> i32;
type Read = unsafe extern "C" fn(*mut *mut u8, *mut usize) -> i32;

#[derive(Copy, Clone, Default)]
struct Callbacks {
    write: Option<Write>,
    read: Option<Read>,
}

static CALLBACKS: Mutex<Callbacks> = Mutex::new(Callbacks {
    write: None,
    read: None,
});

pub(crate) fn register(write: Option<Write>, read: Option<Read>) {
    *CALLBACKS.lock().unwrap_or_else(|e| e.into_inner()) = Callbacks { write, read };
}

pub(crate) struct HostClipboard;

impl Clipboard for HostClipboard {
    fn read(&self) -> String {
        let callback = CALLBACKS.lock().unwrap_or_else(|e| e.into_inner()).read;
        let Some(read) = callback else {
            return String::new();
        };
        let mut data = std::ptr::null_mut();
        let mut len = 0;
        // Copy before another host call can recycle the buffer. Registration may reenter.
        let result = unsafe { read(&mut data, &mut len) };
        if result != 0 || data.is_null() || len == 0 || len > isize::MAX as usize {
            return String::new();
        }
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(data, len) }).into_owned()
    }

    fn write(&self, text: &str) {
        self.try_write(text);
    }

    fn try_write(&self, text: &str) -> bool {
        let callback = CALLBACKS.lock().unwrap_or_else(|e| e.into_inner()).write;
        // The host copies UTF-8 synchronously and reports zero on success.
        callback.is_some_and(|write| unsafe { write(text.as_ptr(), text.len()) == 0 })
    }
}
