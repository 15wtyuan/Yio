use crate::frame::{CanvasFrame, canvas_transform, color};
use godot::classes::IRefCounted;
use godot::prelude::*;
use yio_runtime::Stage;
use yio_runtime::input::{KeyEvent, PointerEvent, PointerKind};
use yio_runtime::scene::node::{ControlState, NodeId, NodeKind, Scene, kind_to_html_tag};
use yio_runtime::{list, scroll::WheelEvent};

mod events;
mod text_input;

#[derive(GodotClass)]
#[class(base=RefCounted)]
struct YioRuntime {
    stage: Stage,
    frame: CanvasFrame,
    pointers: Vec<PointerEvent>,
    keys: Vec<KeyEvent>,
    text: Vec<u32>,
    wheels: Vec<WheelEvent>,
    package: String,
    page: NodeId,
    has_default_font: bool,
    clipboard: text_input::GodotClipboard,
}

#[godot_api]
impl IRefCounted for YioRuntime {
    fn init(_: Base<RefCounted>) -> Self {
        Self {
            stage: Stage::new((1.0, 1.0)).expect("initial stage size"),
            frame: CanvasFrame::default(),
            pointers: Vec::new(),
            keys: Vec::new(),
            text: Vec::new(),
            wheels: Vec::new(),
            package: String::new(),
            page: NodeId::INVALID,
            has_default_font: false,
            clipboard: Default::default(),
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
        #[opt(default = false)] page_defaults: bool,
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
                let template = template.to_string();
                let page = if page_defaults {
                    self.stage.instantiate_page(&package, &template)?
                } else {
                    self.stage.instantiate(&package, &template)?
                };
                if viewport_root {
                    self.stage.set_inline_override(
                        page,
                        "box-sizing:border-box;width:100%;height:100%;line-height:1",
                    )?;
                }
                self.stage.append_child(root, page)?;
                self.page = page;
                self.package = package;
                Ok(())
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
        let Some(scene) = &self.stage.scene else {
            return VarDictionary::new();
        };
        let Some(node) = scene.get(node_id) else {
            return VarDictionary::new();
        };
        let handle = node_id.0 as i64;
        let classes: PackedStringArray = node.classes.iter().map(GString::from).collect();
        vdict! {
            "id" => &id, "tag" => kind_to_html_tag(node.kind), "text" => self.read_text(handle),
            "rect" => self.node_rect(handle), "classes" => &classes,
            "font_size" => node.style.font_size, "color" => color(node.style.color),
            "background" => color(node.style.background_color.unwrap_or_default()),
            "padding" => node.style.taffy_style.padding.left.into_raw().value(),
        }
    }

    #[func]
    fn read_text(&self, handle: i64) -> String {
        let mut text = String::new();
        if let Some(scene) = &self.stage.scene {
            text_content(scene, NodeId(handle as u64), &mut text);
        }
        text
    }

    #[func]
    fn node_rect(&self, handle: i64) -> Rect2 {
        let id = NodeId(handle as u64);
        match (
            self.stage.get_node_layout_rect(id),
            self.stage.get_node_world_matrix(id),
        ) {
            (Some(bounds), Some(matrix)) => {
                canvas_transform(matrix) * Rect2::from_components(0.0, 0.0, bounds.w, bounds.h)
            }
            _ => Rect2::default(),
        }
    }

    #[func]
    fn has_node_class(&self, handle: i64, class: GString) -> bool {
        self.stage
            .has_class(NodeId(handle as u64), &class.to_string())
            .unwrap_or(false)
    }

    #[func]
    fn set_text(&mut self, id: GString, value: GString) -> bool {
        let Some(id) = self.stage.find_node_by_id(&id.to_string()) else {
            return false;
        };
        self.write_text(id.0 as i64, value)
    }

    #[func]
    fn write_text(&mut self, handle: i64, value: GString) -> bool {
        let id = NodeId(handle as u64);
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
        self.toggle_node_class(node.0 as i64, class, enabled)
    }

    #[func]
    fn toggle_node_class(&mut self, handle: i64, class: GString, enabled: bool) -> bool {
        let node = NodeId(handle as u64);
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
    fn page_handle(&self) -> i64 {
        self.page.0 as i64
    }

    #[func]
    fn focused_handle(&self) -> i64 {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| scene.focused_node)
            .map_or(-1, |id| id.0 as i64)
    }

    #[func]
    fn request_node_focus(&mut self, handle: i64) {
        if handle < 0 {
            self.stage.blur();
        } else {
            self.stage.request_focus(NodeId(handle as u64));
        }
    }

    #[func]
    fn has_modal(&self) -> bool {
        self.stage
            .scene
            .as_ref()
            .and_then(yio_runtime::scene::dialog::active)
            .is_some()
    }

    #[func]
    fn is_ui_at(&self, point: Vector2) -> bool {
        self.stage.scene.as_ref().is_some_and(|scene| {
            yio_runtime::input::PointerState::is_ui_at(scene, (point.x, point.y))
        })
    }

    #[func]
    fn find_descendant(&self, parent: i64, id: GString) -> i64 {
        self.stage
            .find_node_by_id_in_subtree(NodeId(parent as u64), &id.to_string())
            .map_or(-1, |node| node.0 as i64)
    }

    #[func]
    fn node_type(&self, handle: i64) -> GString {
        match self.stage.get_node_kind(NodeId(handle as u64)) {
            Some(NodeKind::Button) => "Button",
            Some(NodeKind::Image) => "Image",
            Some(NodeKind::NumberField) => "NumberField",
            Some(NodeKind::TextField) => "TextField",
            Some(NodeKind::TextArea) => "TextArea",
            Some(NodeKind::ListView) => "ListView",
            Some(NodeKind::ListItem) => "ListItem",
            Some(NodeKind::TextElement | NodeKind::TextNode) => "Text",
            Some(_) => "Element",
            None => "",
        }
        .into()
    }

    #[func]
    fn set_image(&mut self, handle: i64, src: GString) -> bool {
        self.stage
            .set_src(NodeId(handle as u64), &src.to_string())
            .is_ok()
    }

    #[func]
    fn set_image_texture(&mut self, handle: i64, texture: i64) -> bool {
        self.stage.scene.as_mut().is_some_and(|scene| {
            yio_runtime::scene::dynamic::set_image_texture(
                scene,
                NodeId(handle as u64),
                texture as u64,
            )
            .is_ok()
        })
    }

    #[func]
    fn image_layout_size(&self, handle: i64) -> Vector2 {
        let Some(scene) = &self.stage.scene else {
            return Vector2::ZERO;
        };
        let id = NodeId(handle as u64);
        let Some(node) = scene.get(id) else {
            return Vector2::ZERO;
        };
        // Inline images receive their box from line layout and have no standalone layout box.
        let mut parent = node.parent;
        while let Some(ancestor) = parent.and_then(|id| scene.get(id)) {
            if ancestor.rich_text_block
                && let Some(image) = scene
                    .text_layouts
                    .get(ancestor.id.index())
                    .and_then(Option::as_ref)
                    .and_then(|line| line.images.iter().find(|image| image.source == id))
            {
                return Vector2::new(image.w, image.h);
            }
            parent = ancestor.parent;
        }
        Vector2::new(node.layout_rect.w, node.layout_rect.h)
    }

    #[func]
    fn mount_template(&mut self, parent: i64, template: GString) -> i64 {
        let parent = NodeId(parent as u64);
        if self.stage.get_node_kind(parent).is_none() {
            return -1;
        }
        let Ok(node) = self.stage.instantiate(&self.package, &template.to_string()) else {
            return -1;
        };
        if self.stage.append_child(parent, node).is_err() {
            self.stage.remove_node(node);
            return -1;
        }
        node.0 as i64
    }

    #[func]
    fn remove_subtree(&mut self, handle: i64) {
        self.stage.remove_node(NodeId(handle as u64));
    }

    #[func]
    fn take_removed(&mut self) -> PackedInt64Array {
        self.stage
            .drain_removed_nodes()
            .into_iter()
            .map(|id| id.0 as i64)
            .collect()
    }

    #[func]
    fn set_clipboard(&mut self, display_server: Gd<Object>) {
        self.clipboard = text_input::GodotClipboard(Some(display_server));
    }

    #[func]
    fn editor_value(&self, handle: i64) -> GString {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| text_input::editor(scene, NodeId(handle as u64)))
            .map_or_else(GString::new, |edit| edit.value.as_str().into())
    }

    #[func]
    fn write_editor_value(&mut self, handle: i64, value: GString) -> bool {
        self.stage
            .set_control_text(NodeId(handle as u64), &value.to_string())
    }

    #[func]
    fn editor_selection(&self, handle: i64) -> Vector2i {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| text_input::editor(scene, NodeId(handle as u64)))
            .map_or(Vector2i::ZERO, |e| {
                Vector2i::new(e.anchor as i32, e.cursor as i32)
            })
    }

    #[func]
    fn write_selection(&mut self, handle: i64, selection: Vector2i) {
        let Some(
            ControlState::TextField(e)
            | ControlState::TextArea(e)
            | ControlState::NumberField { edit: e, .. },
        ) = self
            .stage
            .scene
            .as_mut()
            .and_then(|scene| scene.controls.get_mut(NodeId(handle as u64)))
        else {
            return;
        };
        e.anchor = e.value.ceil_char_boundary(selection.x.max(0) as usize);
        e.cursor = e.value.ceil_char_boundary(selection.y.max(0) as usize);
        e.composition = None;
        e.ideal_cursor_valid = false;
        e.cursor_visible = true;
        e.cursor_timer = 0.0;
    }

    #[func]
    fn replace_editor_selection(&mut self, handle: i64, text: GString) {
        self.stage
            .replace_selection(NodeId(handle as u64), &text.to_string());
    }

    #[func]
    fn finish_editor(
        &mut self,
        handle: i64,
        range: Vector2i,
        replacement: GString,
        submit: bool,
    ) -> bool {
        let text = replacement.to_string();
        let edit = (range != Vector2i::new(-1, -1)).then(|| {
            (
                range.x.max(0) as usize..range.y.max(0) as usize,
                text.as_str(),
            )
        });
        self.stage
            .finish_editor(NodeId(handle as u64), edit, submit)
    }

    #[func]
    fn editor_composition(&self, handle: i64) -> GString {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| text_input::editor(scene, NodeId(handle as u64)))
            .and_then(|e| e.composition.as_ref())
            .map_or_else(GString::new, |comp| comp.text.as_str().into())
    }

    #[func]
    fn focused_editor(&self) -> i64 {
        let Some(scene) = self.stage.scene.as_ref() else {
            return -1;
        };
        scene
            .focused_node
            .filter(|id| text_input::editor(scene, *id).is_some_and(|e| !e.readonly))
            .map_or(-1, |id| id.0 as i64)
    }

    #[func]
    fn write_composition(&mut self, handle: i64, text: GString, caret: i32) {
        let text = text.to_string();
        let offset = text
            .char_indices()
            .nth(caret.max(0) as usize)
            .map_or(text.len(), |(offset, _)| offset);
        self.stage
            .set_composition(NodeId(handle as u64), &text, offset);
    }

    #[func]
    fn editor_caret(&self, handle: i64) -> Rect2 {
        self.stage.cursor_rect(NodeId(handle as u64)).map_or_else(
            || self.node_rect(handle),
            |r| Rect2::from_components(r.x, r.y, r.w, r.h),
        )
    }

    #[func]
    fn write_ranged_composition(
        &mut self,
        handle: i64,
        text: GString,
        caret_byte: i32,
        range: Vector2i,
    ) {
        self.stage.set_composition_replacing(
            NodeId(handle as u64),
            &text.to_string(),
            caret_byte.max(0) as usize,
            Some(range.x.max(0) as usize..range.y.max(0) as usize),
        );
    }

    #[func]
    fn number_value(&self, handle: i64) -> f32 {
        match self
            .stage
            .scene
            .as_ref()
            .and_then(|s| s.controls.get(NodeId(handle as u64)))
        {
            Some(ControlState::NumberField { edit, .. }) => edit.value.parse().unwrap_or(f32::NAN),
            _ => f32::NAN,
        }
    }

    #[func]
    fn write_number(&mut self, handle: i64, value: f32) -> bool {
        self.stage
            .scene
            .as_mut()
            .and_then(|s| s.controls.get_mut(NodeId(handle as u64)))
            .and_then(|state| yio_runtime::scene::control::set_number_value(state, value))
            .is_some()
    }

    #[func]
    fn configure_list(&mut self, handle: i64, count: i32) -> bool {
        let list = NodeId(handle as u64);
        let Ok(count) = usize::try_from(count) else {
            return false;
        };
        if self
            .stage
            .scene
            .as_ref()
            .and_then(|s| s.lists.get(list))
            .is_none()
        {
            let ordinal = self.stage.next_list_ordinal;
            if list::enter_data_driven(&mut self.stage, list, ordinal).is_err() {
                return false;
            }
            self.stage.next_list_ordinal = ordinal.wrapping_add(1);
        }
        list::set_item_count(&mut self.stage, list, count);
        true
    }

    #[func]
    fn row_index(&self, handle: i64) -> i32 {
        self.stage
            .scene
            .as_ref()
            .and_then(|s| events::row_index(s, NodeId(handle as u64)))
            .unwrap_or(-1)
    }

    #[func]
    fn key_input(&mut self, code: u32, modifiers: u8, pressed: bool, unicode: u32) {
        if code != 0 {
            self.keys.push(KeyEvent {
                key_code: code,
                modifiers,
                is_down: pressed,
                pad: [0; 2],
            });
        }
        if pressed && (unicode >= 32 || (code == 0 && unicode == 10)) && modifiers & 2 == 0 {
            self.text.push(unicode);
        }
    }

    #[func]
    fn scroll_position(&self, handle: i64) -> Vector2 {
        let (x, y) = self
            .stage
            .get_scroll_pos(NodeId(handle as u64))
            .unwrap_or_default();
        Vector2::new(x, y)
    }

    #[func]
    fn page_index(&self, handle: i64) -> i32 {
        self.stage
            .get_page_index(NodeId(handle as u64))
            .unwrap_or(-1)
    }

    #[func]
    fn scroll_to_page(&mut self, handle: i64, index: i32, animated: bool) {
        self.stage
            .scroll_to_page(NodeId(handle as u64), index, animated);
    }

    #[func]
    fn configure_viewport(
        &mut self,
        design: Vector2,
        size: Vector2,
        safe: Rect2,
        mode: u32,
    ) -> VarDictionary {
        use yio_runtime::adapt::{AdaptMode, compute};
        let safe = (safe.position.x, safe.position.y, safe.size.x, safe.size.y);
        let layout = compute(
            (design.x, design.y),
            (size.x, size.y),
            safe,
            AdaptMode::from_u32(mode).unwrap_or(AdaptMode::Letterbox),
        );
        let _ = self.stage.set_safe_insets(layout.safe_insets(safe));
        let transform = Transform2D::from_cols(
            Vector2::new(layout.scale, 0.0),
            Vector2::new(0.0, layout.scale),
            Vector2::new(layout.offset_x, layout.offset_y),
        );
        vdict! { "root_size" => Vector2::new(layout.root_w,layout.root_h), "transform" => transform }
    }

    #[func]
    fn mouse_wheel(&mut self, position: Vector2, delta: Vector2) {
        self.wheels.push(WheelEvent {
            x: position.x,
            y: position.y,
            delta_x: delta.x,
            delta_y: delta.y,
        });
    }

    #[func]
    fn pointer_input(&mut self, position: Vector2, kind: u8, touch_id: i32, button: u8) {
        let kind = match kind {
            0 => PointerKind::Down,
            1 => PointerKind::Up,
            2 => PointerKind::Move,
            3 => PointerKind::Canceled,
            4 => PointerKind::Leave,
            _ => return,
        };
        self.pointers.push(PointerEvent {
            kind,
            button,
            pad: [0; 2],
            touch_id,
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
        self.stage.set_key_input(&self.keys);
        self.stage.set_text_input(&self.text);
        self.stage.set_wheel_input(&self.wheels);
        let hit_rows = if !self.keys.is_empty() || !self.pointers.is_empty() {
            events::active_rows(&self.stage)
        } else {
            Default::default()
        };
        self.keys.clear();
        self.text.clear();
        self.wheels.clear();
        self.pointers.clear();
        self.stage.advance_time(elapsed);
        let data = self.stage.tick_with_clipboard(&self.clipboard);
        if let Some(scene) = &mut self.stage.scene {
            for message in scene.warnings.drain(..) {
                godot_warn!("Yio: {message}");
            }
        }
        for message in self.stage.take_missing_glyph_reports() {
            godot_warn!("Yio: {message}");
        }
        let mut frame = self
            .frame
            .publish(data, &mut self.stage.host.borrow_mut().glyph_atlas);
        frame.set("events", &events::collect(&self.stage, &hit_rows));
        frame.set("binds", &events::take_binds(&mut self.stage));
        frame
    }
}
