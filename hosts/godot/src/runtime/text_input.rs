use godot::prelude::*;
use yio_runtime::scene::control::Clipboard;
use yio_runtime::scene::node::{ControlState, EditState, NodeId, Scene};

pub(super) fn editor(scene: &Scene, id: NodeId) -> Option<&EditState> {
    match scene.controls.get(id)? {
        ControlState::TextField(edit)
        | ControlState::TextArea(edit)
        | ControlState::NumberField { edit, .. } => Some(edit),
        _ => None,
    }
}

// DisplayServer isn't generated in godot-rust's minimal class set.
#[derive(Default)]
pub(super) struct GodotClipboard(pub(super) Option<Gd<Object>>);

impl Clipboard for GodotClipboard {
    fn read(&self) -> String {
        self.0.clone().map_or_else(String::new, |mut server| {
            server
                .call("clipboard_get", &[])
                .to::<GString>()
                .to_string()
                .replace("\r\n", "\n")
        })
    }

    fn write(&self, text: &str) {
        if let Some(mut server) = self.0.clone() {
            server.call("clipboard_set", &[text.to_variant()]);
        }
    }

    fn try_write(&self, text: &str) -> bool {
        self.write(text);
        self.0.is_some() && self.read() == text
    }
}
