mod frame;
mod runtime;

use godot::prelude::*;
use yio_core::{Document, Page, Rgba, Tag};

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

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct YioDocument {
    document: Option<Document>,
}

fn godot_color([r, g, b, a]: Rgba) -> Color {
    Color::from_rgba8(r, g, b, a)
}

#[godot_api]
impl YioDocument {
    #[func]
    fn runtime_version(&self) -> GString {
        env!("CARGO_PKG_VERSION").into()
    }

    #[func]
    fn open_package(&mut self, json: GString) -> GString {
        let result = serde_json::from_str::<Page>(&json.to_string())
            .map_err(|e| e.to_string())
            .and_then(Document::new);
        match result {
            Ok(document) => {
                self.document = Some(document);
                GString::new()
            }
            Err(error) => GString::from(&error),
        }
    }

    #[func]
    fn elements(&self) -> Array<VarDictionary> {
        let Some(document) = &self.document else {
            return Array::new();
        };
        document.elements().map(|(element, style)| {
            let tag = match element.tag { Tag::Div => "div", Tag::Span => "span", Tag::Button => "button" };
            let classes: PackedStringArray = element.classes.iter().map(GString::from).collect();
            vdict! {
                "tag" => tag, "id" => element.id.as_str(), "text" => element.text.as_str(),
                "classes" => &classes,
                "font_size" => i64::from(style.font_size), "padding" => style.padding,
                "color" => godot_color(style.color), "background" => godot_color(style.background),
            }
        }).collect()
    }

    #[func]
    fn boxes(&self, viewport: Vector2, measurements: PackedVector2Array) -> PackedVector4Array {
        let Some(document) = &self.document else {
            return PackedVector4Array::new();
        };
        let sizes: Vec<_> = measurements.as_slice().iter().map(|v| [v.x, v.y]).collect();
        match document.layout([viewport.x, viewport.y], &sizes) {
            Ok(boxes) => boxes
                .into_iter()
                .map(|b| Vector4::new(b.x, b.y, b.width, b.height))
                .collect(),
            Err(e) => {
                godot_error!("Yio layout: {e}");
                PackedVector4Array::new()
            }
        }
    }

    #[func]
    fn set_text(&mut self, id: GString, value: GString) -> bool {
        self.document
            .as_mut()
            .is_some_and(|d| d.set_text(&id.to_string(), &value.to_string()))
    }

    #[func]
    fn set_class(&mut self, id: GString, class: GString, enabled: bool) -> bool {
        let Some(document) = &mut self.document else {
            return false;
        };
        match document.set_class(&id.to_string(), &class.to_string(), enabled) {
            Ok(found) => found,
            Err(error) => {
                godot_error!("Yio class change: {error}");
                false
            }
        }
    }
}
