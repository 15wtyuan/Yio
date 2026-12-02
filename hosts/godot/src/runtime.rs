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
    fn replace_node_class(&mut self, handle: i64, old_class: GString, new_class: GString) -> bool {
        self.stage
            .replace_class(
                NodeId(handle as u64),
                &old_class.to_string(),
                &new_class.to_string(),
            )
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
    fn query_descendants(&self, parent: i64, selector: GString) -> PackedInt64Array {
        let Some(scene) = self.stage.scene.as_ref() else {
            return PackedInt64Array::new();
        };
        let selector = selector.to_string();
        let selector = selector.trim();
        let (tag, class) = selector
            .split_once('.')
            .map_or((selector, None), |(tag, class)| (tag, Some(class)));
        if tag.is_empty() && class.is_none_or(str::is_empty) {
            return PackedInt64Array::new();
        }
        let mut found = Vec::new();
        let mut stack = scene
            .get(NodeId(parent as u64))
            .map(|node| node.children.iter().rev().copied().collect::<Vec<_>>())
            .unwrap_or_default();
        while let Some(id) = stack.pop() {
            let Some(node) = scene.get(id) else {
                continue;
            };
            let tag_matches = tag.is_empty() || kind_to_html_tag(node.kind) == tag;
            let class_matches =
                class.is_none_or(|name| node.classes.iter().any(|value| value == name));
            if tag_matches && class_matches {
                found.push(id.0 as i64);
            }
            if !node
                .interaction
                .flags
                .contains(yio_runtime::scene::node::NodeFlags::LOOKUP_SCOPE)
            {
                stack.extend(node.children.iter().rev().copied());
            }
        }
        found.into_iter().collect()
    }

    #[func]
    fn node_type(&self, handle: i64) -> GString {
        match self.stage.get_node_kind(NodeId(handle as u64)) {
            Some(NodeKind::Button) => "Button",
            Some(NodeKind::Image) => "Image",
            Some(NodeKind::NumberField) => "NumberField",
            Some(NodeKind::TextField) => "TextField",
            Some(NodeKind::TextArea) => "TextArea",
            Some(NodeKind::Slider) => "Slider",
            Some(NodeKind::Toggle) => "Toggle",
            Some(NodeKind::RadioButton) => "RadioButton",
            Some(NodeKind::Dropdown) => "Dropdown",
            Some(NodeKind::OptionItem) => "OptionItem",
            Some(NodeKind::ProgressBar) => "ProgressBar",
            Some(NodeKind::TabList) => "TabList",
            Some(NodeKind::Tab) => "Tab",
            Some(NodeKind::Tree) => "Tree",
            Some(NodeKind::TreeItem) => "TreeItem",
            Some(NodeKind::Link) => "Link",
            Some(NodeKind::ListView) => "ListView",
            Some(NodeKind::ListItem) => "ListItem",
            Some(NodeKind::TextElement | NodeKind::TextNode) => "Text",
            Some(_) => "Element",
            None => "",
        }
        .into()
    }

    #[func]
    fn control_get(&self, handle: i64, property: GString) -> Variant {
        let id = NodeId(handle as u64);
        let Some(scene) = self.stage.scene.as_ref() else {
            return Variant::nil();
        };
        let property = property.to_string();
        if property == "disabled" {
            return self.stage.get_node_disabled(id).to_variant();
        }
        if property == "tag" {
            return scene
                .get(id)
                .and_then(|node| node.custom_tag.as_deref())
                .map_or_else(Variant::nil, |tag| GString::from(tag).to_variant());
        }
        let value = match (property.as_str(), scene.controls.get(id)) {
            (
                "value",
                Some(ControlState::Slider { value, .. } | ControlState::Progress { value, .. }),
            ) => *value,
            (
                "checked",
                Some(ControlState::Toggle { checked } | ControlState::Radio { checked, .. }),
            ) => return checked.to_variant(),
            (
                "min",
                Some(
                    ControlState::Slider { min, .. }
                    | ControlState::Progress { min, .. }
                    | ControlState::NumberField { min, .. },
                ),
            ) => *min,
            (
                "max",
                Some(
                    ControlState::Slider { max, .. }
                    | ControlState::Progress { max, .. }
                    | ControlState::NumberField { max, .. },
                ),
            ) => *max,
            (
                "step",
                Some(ControlState::Slider { step, .. } | ControlState::NumberField { step, .. }),
            ) => *step,
            ("indeterminate", Some(ControlState::Progress { indeterminate, .. })) => {
                return indeterminate.to_variant();
            }
            (
                "selected_index",
                Some(
                    ControlState::Dropdown { selected_index, .. }
                    | ControlState::TabList { selected_index, .. },
                ),
            ) => return (*selected_index as i64).to_variant(),
            ("open", Some(ControlState::Dropdown { open, .. })) => return open.to_variant(),
            ("name", Some(ControlState::Radio { name, .. })) => {
                return GString::from(name.as_str()).to_variant();
            }
            ("selected_value", Some(ControlState::Dropdown { .. })) => {
                return yio_runtime::scene::control::dropdown_selected_value(scene, id)
                    .unwrap_or_default()
                    .to_variant();
            }
            ("option_value", _) => {
                return yio_runtime::scene::control::option_value(scene, id)
                    .unwrap_or_default()
                    .to_variant();
            }
            ("option_index", _) => {
                return yio_runtime::scene::control::option_index(scene, id)
                    .map_or(-1_i64, |(_, index)| index as i64)
                    .to_variant();
            }
            ("selected", Some(ControlState::Tree { selected })) => {
                return selected.map_or(-1_i64, |item| item.0 as i64).to_variant();
            }
            ("selected", Some(ControlState::TreeItem { .. })) => {
                return yio_runtime::scene::control::tree_item_selected(scene, id)
                    .unwrap_or(false)
                    .to_variant();
            }
            ("selected", _) if scene.get(id).is_some_and(|node| node.kind == NodeKind::Tab) => {
                return yio_runtime::scene::control::tab_selected(scene, id)
                    .unwrap_or(false)
                    .to_variant();
            }
            ("selected", _) => {
                return yio_runtime::scene::control::option_selected(scene, id)
                    .unwrap_or(false)
                    .to_variant();
            }
            ("is_branch", Some(ControlState::TreeItem { .. })) => {
                return yio_runtime::scene::control::is_branch(scene, id).to_variant();
            }
            ("level", Some(ControlState::TreeItem { .. })) => {
                return yio_runtime::scene::control::tree_item_level(scene, id)
                    .unwrap_or(0)
                    .to_variant();
            }
            ("item_count", _) => {
                return scene
                    .lists
                    .get(id)
                    .map_or(0_i64, |list| list.item_count as i64)
                    .to_variant();
            }
            (
                "manual_activation",
                Some(ControlState::TabList {
                    manual_activation, ..
                }),
            ) => return manual_activation.to_variant(),
            ("expanded", Some(ControlState::TreeItem { expanded }))
                if yio_runtime::scene::control::is_branch(scene, id) =>
            {
                return expanded.to_variant();
            }
            (
                "readonly",
                Some(
                    ControlState::TextField(edit)
                    | ControlState::TextArea(edit)
                    | ControlState::NumberField { edit, .. },
                ),
            ) => return edit.readonly.to_variant(),
            (
                "placeholder",
                Some(
                    ControlState::TextField(edit)
                    | ControlState::TextArea(edit)
                    | ControlState::NumberField { edit, .. },
                ),
            ) => return GString::from(edit.placeholder.as_str()).to_variant(),
            (
                "max_length",
                Some(
                    ControlState::TextField(edit)
                    | ControlState::TextArea(edit)
                    | ControlState::NumberField { edit, .. },
                ),
            ) => return (edit.max_length.unwrap_or(0) as i64).to_variant(),
            _ => return Variant::nil(),
        };
        value.to_variant()
    }

    #[func]
    fn control_set(&mut self, handle: i64, property: GString, value: Variant) -> bool {
        let id = NodeId(handle as u64);
        let property = property.to_string();
        if property == "disabled" {
            self.stage.set_node_disabled(id, value.to::<bool>());
            return self.stage.get_node_kind(id).is_some();
        }
        if property == "selected" {
            let item = value.to::<i64>();
            let Some(scene) = self.stage.scene.as_mut() else {
                return false;
            };
            let mut parent = scene.get(id).and_then(|node| node.parent);
            while let Some(current) = parent {
                if scene
                    .get(current)
                    .is_some_and(|node| node.kind == NodeKind::Tree)
                {
                    if let Some(ControlState::Tree { selected }) = scene.controls.get_mut(current) {
                        *selected = (item >= 0).then_some(NodeId(item as u64));
                        return true;
                    }
                    return false;
                }
                parent = scene.get(current).and_then(|node| node.parent);
            }
            return false;
        }
        if property == "selected_index"
            && self
                .stage
                .scene
                .as_ref()
                .and_then(|scene| scene.get(id))
                .is_some_and(|node| node.kind == NodeKind::TabList)
        {
            return self
                .stage
                .scene
                .as_mut()
                .and_then(|scene| {
                    yio_runtime::scene::control::set_tab_selection(
                        scene,
                        id,
                        value.to::<i64>().max(0) as usize,
                    )
                })
                .is_some();
        }
        if property == "checked" {
            return self
                .stage
                .scene
                .as_mut()
                .and_then(|scene| {
                    yio_runtime::scene::control::set_checked(scene, id, value.to::<bool>())
                })
                .is_some();
        }
        if property == "expanded" {
            let Some(scene) = self.stage.scene.as_mut() else {
                return false;
            };
            if !yio_runtime::scene::control::is_branch(scene, id) {
                return false;
            }
        }
        let Some(scene) = self.stage.scene.as_mut() else {
            return false;
        };
        let Some(state) = scene.controls.get_mut(id) else {
            return false;
        };
        match (property.as_str(), state) {
            (
                "value",
                ControlState::Slider {
                    value: current,
                    min,
                    max,
                    step,
                    ..
                },
            ) => {
                let raw = value.to::<f32>();
                if !raw.is_finite() {
                    return false;
                }
                *current = yio_runtime::scene::control::bounded_number(raw, *min, *max, *step)
                    .unwrap_or(raw.clamp(*min, *max));
            }
            (
                "value",
                ControlState::Progress {
                    value: current,
                    min,
                    max,
                    ..
                },
            ) => *current = value.to::<f32>().clamp(*min, *max),
            ("value", state @ ControlState::NumberField { .. }) => {
                return yio_runtime::scene::control::set_number_value(state, value.to::<f32>())
                    .is_some();
            }
            (
                "min",
                ControlState::Slider { min, .. }
                | ControlState::Progress { min, .. }
                | ControlState::NumberField { min, .. },
            ) => *min = value.to::<f32>(),
            (
                "max",
                ControlState::Slider { max, .. }
                | ControlState::Progress { max, .. }
                | ControlState::NumberField { max, .. },
            ) => *max = value.to::<f32>(),
            (
                "step",
                ControlState::Slider { step, .. } | ControlState::NumberField { step, .. },
            ) => *step = value.to::<f32>().max(0.0),
            ("indeterminate", ControlState::Progress { indeterminate, .. }) => {
                *indeterminate = value.to::<bool>()
            }
            (
                "selected_index",
                ControlState::Dropdown {
                    selected_index,
                    value_lock,
                    ..
                },
            ) => {
                *selected_index = value.to::<i64>().max(0) as usize;
                *value_lock = true;
            }
            ("selected_index", ControlState::TabList { selected_index, .. }) => {
                *selected_index = value.to::<i64>().max(0) as usize
            }
            ("open", ControlState::Dropdown { open, .. }) => *open = value.to::<bool>(),
            (
                "manual_activation",
                ControlState::TabList {
                    manual_activation, ..
                },
            ) => *manual_activation = value.to::<bool>(),
            ("expanded", ControlState::TreeItem { expanded }) => *expanded = value.to::<bool>(),
            (
                "readonly",
                ControlState::TextField(edit)
                | ControlState::TextArea(edit)
                | ControlState::NumberField { edit, .. },
            ) => edit.readonly = value.to::<bool>(),
            (
                "placeholder",
                ControlState::TextField(edit)
                | ControlState::TextArea(edit)
                | ControlState::NumberField { edit, .. },
            ) => edit.placeholder = value.to::<GString>().to_string(),
            (
                "max_length",
                ControlState::TextField(edit)
                | ControlState::TextArea(edit)
                | ControlState::NumberField { edit, .. },
            ) => {
                let n = value.to::<i64>();
                edit.max_length = (n > 0).then_some(n as usize);
            }
            _ => return false,
        }
        true
    }

    #[func]
    fn node_focusable(&self, handle: i64) -> bool {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| scene.get(NodeId(handle as u64)))
            .is_some_and(|node| matches!(node.interaction.tabindex, Some(index) if index >= 0))
    }

    #[func]
    fn set_node_focusable(&mut self, handle: i64, enabled: bool) {
        self.stage
            .set_node_focusable(NodeId(handle as u64), enabled);
    }

    #[func]
    fn node_touchable(&self, handle: i64) -> bool {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| scene.get(NodeId(handle as u64)))
            .is_some_and(|node| node.interaction.touchable)
    }

    #[func]
    fn set_node_touchable(&mut self, handle: i64, enabled: bool) {
        self.stage
            .set_node_touchable(NodeId(handle as u64), enabled);
    }

    #[func]
    fn node_draggable(&self, handle: i64) -> bool {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| scene.get(NodeId(handle as u64)))
            .is_some_and(|node| node.interaction.draggable)
    }

    #[func]
    fn set_node_draggable(&mut self, handle: i64, enabled: bool) {
        self.stage
            .set_node_draggable(NodeId(handle as u64), enabled);
    }

    #[func]
    fn set_pointer_capture(&mut self, handle: i64, contact: i32) {
        self.stage.add_touch_monitor(contact, NodeId(handle as u64));
    }

    #[func]
    fn cancel_click(&mut self, contact: i32) {
        self.stage.cancel_click(contact);
    }

    #[func]
    fn link_href(&self, handle: i64) -> GString {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| scene.link_hrefs.get(&NodeId(handle as u64)))
            .map_or_else(GString::new, |href| href.as_str().into())
    }

    #[func]
    fn child_count(&self, handle: i64) -> i64 {
        self.stage
            .get_child_count(NodeId(handle as u64))
            .unwrap_or(0) as i64
    }

    #[func]
    fn child_at(&self, handle: i64, index: i64) -> i64 {
        let Ok(index) = usize::try_from(index) else {
            return -1;
        };
        self.stage
            .get_children(NodeId(handle as u64))
            .and_then(|children| children.get(index).copied())
            .map_or(-1, |child| child.0 as i64)
    }

    #[func]
    fn node_id(&self, handle: i64) -> GString {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| scene.get(NodeId(handle as u64)))
            .and_then(|node| node.id_attr.as_deref())
            .map_or_else(GString::new, GString::from)
    }

    #[func]
    fn parent_handle(&self, handle: i64) -> i64 {
        self.stage
            .scene
            .as_ref()
            .and_then(|scene| scene.get(NodeId(handle as u64)))
            .and_then(|node| node.parent)
            .map_or(-1, |parent| parent.0 as i64)
    }

    #[func]
    fn child_handles(&self, handle: i64) -> PackedInt64Array {
        self.stage
            .get_children(NodeId(handle as u64))
            .unwrap_or_default()
            .into_iter()
            .map(|child| child.0 as i64)
            .collect()
    }

    #[func]
    fn child_index(&self, parent: i64, child: i64) -> i64 {
        self.stage
            .get_children(NodeId(parent as u64))
            .and_then(|children| children.iter().position(|id| id.0 as i64 == child))
            .map_or(-1, |index| index as i64)
    }

    #[func]
    fn remove_from_parent(&mut self, handle: i64) -> bool {
        let child = NodeId(handle as u64);
        let parent = self
            .stage
            .scene
            .as_ref()
            .and_then(|scene| scene.get(child))
            .and_then(|node| node.parent);
        parent.is_some_and(|parent| self.stage.remove_child(parent, child).is_ok())
    }

    #[func]
    fn set_child_index(&mut self, parent: i64, child: i64, index: i64) -> bool {
        let parent = NodeId(parent as u64);
        let child = NodeId(child as u64);
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        let Some(children) = self.stage.get_children(parent) else {
            return false;
        };
        if index >= children.len() || !children.contains(&child) {
            return false;
        }
        let mut order = children;
        order.retain(|id| *id != child);
        order.insert(index, child);
        for at in (0..order.len()).rev() {
            let before = order.get(at + 1).copied().unwrap_or(NodeId::INVALID);
            if self.stage.insert_before(parent, order[at], before).is_err() {
                return false;
            }
        }
        true
    }

    #[func]
    fn attach_child(&mut self, parent: i64, child: i64, index: i64) -> bool {
        let parent = NodeId(parent as u64);
        let child = NodeId(child as u64);
        if self
            .stage
            .scene
            .as_ref()
            .and_then(|scene| scene.get(child))
            .is_none_or(|node| node.parent.is_some())
        {
            return false;
        }
        if index < 0 {
            return self.stage.append_child(parent, child).is_ok();
        }
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        let Some(children) = self.stage.get_children(parent) else {
            return false;
        };
        if index > children.len() {
            return false;
        }
        let before = children.get(index).copied().unwrap_or(NodeId::INVALID);
        self.stage.insert_before(parent, child, before).is_ok()
    }

    #[func]
    fn swap_children(&mut self, parent: i64, first: i64, second: i64) -> bool {
        let parent_id = NodeId(parent as u64);
        let first_id = NodeId(first as u64);
        let second_id = NodeId(second as u64);
        let Some(children) = self.stage.get_children(parent_id) else {
            return false;
        };
        let (Some(a), Some(b)) = (
            children.iter().position(|id| *id == first_id),
            children.iter().position(|id| *id == second_id),
        ) else {
            return false;
        };
        if a == b {
            return true;
        }
        let mut order = children;
        order.swap(a, b);
        for index in (0..order.len()).rev() {
            let before = order.get(index + 1).copied().unwrap_or(NodeId::INVALID);
            if self
                .stage
                .insert_before(parent_id, order[index], before)
                .is_err()
            {
                return false;
            }
        }
        true
    }

    #[func]
    fn list_notify_inserted(&mut self, handle: i64, at: i64, count: i64) -> bool {
        let (Ok(at), Ok(count)) = (usize::try_from(at), usize::try_from(count)) else {
            return false;
        };
        self.stage.scene.as_mut().is_some_and(|scene| {
            yio_runtime::list::notify_inserted(scene, NodeId(handle as u64), at, count).is_ok()
        })
    }

    #[func]
    fn list_notify_removed(&mut self, handle: i64, at: i64, count: i64) -> bool {
        let (Ok(at), Ok(count)) = (usize::try_from(at), usize::try_from(count)) else {
            return false;
        };
        self.stage.scene.as_mut().is_some_and(|scene| {
            yio_runtime::list::notify_removed(scene, NodeId(handle as u64), at, count).is_ok()
        })
    }

    #[func]
    fn list_notify_moved(&mut self, handle: i64, from: i64, to: i64) -> bool {
        let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) else {
            return false;
        };
        self.stage.scene.as_mut().is_some_and(|scene| {
            yio_runtime::list::notify_moved(scene, NodeId(handle as u64), from, to).is_ok()
        })
    }

    #[func]
    fn list_refresh_items(&mut self, handle: i64, start: i64, count: i64) -> bool {
        let (Ok(start), Ok(count)) = (usize::try_from(start), usize::try_from(count)) else {
            return false;
        };
        self.stage.scene.as_mut().is_some_and(|scene| {
            yio_runtime::list::refresh_items(scene, NodeId(handle as u64), start, count).is_ok()
        })
    }

    #[func]
    fn list_scroll_to_item(&mut self, handle: i64, index: i64, animated: bool) -> bool {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        yio_runtime::list::scroll_to_item(
            &mut self.stage,
            NodeId(handle as u64),
            index,
            u8::from(animated),
        )
        .is_ok()
    }

    #[func]
    fn animation_play(&mut self, handle: i64, name: GString, duration: f32) -> i64 {
        let Some(scene) = self.stage.scene.as_mut() else {
            return -1;
        };
        yio_runtime::scene::animation::play_programmatic_with_duration(
            scene,
            NodeId(handle as u64),
            &name.to_string(),
            duration,
        )
        .map_or(-1, |key| {
            yio_runtime::scene::animation::player_key_as_u64(key) as i64
        })
    }

    #[func]
    fn animation_get(&self, handle: i64, property: GString) -> Variant {
        let Some(scene) = self.stage.scene.as_ref() else {
            return Variant::nil();
        };
        let key = yio_runtime::scene::animation::player_key_from_u64(handle as u64);
        let Some(player) = scene.players.get(key) else {
            return Variant::nil();
        };
        match property.to_string().as_str() {
            "name" => player.spec.name.as_str().to_variant(),
            "time" => player.elapsed.to_variant(),
            "is_playing" => (player.play_state
                == yio_runtime::scene::animation::PlayerPlayState::Playing)
                .to_variant(),
            _ => Variant::nil(),
        }
    }

    #[func]
    fn animation_set_state(&mut self, handle: i64, state: GString) -> bool {
        let Some(scene) = self.stage.scene.as_mut() else {
            return false;
        };
        let key = yio_runtime::scene::animation::player_key_from_u64(handle as u64);
        let Some(player) = scene.players.get_mut(key) else {
            return false;
        };
        player.play_state = match state.to_string().as_str() {
            "playing" => yio_runtime::scene::animation::PlayerPlayState::Playing,
            "paused" => yio_runtime::scene::animation::PlayerPlayState::Paused,
            "stopped" => yio_runtime::scene::animation::PlayerPlayState::Stopped,
            _ => return false,
        };
        true
    }

    #[func]
    fn animation_set_time(&mut self, handle: i64, time: f32) -> bool {
        if !time.is_finite() {
            return false;
        }
        let Some(scene) = self.stage.scene.as_mut() else {
            return false;
        };
        let key = yio_runtime::scene::animation::player_key_from_u64(handle as u64);
        let Some(player) = scene.players.get_mut(key) else {
            return false;
        };
        player.seek(time);
        true
    }

    #[func]
    fn animation_on_key(&mut self, handle: i64, progress: f32) -> bool {
        let Some(scene) = self.stage.scene.as_mut() else {
            return false;
        };
        let key = yio_runtime::scene::animation::player_key_from_u64(handle as u64);
        if scene.players.get(key).is_none() {
            return false;
        }
        yio_runtime::scene::animation::register_on_key(scene, key, progress);
        true
    }

    #[func]
    fn set_tree_expanded(&mut self, handle: i64, expanded: bool) -> bool {
        let Some(scene) = self.stage.scene.as_mut() else {
            return false;
        };
        let tree = NodeId(handle as u64);
        if !matches!(scene.controls.get(tree), Some(ControlState::Tree { .. })) {
            return false;
        }
        for item in yio_runtime::scene::control::tree_items_document_order(scene, tree) {
            if let Some(ControlState::TreeItem { expanded: state }) = scene.controls.get_mut(item) {
                *state = expanded;
            }
        }
        true
    }

    #[func]
    fn select_tree_item(&mut self, handle: i64) -> bool {
        let item = NodeId(handle as u64);
        let Some(scene) = self.stage.scene.as_mut() else {
            return false;
        };
        let mut parent = scene.get(item).and_then(|node| node.parent);
        let mut tree = None;
        while let Some(current) = parent {
            if scene
                .get(current)
                .is_some_and(|node| node.kind == NodeKind::Tree)
            {
                tree = Some(current);
                break;
            }
            parent = scene.get(current).and_then(|node| node.parent);
        }
        let Some(tree) = tree else {
            return false;
        };
        if let Some(ControlState::Tree { selected }) = scene.controls.get_mut(tree) {
            *selected = Some(item);
            true
        } else {
            false
        }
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
        let Some(ControlState::TextField(e) | ControlState::TextArea(e)) = self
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
