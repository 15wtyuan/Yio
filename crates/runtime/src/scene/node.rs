use crate::style::dynamic::InlineSet;
use crate::style::resolved::ResolvedStyle;
use serde::{Deserialize, Serialize};
use slotmap::{DefaultKey, Key, KeyData, SlotMap};

bitflags::bitflags! {
    /// 节点的伪类状态和作用域边界。
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub struct NodeFlags: u8 {
        const HOVERED  = 1 << 0;
        const ACTIVE   = 1 << 1;
        const FOCUSED  = 1 << 2;
        const DISABLED = 1 << 3;
        const CASCALED = 1 << 4;
        /// 后代的组件样式选择器在此停止向上匹配。
        const SCOPE_ROOT = 1 << 5;
        /// 按 id 查找时，不进入嵌套查找根的子树。虚拟列表的行也可单独建立查找范围。
        const LOOKUP_SCOPE = 1 << 6;
        /// 组件宿主自身匹配外层样式，其后代使用组件作用域。
        const HOST_IN_PARENT_SCOPE = 1 << 7;
    }
}

#[derive(Debug, Clone, Default)]
pub struct NodeInteraction {
    pub flags: NodeFlags,
    pub touchable: bool,
    pub ignore_host_hit: bool,
    pub draggable: bool,
    pub tabindex: Option<i32>,
}

/// 宿主与运行时共用的 64 位句柄。低 32 位为槽位，中间 24 位为代数，最高 8 位为绘制层标签。
/// 真实节点的标签为零。合成绘制行沿用来源节点的槽位和代数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u64);

impl NodeId {
    /// 宿主接口用此值表示无节点。
    pub const INVALID: NodeId = NodeId(u64::MAX);
    pub fn is_valid(self) -> bool {
        self.0 != u64::MAX
    }
    pub fn index(self) -> usize {
        (self.0 & 0xFFFF_FFFF) as usize
    }
    pub fn gen(self) -> u32 {
        ((self.0 >> 32) & 0xFF_FFFF) as u32
    }
    pub fn tag_byte(self) -> u8 {
        (self.0 >> 56) as u8
    }

    /// 每个槽位可编码 24 位代数。超出范围会丢失 slotmap 版本的高位。
    pub fn from_key(k: DefaultKey) -> NodeId {
        let ffi = k.data().as_ffi();
        let idx = ffi & 0xFFFF_FFFF;
        let version = ffi >> 32;
        debug_assert!(
            version <= 0xFF_FFFF,
            "NodeId generation overflow: slot {idx} reused past 24-bit capacity \
             (version {version}) — id aliasing would corrupt the scene."
        );
        NodeId(idx | ((version & 0xFF_FFFF) << 32))
    }

    pub fn to_key(self) -> DefaultKey {
        // SlotMap normalizes even generations to odd. Reject aliases before decoding a host handle.
        if self.tag_byte() != 0 || self.gen() & 1 == 0 {
            return DefaultKey::null();
        }
        DefaultKey::from(KeyData::from_ffi(self.0))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum NodeKind {
    #[default]
    Container,
    TextNode,
    TextElement,
    Button,
    Image,
    TextField,
    NumberField,
    Slider,
    Toggle,
    RadioButton,
    TextArea,
    Dropdown,
    OptionItem,
    ProgressBar,
    ListView,
    ListItem,
    Slot,
    CustomElement,
    /// 列表项模板只提供克隆源，不参与布局或命中。
    Template,
    TabList,
    Tab,
    /// 链接的文字可跨多段排版，命中目标统一归到链接节点。
    Link,
    Tree,
    /// 叶子项也持有控件状态，点击叶子时才不会落到上层分支。
    TreeItem,
    LineBreak,
}

/// 为与浏览器的 DOM 比对，语义控件使用对应的 HTML 标签名。
pub fn kind_to_html_tag(k: NodeKind) -> &'static str {
    match k {
        NodeKind::LineBreak => "br",
        NodeKind::Container => "div",
        NodeKind::TextNode => "#text",
        NodeKind::TextElement => "span",
        NodeKind::Button => "button",
        NodeKind::Image => "img",
        NodeKind::TextField
        | NodeKind::NumberField
        | NodeKind::Slider
        | NodeKind::Toggle
        | NodeKind::RadioButton => "input",
        NodeKind::TextArea => "textarea",
        NodeKind::Dropdown => "select",
        NodeKind::OptionItem => "option",
        NodeKind::ProgressBar => "progress",
        NodeKind::ListView => "ul",
        NodeKind::ListItem => "li",
        NodeKind::Slot => "slot",
        NodeKind::CustomElement => "custom",
        NodeKind::Template => "template",
        NodeKind::TabList => "div",
        NodeKind::Tab => "button",
        NodeKind::Tree | NodeKind::TreeItem => "div",
        NodeKind::Link => "a",
    }
}

impl NodeKind {
    /// 输入包保存枚举编号，新增类型必须追加到末尾。
    pub fn from_u8(b: u8) -> Option<NodeKind> {
        match b {
            0 => Some(NodeKind::Container),
            1 => Some(NodeKind::TextNode),
            2 => Some(NodeKind::TextElement),
            3 => Some(NodeKind::Button),
            4 => Some(NodeKind::Image),
            5 => Some(NodeKind::TextField),
            6 => Some(NodeKind::NumberField),
            7 => Some(NodeKind::Slider),
            8 => Some(NodeKind::Toggle),
            9 => Some(NodeKind::RadioButton),
            10 => Some(NodeKind::TextArea),
            11 => Some(NodeKind::Dropdown),
            12 => Some(NodeKind::OptionItem),
            13 => Some(NodeKind::ProgressBar),
            14 => Some(NodeKind::ListView),
            15 => Some(NodeKind::ListItem),
            16 => Some(NodeKind::Slot),
            17 => Some(NodeKind::CustomElement),
            18 => Some(NodeKind::Template),
            19 => Some(NodeKind::TabList),
            20 => Some(NodeKind::Tab),
            21 => Some(NodeKind::Link),
            22 => Some(NodeKind::Tree),
            23 => Some(NodeKind::TreeItem),
            24 => Some(NodeKind::LineBreak),
            _ => None,
        }
    }

    /// 接受作者定义的子节点。
    pub fn is_container(self) -> bool {
        matches!(
            self,
            Self::Container
                | Self::TextElement
                | Self::Button
                | Self::ListView
                | Self::ListItem
                | Self::Slot
                | Self::CustomElement
                | Self::TabList
                | Self::Tab
                | Self::Tree
                | Self::TreeItem
                | Self::Link
        )
    }

    pub fn ua_hover_hand(self) -> bool {
        matches!(
            self,
            Self::Button
                | Self::Tab
                | Self::TreeItem
                | Self::Toggle
                | Self::RadioButton
                | Self::Slider
                | Self::Dropdown
                | Self::OptionItem
                | Self::Link
        )
    }

    pub fn is_leaf(self) -> bool {
        !self.is_container()
    }

    pub fn has_children(self) -> bool {
        self.is_container()
    }
}

/// 枚举增项时，要求同时检查包中的类型编号。
const _: () = {
    fn _assert_from_u8_exhaustive(k: NodeKind) {
        match k {
            NodeKind::Container
            | NodeKind::TextNode
            | NodeKind::TextElement
            | NodeKind::Button
            | NodeKind::Image
            | NodeKind::TextField
            | NodeKind::NumberField
            | NodeKind::Slider
            | NodeKind::Toggle
            | NodeKind::RadioButton
            | NodeKind::TextArea
            | NodeKind::Dropdown
            | NodeKind::OptionItem
            | NodeKind::ProgressBar
            | NodeKind::ListView
            | NodeKind::ListItem
            | NodeKind::Slot
            | NodeKind::CustomElement
            | NodeKind::Template
            | NodeKind::TabList
            | NodeKind::Tab
            | NodeKind::Tree
            | NodeKind::TreeItem
            | NodeKind::LineBreak
            | NodeKind::Link => {}
        }
    }
};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub kind: NodeKind,
    pub style: ResolvedStyle,
    /// Border box in document coordinates, before visual transforms.
    pub layout_rect: Rect,
    /// 溢出裁剪使用节点的边框盒。
    pub clip_rect: Option<Rect>,
    pub children: Vec<NodeId>,
    pub dirty_mesh: bool,
    pub dirty_text: bool,
    /// 影响绘制行的输入发生变化时递增，用于使缓存失效。
    pub render_input_version: u32,
    /// 隐藏该节点的绘制行。子树、布局与输入仍有效。
    pub render_hidden: bool,
    /// A nonzero host texture replaces only the drawn pixels of an image.
    pub image_texture: u64,
    /// 重新匹配运行时样式时使用的编译期基准。
    pub base_style: ResolvedStyle,
    pub classes: Vec<String>,
    pub id_attr: Option<String>,
    pub custom_tag: Option<String>,
    pub interaction: NodeInteraction,
    pub reuse_key: u32,
    /// 游戏写入的行内样式在规则匹配之后应用。
    pub inline_override: ResolvedStyle,
    /// 只有置位的属性才参与行内覆盖。
    pub inline_set: InlineSet,
    /// 游戏设置的变换影响绘制和命中，布局尺寸仍在局部坐标中计算。
    pub user_transform: crate::transform::NodeTransform,
    pub rich_text_block: bool,
}

impl Default for Node {
    fn default() -> Self {
        Node {
            id: NodeId(0),
            parent: None,
            kind: NodeKind::default(),
            style: ResolvedStyle::default(),
            layout_rect: Rect::default(),
            clip_rect: None,
            children: Vec::new(),
            dirty_mesh: true,
            dirty_text: false,
            render_input_version: 0,
            render_hidden: false,
            image_texture: 0,
            base_style: ResolvedStyle::default(),
            classes: Vec::new(),
            id_attr: None,
            custom_tag: None,
            interaction: NodeInteraction {
                flags: NodeFlags::empty(),
                touchable: true,
                ignore_host_hit: false,
                draggable: false,
                tabindex: None,
            },
            reuse_key: 0,
            inline_override: ResolvedStyle::default(),
            inline_set: InlineSet(0),
            user_transform: crate::transform::NodeTransform::default(),
            rich_text_block: false,
        }
    }
}

/// 各动画属性独立覆盖已计算样式。None 表示沿用该属性的样式值。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NodeAnim {
    pub opacity: Option<f32>,
    pub filter: Option<crate::style::color_filter::FilterList>,
    pub transform: Option<crate::style::LocalTransform>,
    pub bg_color: Option<[f32; 4]>,
    pub text_color: Option<[f32; 4]>,
    pub width: Option<crate::scene::animation::AnimLen>,
    pub height: Option<crate::scene::animation::AnimLen>,
    pub flex_grow: Option<f32>,
    pub box_shadow: Option<Vec<crate::style::resolved::BoxShadow>>,
}

impl NodeAnim {
    pub fn is_empty(&self) -> bool {
        self.opacity.is_none()
            && self.filter.is_none()
            && self.transform.is_none()
            && self.bg_color.is_none()
            && self.text_color.is_none()
            && self.width.is_none()
            && self.height.is_none()
            && self.flex_grow.is_none()
            && self.box_shadow.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnimTable(pub std::collections::HashMap<NodeId, NodeAnim>);

impl AnimTable {
    pub fn get(&self, node: NodeId) -> Option<&NodeAnim> {
        self.0.get(&node).filter(|a| !a.is_empty())
    }

    pub fn ensure(&mut self, node: NodeId) -> &mut NodeAnim {
        self.0.entry(node).or_default()
    }

    pub fn clear_node(&mut self, node: NodeId) {
        self.0.remove(&node);
    }

    /// 平移、旋转和缩放共享同一个变换通道。
    pub fn clear_prop(&mut self, node: NodeId, prop: crate::tween::TweenProp) {
        let a = match self.0.get_mut(&node) {
            Some(a) => a,
            None => return,
        };
        use crate::tween::TweenProp;
        match prop {
            TweenProp::Opacity => a.opacity = None,
            TweenProp::Filter => a.filter = None,
            TweenProp::Translate
            | TweenProp::Scale
            | TweenProp::Rotation
            | TweenProp::Transform => a.transform = None,
            TweenProp::BgColor => a.bg_color = None,
            TweenProp::TextColor => a.text_color = None,
            TweenProp::Width => a.width = None,
            TweenProp::Height => a.height = None,
            TweenProp::FlexGrow => a.flex_grow = None,
            TweenProp::BoxShadow => a.box_shadow = None,
        }
    }
}

/// 输入法预编辑串，以及提交时要替换的原文字节范围。
#[derive(Debug, Clone, PartialEq)]
pub struct Composition {
    pub text: String,
    pub(crate) caret: usize,
    pub(crate) replace: std::ops::Range<usize>,
}

/// cursor 和 anchor 都是 value 中合法的 UTF-8 字节边界。
#[derive(Debug, Clone, PartialEq)]
pub struct EditState {
    pub value: String,
    pub placeholder: String,
    pub cursor: usize,
    pub anchor: usize, // 选区固定端。可移动端为 cursor。
    pub composition: Option<Composition>,
    pub max_length: Option<usize>, // HTML maxlength 以 UTF-16 码元计数。
    pub readonly: bool,
    pub cursor_visible: bool,
    pub cursor_timer: f32,
    pub ideal_cursor_x: f32, // 垂直移动光标时维持的横坐标。
    /// 横向移动或修改文本后，须重新计算目标横坐标。
    pub ideal_cursor_valid: bool,
    pub view_x: f32,
    pub view_y: f32,
}

impl EditState {
    pub fn from_init(
        value: String,
        placeholder: String,
        max_length: usize,
        readonly: bool,
    ) -> Self {
        Self::with_limit(
            value,
            placeholder,
            (max_length != 0).then_some(max_length),
            readonly,
        )
    }

    pub(crate) fn with_limit(
        value: String,
        placeholder: String,
        max_length: Option<usize>,
        readonly: bool,
    ) -> Self {
        let cursor = value.len();
        Self {
            value,
            placeholder,
            cursor,
            anchor: cursor,
            composition: None,
            max_length,
            readonly,
            cursor_visible: true,
            cursor_timer: 0.0,
            ideal_cursor_x: 0.0,
            ideal_cursor_valid: false,
            view_x: 0.0,
            view_y: 0.0,
        }
    }

    /// 有序的 UTF-8 字节边界，范围为左闭右开。
    pub fn selection_range(&self) -> (usize, usize) {
        if self.anchor <= self.cursor {
            (self.anchor, self.cursor)
        } else {
            (self.cursor, self.anchor)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlState {
    Progress {
        value: f32,
        min: f32,
        max: f32,
        indeterminate: bool,
    },
    Toggle {
        checked: bool,
    },
    Radio {
        checked: bool,
        name: String,
    },
    Slider {
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        dragging: bool,
    },
    TextField(EditState),
    TextArea(EditState),
    /// 展开时以 selected_index 表示当前高亮项，取消时恢复展开前的选择。
    Dropdown {
        selected_index: usize,
        open: bool,
        value_lock: bool,
        open_selected_index: Option<usize>,
        option_values: Vec<Option<String>>,
    },
    NumberField {
        edit: EditState,
        min: f32,
        max: f32,
        step: f32,
    },
    /// 手动激活时，键盘焦点与当前显示的面板可以属于不同标签。
    TabList {
        selected_index: usize,
        manual_activation: bool,
    },
    /// 保存选中项的句柄，以便折叠分支后仍可识别它。
    Tree {
        selected: Option<NodeId>,
    },
    TreeItem {
        expanded: bool,
    },
}

impl ControlState {
    pub(crate) fn editor_mut(&mut self) -> Option<(NodeKind, &mut EditState)> {
        match self {
            Self::TextField(edit) => Some((NodeKind::TextField, edit)),
            Self::TextArea(edit) => Some((NodeKind::TextArea, edit)),
            Self::NumberField { edit, .. } => Some((NodeKind::NumberField, edit)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ControlTable(pub std::collections::HashMap<NodeId, ControlState>);

impl ControlTable {
    pub fn get(&self, id: NodeId) -> Option<&ControlState> {
        self.0.get(&id)
    }
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut ControlState> {
        self.0.get_mut(&id)
    }
    pub fn ensure(&mut self, id: NodeId, state: ControlState) {
        self.0.insert(id, state);
    }
    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &ControlState)> {
        self.0.iter().map(|(&k, v)| (k, v))
    }
    pub fn remove(&mut self, id: NodeId) {
        self.0.remove(&id);
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// 普通节点仅在带有可查询的 HTML 属性时需要此记录。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoleInfo {
    pub role: Option<String>,
    pub slots: std::collections::HashMap<String, String>,
    /// 属性按名称查询，关联的 id 在组件自身的查找范围内解析。
    pub attrs: Vec<(String, String)>,
}

impl RoleInfo {
    pub fn is_empty(&self) -> bool {
        self.role.is_none() && self.slots.is_empty() && self.attrs.is_empty()
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone, Default)]
pub struct RoleTable {
    entries: std::collections::HashMap<NodeId, RoleInfo>,
    dialogs: Vec<NodeId>,
}

impl RoleTable {
    pub fn get(&self, id: NodeId) -> Option<&RoleInfo> {
        self.entries.get(&id)
    }
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut RoleInfo> {
        self.entries.get_mut(&id)
    }
    pub(crate) fn set_attr(&mut self, id: NodeId, name: &str, value: Option<&str>) {
        if let Some(value) = value {
            let attrs = &mut self.entries.entry(id).or_default().attrs;
            if let Some((_, old)) = attrs.iter_mut().find(|(key, _)| key == name) {
                value.clone_into(old);
            } else {
                attrs.push((name.to_owned(), value.to_owned()));
            }
        } else if let Some(info) = self.entries.get_mut(&id) {
            info.attrs.retain(|(key, _)| key != name);
            if info.is_empty() {
                self.entries.remove(&id);
            }
        }
    }
    pub(crate) fn dialogs(&self) -> &[NodeId] {
        &self.dialogs
    }

    pub fn insert(&mut self, id: NodeId, info: RoleInfo) {
        self.dialogs.retain(|node| *node != id);
        if info.role.as_deref() == Some("dialog") {
            self.dialogs.push(id);
        }
        if !info.is_empty() {
            self.entries.insert(id, info);
        }
    }
    pub fn remove(&mut self, id: NodeId) {
        self.entries.remove(&id);
        self.dialogs.retain(|node| *node != id);
    }
    pub fn role_of(&self, id: NodeId) -> Option<&str> {
        self.entries.get(&id).and_then(|i| i.role.as_deref())
    }
    pub fn slot_of(&self, id: NodeId, slot: &str) -> Option<&str> {
        self.entries
            .get(&id)
            .and_then(|i| i.slots.get(slot).map(|s| s.as_str()))
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.dialogs.clear();
    }
}

#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub roots: Vec<NodeId>,
    /// 有界的释放历史，供失效句柄诊断。
    pub free_log: std::collections::VecDeque<(NodeId, u64)>,
    pub free_seq: u64,
    /// 等待宿主读取的节点释放通知，按释放顺序排列。
    pub removed_nodes: Vec<NodeId>,
    pub nodes: SlotMap<DefaultKey, Node>,
    pub dynamic_rules: crate::style::dynamic::ScopedRuleTable,
    /// 注入的规则可以匹配各组件。优先级相同时排在包内规则之后。
    pub runtime_rule_sets: Vec<crate::style::dynamic::RuntimeRuleSet>,
    /// 从 1 开始分配，0 表示无句柄。
    pub next_rule_set_id: u64,
    /// 节点上由游戏设置的 CSS 变量优先于样式表声明。
    pub node_vars: std::collections::HashMap<NodeId, Vec<(String, String)>>,
    pub focused_node: Option<NodeId>,
    pub(crate) modal_key_owners: std::collections::HashMap<u32, NodeId>,
    pub(crate) open_dialogs: Vec<super::dialog::OpenDialog>,
    pub(crate) space_pressed_button: Option<NodeId>,
    /// 按 NodeId 的槽位下标索引。
    pub world_transforms: Vec<crate::transform::Affine2>,
    /// 合批前的绘制顺序，命中测试使用同一顺序。
    pub node_sort_keys: Vec<u32>,
    pub anim: AnimTable,
    pub scroll: crate::scroll::ScrollTable,
    pub lists: crate::list::ListTable,
    pub exit_classes: std::collections::HashMap<NodeId, String>,
    pub exiting_rows: std::collections::HashMap<NodeId, crate::list::ExitingRow>,
    pub pending_lists: std::collections::HashMap<NodeId, crate::list::PendingListCfg>,
    pub controls: ControlTable,
    /// 克隆控件时从此初值建新状态，避免继承源节点当前的交互状态。
    pub control_inits: std::collections::HashMap<NodeId, crate::asset::ControlInit>,
    pub roles: RoleTable,
    /// 保留布局阶段实际使用的断行结果，绘制和光标命中均复用它。
    pub text_layouts: Vec<Option<crate::text::layout::TextLayout>>,
    /// 每次更新排版都递增；即使节点样式没变，文字几何也可能需要重建。
    pub text_layout_versions: Vec<u32>,
    pub text_measure_cache: Vec<Option<crate::text::layout::TextMeasureCache>>,
    pub layout_cache: crate::layout::LayoutCache,
    pub text_contents: std::collections::HashMap<NodeId, String>,
    pub image_srcs: std::collections::HashMap<NodeId, String>,
    pub link_hrefs: std::collections::HashMap<NodeId, String>,
    /// 仅登记挂载根。其子树的绘制顶点相对该根，槽位 0 保留给屏幕空间。
    pub mounts: std::collections::HashMap<NodeId, u32>,
    /// Absolute design-space origins supplied by the host. Children inherit the resulting matrix.
    pub(crate) projected_origins: std::collections::HashMap<NodeId, [f32; 2]>,
    pub pending_transitions: Vec<crate::tween::TransitionRequest>,
    pub pending_anim_warnings: Vec<crate::event::UiEvent>,
    /// 场景内按名称查找关键帧，实例化组件时合并其定义。
    pub keyframes: std::collections::HashMap<String, crate::scene::animation::KeyframesRule>,
    pub players:
        SlotMap<crate::scene::animation::PlayerKey, crate::scene::animation::KeyframePlayer>,
    pub event_strs: crate::event::EventNames,
    /// 宿主可取走的运行时诊断。warn_once 对相同来源去重。
    pub warnings: Vec<String>,
    pub warned_keys: std::collections::HashSet<String>,
}

impl Scene {
    pub(crate) fn reflect_tab_stop(&mut self, id: NodeId, focusable: bool) {
        if let Some(node) = self.get_mut(id) {
            node.interaction.tabindex = Some(if focusable { 0 } else { -1 });
            self.roles
                .set_attr(id, "tabindex", Some(if focusable { "0" } else { "-1" }));
        }
    }
    pub(crate) fn alloc_node_slot(&mut self, id: NodeId, kind: NodeKind) {
        let need = self.nodes.capacity() + 1;
        if self.text_layouts.len() < need {
            self.text_layouts.resize(need, None);
        }
        if self.text_layout_versions.len() < need {
            self.text_layout_versions.resize(need, 0);
        }
        if self.text_measure_cache.len() < need {
            self.text_measure_cache.resize(need, None);
        }
        // 槽位可能被重新分配；清除前任节点的按下标缓存。
        let idx = id.index();
        if idx < self.world_transforms.len() {
            self.world_transforms[idx] = crate::transform::IDENTITY;
        }
        if idx < self.node_sort_keys.len() {
            self.node_sort_keys[idx] = 0;
        }
        self.text_layouts[idx] = None;
        if idx < self.text_layout_versions.len() {
            self.text_layout_versions[idx] = 0;
        }
        self.text_measure_cache[idx] = None;
        match kind {
            NodeKind::TextNode => {
                self.text_contents.insert(id, String::new());
            }
            NodeKind::Image => {
                self.image_srcs.insert(id, String::new());
            }
            _ => {}
        }
    }

    /// 释放节点时一并撤销其运行时状态，并记录宿主断开通知。
    pub(crate) fn free_node_slot(&mut self, id: NodeId) {
        self.free_seq += 1;
        self.free_log.push_back((id, self.free_seq));
        if self.free_log.len() > 32 {
            self.free_log.pop_front();
        }
        self.removed_nodes.push(id);
        let idx = id.index();
        if idx < self.world_transforms.len() {
            self.world_transforms[idx] = crate::transform::IDENTITY;
        }
        if idx < self.node_sort_keys.len() {
            self.node_sort_keys[idx] = 0;
        }
        if idx < self.text_layouts.len() {
            self.text_layouts[idx] = None;
        }
        if idx < self.text_layout_versions.len() {
            self.text_layout_versions[idx] = 0;
        }
        if idx < self.text_measure_cache.len() {
            self.text_measure_cache[idx] = None;
        }
        self.anim.clear_node(id);
        self.scroll.remove(id);
        self.controls.remove(id);
        self.control_inits.remove(&id);
        self.roles.remove(id);
        self.lists.remove(id);
        self.pending_lists.remove(&id);
        self.exit_classes.remove(&id);
        self.exiting_rows.remove(&id);
        self.text_contents.remove(&id);
        self.image_srcs.remove(&id);
        self.link_hrefs.remove(&id);
        self.mounts.remove(&id);
        self.projected_origins.remove(&id);
        self.node_vars.remove(&id);
    }

    /// 取走自上次读取以来的全部释放通知。
    pub fn take_removed_nodes(&mut self) -> Vec<NodeId> {
        std::mem::take(&mut self.removed_nodes)
    }

    /// entries 按先序排列，父索引指向输入数组，下标与分配出的节点句柄独立。
    pub fn build(
        entries: &[(
            Option<usize>,
            NodeKind,
            ResolvedStyle,
            Vec<String>,
            Option<String>,
            bool,
            Option<i32>,
            Option<String>, // 兼容现有调用方保留的元组字段。
            Option<String>,
            Option<String>,
        )],
    ) -> Scene {
        let mut scene = Scene::default();
        let mut ids: Vec<NodeId> = Vec::with_capacity(entries.len());
        for (
            _,
            kind,
            style,
            classes,
            id_attr,
            draggable,
            tabindex,
            _data_controller,
            content,
            src,
        ) in entries.iter()
        {
            let mut node = Node::styled(*kind, style.clone());
            node.classes.clone_from(classes);
            node.id_attr.clone_from(id_attr);
            node.interaction.draggable = *draggable;
            node.interaction.tabindex = *tabindex;
            let id = scene.insert_node(node);
            ids.push(id);
            if let Some(c) = content {
                scene.text_contents.insert(id, c.clone());
            }
            if let Some(src) = src {
                scene.image_srcs.insert(id, src.clone());
            }
        }
        for (i, (parent_idx, _, _, _, _, _, _, _, _, _)) in entries.iter().enumerate() {
            match parent_idx {
                Some(p) => {
                    let child_id = ids[i];
                    let parent_id = ids[*p];
                    super::tree::append_child(&mut scene, parent_id, child_id)
                        .expect("valid scene edge");
                }
                None => scene.roots.push(ids[i]),
            }
        }
        scene
    }

    pub fn from_nodes(nodes: Vec<Node>, edges: Vec<(usize, usize)>) -> Scene {
        let mut scene = Scene::default();
        let mut ids: Vec<NodeId> = Vec::with_capacity(nodes.len());
        for mut n in nodes {
            n.parent = None;
            n.children.clear();
            ids.push(scene.insert_node(n));
        }
        for (p, c) in edges {
            let pid = ids[p];
            let cid = ids[c];
            super::tree::append_child(&mut scene, pid, cid).expect("valid scene edge");
        }
        for &id in &ids {
            if scene.nodes.get(id.to_key()).unwrap().parent.is_none() {
                scene.roots.push(id);
            }
        }
        scene
    }

    pub fn key_for(&self, id: NodeId) -> DefaultKey {
        id.to_key()
    }

    pub fn warn_once(&mut self, key: &str, msg: String) {
        if self.warned_keys.insert(key.to_string()) {
            self.warnings.push(msg);
        }
    }

    /// 返回与句柄代数匹配的节点。
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.to_key())
    }
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(id.to_key())
    }

    /// 失效的句柄会触发带调用位置和最近释放记录的诊断。
    pub fn get_live(&self, id: NodeId, site: &str) -> &Node {
        match self.get(id) {
            Some(n) => n,
            None => {
                let frees: Vec<String> = self
                    .free_log
                    .iter()
                    .rev()
                    .enumerate()
                    .filter(|(_, (fid, _))| *fid == id)
                    .map(|(age, (_, seq))| format!("seq={seq} age={age}frees-ago"))
                    .collect();
                let tail: Vec<String> = self
                    .free_log
                    .iter()
                    .rev()
                    .take(4)
                    .map(|(fid, seq)| format!("{:?}@{seq}", fid))
                    .collect();
                panic!(
                    "live node [{}] id={:?} idx={} side-table residue controls={} lists={} scroll={} | frees of this id: {} | free_log tail: {} | free_seq={}",
                    site,
                    id,
                    id.index(),
                    self.controls.get(id).is_some(),
                    self.lists.0.contains_key(&id),
                    self.scroll.get(id).is_some(),
                    if frees.is_empty() { "none (>32 frees ago or bypassed the free_node_slot funnel)".to_string() } else { frees.join("; ") },
                    tail.join(" "),
                    self.free_seq,
                );
            }
        }
    }
    pub fn get_live_mut(&mut self, id: NodeId, site: &str) -> &mut Node {
        if self.get(id).is_none() {
            panic!(
                "live node [{}] id={:?} idx={} side-table residue controls={} lists={} scroll={}",
                site,
                id,
                id.index(),
                self.controls.get(id).is_some(),
                self.lists.0.contains_key(&id),
                self.scroll.get(id).is_some(),
            );
        }
        self.get_mut(id).expect("live node (recheck)")
    }

    pub fn find_by_id_attr(&self, id: &str) -> Option<NodeId> {
        self.nodes
            .iter()
            .find(|(_, n)| n.id_attr.as_deref() == Some(id))
            .map(|(_, n)| n.id)
    }

    /// 从最近的查找根解析 id。组件和虚拟列表行可以重复使用相同的局部 id。
    pub fn find_node_by_id_in_own_scope(&self, node: NodeId, id: &str) -> Option<NodeId> {
        let mut cur = Some(node);
        while let Some(nid) = cur {
            let n = self.get(nid)?;
            if n.interaction.flags.contains(NodeFlags::LOOKUP_SCOPE) {
                return self.find_node_by_id_in_subtree(nid, id);
            }
            cur = n.parent;
        }
        self.find_by_id_attr(id)
    }

    /// 接受以空格分隔的 ARIA IDREF 列表，按当前作用域解析。
    pub fn attr_idrefs(&self, node: NodeId, name: &str) -> Vec<NodeId> {
        let Some(info) = self.roles.get(node) else {
            return Vec::new();
        };
        let Some(raw) = info.attr(name) else {
            return Vec::new();
        };
        raw.split_whitespace()
            .filter_map(|id| self.find_node_by_id_in_own_scope(node, id))
            .collect()
    }

    /// 按先序查找后代。嵌套查找根的自身 id 可见，其子树对外层隐藏。
    pub fn find_node_by_id_in_subtree(&self, root: NodeId, id: &str) -> Option<NodeId> {
        let node = self.get(root)?;
        let mut stack: Vec<NodeId> = node.children.iter().rev().copied().collect();
        while let Some(nid) = stack.pop() {
            let n = self.get(nid)?;
            if n.id_attr.as_deref() == Some(id) {
                return Some(nid);
            }
            if !n.interaction.flags.contains(NodeFlags::LOOKUP_SCOPE) {
                stack.extend(n.children.iter().rev());
            }
        }
        None
    }

    /// 休眠行本帧没有绘制数据。告知宿主保留整行子树的镜像，供下次显示时复用。
    pub fn parked_keepalive_nodes(&self) -> Vec<(NodeId, u32)> {
        let mut out: Vec<(NodeId, u32)> = Vec::new();
        for ls in self.lists.0.values() {
            for slot in ls
                .slots
                .iter()
                .filter(|s| s.parked && !self.exiting_rows.contains_key(&s.node))
            {
                let mut stack = vec![slot.node];
                while let Some(nid) = stack.pop() {
                    let Some(n) = self.get(nid) else {
                        continue;
                    };
                    let nested_hidden = nid != slot.node
                        && matches!(n.style.taffy_style.display, taffy::style::Display::None);
                    if !nested_hidden && !is_whitespace_only_text(self, nid) {
                        out.push((nid, n.reuse_key));
                    }
                    if !nested_hidden {
                        stack.extend(n.children.iter().rev());
                    }
                }
            }
        }
        out
    }
}

/// 块级布局折叠标签间的缩进空白。行内文字中的空格由文字排版处理。
pub fn is_whitespace_only_text(scene: &Scene, id: NodeId) -> bool {
    let node = match scene.nodes.get(id.to_key()) {
        Some(n) => n,
        None => return false,
    };
    if !matches!(node.kind, NodeKind::TextNode) {
        return false;
    }
    match scene.text_contents.get(&id) {
        Some(c) if !c.is_empty() => c.chars().all(char::is_whitespace),
        _ => false,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod repr_tests {
    use super::NodeKind;

    #[test]
    fn kind_as_u8_is_discriminant() {
        assert_eq!(NodeKind::Container as u8, 0);
        assert_eq!(NodeKind::TextNode as u8, 1);
        assert_eq!(NodeKind::Button as u8, 3);
        assert_eq!(NodeKind::Image as u8, 4);
        assert_eq!(NodeKind::Template as u8, 18);
        assert_eq!(NodeKind::TabList as u8, 19);
        assert_eq!(NodeKind::Tab as u8, 20);
        assert_eq!(NodeKind::Link as u8, 21);
    }

    #[test]
    fn from_u8_roundtrip_all_variants() {
        let all = [
            NodeKind::Container,
            NodeKind::TextNode,
            NodeKind::TextElement,
            NodeKind::Button,
            NodeKind::Image,
            NodeKind::TextField,
            NodeKind::NumberField,
            NodeKind::Slider,
            NodeKind::Toggle,
            NodeKind::RadioButton,
            NodeKind::TextArea,
            NodeKind::Dropdown,
            NodeKind::OptionItem,
            NodeKind::ProgressBar,
            NodeKind::ListView,
            NodeKind::ListItem,
            NodeKind::Slot,
            NodeKind::CustomElement,
            NodeKind::Template,
            NodeKind::TabList,
            NodeKind::Tab,
            NodeKind::Link,
            NodeKind::Tree,
            NodeKind::TreeItem,
            NodeKind::LineBreak,
        ];
        for &k in &all {
            assert_eq!(NodeKind::from_u8(k as u8), Some(k));
        }
        assert_eq!(NodeKind::from_u8(25), None);
        assert_eq!(NodeKind::from_u8(255), None);
    }

    #[test]
    fn ua_hover_hand_exact_kind_set() {
        const EXPECTED_HAND: &[NodeKind] = &[
            NodeKind::Button,
            NodeKind::Tab,
            NodeKind::Toggle,
            NodeKind::RadioButton,
            NodeKind::Slider,
            NodeKind::Dropdown,
            NodeKind::OptionItem,
            NodeKind::Link,
        ];
        for b in 0..=21u8 {
            let Some(k) = NodeKind::from_u8(b) else {
                continue;
            };
            let in_set = EXPECTED_HAND.contains(&k);
            assert_eq!(
                k.ua_hover_hand(),
                in_set,
                "{k:?} 的 UA 手型判定与钉住值集不符（新 pressable 控件须两处同改）"
            );
        }
    }

    #[test]
    fn tablist_tab_kind_roundtrip_and_container() {
        assert_eq!(NodeKind::TabList as u8, 19);
        assert_eq!(NodeKind::Tab as u8, 20);
        assert_eq!(NodeKind::from_u8(19), Some(NodeKind::TabList));
        assert_eq!(NodeKind::from_u8(20), Some(NodeKind::Tab));
        assert!(NodeKind::TabList.is_container());
        assert!(NodeKind::Tab.is_container());
        assert!(!NodeKind::TabList.is_leaf());
        assert!(!NodeKind::Tab.is_leaf());
    }
}
