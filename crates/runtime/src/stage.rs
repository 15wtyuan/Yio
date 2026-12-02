mod frame;

use crate::event::UiEvent;
use crate::input::{PointerEvent, PointerState};
use frame::{FocusChange, FrameHistory, FrameInput};

use crate::scene::node::{NodeFlags, NodeId, NodeKind, Rect, Scene};
use crate::style::resolved::OverflowMode;

pub use crate::input::CursorIntent;

/// 留给 CSS 过渡的补间标签，宿主用它识别过渡完成事件。
const TRANSITION_TAG: u32 = 0xFFFF_FFFE;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextMetrics {
    pub width: f32,
    pub height: f32,
    /// 空文本为 0 行。
    pub line_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MeasureTextError {
    UnknownFamily(String),
    InvalidParams(String),
}

pub struct Stage {
    pub scene: Option<Scene>,
    pub host: std::rc::Rc<std::cell::RefCell<crate::host::ResourceHost>>,
    host_generation_seen: u64,
    pub root_size: (f32, f32),
    pub safe_insets: [f32; 4],
    pub pointer_state: PointerState,
    pub tweens: crate::tween::TweenManager,
    pub incremental_render: bool,
    pub next_list_ordinal: u32,
    input: FrameInput,
    last_events: Vec<UiEvent>,
    history: FrameHistory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadPkgError {
    TooOld { pkg: u32, min: u32 },
    TooNew { pkg: u32, max: u32 },
    Malformed(String),
}

impl std::fmt::Display for LoadPkgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadPkgError::TooOld { pkg, min } => {
                write!(f, "package formatVersion {pkg} too old (min {min})")
            }
            LoadPkgError::TooNew { pkg, max } => {
                write!(f, "package formatVersion {pkg} too new (max {max})")
            }
            LoadPkgError::Malformed(s) => write!(f, "{s}"),
        }
    }
}

// 更换同名字体时节点的 CSS 不变，但字形宽度和布局都可能变化。
fn invalidate_text_after_host_change(scene: &mut Scene) {
    scene.text_layouts.fill(None);
    scene.text_measure_cache.fill(None);
    scene.layout_cache.invalidate_measurements();
}

impl Stage {
    pub fn new(root_size: (f32, f32)) -> Result<Self, String> {
        Self::new_bound(
            std::rc::Rc::new(std::cell::RefCell::new(crate::host::ResourceHost::new())),
            root_size,
        )
    }

    /// 多个舞台可以共享同一宿主的资源。最后一个引用释放时才释放资源。
    pub fn new_bound(
        host: std::rc::Rc<std::cell::RefCell<crate::host::ResourceHost>>,
        root_size: (f32, f32),
    ) -> Result<Self, String> {
        let host_generation_seen = host.borrow().generation;
        Ok(Stage {
            scene: None,
            host,
            host_generation_seen,
            root_size,
            safe_insets: [0.0; 4],
            pointer_state: PointerState::new(),
            input: FrameInput::default(),
            last_events: Vec::new(),
            history: FrameHistory::default(),
            tweens: crate::tween::TweenManager::new(),
            incremental_render: true,
            next_list_ordinal: 0,
        })
    }

    /// 注册的字体对共享同一宿主的舞台可见。
    pub fn register_font(
        &mut self,
        family: &str,
        bytes: Vec<u8>,
        is_default: bool,
    ) -> Result<(), String> {
        self.host
            .borrow_mut()
            .register_font(family, bytes, is_default)
    }

    pub fn set_root_size(&mut self, w: f32, h: f32) -> Result<(), String> {
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return Err(format!("set_root_size: invalid size {w}x{h}"));
        }
        self.root_size = (w, h);
        Ok(())
    }

    /// 安全区内边距按上、右、下、左排列，单位为设计像素。
    pub fn set_safe_insets(&mut self, insets: [f32; 4]) -> Result<(), String> {
        if insets.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(format!("set_safe_insets: invalid insets {insets:?}"));
        }
        self.safe_insets = insets;
        Ok(())
    }

    /// 主字体缺字时按此顺序尝试已注册的字体。
    pub fn set_fallback_families(&mut self, families: &[String]) {
        let mut host = self.host.borrow_mut();
        host.bump_generation();
        host.fonts.set_fallback_families(families);
    }

    /// 取走自上次读取以来的缺字报告。同一字体和字符只报告一次。
    pub fn take_missing_glyph_reports(&mut self) -> Vec<String> {
        self.host.borrow_mut().fonts.take_missing_glyph_reports()
    }

    /// 以布局使用的字体度量估算纯文本尺寸。max_width 为正时按给定宽度断行。
    pub fn measure_text(
        &self,
        text: &str,
        family: &str,
        size_px: f32,
        max_width: f32,
    ) -> Result<TextMetrics, MeasureTextError> {
        if !self.host.borrow().fonts.contains_family(family) {
            return Err(MeasureTextError::UnknownFamily(format!(
                "measure_text: family `{family}` not registered (register_font it first; \
                 measure must use the same font that will render)"
            )));
        }
        if !size_px.is_finite() || size_px <= 0.0 {
            return Err(MeasureTextError::InvalidParams(format!(
                "measure_text: invalid font size {size_px}"
            )));
        }
        if !max_width.is_finite() {
            return Err(MeasureTextError::InvalidParams(format!(
                "measure_text: invalid max_width {max_width}"
            )));
        }
        let host = self.host.borrow();
        let stack = host.fonts.stack_for(Some(family));
        let layout = crate::text::layout::measure_text(
            text,
            size_px,
            0.0,
            0.0,
            crate::style::resolved::TextAlign::Left,
            crate::text::layout::WrapControl::default(),
            (max_width > 0.0).then_some(max_width),
            &stack,
            [0.0, 0.0, 0.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        Ok(TextMetrics {
            width: layout.text_width,
            height: layout.text_height,
            line_count: layout.lines.len() as u32,
        })
    }

    /// 注册包中的组件模板。同名加载会替换模板。宿主创建场景后即可实例化组件。
    /// 图片尺寸随宿主图集注册。
    pub fn load_package(&mut self, name: &str, bytes: &[u8]) -> Result<(), LoadPkgError> {
        crate::host::load_package_into(&mut self.host.borrow_mut(), name, bytes)
    }

    /// 返回最近一次版本不匹配的包所声明的格式版本。0 表示没有记录。
    pub fn last_pkg_load_version(&self) -> u32 {
        self.host.borrow().last_pkg_load_version
    }

    /// 移除包中的模板。已实例化的节点拥有独立状态，多个包共享舞台的字体和图片。
    pub fn unload_package(&mut self, name: &str) -> Result<(), String> {
        let mut host = self.host.borrow_mut();
        host.bump_generation();
        host.packages
            .remove(name)
            .map(|_| ())
            .ok_or_else(|| format!("package `{name}` is not loaded"))
    }

    pub fn image_size(&self, path: &str) -> Option<(u32, u32)> {
        self.host
            .borrow()
            .image_sizes
            .get(path)
            .copied()
            .filter(|(w, h)| *w != 0 && *h != 0)
    }

    /// 同路径的后一次登记会替换原尺寸。其他图片不受影响。
    pub fn set_image_sizes(&mut self, sizes: &[(String, u32, u32)]) {
        let mut host = self.host.borrow_mut();
        host.bump_generation();
        for (path, w, h) in sizes {
            host.image_sizes.insert(path.clone(), (*w, *h));
        }
    }

    /// 替换下一次 tick 要处理的指针事件。
    pub fn set_input(&mut self, events: &[PointerEvent]) {
        self.input.pointers.clear();
        self.input.pointers.extend_from_slice(events);
    }

    pub fn set_node_disabled(&mut self, node_id: NodeId, disabled: bool) {
        if let Some(scene) = self.scene.as_mut() {
            if let Some(n) = scene.get_mut(node_id) {
                n.interaction.flags.set(NodeFlags::DISABLED, disabled);
                scene
                    .roles
                    .set_attr(node_id, "disabled", disabled.then_some(""));
            }
        }
    }

    pub fn accepts_pointer_click(&self, node: NodeId) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|scene| crate::input::accepts_pointer(scene, node))
    }

    /// 只切换此节点是否参与命中，子节点可独立接收输入。
    pub fn set_node_touchable(&mut self, node_id: NodeId, touchable: bool) {
        if let Some(scene) = self.scene.as_mut() {
            if let Some(n) = scene.get_mut(node_id) {
                n.interaction.ignore_host_hit = !touchable;
                n.interaction.touchable = touchable && n.style.touchable;
            }
        }
    }

    /// 显式指定节点是否加入 Tab 导航顺序，覆盖控件类型的默认值。
    pub fn set_node_focusable(&mut self, node_id: NodeId, focusable: bool) {
        if let Some(scene) = self.scene.as_mut() {
            scene.reflect_tab_stop(node_id, focusable);
        }
    }

    pub fn set_node_draggable(&mut self, node_id: NodeId, draggable: bool) {
        if let Some(scene) = self.scene.as_mut() {
            if let Some(n) = scene.get_mut(node_id) {
                n.interaction.draggable = draggable;
                scene.roles.set_attr(
                    node_id,
                    "draggable",
                    Some(if draggable { "true" } else { "false" }),
                );
            }
        }
    }

    /// 手动激活时，方向键只移动标签焦点，提交键切换面板。
    pub fn set_tab_activation(&mut self, node_id: NodeId, manual: bool) -> bool {
        if let Some(scene) = self.scene.as_mut() {
            if let Some(crate::scene::node::ControlState::TabList {
                manual_activation, ..
            }) = scene.controls.get_mut(node_id)
            {
                *manual_activation = manual;
                return true;
            }
        }
        false
    }

    pub fn get_tab_activation(&self, node_id: NodeId) -> Option<bool> {
        self.scene
            .as_ref()
            .and_then(|s| match s.controls.get(node_id) {
                Some(crate::scene::node::ControlState::TabList {
                    manual_activation, ..
                }) => Some(*manual_activation),
                _ => None,
            })
    }

    pub fn find_node_by_id(&self, id: &str) -> Option<NodeId> {
        self.scene.as_ref().and_then(|s| s.find_by_id_attr(id))
    }

    /// 查找范围为根的后代，在嵌套组件或列表行的查找边界处停止。
    pub fn find_node_by_id_in_subtree(&self, root: NodeId, id: &str) -> Option<NodeId> {
        self.scene
            .as_ref()
            .and_then(|s| s.find_node_by_id_in_subtree(root, id))
    }

    /// 活跃指针命中非根 UI 节点时为真。
    pub fn is_pointer_on_ui(&self) -> bool {
        match &self.scene {
            None => false,
            Some(scene) => self.pointer_state.is_pointer_on_ui(scene),
        }
    }

    pub fn cursor_intent(&self) -> CursorIntent {
        match &self.scene {
            None => CursorIntent::Arrow,
            Some(scene) => self.pointer_state.cursor_intent(scene),
        }
    }

    pub fn add_touch_monitor(&mut self, touch_id: i32, node: NodeId) {
        self.pointer_state.add_touch_monitor(touch_id, node);
    }
    pub fn remove_touch_monitor(&mut self, node: NodeId) {
        self.pointer_state.remove_touch_monitor(node);
    }

    pub fn advance_time(&mut self, dt: f32) {
        if dt.is_finite() && dt >= 0.0 {
            self.pointer_state.time_s += dt;
            self.input.elapsed += dt;
        }
    }

    pub fn cancel_click(&mut self, touch_id: i32) {
        self.pointer_state.cancel_click(touch_id);
    }

    pub fn cancel_click_for_press(&mut self, touch_id: i32, press_id: u32) {
        self.pointer_state
            .cancel_click_for_press(touch_id, Some(press_id));
    }

    /// 替换下一次 tick 要处理的键盘事件。
    pub fn set_key_input(&mut self, keys: &[crate::input::KeyEvent]) {
        self.input.keys.clear();
        self.input.keys.extend_from_slice(keys);
    }

    /// 替换下一次 tick 的文本输入，元素为平台完成修饰键转换后的 Unicode 码点。
    pub fn set_text_input(&mut self, codepoints: &[u32]) {
        self.input.text.clear();
        self.input.text.extend_from_slice(codepoints);
    }

    pub fn set_control_text(&mut self, id: NodeId, value: &str) -> bool {
        use crate::scene::node::ControlState::{TextArea, TextField};
        let Some(TextField(edit) | TextArea(edit)) =
            self.scene.as_mut().and_then(|s| s.controls.get_mut(id))
        else {
            return false;
        };
        if edit.value != value {
            edit.value.clear();
            edit.value.push_str(value);
            edit.cursor_visible = true;
            edit.cursor_timer = 0.0;
            crate::scene::control::emit_edit_changed(
                &mut self.input.events,
                id,
                NodeKind::TextField,
                edit,
            );
        }
        edit.cursor = edit.value.len();
        edit.anchor = edit.cursor;
        edit.composition = None;
        true
    }

    pub fn set_composition(&mut self, node: NodeId, text: &str, preedit_byte: usize) {
        self.set_composition_replacing(node, text, preedit_byte, None);
    }

    /// An IME can reconvert a committed word while its insertion caret stays collapsed.
    pub fn set_composition_replacing(
        &mut self,
        node: NodeId,
        text: &str,
        preedit_byte: usize,
        replacement: Option<std::ops::Range<usize>>,
    ) {
        if let Some((_, edit)) = self
            .scene
            .as_mut()
            .and_then(|s| s.controls.get_mut(node))
            .and_then(crate::scene::node::ControlState::editor_mut)
        {
            crate::scene::control::set_composition(edit, text, edit.cursor);
            if let Some(preedit) = &mut edit.composition {
                preedit.caret = text.floor_char_boundary(preedit_byte);
                if let Some(range) = replacement {
                    let start = edit.value.floor_char_boundary(range.start);
                    preedit.replace = start..edit.value.floor_char_boundary(range.end).max(start);
                }
            }
        }
    }

    /// Finish an editing session on its original field even if focus has already moved.
    pub fn finish_editor(
        &mut self,
        node: NodeId,
        replacement: Option<(std::ops::Range<usize>, &str)>,
        submit: bool,
    ) -> bool {
        use crate::scene::node::ControlState;
        let Some(scene) = &mut self.scene else {
            return false;
        };
        if crate::input::activation_disabled(scene, node) {
            return false;
        }
        let Some((kind, edit)) = scene
            .controls
            .get_mut(node)
            .and_then(ControlState::editor_mut)
        else {
            return false;
        };
        if edit.readonly || (submit && kind == NodeKind::TextArea) {
            return false;
        }
        edit.composition = None;
        let change = replacement.and_then(|(range, text)| {
            edit.anchor = edit.value.ceil_char_boundary(range.start);
            edit.cursor = edit.value.ceil_char_boundary(range.end);
            crate::scene::control::replace_editor_selection(node, edit, kind, text)
        });
        let submitted = submit.then(|| {
            let value = change
                .as_ref()
                .and_then(|event| event.text_value.clone())
                .unwrap_or_else(|| edit.value.as_str().into());
            UiEvent::submitted(node, value)
        });
        self.input.events.extend(change);
        self.input.events.extend(submitted);
        true
    }

    /// Replace the focused editor's selection in one native input transaction.
    pub fn replace_selection(&mut self, node: NodeId, text: &str) {
        use crate::scene::node::ControlState;
        let Some(scene) = &mut self.scene else { return };
        if scene.focused_node != Some(node) || crate::input::activation_disabled(scene, node) {
            return;
        }
        let Some((kind, edit)) = scene
            .controls
            .get_mut(node)
            .and_then(ControlState::editor_mut)
        else {
            return;
        };
        self.input
            .events
            .extend(crate::scene::control::replace_editor_selection(
                node, edit, kind, text,
            ));
    }

    pub fn commit_composition(&mut self, node: NodeId) -> bool {
        let Some((kind, edit)) = self
            .scene
            .as_mut()
            .and_then(|s| s.controls.get_mut(node))
            .and_then(crate::scene::node::ControlState::editor_mut)
        else {
            return false;
        };
        let changed = crate::scene::control::commit_composition(edit, kind);
        if changed {
            crate::scene::control::emit_edit_changed(&mut self.input.events, node, kind, edit);
        }
        changed
    }

    /// 追加滚轮事件。同一帧内的多次调用都会保留。
    pub fn set_wheel_input(&mut self, events: &[crate::scroll::WheelEvent]) {
        self.input.wheels.extend_from_slice(events);
    }

    pub fn set_scroll_pos(&mut self, node: NodeId, x: f32, y: f32, animated: bool) {
        if let Some(scene) = self.scene.as_mut() {
            if scene.get(node).is_some() {
                if let Some(s) = scene.scroll.get_mut(node) {
                    s.set_pos((x, y), animated);
                }
            }
        }
    }

    /// 返回最近的吸附页，没有吸附点时为 -1。
    pub fn get_page_index(&self, node: NodeId) -> Option<i32> {
        Some(self.scene.as_ref()?.scroll.get(node)?.page_index())
    }

    pub fn scroll_to_page(&mut self, node: NodeId, index: i32, animated: bool) {
        if let Some(scene) = self.scene.as_mut() {
            if scene.get(node).is_some() {
                if let Some(s) = scene.scroll.get_mut(node) {
                    s.scroll_to_page(index, animated);
                }
            }
        }
    }

    /// 显式提供内容尺寸后，布局仍会更新视口和可滚范围。
    pub fn set_content_size(&mut self, node: NodeId, w: f32, h: f32) {
        if let Some(scene) = self.scene.as_mut() {
            let n = scene.get(node);
            let is_scroll = n
                .map(|n| {
                    n.style.overflow_x != OverflowMode::Visible
                        || n.style.overflow_y != OverflowMode::Visible
                })
                .unwrap_or(false);
            if !is_scroll {
                return;
            }
            let st = scene.scroll.ensure(node);
            st.content_size = (w, h);
            st.content_size_overridden = true;
            st.viewport_size = (0.0, 0.0);
            st.overlap = (0.0, 0.0);
        }
    }

    pub fn clear_content_size_override(&mut self, node: NodeId) {
        if let Some(scene) = self.scene.as_mut() {
            if let Some(st) = scene.scroll.get_mut(node) {
                st.content_size_overridden = false;
            }
        }
    }

    pub fn get_scroll_pos(&self, node: NodeId) -> Option<(f32, f32)> {
        self.scene.as_ref()?.scroll.get(node).map(|s| s.scroll_pos)
    }

    pub fn get_node_layout_rect(&self, node: NodeId) -> Option<Rect> {
        self.scene.as_ref()?.get(node).map(|n| n.layout_rect)
    }

    pub fn get_node_kind(&self, node: NodeId) -> Option<crate::scene::node::NodeKind> {
        self.scene.as_ref()?.get(node).map(|n| n.kind)
    }

    pub fn get_node_computed_style(
        &self,
        node: NodeId,
    ) -> Option<crate::style::computed::ComputedNodeStyle> {
        self.scene
            .as_ref()?
            .get(node)
            .map(|n| crate::style::computed::ComputedNodeStyle::from_resolved(&n.style))
    }

    /// 返回最近一次计算的世界矩阵。句柄被回收后无法读取其旧槽位。
    pub fn get_node_world_matrix(&self, node: NodeId) -> Option<crate::transform::Affine2> {
        let scene = self.scene.as_ref()?;
        scene.get(node)?;
        scene.world_transforms.get(node.index()).copied()
    }

    /// 返回输入法候选窗使用的世界坐标矩形。掩码和预编辑状态使用实际显示文本定位。
    pub fn cursor_rect(&self, node: NodeId) -> Option<crate::scene::node::Rect> {
        use crate::scene::control::{caret_rect, display_value_masked};
        use crate::scene::node::ControlState;
        let scene = self.scene.as_ref()?;
        let n = scene.get(node)?;
        let e = match scene.controls.get(node)? {
            ControlState::TextField(e)
            | ControlState::TextArea(e)
            | ControlState::NumberField { edit: e, .. } => e,
            _ => return None,
        };
        let layout = scene.text_layouts.get(node.index())?.as_ref()?;
        let mask = n.style.text_security.map(crate::scene::control::mask_char);
        let (display, comp_range) = display_value_masked(e, mask);
        let caret = caret_rect(e, layout, &display, comp_range, n)?;
        let wm = scene
            .world_transforms
            .get(node.index())
            .copied()
            .unwrap_or(crate::transform::IDENTITY);
        let (center_x, center_y) =
            crate::transform::apply_point(&wm, caret.x + caret.w * 0.5, caret.y + caret.h * 0.5);
        let width = (wm[0] * caret.w).abs() + (wm[2] * caret.h).abs();
        let height = (wm[1] * caret.w).abs() + (wm[3] * caret.h).abs();
        Some(Rect {
            x: center_x - width * 0.5,
            y: center_y - height * 0.5,
            w: width,
            h: height,
        })
    }

    /// 返回合批前的绘制顺序，即使节点本身没有独立绘制行也可以读取。
    pub fn get_node_sort_key(&self, node: NodeId) -> Option<u32> {
        let scene = self.scene.as_ref()?;
        scene.get(node)?;
        scene.node_sort_keys.get(node.index()).copied()
    }

    pub fn get_node_visible(&self, node: NodeId) -> bool {
        let scene = match self.scene.as_ref() {
            Some(s) => s,
            None => return false,
        };
        match scene.get(node) {
            None => false,
            Some(n) => !matches!(n.style.taffy_style.display, taffy::Display::None),
        }
    }

    pub fn get_node_disabled(&self, node: NodeId) -> bool {
        let scene = match self.scene.as_ref() {
            Some(s) => s,
            None => return false,
        };
        match scene.get(node) {
            None => false,
            Some(n) => n.interaction.flags.contains(NodeFlags::DISABLED),
        }
    }

    /// 返回实际写入 out 的页数，等于缓冲区容量时可能还有更多页。
    pub fn font_atlas_dirty_pages(&self, out: &mut [u32]) -> usize {
        let host = self.host.borrow();
        let dirty = host.glyph_atlas.dirty_pages();
        let n = dirty.len().min(out.len());
        out[..n].copy_from_slice(&dirty[..n]);
        n
    }

    /// 返回 R8 像素所需的字节数。缓冲区过小时不写数据，不存在的页返回 0。
    pub fn font_atlas_page(
        &self,
        page: u32,
        out_w: &mut u32,
        out_h: &mut u32,
        out: &mut [u8],
    ) -> usize {
        let host = self.host.borrow();
        let (bytes, w, h) = host.glyph_atlas.page_bytes(page);
        let needed = (w * h) as usize;
        if out.len() < needed {
            return needed;
        }
        out[..needed].copy_from_slice(bytes);
        *out_w = w;
        *out_h = h;
        needed
    }

    /// 宿主成功上传全部脏页后再清除标记。
    pub fn font_atlas_clear_dirty(&mut self) {
        self.host.borrow_mut().glyph_atlas.clear_dirty();
    }

    /// 下一帧聚焦指定节点。可聚焦不在 Tab 序列中的节点，禁用节点除外。
    pub fn request_focus(&mut self, node_id: NodeId) {
        if let Some(scene) = self.scene.as_ref() {
            match scene.get(node_id) {
                None => return,
                Some(n) if n.interaction.flags.contains(NodeFlags::DISABLED) => return,
                _ => {}
            }
        } else {
            return;
        }
        self.input.focus = FocusChange::To(node_id);
    }

    pub fn blur(&mut self) {
        self.input.focus = FocusChange::Blur;
    }

    pub fn tween(&mut self, node: NodeId, spec: crate::tween::TweenSpec) {
        self.tweens.tween(node, spec);
    }

    pub fn tween_builder(
        &mut self,
        node: NodeId,
        prop: crate::tween::TweenProp,
    ) -> TweenBuilder<'_> {
        TweenBuilder {
            stage: self,
            node,
            spec: crate::tween::TweenSpec::new(prop, [0.0; 8], [0.0; 8]),
        }
    }

    /// 停止该属性的补间，保留末次写入的值。
    pub fn kill_tween(&mut self, node: NodeId, prop: crate::tween::TweenProp) {
        self.tweens.kill(node, prop);
    }

    /// 撤销节点的动画覆盖，使样式表的值重新生效。
    pub fn clear_anim(&mut self, node: NodeId) {
        if let Some(scene) = self.scene.as_mut() {
            scene.anim.clear_node(node);
        }
    }

    pub fn clear_anim_prop(&mut self, node: NodeId, prop: crate::tween::TweenProp) {
        if let Some(scene) = self.scene.as_mut() {
            scene.anim.clear_prop(node, prop);
        }
    }

    /// 递归释放节点及其子树，旧句柄随即失效。
    pub fn remove_node(&mut self, node: NodeId) {
        if let Some(scene) = self.scene.as_mut() {
            crate::scene::dynamic::remove_node(scene, &mut self.tweens, node);
        }
    }

    /// 取走尚未送达宿主的节点释放通知。
    pub fn drain_removed_nodes(&mut self) -> Vec<NodeId> {
        self.scene
            .as_mut()
            .map_or_else(Vec::new, |s| s.take_removed_nodes())
    }

    pub(crate) fn ensure_scene(&mut self) {
        if self.scene.is_none() {
            self.scene = Some(crate::scene::node::Scene::default());
            self.history = FrameHistory::default();
        }
    }

    pub fn create_root(&mut self, kind: &str, css: &str) -> Result<NodeId, String> {
        self.ensure_scene();
        let scene = self.scene.as_mut().unwrap();
        crate::scene::dynamic::create_root(scene, kind, css)
    }

    pub fn create_node(&mut self, kind: &str, css: &str) -> Result<NodeId, String> {
        self.ensure_scene();
        let scene = self.scene.as_mut().unwrap();
        crate::scene::dynamic::create_node(scene, kind, css)
    }

    pub fn append_child(&mut self, parent: NodeId, child: NodeId) -> Result<(), String> {
        crate::scene::dynamic::append_child(self.scene.as_mut().ok_or("no scene")?, parent, child)
    }

    /// ref_id 为 INVALID 时追加到末尾。
    pub fn insert_before(
        &mut self,
        parent: NodeId,
        child: NodeId,
        ref_id: NodeId,
    ) -> Result<(), String> {
        crate::scene::dynamic::insert_before(
            self.scene.as_mut().ok_or("no scene")?,
            parent,
            child,
            ref_id,
        )
    }

    /// 解除父子关系，保留节点及其子树。
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> Result<(), String> {
        crate::scene::dynamic::remove_child(self.scene.as_mut().ok_or("no scene")?, parent, child)
    }

    pub fn set_child_index(
        &mut self,
        parent: NodeId,
        child: NodeId,
        index: usize,
    ) -> Result<(), String> {
        crate::scene::tree::set_child_index(
            self.scene.as_mut().ok_or("no scene")?,
            parent,
            child,
            index,
        )
    }

    pub fn swap_children(
        &mut self,
        parent: NodeId,
        first: NodeId,
        second: NodeId,
    ) -> Result<(), String> {
        crate::scene::tree::swap_children(
            self.scene.as_mut().ok_or("no scene")?,
            parent,
            first,
            second,
        )
    }

    pub fn set_text(&mut self, node: NodeId, text: &str) -> Result<(), String> {
        crate::scene::dynamic::set_text(self.scene.as_mut().ok_or("no scene")?, node, text)
    }

    pub fn restart_animations(&mut self, node: NodeId) -> Result<(), String> {
        let scene = self.scene.as_mut().ok_or("no scene")?;
        if !scene.nodes.contains_key(node.to_key()) {
            return Err("node not live".into());
        }
        crate::scene::animation::restart_animations(scene, node);
        Ok(())
    }

    pub fn set_src(&mut self, node: NodeId, src: &str) -> Result<(), String> {
        crate::scene::dynamic::set_src(self.scene.as_mut().ok_or("no scene")?, node, src)
    }

    /// 控制节点绘制行的可见性，布局和输入仍按原树处理。
    pub fn set_node_render_hidden(&mut self, node: NodeId, hidden: bool) -> Result<(), String> {
        crate::scene::dynamic::set_node_render_hidden(
            self.scene.as_mut().ok_or("no scene")?,
            node,
            hidden,
        )
    }

    /// Pin the local origin after layout, preserving the composed scale, rotation and child transforms.
    pub fn set_projected_origin(
        &mut self,
        node: NodeId,
        point: Option<[f32; 2]>,
    ) -> Result<(), String> {
        let scene = self.scene.as_mut().ok_or("no scene")?;
        if scene.get(node).is_none() {
            return Err("node not live".into());
        }
        if let Some(point) = point {
            scene.projected_origins.insert(node, point);
        } else {
            scene.projected_origins.remove(&node);
        }
        Ok(())
    }

    /// 将子树的绘制行交给宿主的空间挂载槽，槽位 0 表示回到屏幕空间。
    /// 挂载限制在登记前校验，错误时保留先前的挂载。
    pub fn set_node_mount(&mut self, node: NodeId, slot: u32) -> Result<(), String> {
        let scene = self.scene.as_mut().ok_or("no scene")?;
        if scene.get(node).is_none() {
            return Err("node not live".into());
        }
        if slot != 0 {
            let mut bad: Option<String> = None;
            let mut stack = vec![node];
            while let (Some(cur), None) = (stack.pop(), &bad) {
                let n = scene.get(cur).expect("walk live");
                if matches!(
                    n.kind,
                    crate::scene::node::NodeKind::Dropdown
                        | crate::scene::node::NodeKind::OptionItem
                ) {
                    bad = Some("dropdown/option inside mount".into());
                    break;
                }
                if n.style.overflow_x != crate::style::resolved::OverflowMode::Visible
                    || n.style.overflow_y != crate::style::resolved::OverflowMode::Visible
                {
                    bad = Some("overflow (clip/scroll) inside mount".into());
                    break;
                }
                stack.extend(n.children.iter().copied());
            }
            if let Some(reason) = bad {
                return Err(format!("mount rejected (v1): {reason}"));
            }
        }
        if slot == 0 {
            scene.mounts.remove(&node);
        } else {
            scene.mounts.insert(node, slot);
        }
        Ok(())
    }

    pub fn set_inline_override(&mut self, node: NodeId, css: &str) -> Result<(), String> {
        crate::scene::dynamic::set_inline_override(
            self.scene.as_mut().ok_or("no scene")?,
            node,
            css,
        )
    }

    pub fn unset_inline_override(&mut self, node: NodeId, prop: &str) -> Result<(), String> {
        crate::scene::dynamic::unset_inline_override(
            self.scene.as_mut().ok_or("no scene")?,
            node,
            prop,
        )
    }

    pub fn get_child_count(&self, node: NodeId) -> Option<usize> {
        self.scene
            .as_ref()
            .and_then(|s| crate::scene::dynamic::get_child_count(s, node))
    }

    pub fn get_children(&self, node: NodeId) -> Option<Vec<NodeId>> {
        self.scene
            .as_ref()
            .and_then(|s| crate::scene::dynamic::get_children(s, node))
    }

    pub fn add_class(&mut self, node: NodeId, name: &str) -> Result<(), String> {
        crate::scene::dynamic::add_class(self.scene.as_mut().ok_or("no scene")?, node, name)
    }

    pub fn remove_class(&mut self, node: NodeId, name: &str) -> Result<(), String> {
        crate::scene::dynamic::remove_class(self.scene.as_mut().ok_or("no scene")?, node, name)
    }

    pub fn replace_class(&mut self, node: NodeId, old: &str, new: &str) -> Result<(), String> {
        crate::scene::dynamic::replace_class(self.scene.as_mut().ok_or("no scene")?, node, old, new)
    }

    pub fn has_class(&self, node: NodeId, name: &str) -> Option<bool> {
        self.scene
            .as_ref()
            .and_then(|s| crate::scene::dynamic::has_class(s, node, name))
    }

    /// 以全局作用域注册一组运行时样式，返回整组撤销所用的句柄。
    pub fn style_sheet_add_rules(
        &mut self,
        rules: Vec<crate::style::dynamic::DynamicRule>,
    ) -> Result<u64, String> {
        self.ensure_scene();
        Ok(crate::scene::dynamic::style_sheet_add(
            self.scene.as_mut().expect("ensure_scene 后必有 scene"),
            rules,
        ))
    }

    pub fn style_sheet_remove(&mut self, set_id: u64) -> Result<(), String> {
        let removed = crate::scene::dynamic::style_sheet_remove(
            self.scene.as_mut().ok_or("no scene")?,
            set_id,
        );
        if removed {
            Ok(())
        } else {
            Err(format!("rule set {set_id} not found (already disposed?)"))
        }
    }

    /// 仅清除游戏注入的全局样式。
    pub fn style_sheet_clear(&mut self) -> Result<(), String> {
        if let Some(scene) = self.scene.as_mut() {
            crate::scene::dynamic::style_sheet_clear(scene);
        }
        Ok(())
    }

    pub fn node_set_var(&mut self, node: NodeId, name: &str, value: &str) -> Result<(), String> {
        crate::scene::dynamic::node_set_var(
            self.scene.as_mut().ok_or("no scene")?,
            node,
            name,
            value,
        )
    }

    pub fn node_remove_var(&mut self, node: NodeId, name: &str) -> Result<(), String> {
        crate::scene::dynamic::node_remove_var(self.scene.as_mut().ok_or("no scene")?, node, name)
    }

    pub fn set_reuse_key(&mut self, node: NodeId, key: u32) {
        if let Some(scene) = self.scene.as_mut() {
            crate::scene::dynamic::set_reuse_key(scene, node, key);
        }
    }

    pub fn instantiate(&mut self, pkg: &str, component: &str) -> Result<NodeId, String> {
        let scene = self.scene.as_mut().ok_or("no scene (create_root first)")?;
        let resources = self.host.borrow();
        let template = resources
            .packages
            .get(pkg)
            .and_then(|package| package.components.get(component))
            .ok_or_else(|| format!("component `{component}` not in pkg `{pkg}`"))?;
        scene.instantiate(template)
    }

    /// Apply the browser page-root defaults before author rules and inline declarations cascade.
    pub fn instantiate_page(&mut self, pkg: &str, template: &str) -> Result<NodeId, String> {
        let id = self.instantiate(pkg, template)?;
        let node = self.scene.as_mut().unwrap().get_mut(id).unwrap();
        let tag = node
            .custom_tag
            .as_deref()
            .unwrap_or_else(|| crate::scene::node::kind_to_html_tag(node.kind));
        if tag == "div" {
            for (property, value) in [
                ("box-sizing", "border-box"),
                ("width", "100%"),
                ("height", "100%"),
            ] {
                crate::style::mapping::apply_decl(&mut node.base_style, property, value);
            }
        }
        Ok(id)
    }

    pub fn clone_subtree(&mut self, source: NodeId) -> Result<NodeId, String> {
        self.scene
            .as_mut()
            .ok_or("no scene (create_root first)")?
            .clone_subtree(source)
    }

    #[cfg(test)]
    pub fn new_for_test() -> Self {
        let mut s = Stage::new((200.0, 200.0)).unwrap();
        s.register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
            .unwrap();
        s.scene = Some(crate::scene::node::Scene::default());
        s
    }

    /// 最近一次 tick 产生的事件。
    pub fn last_events(&self) -> &[UiEvent] {
        &self.last_events
    }

    pub fn render_json(&mut self) -> String {
        let frame = self.tick_and_render();
        serde_json::to_string_pretty(&frame.nodes).unwrap()
    }
}

/// 链式配置并提交一个补间动画。
///
/// ```ignore
/// stage.tween_builder(node, TweenProp::Opacity)
///     .from(&[0.0]).to(&[1.0])
///     .duration(0.3).delay(0.1)
///     .ease(Ease::CubicOut)
///     .repeat(2, true)   // 额外重播 2 次 + yoyo 往返
///     .tag(7)            // complete 事件按 tag 路由
///     .start();
/// ```
pub struct TweenBuilder<'a> {
    stage: &'a mut Stage,
    node: NodeId,
    spec: crate::tween::TweenSpec,
}

impl<'a> TweenBuilder<'a> {
    pub fn from(mut self, start: &[f32]) -> Self {
        self.spec.start = pad_values(start);
        self
    }

    pub fn to(mut self, end: &[f32]) -> Self {
        self.spec.end = pad_values(end);
        self
    }

    pub fn duration(mut self, secs: f32) -> Self {
        self.spec.duration = secs;
        self
    }

    pub fn delay(mut self, secs: f32) -> Self {
        self.spec.delay = secs;
        self
    }

    pub fn ease(mut self, ease: crate::tween::Ease) -> Self {
        self.spec.ease = ease;
        self
    }

    /// repeat 指额外播放次数，yoyo 在奇数次重播时反向。
    pub fn repeat(mut self, extra: u32, yoyo: bool) -> Self {
        self.spec.repeat = extra;
        self.spec.yoyo = yoyo;
        self
    }

    /// 补间完成时随事件返回给调用方的标签。
    pub fn tag(mut self, tag: u32) -> Self {
        self.spec.tag = tag;
        self
    }

    pub fn start(self) {
        self.stage.tween(self.node, self.spec);
    }
}

fn pad_values(v: &[f32]) -> crate::tween::TweenValue {
    let mut buf = [0.0f32; 8];
    let n = v.len().min(8);
    buf[..n].copy_from_slice(&v[..n]);
    buf
}

#[cfg(test)]
mod dynamic_tests;

#[cfg(test)]
mod load_package_tests;

#[cfg(test)]
mod instantiate_tests;

#[cfg(test)]
mod image_size_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measure_text_rejects_unknown_family_and_bad_params() {
        let s = Stage::new((100.0, 100.0)).unwrap();
        assert!(
            s.measure_text("hi", "no-such-family", 16.0, 0.0).is_err(),
            "未注册 family 拒绝（不静默 fallback 到默认字体）"
        );
        let bytes = crate::test_fonts::DEJAVU.to_vec();
        let mut s = Stage::new((100.0, 100.0)).unwrap();
        s.register_font("dejavu", bytes, true).unwrap();
        assert!(
            s.measure_text("hi", "dejavu", 0.0, 0.0).is_err(),
            "非正字号拒绝"
        );
        assert!(
            s.measure_text("hi", "dejavu", 16.0, f32::NAN).is_err(),
            "NaN max_width 拒绝"
        );
    }

    #[test]
    fn measure_text_wraps_by_max_width() {
        let bytes = crate::test_fonts::DEJAVU.to_vec();
        let mut s = Stage::new((1920.0, 1080.0)).unwrap();
        s.register_font("dejavu", bytes, true).unwrap();
        let m = s.measure_text("hello world", "dejavu", 16.0, 0.0).unwrap();
        assert_eq!(m.line_count, 1, "无 max_width = 单行");
        let single_w = m.width;
        assert!(m.width > 0.0 && m.height > 0.0);

        let m2 = s
            .measure_text("hello world", "dejavu", 16.0, single_w * 0.6)
            .unwrap();
        assert_eq!(m2.line_count, 2, "窄 max_width 断行");
        assert!(m2.width <= single_w * 0.6 + f32::EPSILON);
        assert!(m2.height > m.height, "两行高于一行");
    }

    fn pkg_header_with_version(version: u32) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&crate::asset::PKG_MAGIC.to_le_bytes());
        b.extend_from_slice(&version.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b
    }

    #[test]
    fn load_package_reports_version_mismatch_structured() {
        use crate::asset::{MAX_VERSION, MIN_VERSION};
        let mut s = Stage::new((100.0, 100.0)).unwrap();
        assert_eq!(
            s.load_package("old", &pkg_header_with_version(MIN_VERSION - 1)),
            Err(LoadPkgError::TooOld {
                pkg: MIN_VERSION - 1,
                min: MIN_VERSION
            })
        );
        assert_eq!(
            s.last_pkg_load_version(),
            MIN_VERSION - 1,
            "版本错配记录进宿主（FFI 只读不写）"
        );
        assert_eq!(
            s.load_package("new", &pkg_header_with_version(MAX_VERSION + 1)),
            Err(LoadPkgError::TooNew {
                pkg: MAX_VERSION + 1,
                max: MAX_VERSION
            })
        );
        let mut bad_magic = pkg_header_with_version(MIN_VERSION);
        bad_magic[0] ^= 0xFF;
        assert!(matches!(
            s.load_package("bad", &bad_magic),
            Err(LoadPkgError::Malformed(_))
        ));
    }

    #[test]
    fn get_node_kind_returns_builtin_kinds() {
        let mut s = Stage::new((100.0, 100.0)).unwrap();
        let root = s.create_root("div", "").unwrap();
        let btn = s.create_node("button", "").unwrap();
        s.append_child(root, btn).unwrap();
        let img = s.create_node("img", "").unwrap();
        s.append_child(root, img).unwrap();
        let sp = s.create_node("span", "").unwrap();
        s.append_child(root, sp).unwrap();
        use crate::scene::node::NodeKind;
        assert_eq!(s.get_node_kind(root), Some(NodeKind::Container));
        assert_eq!(s.get_node_kind(btn), Some(NodeKind::Button));
        assert_eq!(s.get_node_kind(img), Some(NodeKind::Image));
        assert_eq!(s.get_node_kind(sp), Some(NodeKind::TextNode));
        assert_eq!(s.get_node_kind(crate::scene::NodeId::INVALID), None);
    }

    #[test]
    fn bound_stages_share_host_resources() {
        let bytes = crate::test_fonts::DEJAVU.to_vec();
        let host = std::rc::Rc::new(std::cell::RefCell::new(crate::host::ResourceHost::new()));
        let mut a = Stage::new_bound(host.clone(), (800.0, 600.0)).unwrap();
        let b = Stage::new_bound(host.clone(), (1920.0, 1080.0)).unwrap();
        a.register_font("dejavu", bytes, true).unwrap();
        assert!(
            b.measure_text("hi", "dejavu", 16.0, 0.0).is_ok(),
            "宿主字体对后挂的 Stage 可见（共享 FontTable）"
        );
        let root = a.create_root("div", "").unwrap();
        assert!(
            b.get_node_kind(root).is_none(),
            "树实例隔离——NodeId 不跨 Stage 泄漏"
        );
        assert_eq!(std::rc::Rc::strong_count(&host), 3);
    }

    #[test]
    fn host_registry_change_forces_text_remeasure() {
        let bytes = crate::test_fonts::DEJAVU.to_vec();
        let mut s = Stage::new((800.0, 600.0)).unwrap();
        s.register_font("dejavu", bytes.clone(), true).unwrap();
        let root = s.create_root("div", "").unwrap();
        let text = s.create_node("span", "hello").unwrap();
        s.append_child(root, text).unwrap();
        s.tick_and_render();
        let scene = s.scene.as_ref().unwrap();
        let font_id_v1 =
            scene.text_layouts[text.index()].as_ref().unwrap().lines[0].runs[0].font_id;

        s.register_font("dejavu", bytes, true).unwrap();
        s.tick_and_render();
        let scene = s.scene.as_ref().unwrap();
        let layout = scene.text_layouts[text.index()]
            .as_ref()
            .expect("失效钩后 text_layouts 仍须被重新填充");
        let font_id_v2 = layout.lines[0].runs[0].font_id;
        assert_ne!(
            font_id_v1, font_id_v2,
            "重注册换 id 后重测必须取新 id（陈旧 = 旧字体面 + atlas 撞键）"
        );
    }

    #[test]
    fn get_node_computed_style_returns_snapshot() {
        use crate::style::resolved::DisplayMode;
        let mut s = Stage::new((100.0, 100.0)).unwrap();
        let root = s.create_root("div", "").unwrap();
        let c = s
            .get_node_computed_style(root)
            .expect("root computed style");
        assert_eq!(c.opacity, 1.0);
        assert_eq!(c.display_mode, DisplayMode::Block);
        assert_eq!(
            s.get_node_computed_style(crate::scene::NodeId::INVALID),
            None,
            "invalid node -> None"
        );
    }

    #[test]
    fn ime_matches_the_drawn_caret_in_a_padded_password_field() {
        use crate::asset::{ControlInit, EditInit};
        use crate::render::node::NodePayload;
        use crate::scene::node::NodeKind;
        let mut stage = Stage::new_for_test();
        let root = stage.create_root("div", "").unwrap();
        let caret_color = [0.7, 0.1, 0.8, 1.0];
        let mut style = crate::style::resolved::ResolvedStyle::default();
        style.taffy_style.padding.top = taffy::prelude::length(8.0);
        style.taffy_style.padding.left = taffy::prelude::length(12.0);
        style.taffy_style.border.top = taffy::prelude::length(2.0);
        style.border_style[0] = crate::style::resolved::BorderStyle::Solid;
        style.text_security = Some(crate::style::resolved::TextSecurity::Disc);
        style.caret_color = Some(caret_color);
        let field = crate::scene::dynamic::create_node_from_template(
            stage.scene.as_mut().unwrap(),
            NodeKind::TextField,
            style,
            Some(ControlInit::TextField(EditInit {
                value: String::new(),
                placeholder: String::new(),
                max_length: None,
                readonly: false,
            })),
        );
        stage.append_child(root, field).unwrap();
        stage.request_focus(field);
        stage.tick_and_render();
        let empty = stage.cursor_rect(field).unwrap();
        assert_eq!((empty.x, empty.y), (12.0, 10.0));
        let mut xs = vec![];
        for byte in [0, 3, 7] {
            stage.set_composition(field, "你🎮", byte);
            let frame = stage.tick_and_render();
            let anchor = stage.cursor_rect(field).unwrap();
            let verts = frame
                .nodes
                .iter()
                .find_map(|node| {
                    let NodePayload::Mesh { verts, colors, .. } = &node.payload;
                    (colors.first() == Some(&caret_color)).then_some(verts)
                })
                .expect("visible caret");
            assert_eq!(verts[0], [anchor.x, anchor.y]);
            assert_eq!(verts[2], [anchor.x + anchor.w, anchor.y + anchor.h]);
            xs.push(anchor.x);
        }
        assert!(xs[0] < xs[1] && xs[1] < xs[2], "{xs:?}");
    }

    #[test]
    fn ime_anchor_encloses_a_rotated_caret() {
        use crate::asset::{ControlInit, EditInit};
        use crate::scene::node::NodeKind;
        use crate::transform::{apply_point, from_trs, IDENTITY};

        let mut stage = Stage::new_for_test();
        let root = stage.create_root("div", "").unwrap();
        let field = crate::scene::dynamic::create_node_from_template(
            stage.scene.as_mut().unwrap(),
            NodeKind::TextField,
            Default::default(),
            Some(ControlInit::TextField(EditInit {
                value: "sample".into(),
                placeholder: String::new(),
                max_length: None,
                readonly: false,
            })),
        );
        stage.append_child(root, field).unwrap();
        stage.tick_and_render();
        stage.scene.as_mut().unwrap().world_transforms[field.index()] = IDENTITY;
        let local = stage.cursor_rect(field).unwrap();
        let world = from_trs(40.0, 20.0, 1.5, 0.8, std::f32::consts::FRAC_PI_4);
        stage.scene.as_mut().unwrap().world_transforms[field.index()] = world;
        let anchor = stage.cursor_rect(field).unwrap();
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for x in [local.x, local.x + local.w] {
            for y in [local.y, local.y + local.h] {
                let (x, y) = apply_point(&world, x, y);
                xs.push(x);
                ys.push(y);
            }
        }
        xs.sort_by(f32::total_cmp);
        ys.sort_by(f32::total_cmp);
        assert!((anchor.x - xs[0]).abs() < 1e-4);
        assert!((anchor.x + anchor.w - xs[3]).abs() < 1e-4);
        assert!((anchor.y - ys[0]).abs() < 1e-4);
        assert!((anchor.y + anchor.h - ys[3]).abs() < 1e-4);
    }

    #[test]
    fn tick_measures_textfield_layout_after_solve() {
        let mut stage = Stage::new((200.0, 100.0)).unwrap();
        stage
            .register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
            .unwrap();
        stage.ensure_scene();
        let scene = stage.scene.as_mut().unwrap();
        let root = crate::scene::dynamic::create_root(scene, "div", "").unwrap();
        let tf = crate::scene::dynamic::create_node_from_template(
            scene,
            crate::scene::node::NodeKind::TextField,
            crate::style::resolved::ResolvedStyle::default(),
            Some(crate::asset::ControlInit::TextField(
                crate::asset::EditInit {
                    value: "hello".into(),
                    placeholder: String::new(),
                    max_length: None,
                    readonly: false,
                },
            )),
        );
        crate::scene::dynamic::append_child(scene, root, tf).unwrap();
        stage.tick_and_render();
        let scene = stage.scene.as_ref().unwrap();
        assert!(
            scene.text_layouts[tf.index()].is_some(),
            "TextField TextLayout must be measured at layout stage (after solve), not lazily at render"
        );
    }

    #[test]
    fn tick_empty_textfield_measures_placeholder_height() {
        let mut stage = Stage::new((200.0, 100.0)).unwrap();
        stage
            .register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
            .unwrap();
        stage.ensure_scene();
        let scene = stage.scene.as_mut().unwrap();
        let root = crate::scene::dynamic::create_root(scene, "div", "").unwrap();
        let tf = crate::scene::dynamic::create_node_from_template(
            scene,
            crate::scene::node::NodeKind::TextField,
            crate::style::resolved::ResolvedStyle::default(),
            Some(crate::asset::ControlInit::TextField(
                crate::asset::EditInit {
                    value: String::new(),
                    placeholder: "enter text".into(),
                    max_length: None,
                    readonly: false,
                },
            )),
        );
        crate::scene::dynamic::append_child(scene, root, tf).unwrap();
        stage.tick_and_render();
        let scene = stage.scene.as_ref().unwrap();
        assert!(
            scene.text_layouts[tf.index()].is_some(),
            "空 value TextField 应缓存 placeholder TextLayout（layout measure 用它算高度）"
        );
        let h = scene.get(tf).unwrap().layout_rect.h;
        assert!(
            h > 1.0,
            "空 TextField 高度应含 placeholder 文字行高（h={:.1}），非 0",
            h
        );
    }

    #[test]
    fn tick_textarea_and_numberfield_measure_intrinsic_height() {
        let cases: Vec<(
            crate::scene::node::NodeKind,
            crate::asset::ControlInit,
            &str,
        )> = vec![
            (
                crate::scene::node::NodeKind::TextArea,
                crate::asset::ControlInit::TextArea(crate::asset::EditInit {
                    value: "multi\nline".into(),
                    placeholder: String::new(),
                    max_length: None,
                    readonly: false,
                }),
                "TextArea",
            ),
            (
                crate::scene::node::NodeKind::NumberField,
                crate::asset::ControlInit::NumberField {
                    edit: crate::asset::EditInit {
                        value: "42".into(),
                        placeholder: String::new(),
                        max_length: None,
                        readonly: false,
                    },
                    min: 0.0,
                    max: 100.0,
                    step: 1.0,
                },
                "NumberField",
            ),
        ];
        for (kind, init, label) in cases {
            let mut stage = Stage::new((200.0, 100.0)).unwrap();
            stage
                .register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
                .unwrap();
            stage.ensure_scene();
            let scene = stage.scene.as_mut().unwrap();
            let root = crate::scene::dynamic::create_root(scene, "div", "").unwrap();
            let node = crate::scene::dynamic::create_node_from_template(
                scene,
                kind,
                crate::style::resolved::ResolvedStyle::default(),
                Some(init),
            );
            crate::scene::dynamic::append_child(scene, root, node).unwrap();
            stage.tick_and_render();
            let scene = stage.scene.as_ref().unwrap();
            assert!(
                scene.text_layouts[node.index()].is_some(),
                "{} TextLayout must be measured at layout stage (after solve)",
                label
            );
            let h = scene.get(node).unwrap().layout_rect.h;
            assert!(
                h > 1.0,
                "{} 高度应含文字行高（h={:.1}），非 padding-only 塌缩",
                label,
                h
            );
        }
    }
}
