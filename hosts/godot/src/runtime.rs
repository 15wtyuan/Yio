use crate::frame::{CanvasFrame, canvas_transform, color};
use godot::classes::IRefCounted;
use godot::prelude::*;
use yio_runtime::Stage;
use yio_runtime::event::{Gesture, Signal};
use yio_runtime::input::{PointerEvent, PointerKind};
use yio_runtime::scene::node::{NodeId, NodeKind, Scene, kind_to_html_tag};

#[derive(GodotClass)]
#[class(base=RefCounted)]
struct YioRuntime {
    stage: Stage,
    frame: CanvasFrame,
    pointers: Vec<PointerEvent>,
    has_default_font: bool,
}

#[godot_api]
impl IRefCounted for YioRuntime {
    fn init(_: Base<RefCounted>) -> Self {
        Self {
            stage: Stage::new((1.0, 1.0)).expect("initial stage size"),
            frame: CanvasFrame::default(),
            pointers: Vec::new(),
            has_default_font: false,
        }
    }
}

fn text_content(scene: &Scene, id: NodeId, output: &mut String) {
    if let Some(text) = scene.text_contents.get(&id) {
        output.push_str(text);
    } else if let Some(node) = scene.get(id) {
        for &child in &node.children {
            text_content(scene, child, output);
        }
    }
}

#[godot_api]
impl YioRuntime {
    #[func]
    fn runtime_version(&self) -> GString {
        env!("CARGO_PKG_VERSION").into()
    }

    #[func]
    fn register_font(&mut self, family: GString, bytes: PackedByteArray, default: bool) -> GString {
        match self
            .stage
            .register_font(&family.to_string(), bytes.as_slice().to_vec(), default)
        {
            Ok(()) => {
                self.has_default_font |= default;
                GString::new()
            }
            Err(reason) => GString::from(&reason),
        }
    }

    #[func]
    fn set_fallbacks(&mut self, names: PackedStringArray) {
        self.stage.set_fallback_families(
            &names
                .as_slice()
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
        );
    }

    #[func]
    fn set_image_size(&mut self, path: GString, size: Vector2i) {
        if size.x > 0 && size.y > 0 {
            self.stage
                .set_image_sizes(&[(path.to_string(), size.x as u32, size.y as u32)]);
        }
    }

    #[func]
    fn open_package(
        &mut self,
        package: GString,
        template: GString,
        bytes: PackedByteArray,
        viewport_root: bool,
    ) -> GString {
        if !self.has_default_font {
            return "missing default font".into();
        }
        let package = package.to_string();
        let result = self
            .stage
            .load_package(&package, bytes.as_slice())
            .map_err(|e| e.to_string())
            .and_then(|()| {
                let root = self.stage.create_root("div", "")?;
                let page = self.stage.instantiate(&package, &template.to_string())?;
                if viewport_root {
                    self.stage.set_inline_override(
                        page,
                        "box-sizing:border-box;width:100%;height:100%;line-height:1",
                    )?;
                }
                self.stage.append_child(root, page)
            });
        result.err().as_deref().unwrap_or("").into()
    }

    #[func]
    fn page_text(&self) -> String {
        self.stage.scene.as_ref().map_or_else(String::new, |scene| {
            scene.text_contents.values().map(String::as_str).collect()
        })
    }

    #[func]
    fn element(&self, id: GString) -> VarDictionary {
        let Some(node_id) = self.stage.find_node_by_id(&id.to_string()) else {
            return VarDictionary::new();
        };
        let scene = self.stage.scene.as_ref().unwrap();
        let node = scene.get(node_id).unwrap();
        let bounds = node.layout_rect;
        let Some(matrix) = self.stage.get_node_world_matrix(node_id) else {
            return VarDictionary::new();
        };
        let rect = canvas_transform(matrix) * Rect2::from_components(0.0, 0.0, bounds.w, bounds.h);
        let classes: PackedStringArray = node.classes.iter().map(GString::from).collect();
        let mut text = String::new();
        text_content(scene, node_id, &mut text);
        vdict! {
            "id" => &id, "tag" => kind_to_html_tag(node.kind), "text" => text,
            "rect" => rect, "classes" => &classes,
            "font_size" => node.style.font_size, "color" => color(node.style.color),
            "background" => color(node.style.background_color.unwrap_or_default()),
            "padding" => node.style.taffy_style.padding.left.into_raw().value(),
        }
    }

    #[func]
    fn set_text(&mut self, id: GString, value: GString) -> bool {
        let Some(id) = self.stage.find_node_by_id(&id.to_string()) else {
            return false;
        };
        let text = match self.stage.get_node_kind(id) {
            Some(NodeKind::TextNode) => id,
            Some(NodeKind::TextElement | NodeKind::Button) => {
                let children = self.stage.get_children(id).unwrap_or_default();
                if let [only] = children.as_slice()
                    && self.stage.get_node_kind(*only) == Some(NodeKind::TextNode)
                {
                    *only
                } else {
                    let Ok(text) = self.stage.create_node("span", "") else {
                        return false;
                    };
                    for child in children {
                        self.stage.remove_node(child);
                    }
                    if self.stage.append_child(id, text).is_err() {
                        return false;
                    }
                    text
                }
            }
            _ => return false,
        };
        self.stage.set_text(text, &value.to_string()).is_ok()
    }

    #[func]
    fn set_class(&mut self, id: GString, class: GString, enabled: bool) -> bool {
        let Some(node) = self.stage.find_node_by_id(&id.to_string()) else {
            return false;
        };
        let class = class.to_string();
        if class.is_empty() || class.bytes().any(|b| b.is_ascii_whitespace()) {
            return false;
        }
        if enabled {
            self.stage.add_class(node, &class)
        } else {
            self.stage.remove_class(node, &class)
        }
        .is_ok()
    }

    #[func]
    fn mouse_motion(&mut self, position: Vector2) {
        self.queue_pointer(position, PointerKind::Move);
    }

    #[func]
    fn mouse_button(&mut self, position: Vector2, pressed: bool) {
        self.queue_pointer(
            position,
            if pressed {
                PointerKind::Down
            } else {
                PointerKind::Up
            },
        );
    }

    fn queue_pointer(&mut self, position: Vector2, kind: PointerKind) {
        self.pointers.push(PointerEvent {
            kind,
            button: 0,
            pad: [0; 2],
            touch_id: -1,
            x: position.x,
            y: position.y,
        });
    }

    #[func]
    fn advance(&mut self, viewport: Vector2, elapsed: f32) -> VarDictionary {
        if viewport.x > 0.0 && viewport.y > 0.0 {
            let _ = self.stage.set_root_size(viewport.x, viewport.y);
        }
        self.stage.set_input(&self.pointers);
        self.pointers.clear();
        self.stage.advance_time(elapsed);
        let data = self.stage.tick_and_render();
        if let Some(scene) = &mut self.stage.scene {
            for message in scene.warnings.drain(..) {
                godot_warn!("Yio: {message}");
            }
            scene.take_removed_nodes();
        }
        for message in self.stage.take_missing_glyph_reports() {
            godot_warn!("Yio: {message}");
        }
        let mut frame = self
            .frame
            .publish(data, &mut self.stage.host.borrow_mut().glyph_atlas);
        let mut clicks = PackedStringArray::new();
        if let Some(scene) = &self.stage.scene {
            for event in self.stage.last_events() {
                if !matches!(event.signal, Signal::Pointer(Gesture::Click, _)) {
                    continue;
                }
                // A label or image inside a button can be the actual hit target.
                let mut target = scene.get(event.target);
                while let Some(node) = target {
                    if node.kind == NodeKind::Button {
                        if let Some(id) = &node.id_attr {
                            clicks.push(&GString::from(id));
                        }
                        break;
                    }
                    target = node.parent.and_then(|id| scene.get(id));
                }
            }
        }
        frame.set("clicks", &clicks);
        frame
    }
}
