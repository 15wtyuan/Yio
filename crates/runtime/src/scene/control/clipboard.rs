use super::text_buffer::{delete_selection, insert_text, selection};
use crate::scene::node::{EditState, NodeKind};

pub trait Clipboard {
    fn read(&self) -> String;
    fn write(&self, text: &str);
    fn try_write(&self, text: &str) -> bool {
        self.write(text);
        true
    }
}

pub struct NoClipboard;

impl Clipboard for NoClipboard {
    fn read(&self) -> String {
        String::new()
    }
    fn write(&self, _text: &str) {}
    fn try_write(&self, _text: &str) -> bool {
        false
    }
}

pub fn selected_text(edit: &EditState) -> &str {
    &edit.value[selection(edit)]
}

pub fn copy_selection<'a>(edit: &'a EditState, clipboard: &dyn Clipboard) -> &'a str {
    let text = selected_text(edit);
    if !text.is_empty() {
        clipboard.write(text);
    }
    text
}

pub fn cut_selection(edit: &mut EditState, clipboard: &dyn Clipboard) -> bool {
    let text = selected_text(edit);
    !text.is_empty() && clipboard.try_write(text) && delete_selection(edit)
}

pub fn paste(edit: &mut EditState, kind: NodeKind, clipboard: &dyn Clipboard) -> bool {
    !edit.readonly && insert_text(edit, kind, &clipboard.read())
}
