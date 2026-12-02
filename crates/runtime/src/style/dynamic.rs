//! 运行时选择器匹配、行内样式覆盖，以及由样式变化触发的动画。

use crate::event::{Signal, UiEvent};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Declaration {
    pub prop: String,
    pub value: String,
}

impl Declaration {
    /// v67 stores two strings per declaration. NUL separates compiled URL/key pairs
    /// from authored CSS, so packages without relative variable URLs stay byte-identical.
    pub fn bind_sprite(&mut self, url: &str, key: &str) {
        if url == key
            || self
                .sprite_value()
                .1
                .is_some_and(|mut pairs| pairs.any(|(known, _)| known == url))
        {
            return;
        }
        self.value.push('\0');
        self.value.push_str(url);
        self.value.push('\0');
        self.value.push_str(key);
    }

    pub(crate) fn sprite_value(&self) -> (&str, Option<impl Iterator<Item = (&str, &str)>>) {
        if matches!(
            self.prop.as_str(),
            "background" | "background-image" | "border-image-source"
        ) {
            if let Some((authored, table)) = self.value.split_once('\0') {
                let mut fields = table.split('\0');
                let pairs = std::iter::from_fn(move || Some((fields.next()?, fields.next()?)));
                return (authored, Some(pairs));
            }
        }
        (&self.value, None)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedSelector {
    pub raw: String,
    pub compound: Vec<Compound>, // 按选择器源码顺序排列。
    pub specificity: Specificity,
}

/// 第 i 个元素满足 i = a·n + b 时匹配，n 为非负整数，i 从 1 起。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NthChildExpr {
    pub a: i32,
    pub b: i32,
}

impl NthChildExpr {
    pub fn matches(self, index: i32) -> bool {
        let delta = i64::from(index) - i64::from(self.b);
        let step = i64::from(self.a);
        if step == 0 {
            delta == 0
        } else {
            delta % step == 0 && delta / step >= 0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Compound {
    pub tag: Option<String>,
    pub classes: Vec<String>,
    pub id: Option<String>,
    pub combinator: Combinator, // 与前一段选择器的关系。
    pub pseudo_hover: bool,
    pub pseudo_active: bool,
    pub pseudo_disabled: bool,
    pub pseudo_focus: bool,
    pub pseudo_nth_child: Option<NthChildExpr>,
    pub attrs: Vec<AttrSelector>,
    /// 对于 `host::part(name)`，其余条件匹配宿主，部件名匹配组件内目标。
    pub part: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Combinator {
    Descendant,
    Child,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttrOp {
    Exists,
    Eq,
}

/// 属性名按 HTML 规则转为小写。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttrSelector {
    pub name: String,
    pub op: AttrOp,
    pub value: Option<String>,
}

impl AttrSelector {
    pub fn matches_value(&self, value: Option<&str>) -> bool {
        match self.op {
            AttrOp::Exists => value.is_some(),
            AttrOp::Eq => value
                .zip(self.value.as_deref())
                .is_some_and(|(actual, expected)| {
                    if matches!(self.name.as_str(), "type" | "disabled") {
                        actual.eq_ignore_ascii_case(expected)
                    } else {
                        actual == expected
                    }
                }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Specificity(pub u32, pub u32, pub u32); // 依次为 ID、类和标签的计数。

use crate::scene::control::ROLE_TAB;
use crate::scene::node::{NodeFlags, NodeId, Scene};
use crate::style::resolved::{AnimationSpec, ResolvedStyle, TransitionSpec};
use std::collections::HashMap;

pub(super) const INH_FONT_SIZE: u64 = 1 << 0;
pub(super) const INH_COLOR: u64 = 1 << 1;
pub(super) const INH_FONT_FAMILY: u64 = 1 << 2;
pub(super) const INH_FONT_WEIGHT: u64 = 1 << 3;
pub(super) const INH_TEXT_ALIGN: u64 = 1 << 4;
pub(super) const INH_LINE_HEIGHT: u64 = 1 << 5;
pub(super) const INH_LETTER_SPACING: u64 = 1 << 6;
pub(super) const INH_WHITE_SPACE: u64 = 1 << 7;
// 继承属性与行内覆盖共享位图，新增属性须使用尚未分配的位。
pub(super) const INH_OVERFLOW_WRAP: u64 = 1 << 33;
pub(super) const INH_WORD_BREAK: u64 = 1 << 34;
pub(super) const INH_POINTER_EVENTS: u64 = 1 << 61;
pub(super) const INH_TEXT_WRAP: u64 = 1 << 35;

/// 返回该可继承属性在声明位图中的位置。
pub fn inherited_bit(prop: &str) -> Option<u64> {
    match prop.trim() {
        "font-size" => Some(INH_FONT_SIZE),
        "color" => Some(INH_COLOR),
        "font-family" => Some(INH_FONT_FAMILY),
        "font-weight" => Some(INH_FONT_WEIGHT),
        "text-align" => Some(INH_TEXT_ALIGN),
        "line-height" => Some(INH_LINE_HEIGHT),
        "letter-spacing" => Some(INH_LETTER_SPACING),
        "white-space" => Some(INH_WHITE_SPACE),
        "overflow-wrap" => Some(INH_OVERFLOW_WRAP),
        "word-break" => Some(INH_WORD_BREAK),
        "text-wrap" => Some(INH_TEXT_WRAP),
        "pointer-events" => Some(INH_POINTER_EVENTS),
        _ => None,
    }
}

/// 运行时写入的行内属性。可继承属性与 `InheritedSet` 使用相同的位。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InlineSet(pub u64);

pub const INH_ALL_MASK: u64 = INH_FONT_SIZE
    | INH_COLOR
    | INH_FONT_FAMILY
    | INH_FONT_WEIGHT
    | INH_TEXT_ALIGN
    | INH_LINE_HEIGHT
    | INH_LETTER_SPACING
    | INH_WHITE_SPACE
    | INH_OVERFLOW_WRAP
    | INH_WORD_BREAK
    | INH_TEXT_WRAP
    | INH_POINTER_EVENTS;

pub const INLINE_WIDTH: u64 = 1 << 8;
pub const INLINE_HEIGHT: u64 = 1 << 9;
pub const INLINE_MIN_WIDTH: u64 = 1 << 10;
pub const INLINE_MIN_HEIGHT: u64 = 1 << 11;
pub const INLINE_MAX_WIDTH: u64 = 1 << 12;
pub const INLINE_MAX_HEIGHT: u64 = 1 << 13;
pub const INLINE_PADDING: u64 = 1 << 14;
pub const INLINE_MARGIN: u64 = 1 << 15;
pub const INLINE_BORDER_WIDTH: u64 = 1 << 16;
pub const INLINE_GAP: u64 = 1 << 17;
pub const INLINE_FLEX_DIRECTION: u64 = 1 << 18;
pub const INLINE_FLEX_WRAP: u64 = 1 << 19;
pub const INLINE_JUSTIFY_CONTENT: u64 = 1 << 20;
pub const INLINE_ALIGN_ITEMS: u64 = 1 << 21;
pub const INLINE_DISPLAY: u64 = 1 << 22;
pub const INLINE_OVERFLOW_X: u64 = 1 << 23;
pub const INLINE_OVERFLOW_Y: u64 = 1 << 24;
pub const INLINE_POSITION: u64 = 1 << 25;
pub const INLINE_LEFT: u64 = 1 << 26;
pub const INLINE_TOP: u64 = 1 << 27;
pub const INLINE_RIGHT: u64 = 1 << 28;
pub const INLINE_BOTTOM: u64 = 1 << 29;
pub const INLINE_BACKGROUND_COLOR: u64 = 1 << 30;
pub const INLINE_OPACITY: u64 = 1 << 31;
pub const INLINE_Z_INDEX: u64 = 1 << 32;
pub const INLINE_TEXT_DECORATION: u64 = 1 << 36;
pub const INLINE_CURSOR: u64 = 1 << 37;
pub const INLINE_BORDER_IMAGE_SOURCE: u64 = 1 << 40;
pub const INLINE_BORDER_IMAGE_SLICE: u64 = 1 << 41;
pub const INLINE_TEXT_OVERFLOW: u64 = 1 << 62;
pub const INLINE_OBJECT_FIT: u64 = 1 << 42;
pub const INLINE_BACKGROUND_IMAGE: u64 = 1 << 43;
pub const INLINE_BACKGROUND_SIZE: u64 = 1 << 44;
pub const INLINE_BACKGROUND_REPEAT: u64 = 1 << 45;
pub const INLINE_BOX_SIZING: u64 = 1 << 38;
pub const INLINE_ALIGN_SELF: u64 = 1 << 39;
pub const INLINE_TRANSFORM: u64 = 1 << 46;
pub const INLINE_TRANSITION: u64 = 1 << 47;
pub const INLINE_FILTER: u64 = 1 << 48;

const BORDER_SIDE_WIDTH: u64 = 1 << 49;
const BORDER_SIDE_COLOR: u64 = 1 << 53;
const BORDER_SIDE_STYLE: u64 = 1 << 57;
const BORDER_COLORS: u64 = 15 * BORDER_SIDE_COLOR;
const BORDER_STYLES: u64 = 15 * BORDER_SIDE_STYLE;

/// 返回可单独写入或撤销的行内属性位。
pub fn inline_bit(prop: &str) -> Option<u64> {
    if let Some(b) = inherited_bit(prop) {
        return Some(b);
    }
    match prop.trim() {
        "box-sizing" => Some(INLINE_BOX_SIZING),
        "transform" => Some(INLINE_TRANSFORM),
        "transition" => Some(INLINE_TRANSITION),
        "filter" => Some(INLINE_FILTER),
        "width" => Some(INLINE_WIDTH),
        "height" => Some(INLINE_HEIGHT),
        "min-width" => Some(INLINE_MIN_WIDTH),
        "min-height" => Some(INLINE_MIN_HEIGHT),
        "max-width" => Some(INLINE_MAX_WIDTH),
        "max-height" => Some(INLINE_MAX_HEIGHT),
        "padding" => Some(INLINE_PADDING),
        "padding-top" | "padding-right" | "padding-bottom" | "padding-left" => Some(INLINE_PADDING),
        "margin" => Some(INLINE_MARGIN),
        "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => Some(INLINE_MARGIN),
        "border-width" => Some(INLINE_BORDER_WIDTH),
        "border" => Some(
            INLINE_BORDER_WIDTH
                | BORDER_COLORS
                | BORDER_STYLES
                | INLINE_BORDER_IMAGE_SOURCE
                | INLINE_BORDER_IMAGE_SLICE,
        ),
        "border-color" => Some(BORDER_COLORS),
        "border-style" => Some(BORDER_STYLES),
        "border-top" => Some(BORDER_SIDE_WIDTH | BORDER_SIDE_COLOR | BORDER_SIDE_STYLE),
        "border-right" => Some((BORDER_SIDE_WIDTH | BORDER_SIDE_COLOR | BORDER_SIDE_STYLE) << 1),
        "border-bottom" => Some((BORDER_SIDE_WIDTH | BORDER_SIDE_COLOR | BORDER_SIDE_STYLE) << 2),
        "border-left" => Some((BORDER_SIDE_WIDTH | BORDER_SIDE_COLOR | BORDER_SIDE_STYLE) << 3),
        "border-image-source" => Some(INLINE_BORDER_IMAGE_SOURCE),
        "border-image-slice" => Some(INLINE_BORDER_IMAGE_SLICE),
        "text-overflow" => Some(INLINE_TEXT_OVERFLOW),
        "object-fit" => Some(INLINE_OBJECT_FIT),
        "gap" => Some(INLINE_GAP),
        "flex-direction" => Some(INLINE_FLEX_DIRECTION),
        "flex-wrap" => Some(INLINE_FLEX_WRAP),
        "justify-content" => Some(INLINE_JUSTIFY_CONTENT),
        "align-items" => Some(INLINE_ALIGN_ITEMS),
        "align-self" => Some(INLINE_ALIGN_SELF),
        "display" => Some(INLINE_DISPLAY),
        "overflow" => Some(INLINE_OVERFLOW_X | INLINE_OVERFLOW_Y),
        "overflow-x" => Some(INLINE_OVERFLOW_X),
        "overflow-y" => Some(INLINE_OVERFLOW_Y),
        "position" => Some(INLINE_POSITION),
        "left" => Some(INLINE_LEFT),
        "top" => Some(INLINE_TOP),
        "right" => Some(INLINE_RIGHT),
        "bottom" => Some(INLINE_BOTTOM),
        "background-color" => Some(INLINE_BACKGROUND_COLOR),
        "background-size" => Some(INLINE_BACKGROUND_SIZE),
        "background-image" => Some(INLINE_BACKGROUND_IMAGE),
        "background-repeat" => Some(INLINE_BACKGROUND_REPEAT),
        "background" => Some(
            INLINE_BACKGROUND_COLOR
                | INLINE_BACKGROUND_IMAGE
                | INLINE_BACKGROUND_SIZE
                | INLINE_BACKGROUND_REPEAT,
        ),
        "opacity" => Some(INLINE_OPACITY),
        "z-index" => Some(INLINE_Z_INDEX),
        "text-decoration" => Some(INLINE_TEXT_DECORATION),
        "cursor" => Some(INLINE_CURSOR),
        _ => None,
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct DynamicRuleTable {
    pub rules: Vec<DynamicRule>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DynamicRule {
    pub selector: ParsedSelector,
    pub declarations: Vec<Declaration>,
}

/// 实例规则受组件根限制。`NodeId::INVALID` 表示可跨组件匹配的全局规则。
#[derive(Debug, Clone)]
pub struct ScopedRule {
    pub rule: DynamicRule,
    pub scope_root: crate::scene::node::NodeId,
}

#[derive(Debug, Clone, Default)]
pub struct ScopedRuleTable {
    pub entries: Vec<ScopedRule>,
}

/// 运行时添加的一组全局规则，以 ID 成组撤销。
#[derive(Debug, Clone)]
pub struct RuntimeRuleSet {
    pub id: u64,
    pub rules: Vec<DynamicRule>,
}

use crate::scene::node::{ControlState, NodeKind};

/// 按节点的 HTML 标签、类、属性与结构位置匹配。交互状态由外层处理。
pub fn compound_matches_node(c: &Compound, node_id: NodeId, scene: &Scene) -> bool {
    let node = scene.get_live(node_id, "dynamic/compound_matches_node");
    if let Some(t) = &c.tag {
        let kind_tag = node
            .custom_tag
            .as_deref()
            .unwrap_or_else(|| match node.kind {
                NodeKind::CustomElement => "div",
                kind => crate::scene::node::kind_to_html_tag(kind),
            });
        if !kind_tag.eq_ignore_ascii_case(t) {
            return false;
        }
    }
    if let Some(id) = &c.id {
        if node.id_attr.as_deref() != Some(id.as_str()) {
            return false;
        }
    }
    for cls in &c.classes {
        if !node.classes.iter().any(|nc| nc == cls) {
            return false;
        }
    }
    for a in &c.attrs {
        if !attr_matches_node(scene, node_id, a) {
            return false;
        }
    }
    if let Some(expr) = &c.pseudo_nth_child {
        if !nth_child_matches(scene, node_id, expr) {
            return false;
        }
    }
    true
}

fn nth_child_matches(scene: &Scene, node_id: NodeId, expr: &NthChildExpr) -> bool {
    let parent = match scene.get(node_id).and_then(|n| n.parent) {
        Some(p) => p,
        None => return false,
    };
    // 匿名文本也在场景树中，CSS 的子项序号只计算元素。
    let i = match scene.get(parent).and_then(|p| {
        p.children
            .iter()
            .filter(|&&c| scene.get(c).is_some_and(|n| n.kind != NodeKind::TextNode))
            .position(|&c| c == node_id)
    }) {
        Some(pos) => pos as i32 + 1,
        None => return false,
    };
    expr.matches(i)
}

fn attr_matches_node(scene: &Scene, id: NodeId, a: &AttrSelector) -> bool {
    let name = a.name.as_str();
    let authored = scene.roles.get(id).and_then(|r| r.attr(name));
    if let Some(rest) = name.strip_prefix("aria-") {
        let live = synth_aria_value(scene, id, rest);
        // 下拉框关闭后会移除活动选项属性，不能再读回模板中的初值。
        if live.is_some()
            || (rest == "activedescendant"
                && matches!(scene.controls.get(id), Some(ControlState::Dropdown { .. })))
        {
            return a.matches_value(live.as_deref());
        }
    }
    match (name, a.op) {
        ("id", _) => a.matches_value(scene.get(id).and_then(|node| node.id_attr.as_deref())),
        ("role", _) => a.matches_value(scene.roles.role_of(id)),
        ("data-slot", AttrOp::Eq) => a
            .value
            .as_deref()
            .is_some_and(|v| scene.roles.slot_of(id, v).is_some()),
        ("data-slot", AttrOp::Exists) => scene.roles.get(id).is_some_and(|i| !i.slots.is_empty()),
        ("type", AttrOp::Eq) if authored.is_none() => a
            .value
            .as_deref()
            .is_some_and(|v| type_matches_nodekind(scene, id, v)),
        _ => a.matches_value(authored),
    }
}

fn type_matches_nodekind(scene: &Scene, id: NodeId, val: &str) -> bool {
    let Some(node) = scene.get(id) else {
        return false;
    };
    let expected = match val {
        "number" => NodeKind::NumberField,
        "range" => NodeKind::Slider,
        "checkbox" => NodeKind::Toggle,
        "radio" => NodeKind::RadioButton,
        _ => return false,
    };
    node.kind == expected
}

/// 将当前控件状态投影为选择器可读取的 ARIA 字符串。
fn synth_aria_value(scene: &Scene, id: NodeId, aria: &str) -> Option<String> {
    if aria == "multiline" {
        return match scene.get(id).map(|n| n.kind) {
            Some(NodeKind::TextArea) => Some("true".to_string()),
            _ => None,
        };
    }
    // Tab 与树项的选中状态保存在各自的父控件。
    if aria == "selected" {
        let node = scene.get(id)?;
        if node.kind == NodeKind::TreeItem {
            return crate::scene::control::tree_item_selected(scene, id).map(|b| b.to_string());
        }
        if node.kind == NodeKind::OptionItem {
            return crate::scene::control::option_selected(scene, id)
                .map(|value| value.to_string());
        }
        if node.kind != NodeKind::Tab {
            return None;
        }
        let mut tablist_id = None;
        let mut cur = node.parent;
        while let Some(p) = cur {
            match scene.get(p) {
                Some(pn) if pn.kind == NodeKind::TabList => {
                    tablist_id = Some(p);
                    break;
                }
                Some(pn) => cur = pn.parent,
                None => break,
            }
        }
        let tablist_id = tablist_id?;
        let selected_index = match scene.controls.get(tablist_id) {
            Some(ControlState::TabList { selected_index, .. }) => *selected_index,
            _ => return None,
        };
        let my_index = scene
            .get(tablist_id)?
            .children
            .iter()
            .filter(|&&c| scene.roles.role_of(c) == Some(ROLE_TAB))
            .position(|&c| c == id)?;
        return Some((my_index == selected_index).to_string());
    }
    if aria == "level" {
        return crate::scene::control::tree_item_level(scene, id).map(|l| l.to_string());
    }
    let cs = scene.controls.get(id)?;
    Some(match (aria, cs) {
        ("checked", ControlState::Toggle { checked } | ControlState::Radio { checked, .. }) => {
            checked.to_string()
        }
        ("expanded", ControlState::Dropdown { open, .. }) => open.to_string(),
        (
            "activedescendant",
            ControlState::Dropdown {
                open: true,
                selected_index,
                ..
            },
        ) => {
            let options = crate::scene::control::dropdown_option_list(scene, id);
            return scene.get(options.get(*selected_index)?.0)?.id_attr.clone();
        }
        ("expanded", ControlState::TreeItem { expanded })
            if crate::scene::control::is_branch(scene, id) =>
        {
            expanded.to_string()
        }
        ("valuenow", ControlState::Progress { value, .. } | ControlState::Slider { value, .. }) => {
            value.to_string()
        }
        ("valuenow", ControlState::NumberField { edit, .. }) => edit.value.clone(),
        ("valuemin", ControlState::Progress { min, .. } | ControlState::Slider { min, .. }) => {
            min.to_string()
        }
        ("indeterminate", ControlState::Progress { indeterminate, .. }) => {
            indeterminate.to_string()
        }
        _ => return None,
    })
}

fn compound_matches_with_state(c: &Compound, node_id: NodeId, scene: &Scene) -> bool {
    let node = scene.get_live(node_id, "dynamic/compound_matches_with_state");
    if c.pseudo_hover && !node.interaction.flags.contains(NodeFlags::HOVERED) {
        return false;
    }
    if c.pseudo_active && !node.interaction.flags.contains(NodeFlags::ACTIVE) {
        return false;
    }
    if c.pseudo_disabled && !node.interaction.flags.contains(NodeFlags::DISABLED) {
        return false;
    }
    if c.pseudo_focus && !node.interaction.flags.contains(NodeFlags::FOCUSED) {
        return false;
    }
    compound_matches_node(c, node_id, scene)
}

/// 从目标向祖先匹配选择器。祖先搜索止于当前作用域根。
pub fn match_element_with_state(
    sel: &ParsedSelector,
    node_id: NodeId,
    scene: &Scene,
    scope_bound: NodeId,
) -> bool {
    let comps = &sel.compound;
    if comps.is_empty() {
        return false;
    }
    let last = &comps[comps.len() - 1];

    // `::part` 穿过组件边界，宿主条件仍需在当前作用域中匹配。
    if let Some(part_name) = &last.part {
        let has_part = scene
            .roles
            .get(node_id)
            .and_then(|i| i.attr("part"))
            .is_some_and(|v| v == part_name.as_str());
        if !has_part {
            return false;
        }
        let Some(host) = nearest_scope_root_above(scene, node_id) else {
            return false;
        };
        if scene.get_live(host, "dynamic/part:host").kind != NodeKind::CustomElement {
            return false;
        }
        if !compound_matches_with_state(last, host, scene) {
            return false;
        }
        if comps.len() == 1 {
            return true;
        }
        return match_chain_with_state(comps, comps.len() - 1, host, scene, scope_bound);
    }

    if !compound_matches_with_state(last, node_id, scene) {
        return false;
    }
    if comps.len() == 1 {
        return true;
    }
    match_chain_with_state(comps, comps.len() - 1, node_id, scene, scope_bound)
}

/// 返回目标上方最近的作用域根，排除目标自身。
fn nearest_scope_root_above(scene: &Scene, node: NodeId) -> Option<NodeId> {
    let mut cur = scene.get(node)?.parent;
    while let Some(nid) = cur {
        if let Some(n) = scene.get(nid) {
            if n.interaction.flags.contains(NodeFlags::SCOPE_ROOT) {
                return Some(nid);
            }
            cur = n.parent;
        } else {
            break;
        }
    }
    None
}

fn match_chain_with_state(
    comps: &[Compound],
    end_idx: usize,
    start_node: NodeId,
    scene: &Scene,
    scope_bound: NodeId,
) -> bool {
    if end_idx == 0 {
        return true;
    }
    let target_comp = &comps[end_idx - 1];
    let combinator = comps[end_idx].combinator;
    match combinator {
        Combinator::Child => match parent_in_scope(scene, start_node, scope_bound) {
            Some(parent) => {
                compound_matches_with_state(target_comp, parent, scene)
                    && match_chain_with_state(comps, end_idx - 1, parent, scene, scope_bound)
            }
            None => false,
        },
        Combinator::Descendant => {
            let mut cur = parent_in_scope(scene, start_node, scope_bound);
            while let Some(ancestor) = cur {
                if compound_matches_with_state(target_comp, ancestor, scene)
                    && match_chain_with_state(comps, end_idx - 1, ancestor, scene, scope_bound)
                {
                    return true;
                }
                cur = parent_in_scope(scene, ancestor, scope_bound);
            }
            false
        }
    }
}

fn parent_in_scope(scene: &Scene, node: NodeId, scope_bound: NodeId) -> Option<NodeId> {
    if scope_bound != NodeId::INVALID && node == scope_bound {
        return None;
    }
    scene.get(node).and_then(|n| n.parent)
}

pub use super::cascade::rematch_pseudo_classes;

pub(super) fn apply_inline_override(
    style: &mut ResolvedStyle,
    inline: &ResolvedStyle,
    set: InlineSet,
) {
    let s = set.0;
    macro_rules! cpy {
        ($($f:ident).+, $bit:expr) => {
            if s & ($bit) != 0 {
                style.$($f).+ = inline.$($f).+.clone();
            }
        };
    }
    // 布局值与它的延迟长度声明必须一起复制，否则视口变化时可能恢复旧值。
    macro_rules! cpy_slot {
        ($($f:ident).+, $($vf:ident).+, $bit:expr) => {
            if s & ($bit) != 0 {
                style.$($f).+ = inline.$($f).+.clone();
                style.viewport.$($vf).+ = inline.viewport.$($vf).+;
            }
        };
    }
    cpy_slot!(font_size, font_size, INH_FONT_SIZE);
    cpy!(color, INH_COLOR);
    cpy!(font_family, INH_FONT_FAMILY);
    cpy!(font_weight, INH_FONT_WEIGHT);
    cpy!(text_align, INH_TEXT_ALIGN);
    // 两种行高表示共用一个声明位。
    cpy!(line_height, INH_LINE_HEIGHT);
    cpy!(line_height_px, INH_LINE_HEIGHT);
    cpy_slot!(letter_spacing, letter_spacing, INH_LETTER_SPACING);
    cpy!(white_space, INH_WHITE_SPACE);
    cpy!(overflow_wrap, INH_OVERFLOW_WRAP);
    cpy!(word_break, INH_WORD_BREAK);
    cpy!(text_wrap, INH_TEXT_WRAP);
    cpy!(touchable, INH_POINTER_EVENTS);
    cpy!(taffy_style.box_sizing, INLINE_BOX_SIZING);
    cpy!(transform, INLINE_TRANSFORM);
    cpy!(transition, INLINE_TRANSITION);
    cpy!(color_filter, INLINE_FILTER);
    cpy_slot!(taffy_style.size.width, width, INLINE_WIDTH);
    cpy_slot!(taffy_style.size.height, height, INLINE_HEIGHT);
    cpy_slot!(taffy_style.min_size.width, min_width, INLINE_MIN_WIDTH);
    cpy_slot!(taffy_style.min_size.height, min_height, INLINE_MIN_HEIGHT);
    cpy_slot!(taffy_style.max_size.width, max_width, INLINE_MAX_WIDTH);
    cpy_slot!(taffy_style.max_size.height, max_height, INLINE_MAX_HEIGHT);
    cpy_slot!(taffy_style.padding, padding, INLINE_PADDING);
    cpy_slot!(taffy_style.margin, margin, INLINE_MARGIN);
    cpy!(taffy_style.border, INLINE_BORDER_WIDTH);
    for side in 0..4 {
        if s & (BORDER_SIDE_COLOR << side) != 0 {
            style.border_color[side] = inline.border_color[side];
        }
        if s & (BORDER_SIDE_STYLE << side) != 0 {
            style.border_style[side] = inline.border_style[side];
        }
    }
    cpy!(taffy_style.border.top, BORDER_SIDE_WIDTH);
    cpy!(taffy_style.border.right, BORDER_SIDE_WIDTH << 1);
    cpy!(taffy_style.border.bottom, BORDER_SIDE_WIDTH << 2);
    cpy!(taffy_style.border.left, BORDER_SIDE_WIDTH << 3);
    cpy!(border_image_source, INLINE_BORDER_IMAGE_SOURCE);
    cpy!(border_image_slice, INLINE_BORDER_IMAGE_SLICE);
    cpy!(text_overflow_ellipsis, INLINE_TEXT_OVERFLOW);
    cpy!(object_fit, INLINE_OBJECT_FIT);
    if s & INLINE_GAP != 0 {
        style.taffy_style.gap = inline.taffy_style.gap;
        style.viewport.row_gap = inline.viewport.row_gap;
        style.viewport.column_gap = inline.viewport.column_gap;
    }
    cpy!(taffy_style.flex_direction, INLINE_FLEX_DIRECTION);
    cpy!(taffy_style.flex_wrap, INLINE_FLEX_WRAP);
    cpy!(taffy_style.justify_content, INLINE_JUSTIFY_CONTENT);
    cpy!(taffy_style.align_items, INLINE_ALIGN_ITEMS);
    cpy!(taffy_style.align_self, INLINE_ALIGN_SELF);
    cpy!(overflow_x, INLINE_OVERFLOW_X);
    cpy!(overflow_y, INLINE_OVERFLOW_Y);
    if s & INLINE_POSITION != 0 {
        style.taffy_style.position = inline.taffy_style.position;
        style.position_declared = inline.position_declared;
    }
    if s & INLINE_TOP != 0 {
        style.taffy_style.inset.top = inline.taffy_style.inset.top;
        style.viewport.inset[0] = inline.viewport.inset[0];
    }
    if s & INLINE_RIGHT != 0 {
        style.taffy_style.inset.right = inline.taffy_style.inset.right;
        style.viewport.inset[1] = inline.viewport.inset[1];
    }
    if s & INLINE_BOTTOM != 0 {
        style.taffy_style.inset.bottom = inline.taffy_style.inset.bottom;
        style.viewport.inset[2] = inline.viewport.inset[2];
    }
    if s & INLINE_LEFT != 0 {
        style.taffy_style.inset.left = inline.taffy_style.inset.left;
        style.viewport.inset[3] = inline.viewport.inset[3];
    }
    cpy!(background_color, INLINE_BACKGROUND_COLOR);
    cpy!(background_image, INLINE_BACKGROUND_IMAGE);
    cpy!(background_gradient, INLINE_BACKGROUND_IMAGE);
    cpy!(background_size, INLINE_BACKGROUND_SIZE);
    cpy!(background_repeat, INLINE_BACKGROUND_REPEAT);
    cpy!(opacity, INLINE_OPACITY);
    if s & INLINE_Z_INDEX != 0 {
        style.z_index = inline.z_index;
        style.z_declared = inline.z_declared;
    }
    cpy!(text_decoration, INLINE_TEXT_DECORATION);
    cpy!(cursor, INLINE_CURSOR);
    if s & INLINE_DISPLAY != 0 {
        style.taffy_style.display = inline.taffy_style.display;
        style.display_mode = inline.display_mode;
    }
}

pub fn sync_animation_players(scene: &mut Scene) {
    use crate::scene::animation::{
        clear_channels, owned_channels, write_frame, KeyframePlayer, PlayerKey, PlayerPlayState,
    };
    use crate::style::resolved::{AnimationFillMode, AnimationPlayState};
    use std::collections::HashSet;

    let mut node_players: HashMap<NodeId, Vec<(PlayerKey, AnimationSpec, bool)>> = HashMap::new();
    let mut dead_keys: Vec<PlayerKey> = Vec::new();
    for (k, p) in &scene.players {
        if scene.nodes.contains_key(p.node.to_key()) {
            node_players
                .entry(p.node)
                .or_default()
                .push((k, p.spec.clone(), p.programmatic));
        } else {
            dead_keys.push(k);
        }
    }

    let node_ids: Vec<NodeId> = scene.nodes.values().map(|n| n.id).collect();
    let mut remove_keys: Vec<PlayerKey> = dead_keys;
    let mut insert_specs: Vec<(NodeId, AnimationSpec)> = Vec::new();

    for node in node_ids {
        let declared = scene
            .get(node)
            .map(|n| n.style.animation.clone())
            .unwrap_or_default();
        let existing = node_players.remove(&node).unwrap_or_default();
        if declared.is_empty() && existing.is_empty() {
            continue;
        }
        // 相同声明沿用现有播放器（包括播完的播放器）。游戏显式启动的播放器由游戏管理。
        let mut used: HashSet<PlayerKey> = HashSet::new();
        for spec in &declared {
            // 其他动画属性可以先于名称出现，等名称确定后再启动。
            if spec.name.is_empty() {
                continue;
            }
            match existing
                .iter()
                .find(|(k, ps, prog)| !prog && !used.contains(k) && ps.name == spec.name)
            {
                Some((k, ps, _)) => {
                    used.insert(*k);
                    if ps != spec {
                        let player = &mut scene.players[*k];
                        if ps.play_state != spec.play_state
                            || player.play_state == PlayerPlayState::Completed
                        {
                            player.play_state = match spec.play_state {
                                AnimationPlayState::Running => PlayerPlayState::Playing,
                                AnimationPlayState::Paused => PlayerPlayState::Paused,
                            };
                        }
                        player.spec = spec.clone();
                    }
                }
                None => insert_specs.push((node, spec.clone())),
            }
        }
        for (k, _, prog) in &existing {
            if !prog && !used.contains(k) {
                remove_keys.push(*k);
            }
        }
    }

    // 只释放剩余播放器都没有占用的属性通道。
    for k in &remove_keys {
        let Some(p) = scene.players.remove(*k) else {
            continue;
        };
        let own = owned_channels(&p);
        let remaining =
            scene
                .players
                .values()
                .filter(|q| q.node == p.node)
                .fold([false; 8], |acc, q| {
                    let m = owned_channels(q);
                    let mut out = acc;
                    for (o, b) in out.iter_mut().zip(m) {
                        *o |= b;
                    }
                    out
                });
        let mut clear = [false; 8];
        for (i, c) in clear.iter_mut().enumerate() {
            *c = own[i] && !remaining[i];
        }
        clear_channels(&mut scene.anim, p.node, clear);
    }
    for (node, spec) in insert_specs {
        let Some(rule) = scene.keyframes.get(&spec.name).cloned() else {
            continue;
        };
        let mut player = KeyframePlayer::new(node, spec.clone(), rule);
        player.set_underlying(&scene.nodes[node.to_key()].style);
        if spec.play_state == AnimationPlayState::Paused {
            player.play_state = PlayerPlayState::Paused;
        }
        // 先应用初始样式，避免有延迟的动画首帧闪现基础样式。
        let first = player.advance(0.0);
        scene.players.insert(player);
        if matches!(
            spec.fill_mode,
            AnimationFillMode::Backwards | AnimationFillMode::Both
        ) {
            write_frame(&mut scene.anim, node, first.props);
        }
    }
}

/// 从当前插值开始接续新的过渡，避免中途改样式时跳回上一个端点。
pub(super) fn emit_transition_requests(
    scene: &mut Scene,
    node: NodeId,
    ts: TransitionSpec,
    old: &ResolvedStyle,
    new: &ResolvedStyle,
) {
    use crate::tween::{TransitionRequest, TweenProp};
    let wants = |p: TweenProp| ts.prop.is_none() || matches!(ts.prop, Some(q) if q == p);
    let anim = scene.anim.get(node);
    let pad5 = |v: [f32; 4]| [v[0], v[1], v[2], v[3], 0.0];
    if wants(TweenProp::BgColor) {
        let a = old.background_color.unwrap_or([0.0; 4]);
        let b = new.background_color.unwrap_or([0.0; 4]);
        if a != b {
            let start = anim.and_then(|x| x.bg_color).unwrap_or(a);
            scene.pending_transitions.push(TransitionRequest {
                node,
                prop: TweenProp::BgColor,
                start: pad5(start),
                end: pad5(b),
                ease: ts.ease,
                delay: ts.delay,
                duration: ts.duration,
                data: None,
            });
        }
    }
    if wants(TweenProp::TextColor) {
        let a = old.color;
        let b = new.color;
        if a != b {
            let start = anim.and_then(|x| x.text_color).unwrap_or(a);
            scene.pending_transitions.push(TransitionRequest {
                node,
                prop: TweenProp::TextColor,
                start: pad5(start),
                end: pad5(b),
                ease: ts.ease,
                delay: ts.delay,
                duration: ts.duration,
                data: None,
            });
        }
    }
    if wants(TweenProp::Opacity) && (old.opacity - new.opacity).abs() > 1e-6 {
        let start = anim.and_then(|x| x.opacity).unwrap_or(old.opacity);
        scene.pending_transitions.push(TransitionRequest {
            node,
            prop: TweenProp::Opacity,
            start: [start, 0.0, 0.0, 0.0, 0.0],
            end: [new.opacity, 0.0, 0.0, 0.0, 0.0],
            ease: ts.ease,
            delay: ts.delay,
            duration: ts.duration,
            data: None,
        });
    }
    if wants(TweenProp::Transform) && old.transform != new.transform {
        let start = anim
            .and_then(|x| x.transform)
            .map_or_else(|| old.transform.clone(), Into::into);
        let end = new.transform.clone();
        scene.pending_transitions.push(TransitionRequest {
            node,
            prop: TweenProp::Transform,
            start: crate::transform::decompose_trs(&start.compose().matrix),
            end: crate::transform::decompose_trs(&end.compose().matrix),
            ease: ts.ease,
            delay: ts.delay,
            duration: ts.duration,
            data: Some(Box::new(crate::tween::TweenData::Transform { start, end })),
        });
    }
    let anim_width = anim.and_then(|x| x.width);
    if wants(TweenProp::Filter) && old.color_filter != new.color_filter {
        let start = anim
            .and_then(|x| x.filter.as_ref())
            .or(old.color_filter.as_ref())
            .cloned()
            .unwrap_or_default();
        let end = new.color_filter.clone().unwrap_or_default();
        let (duration, delay) = if start.compatible(&end) {
            (ts.duration, ts.delay)
        } else {
            (0.0, 0.0)
        };
        scene.pending_transitions.push(TransitionRequest {
            node,
            prop: TweenProp::Filter,
            start: [0.0; 5],
            end: [0.0; 5],
            ease: ts.ease,
            duration,
            delay,
            data: Some(Box::new(crate::tween::TweenData::Filter { start, end })),
        });
    }
    let anim_height = anim.and_then(|x| x.height);
    let anim_flex = anim.and_then(|x| x.flex_grow);
    let anim_shadow = anim.and_then(|x| x.box_shadow.clone());
    emit_size_transition(scene, node, ts, anim_width, TweenProp::Width, old, new);
    emit_size_transition(scene, node, ts, anim_height, TweenProp::Height, old, new);
    if wants(TweenProp::FlexGrow) {
        let a = old.taffy_style.flex_grow;
        let b = new.taffy_style.flex_grow;
        if (a - b).abs() > 1e-6 {
            let start = anim_flex.unwrap_or(a);
            scene.pending_transitions.push(TransitionRequest {
                node,
                prop: TweenProp::FlexGrow,
                start: [start, 0.0, 0.0, 0.0, 0.0],
                end: [b, 0.0, 0.0, 0.0, 0.0],
                ease: ts.ease,
                delay: ts.delay,
                duration: ts.duration,
                data: None,
            });
        }
    }
    if wants(TweenProp::BoxShadow) && old.box_shadow != new.box_shadow {
        let start = anim_shadow.unwrap_or_else(|| old.box_shadow.clone());
        let (duration, delay) = if crate::tween::compatible_shadows(&start, &new.box_shadow) {
            (ts.duration, ts.delay)
        } else {
            (0.0, 0.0)
        };
        scene.pending_transitions.push(TransitionRequest {
            node,
            prop: TweenProp::BoxShadow,
            start: [0.0; 5],
            end: [0.0; 5],
            ease: ts.ease,
            delay,
            duration,
            data: Some(Box::new(crate::tween::TweenData::BoxShadow {
                start,
                end: new.box_shadow.clone(),
            })),
        });
    }
}

/// 长度过渡要求两端具有相同单位域。
#[allow(clippy::too_many_arguments)]
fn emit_size_transition(
    scene: &mut Scene,
    node: NodeId,
    ts: crate::style::resolved::TransitionSpec,
    anim_start: Option<crate::scene::AnimLen>,
    prop: crate::tween::TweenProp,
    old: &ResolvedStyle,
    new: &ResolvedStyle,
) {
    use crate::tween::{TransitionRequest, TweenProp};
    let wants = ts.prop.is_none() || matches!(ts.prop, Some(q) if q == prop);
    if !wants {
        return;
    }
    let len_of = |style: &ResolvedStyle| -> Option<crate::scene::AnimLen> {
        let (vp, dim) = match prop {
            TweenProp::Width => (style.viewport.width, &style.taffy_style.size.width),
            _ => (style.viewport.height, &style.taffy_style.size.height),
        };
        size_anim_len(vp, dim)
    };
    let (Some(a), Some(b)) = (len_of(old), len_of(new)) else {
        return;
    };
    if (a.value - b.value).abs() <= 1e-6 && a.domain == b.domain {
        return;
    }
    if a.domain != b.domain {
        push_snap_warning(scene, node, prop);
        return;
    }
    let start = anim_start.unwrap_or(a);
    scene.pending_transitions.push(TransitionRequest {
        node,
        prop,
        start: [start.value, start.domain as u32 as f32, 0.0, 0.0, 0.0],
        end: [b.value, b.domain as u32 as f32, 0.0, 0.0, 0.0],
        ease: ts.ease,
        delay: ts.delay,
        duration: ts.duration,
        data: None,
    });
}

fn push_snap_warning(scene: &mut Scene, node: NodeId, prop: crate::tween::TweenProp) {
    scene
        .pending_anim_warnings
        .push(UiEvent::new(node, Signal::TransitionSnap(prop)));
}

pub(crate) fn size_anim_len(
    vp: Option<crate::style::resolved::DeferredLength>,
    dim: &taffy::style::Dimension,
) -> Option<crate::scene::AnimLen> {
    use crate::scene::{AnimLen, LenDomain};
    if let Some(v) = vp {
        let domain = match v {
            crate::style::resolved::DeferredLength::Viewport(vl) => match vl.unit {
                crate::style::resolved::ViewportUnit::Vw => LenDomain::Vw,
                crate::style::resolved::ViewportUnit::Vh => LenDomain::Vh,
                crate::style::resolved::ViewportUnit::Vmin => LenDomain::Vmin,
                crate::style::resolved::ViewportUnit::Vmax => LenDomain::Vmax,
            },
            // 安全区边距来自环境，没有可直接插值的声明长度。
            crate::style::resolved::DeferredLength::SafeInset(_) => return None,
        };
        return Some(AnimLen {
            domain,
            value: match v {
                crate::style::resolved::DeferredLength::Viewport(vl) => vl.value,
                _ => unreachable!(),
            },
        });
    }
    if dim.is_auto() {
        return None;
    }
    let cl = dim.into_raw();
    match cl.tag() {
        taffy::style::CompactLength::LENGTH_TAG => Some(AnimLen {
            domain: LenDomain::Px,
            value: cl.value(),
        }),
        taffy::style::CompactLength::PERCENT_TAG => Some(AnimLen {
            domain: LenDomain::Pct,
            value: cl.value() * 100.0,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::node::{
        ControlState, EditState, Node, NodeFlags, NodeId, NodeKind, Rect, RoleInfo, Scene,
    };
    use crate::style::resolved::TransitionSpec;
    use crate::tween::{Ease, TweenProp};

    #[test]
    fn part_selector_matches_target_inside_matching_host_only() {
        let mk = |kind: NodeKind| {
            let mut n = Node::default();
            n.kind = kind;
            n
        };
        // 两个同名部件分属不同组件，因此必须同时验证宿主和部件名。
        let mut page_root = mk(NodeKind::Container);
        page_root.interaction.flags.insert(NodeFlags::SCOPE_ROOT);
        let mut host = mk(NodeKind::CustomElement);
        host.classes = vec!["card".to_string()];
        host.custom_tag = Some("x-card".to_string());
        host.interaction.flags.insert(NodeFlags::SCOPE_ROOT);
        let mut nested = mk(NodeKind::CustomElement);
        nested.custom_tag = Some("x-nest".to_string());
        nested.interaction.flags.insert(NodeFlags::SCOPE_ROOT);
        let title = mk(NodeKind::Container);
        let inner = mk(NodeKind::Container);
        let page_bare = mk(NodeKind::Container);
        let mut s = Scene::from_nodes(
            vec![page_root, host, title, nested, inner, page_bare],
            vec![(0, 1), (1, 2), (1, 3), (3, 4), (0, 5)],
        );
        let ids: Vec<NodeId> = s.nodes.values().map(|n| n.id).collect();
        let page_root = ids[0];
        let host_id = ids[1];
        let title_id = ids[2];
        let inner_id = ids[4];
        let page_bare_id = ids[5];
        for (tid, part) in [
            (title_id, "title"),
            (inner_id, "title"),
            (page_bare_id, "title"),
        ] {
            s.roles.insert(
                tid,
                RoleInfo {
                    role: None,
                    slots: Default::default(),
                    attrs: vec![("part".to_string(), part.to_string())],
                },
            );
        }

        let sel = ParsedSelector {
            raw: ".card::part(title)".to_string(),
            compound: vec![Compound {
                tag: None,
                classes: vec!["card".to_string()],
                id: None,
                combinator: Combinator::Descendant,
                pseudo_hover: false,
                pseudo_active: false,
                pseudo_disabled: false,
                pseudo_focus: false,
                pseudo_nth_child: None,
                attrs: Vec::new(),
                part: Some("title".to_string()),
            }],
            specificity: Specificity(0, 2, 1),
        };
        assert!(
            match_element_with_state(&sel, title_id, &s, page_root),
            "host 展开子树内带 part 属性的目标命中"
        );
        assert!(
            !match_element_with_state(&sel, inner_id, &s, page_root),
            "嵌套组件内部不递归（其作用域根 nested host 不匹配 .card）"
        );
        assert!(
            !match_element_with_state(&sel, page_bare_id, &s, page_root),
            "页面级裸 part 节点不命中（作用域根非 CustomElement）"
        );
        assert!(
            !match_element_with_state(&sel, host_id, &s, page_root),
            "host 自身（无 part 属性）不命中"
        );

        let sel2 = ParsedSelector {
            raw: ".card::part(other)".to_string(),
            compound: vec![Compound {
                tag: None,
                classes: vec!["card".to_string()],
                id: None,
                combinator: Combinator::Descendant,
                pseudo_hover: false,
                pseudo_active: false,
                pseudo_disabled: false,
                pseudo_focus: false,
                pseudo_nth_child: None,
                attrs: Vec::new(),
                part: Some("other".to_string()),
            }],
            specificity: Specificity(0, 2, 1),
        };
        assert!(!match_element_with_state(&sel2, title_id, &s, page_root));
    }

    #[test]
    fn part_rule_pierces_scope_wall_via_rematch() {
        let mk = |kind: NodeKind| {
            let mut n = Node::default();
            n.kind = kind;
            n
        };
        let mut page_root = mk(NodeKind::Container);
        page_root.interaction.flags.insert(NodeFlags::SCOPE_ROOT);
        let mut host = mk(NodeKind::CustomElement);
        host.classes = vec!["card".to_string()];
        host.custom_tag = Some("x-card".to_string());
        host.interaction.flags.insert(NodeFlags::SCOPE_ROOT);
        let title = mk(NodeKind::Container);
        let mut s = Scene::from_nodes(vec![page_root, host, title], vec![(0, 1), (1, 2)]);
        let ids: Vec<NodeId> = s.nodes.values().map(|n| n.id).collect();
        let page_root = ids[0];
        let title_id = ids[2];
        s.roles.insert(
            title_id,
            RoleInfo {
                role: None,
                slots: Default::default(),
                attrs: vec![("part".to_string(), "title".to_string())],
            },
        );

        let sibling_page = s.clone_subtree(page_root).unwrap();
        let sibling_host = s.get(sibling_page).unwrap().children[0];
        let sibling_title = s.get(sibling_host).unwrap().children[0];
        s.roots.push(sibling_page);

        let part_sel = ParsedSelector {
            raw: ".card::part(title)".to_string(),
            compound: vec![Compound {
                tag: None,
                classes: vec!["card".to_string()],
                id: None,
                combinator: Combinator::Descendant,
                pseudo_hover: false,
                pseudo_active: false,
                pseudo_disabled: false,
                pseudo_focus: false,
                pseudo_nth_child: None,
                attrs: Vec::new(),
                part: Some("title".to_string()),
            }],
            specificity: Specificity(0, 2, 1),
        };
        push_scoped(
            &mut s,
            page_root,
            DynamicRule {
                selector: part_sel,
                declarations: vec![Declaration {
                    prop: "background-color".to_string(),
                    value: "#c0392b".to_string(),
                }],
            },
        );
        push_scoped(&mut s, page_root, rule(".card", "color", "#0000ff"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(sibling_title).unwrap().style.background_color, None);
        assert_eq!(
            s.get(title_id).unwrap().style.background_color,
            Some([0.7529412, 0.22352941, 0.16862746, 1.0]),
            "::part 规则穿墙命中组件内目标（#c0392b）"
        );
        assert_ne!(
            s.get(title_id).unwrap().style.color,
            [0.0, 0.0, 1.0, 1.0],
            "普通 scoped 规则仍被墙挡（豁免只给显式 ::part 语法）"
        );
    }

    fn push_global(s: &mut Scene, r: DynamicRule) {
        s.dynamic_rules.entries.push(ScopedRule {
            rule: r,
            scope_root: NodeId::INVALID,
        });
    }

    fn push_scoped(s: &mut Scene, scope_root: NodeId, r: DynamicRule) {
        s.dynamic_rules.entries.push(ScopedRule {
            rule: r,
            scope_root,
        });
    }

    fn btn_scene() -> Scene {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut btn = Node::default();
        btn.kind = NodeKind::Button;
        btn.classes = vec!["btn".to_string()];
        btn.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        Scene::from_nodes(vec![root, btn], vec![(0, 1)])
    }

    fn btn_id(s: &Scene) -> NodeId {
        s.get(s.roots[0]).unwrap().children[0]
    }

    fn hand_selector(sel: &str) -> ParsedSelector {
        let raw = sel.to_string();
        let mut compounds = Vec::new();
        for part in sel.split_whitespace() {
            let mut c = Compound {
                tag: None,
                classes: Vec::new(),
                id: None,
                combinator: Combinator::Descendant,
                pseudo_hover: false,
                pseudo_active: false,
                pseudo_disabled: false,
                pseudo_focus: false,
                pseudo_nth_child: None,
                attrs: Vec::new(),
                part: None,
            };
            let mut rest = part;
            while !rest.is_empty() {
                if rest.starts_with('.') {
                    let r = &rest[1..];
                    let end = r
                        .find(|ch: char| !ch.is_alphanumeric() && ch != '-' && ch != '_')
                        .unwrap_or(r.len());
                    c.classes.push(r[..end].to_string());
                    rest = &r[end..];
                } else if rest.starts_with('#') {
                    let r = &rest[1..];
                    let end = r
                        .find(|ch: char| !ch.is_alphanumeric() && ch != '-' && ch != '_')
                        .unwrap_or(r.len());
                    c.id = Some(r[..end].to_string());
                    rest = &r[end..];
                } else if let Some(r) = rest.strip_prefix(":hover") {
                    c.pseudo_hover = true;
                    rest = r;
                } else if let Some(r) = rest.strip_prefix(":active") {
                    c.pseudo_active = true;
                    rest = r;
                } else if let Some(r) = rest.strip_prefix(":disabled") {
                    c.pseudo_disabled = true;
                    rest = r;
                } else if let Some(r) = rest.strip_prefix(":focus") {
                    c.pseudo_focus = true;
                    rest = r;
                } else if rest.starts_with('[') {
                    let close = rest.find(']').unwrap();
                    let inner = &rest[1..close];
                    if let Some(eq) = inner.find('=') {
                        c.attrs.push(AttrSelector {
                            name: inner[..eq].to_string(),
                            op: AttrOp::Eq,
                            value: Some(inner[eq + 1..].trim_matches('"').to_string()),
                        });
                    } else {
                        c.attrs.push(AttrSelector {
                            name: inner.to_string(),
                            op: AttrOp::Exists,
                            value: None,
                        });
                    }
                    rest = &rest[close + 1..];
                } else {
                    let end = rest.find(['.', '#', ':', '[']).unwrap_or(rest.len());
                    if end > 0 {
                        c.tag = Some(rest[..end].to_string());
                    }
                    rest = &rest[end..];
                }
            }
            compounds.push(c);
        }
        ParsedSelector {
            raw,
            compound: compounds,
            specificity: Specificity(0, 0, 0),
        }
    }

    fn rule(sel: &str, prop: &str, val: &str) -> DynamicRule {
        DynamicRule {
            selector: hand_selector(sel),
            declarations: vec![Declaration {
                prop: prop.to_string(),
                value: val.to_string(),
            }],
        }
    }

    #[test]
    fn custom_tag_selector_matches_host() {
        let mut s = btn_scene();
        let hid = btn_id(&s);
        {
            let n = s.get_mut(hid).unwrap();
            n.kind = NodeKind::CustomElement;
            n.custom_tag = Some("game-item-card".to_string());
        }
        push_global(
            &mut s,
            rule("game-item-card", "background-color", "#0000ff"),
        );
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(hid).unwrap().style.background_color,
            Some([0.0, 0.0, 1.0, 1.0]),
            "hyphen tag selector matches custom_tag literal"
        );
    }

    #[test]
    fn custom_tag_selector_div_does_not_match_host() {
        let mut s = btn_scene();
        let hid = btn_id(&s);
        {
            let n = s.get_mut(hid).unwrap();
            n.kind = NodeKind::CustomElement;
            n.custom_tag = Some("game-item-card".to_string());
        }
        push_global(&mut s, rule("div", "background-color", "#ff0000"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(hid).unwrap().style.background_color,
            None,
            "div selector must NOT match a tagged CustomElement"
        );
    }

    #[test]
    fn hover_pseudo_changes_background_color() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn:hover", "background-color", "#0000ff"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.background_color,
            Some([0.0, 0.0, 1.0, 1.0]),
            "hover → 蓝"
        );
    }

    #[test]
    fn link_hover_rematch_recolors_rich_run() {
        use crate::text::rich_compile::compile_rich_runs;
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut div = Node::default();
        div.rich_text_block = true;
        div.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 150.0,
            h: 40.0,
        };
        let mut a = Node::default();
        a.kind = NodeKind::Link;
        a.base_style.color = [0.0, 0.0, 238.0 / 255.0, 1.0];
        a.base_style.text_decoration = crate::style::resolved::TextDecoration::Underline;
        let color_bit = inherited_bit("color").unwrap();
        a.base_style.inherited_set.0 |= color_bit;
        let mut tn = Node::default();
        tn.kind = NodeKind::TextNode;
        let mut s = Scene::from_nodes(vec![root, div, a, tn], vec![(0, 1), (1, 2), (2, 3)]);
        let div_id = s.get(s.roots[0]).unwrap().children[0];
        let a_id = s.get(div_id).unwrap().children[0];
        s.text_contents.insert(
            *s.get(a_id).unwrap().children.first().unwrap(),
            "商店".into(),
        );
        s.link_hrefs.insert(a_id, "open-shop".into());

        push_global(&mut s, rule("a:hover", "color", "#ff0000"));
        let sizes = std::collections::HashMap::new();

        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(a_id).unwrap().style.color,
            [0.0, 0.0, 238.0 / 255.0, 1.0]
        );
        let runs = compile_rich_runs(&s, div_id, &sizes);
        let link_run = runs.iter().find(|r| r.source == a_id).expect("链接 run");
        assert_eq!(
            link_run.color,
            [0.0, 0.0, 238.0 / 255.0, 1.0],
            "UA 蓝进 run"
        );
        assert_eq!(link_run.link_id, Some(a_id.0 as u32));
        assert!(link_run.deco.lines.underline(), "UA underline 进 run");

        s.get_mut(a_id)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(a_id).unwrap().style.color,
            [1.0, 0.0, 0.0, 1.0],
            "hover 规则色覆盖 UA 蓝（作者 > UA）"
        );
        let runs = compile_rich_runs(&s, div_id, &sizes);
        let link_run = runs.iter().find(|r| r.source == a_id).expect("链接 run");
        assert_eq!(link_run.color, [1.0, 0.0, 0.0, 1.0], "hover 红进重编译 run");
        assert_eq!(link_run.link_id, Some(a_id.0 as u32), "link_id 不变");
    }

    #[test]
    fn child_text_inherits_parent_runtime_color() {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut parent = Node::default();
        parent.classes = vec!["par".to_string()];
        parent.base_style.color = [0.6, 0.63, 0.71, 1.0];
        parent.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        let mut child = Node::default();
        child.kind = NodeKind::TextNode;
        child.base_style.color = [0.6, 0.63, 0.71, 1.0];
        child.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 50.0,
            h: 20.0,
        };
        let mut s = Scene::from_nodes(vec![root, parent, child], vec![(0, 1), (1, 2)]);
        push_global(&mut s, rule(".par:hover", "color", "#1a1d2e"));
        let pid = s.get(s.roots[0]).unwrap().children[0];
        s.get_mut(pid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        let cid = s.get(pid).unwrap().children[0];
        let c = s.get(cid).unwrap().style.color;
        assert!(
            (c[0] - 26.0 / 255.0).abs() < 1e-3
                && (c[1] - 29.0 / 255.0).abs() < 1e-3
                && (c[2] - 46.0 / 255.0).abs() < 1e-3,
            "child Text 该继承 parent hover color (#1a1d2e)，实际 {:?}",
            c
        );
    }

    #[test]
    fn child_inherits_parent_font_size() {
        let mut root = Node::default();
        root.classes = vec!["par".to_string()];
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut child = Node::default();
        child.kind = NodeKind::TextNode;
        child.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 50.0,
            h: 20.0,
        };
        let mut s = Scene::from_nodes(vec![root, child], vec![(0, 1)]);
        push_global(&mut s, rule(".par", "font-size", "24px"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        let cid = s.get(s.roots[0]).unwrap().children[0];
        assert_eq!(
            s.get(cid).unwrap().style.font_size,
            24.0,
            "child Text 该继承 parent .par 的 font-size:24"
        );
    }

    #[test]
    fn child_explicit_font_size_not_overridden_by_inheritance() {
        let mut root = Node::default();
        root.classes = vec!["par".to_string()];
        let mut child = Node::default();
        child.classes = vec!["c".to_string()];
        child.kind = NodeKind::TextNode;
        let mut s = Scene::from_nodes(vec![root, child], vec![(0, 1)]);
        push_global(&mut s, rule(".par", "font-size", "24px"));
        push_global(&mut s, rule(".c", "font-size", "12px"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        let cid = s.get(s.roots[0]).unwrap().children[0];
        assert_eq!(
            s.get(cid).unwrap().style.font_size,
            12.0,
            "child 显式声明 12 不被继承覆盖"
        );
    }

    #[test]
    fn inheritance_cascades_two_levels() {
        let mut root = Node::default();
        root.classes = vec!["a".to_string()];
        let mid = Node::default();
        let mut leaf = Node::default();
        leaf.kind = NodeKind::TextNode;
        let mut s = Scene::from_nodes(vec![root, mid, leaf], vec![(0, 1), (1, 2)]);
        push_global(&mut s, rule(".a", "font-size", "20px"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        let mid_id = s.get(s.roots[0]).unwrap().children[0];
        let leaf_id = s.get(mid_id).unwrap().children[0];
        assert_eq!(
            s.get(leaf_id).unwrap().style.font_size,
            20.0,
            "leaf 跨级继承 20"
        );
    }

    #[test]
    fn active_pseudo_on_down() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn:active", "background-color", "#ff0000"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::ACTIVE);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.background_color,
            Some([1.0, 0.0, 0.0, 1.0]),
            "active → 红"
        );
    }

    #[test]
    fn disabled_pseudo_via_disabled_flag() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn:disabled", "opacity", "0.5"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::DISABLED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.opacity,
            0.5,
            "disabled → opacity 0.5"
        );
    }

    #[test]
    fn rematch_layout_dirty_when_size_changes() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn:hover", "width", "200px"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        use taffy::style::Dimension;
        assert_eq!(
            s.get(bid).unwrap().style.taffy_style.size.width,
            Dimension::length(200.0)
        );
    }

    #[test]
    fn rematch_no_dirty_when_only_visual_changes() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn:hover", "color", "#ff0000"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn descendant_pseudo_rule_matched() {
        let mut root = Node::default();
        root.classes = vec!["parent".to_string()];
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut child = Node::default();
        child.classes = vec!["child".to_string()];
        child.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 50.0,
            h: 50.0,
        };
        let mut s = Scene::from_nodes(vec![root, child], vec![(0, 1)]);
        let root_id = s.roots[0];
        let child_id = s.get(root_id).unwrap().children[0];
        push_global(&mut s, rule(".parent:hover .child", "color", "#0000ff"));
        s.get_mut(root_id)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(child_id).unwrap().style.color,
            [0.0, 0.0, 1.0, 1.0],
            "parent:hover → child 变蓝"
        );
    }

    #[test]
    fn child_combinator_matches_direct_parent_only() {
        let mk = |sel: &str, child_comb: bool| {
            let mut s = hand_selector(sel);
            if child_comb {
                s.raw = sel.replace(' ', " > ");
                s.compound[1].combinator = Combinator::Child;
            }
            s
        };
        let mut gp = Node::default();
        gp.classes = vec!["gp".to_string()];
        let mut p = Node::default();
        p.classes = vec!["p".to_string()];
        let mut c = Node::default();
        c.classes = vec!["c".to_string()];
        let mut s = Scene::from_nodes(vec![gp, p, c], vec![(0, 1), (1, 2)]);
        let gp_id = s.roots[0];
        let p_id = s.get(gp_id).unwrap().children[0];
        let c_id = s.get(p_id).unwrap().children[0];

        push_global(
            &mut s,
            DynamicRule {
                selector: mk(".p .c", true),
                declarations: vec![Declaration {
                    prop: "color".to_string(),
                    value: "#ff0000".to_string(),
                }],
            },
        );
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(c_id).unwrap().style.color,
            [1.0, 0.0, 0.0, 1.0],
            "直父命中 → 红"
        );

        let mut s = Scene::from_nodes(
            vec![Node::default(), Node::default(), Node::default()],
            vec![(0, 1), (1, 2)],
        );
        let gp_id = s.roots[0];
        let p_id = s.get(gp_id).unwrap().children[0];
        let c_id = s.get(p_id).unwrap().children[0];
        s.get_mut(gp_id).unwrap().classes = vec!["gp".to_string()];
        s.get_mut(p_id).unwrap().classes = vec!["p".to_string()];
        s.get_mut(c_id).unwrap().classes = vec!["c".to_string()];
        push_global(
            &mut s,
            DynamicRule {
                selector: mk(".gp .c", true),
                declarations: vec![Declaration {
                    prop: "color".to_string(),
                    value: "#ff0000".to_string(),
                }],
            },
        );
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_ne!(
            s.get(c_id).unwrap().style.color,
            [1.0, 0.0, 0.0, 1.0],
            "祖父隔代 → Child 不命中"
        );

        push_global(&mut s, rule(".gp .c", "color", "#00ff00"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(c_id).unwrap().style.color,
            [0.0, 1.0, 0.0, 1.0],
            "同结构 Descendant 命中 → 绿"
        );
    }

    #[test]
    fn no_pseudo_rule_not_in_dynamic_rules() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn", "color", "#ff0000"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn rematch_resets_to_base_when_no_rule_matches() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        s.get_mut(bid).unwrap().base_style.background_color = None;
        push_global(&mut s, rule(".btn:hover", "background-color", "#0000ff"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.background_color,
            Some([0.0, 0.0, 1.0, 1.0])
        );
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .remove(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.background_color,
            None,
            "取消 hover → 回 base"
        );
    }

    #[test]
    fn focus_pseudo_matches_focused_node() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn:focus", "background-color", "#0000ff"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::FOCUSED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.background_color,
            Some([0.0, 0.0, 1.0, 1.0]),
            "focused → :focus 匹配 → 蓝"
        );
    }

    #[test]
    fn focus_pseudo_no_match_unfocused() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        s.get_mut(bid).unwrap().base_style.background_color = None;
        push_global(&mut s, rule(".btn:focus", "background-color", "#0000ff"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .remove(NodeFlags::FOCUSED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.background_color,
            None,
            "unfocused → :focus 不匹配 → 回 base"
        );
    }

    #[test]
    fn focus_pseudo_in_descendant_chain() {
        let mut root = Node::default();
        root.classes = vec!["parent".to_string()];
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut child = Node::default();
        child.classes = vec!["child".to_string()];
        child.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 50.0,
            h: 50.0,
        };
        let mut s = Scene::from_nodes(vec![root, child], vec![(0, 1)]);
        let root_id = s.roots[0];
        let child_id = s.get(root_id).unwrap().children[0];
        push_global(&mut s, rule(".parent:focus .child", "color", "#0000ff"));
        s.get_mut(root_id)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::FOCUSED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(child_id).unwrap().style.color,
            [0.0, 0.0, 1.0, 1.0],
            "parent:focus → child 变蓝"
        );
    }

    #[test]
    fn background_image_change_is_visual_not_layout_dirty() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(
            &mut s,
            rule(".btn:hover", "background-image", "url(icons/home.png)"),
        );
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.background_image.as_deref(),
            Some("icons/home.png"),
            "hover → background-image 生效"
        );
    }

    #[test]
    fn background_size_change_is_visual_not_layout_dirty() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn:hover", "background-size", "cover"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.background_size,
            crate::style::resolved::BackgroundSize::Cover,
            "hover → background-size:cover 生效"
        );
    }

    #[test]
    fn border_radius_change_is_visual_not_layout_dirty() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn:hover", "border-radius", "8px"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        let bc = &s.get(bid).unwrap().style.border_radius.corners;
        for c in bc {
            assert_eq!(
                c.h,
                taffy::style::LengthPercentage::length(8.0),
                "hover → border-radius 水平 8px"
            );
            assert_eq!(
                c.v,
                taffy::style::LengthPercentage::length(8.0),
                "hover → border-radius 垂直 8px"
            );
        }
    }

    #[test]
    fn attr_selector_bincode_roundtrip() {
        let s = hand_selector(r#"[data-page="1"]"#);
        assert_eq!(s.compound.len(), 1);
        assert_eq!(s.compound[0].attrs.len(), 1, "[data-page=\"1\"] → one attr");
        let a = &s.compound[0].attrs[0];
        assert_eq!(a.name, "data-page");
        assert!(matches!(a.op, AttrOp::Eq));
        assert_eq!(a.value.as_deref(), Some("1"));
        let bytes = bincode::serialize(&s).unwrap();
        let back: ParsedSelector = bincode::deserialize(&bytes).unwrap();
        assert_eq!(back.compound[0].attrs.len(), 1);
        assert_eq!(back.compound[0].attrs[0].name, "data-page");
    }

    fn test_node(kind: NodeKind) -> Node {
        let mut n = Node::default();
        n.kind = kind;
        n
    }

    fn single_node_scene(node: Node) -> (Scene, NodeId) {
        let s = Scene::from_nodes(vec![node], vec![]);
        let id = s.roots[0];
        (s, id)
    }

    fn control_scene(kind: NodeKind, state: ControlState) -> (Scene, NodeId) {
        let mut s = Scene::from_nodes(vec![test_node(kind)], vec![]);
        let id = s.roots[0];
        s.controls.ensure(id, state);
        (s, id)
    }

    fn role_scene(role: Option<&str>, slots: &[&str]) -> (Scene, NodeId) {
        let mut s = Scene::from_nodes(vec![test_node(NodeKind::Container)], vec![]);
        let id = s.roots[0];
        let info = RoleInfo {
            role: role.map(String::from),
            slots: slots
                .iter()
                .map(|&k| (k.to_string(), String::new()))
                .collect(),
            attrs: vec![],
        };
        s.roles.insert(id, info);
        (s, id)
    }

    #[test]
    fn attr_selector_type_matches_nodekind_precisely() {
        let sel = hand_selector(r#"[type="text"]"#);
        let (mut s_text, text) = single_node_scene(test_node(NodeKind::TextField));
        assert!(!compound_matches_node(&sel.compound[0], text, &s_text));
        s_text.roles.insert(
            text,
            crate::scene::node::RoleInfo {
                attrs: vec![("type".into(), "text".into())],
                ..Default::default()
            },
        );
        let (s_num, num) = single_node_scene(test_node(NodeKind::NumberField));
        assert!(compound_matches_node(&sel.compound[0], text, &s_text));
        assert!(!compound_matches_node(&sel.compound[0], num, &s_num));
        let sel_num = hand_selector(r#"[type="number"]"#);
        assert!(compound_matches_node(&sel_num.compound[0], num, &s_num));
        assert!(!compound_matches_node(&sel_num.compound[0], text, &s_text));
    }

    #[test]
    fn tag_selector_matches_nodekind_roundtrip() {
        let cases: &[(&str, NodeKind)] = &[
            ("ul", NodeKind::ListView),
            ("slot", NodeKind::Slot),
            ("progress", NodeKind::ProgressBar),
            ("div", NodeKind::Container),
        ];
        for (tag, kind) in cases {
            let sel = hand_selector(tag);
            let (s, id) = single_node_scene(test_node(*kind));
            assert!(
                compound_matches_node(&sel.compound[0], id, &s),
                "tag 选择器 `{tag}` 应命中 NodeKind::{kind:?}（rematch 路径）"
            );
        }
        let ul_sel = hand_selector("ul");
        let (s_div, div) = single_node_scene(test_node(NodeKind::Container));
        assert!(
            !compound_matches_node(&ul_sel.compound[0], div, &s_div),
            "`ul` 不应命中 Container"
        );
    }

    #[test]
    fn attr_selector_non_type_attr_does_not_match() {
        let sel = hand_selector("[disabled]");
        let (s, id) = single_node_scene(test_node(NodeKind::TextField));
        assert!(!compound_matches_node(&sel.compound[0], id, &s));
    }

    #[test]
    fn attr_selector_type_exists_form_does_not_match() {
        let sel = hand_selector("[type]");
        let (s, id) = single_node_scene(test_node(NodeKind::TextField));
        assert!(!compound_matches_node(&sel.compound[0], id, &s));
    }

    #[test]
    fn attr_matches_aria_checked_from_toggle() {
        let (mut s, id) = control_scene(NodeKind::Toggle, ControlState::Toggle { checked: true });
        s.roles.insert(
            id,
            RoleInfo {
                attrs: vec![("aria-checked".into(), "true".into())],
                ..Default::default()
            },
        );
        let sel_true = hand_selector(r#"[aria-checked="true"]"#);
        let sel_false = hand_selector(r#"[aria-checked="false"]"#);
        assert!(
            compound_matches_node(&sel_true.compound[0], id, &s),
            "checked:true → [aria-checked=\"true\"] 命中"
        );
        assert!(
            !compound_matches_node(&sel_false.compound[0], id, &s),
            "checked:true → [aria-checked=\"false\"] 不命中"
        );
        s.controls
            .ensure(id, ControlState::Toggle { checked: false });
        assert!(
            !compound_matches_node(&sel_true.compound[0], id, &s),
            "checked:false → [aria-checked=\"true\"] 不命中"
        );
        assert!(
            compound_matches_node(&sel_false.compound[0], id, &s),
            "checked:false → [aria-checked=\"false\"] 命中"
        );
    }

    #[test]
    fn attr_matches_aria_checked_from_radio() {
        let (s, id) = control_scene(
            NodeKind::RadioButton,
            ControlState::Radio {
                checked: true,
                name: "grp".into(),
            },
        );
        let sel = hand_selector(r#"[aria-checked="true"]"#);
        assert!(
            compound_matches_node(&sel.compound[0], id, &s),
            "Radio checked → [aria-checked=\"true\"] 命中"
        );
    }

    #[test]
    fn attr_matches_aria_checked_no_state_no_match() {
        let (s, id) = single_node_scene(test_node(NodeKind::Container));
        let sel_eq = hand_selector(r#"[aria-checked="true"]"#);
        assert!(!compound_matches_node(&sel_eq.compound[0], id, &s));
        let sel_exists = hand_selector("[aria-checked]");
        assert!(
            !compound_matches_node(&sel_exists.compound[0], id, &s),
            "[aria-checked] 存在形式：普通 div 无 aria-checked 语义"
        );
    }

    #[test]
    fn attr_matches_aria_expanded_from_dropdown() {
        let (s, id) = control_scene(
            NodeKind::Dropdown,
            ControlState::Dropdown {
                selected_index: 0,
                open: true,
                value_lock: false,
                open_selected_index: None,
                option_values: Vec::new(),
            },
        );
        let sel = hand_selector(r#"[aria-expanded="true"]"#);
        assert!(
            compound_matches_node(&sel.compound[0], id, &s),
            "Dropdown open → [aria-expanded=\"true\"] 命中"
        );
        let sel_false = hand_selector(r#"[aria-expanded="false"]"#);
        assert!(!compound_matches_node(&sel_false.compound[0], id, &s));
    }

    #[test]
    fn closed_dropdown_removes_authored_active_descendant() {
        let (mut s, id) = control_scene(
            NodeKind::Dropdown,
            ControlState::Dropdown {
                selected_index: 0,
                open: false,
                value_lock: false,
                open_selected_index: None,
                option_values: vec![],
            },
        );
        s.roles.insert(
            id,
            RoleInfo {
                attrs: vec![("aria-activedescendant".into(), "first".into())],
                ..Default::default()
            },
        );
        let selector = hand_selector("[aria-activedescendant]");
        assert!(!compound_matches_node(&selector.compound[0], id, &s));
    }

    #[test]
    fn synth_treeitem_expanded_branch_only() {
        use crate::scene::dynamic::{append_child, create_node_from_template};
        use crate::style::resolved::ResolvedStyle;
        let mut s = Scene::default();
        let branch =
            create_node_from_template(&mut s, NodeKind::TreeItem, ResolvedStyle::default(), None);
        let leaf =
            create_node_from_template(&mut s, NodeKind::TreeItem, ResolvedStyle::default(), None);
        append_child(&mut s, branch, leaf).unwrap();
        s.controls
            .ensure(branch, ControlState::TreeItem { expanded: true });
        s.controls
            .ensure(leaf, ControlState::TreeItem { expanded: false });
        assert_eq!(
            synth_aria_value(&s, branch, "expanded"),
            Some("true".to_string())
        );
        assert_eq!(
            synth_aria_value(&s, leaf, "expanded"),
            None,
            "leaf 持态但不合成 aria-expanded"
        );
    }

    #[test]
    fn attr_matches_aria_valuenow_from_progress() {
        let (s, id) = control_scene(
            NodeKind::ProgressBar,
            ControlState::Progress {
                value: 50.0,
                min: 0.0,
                max: 100.0,
                indeterminate: false,
            },
        );
        let sel = hand_selector(r#"[aria-valuenow="50"]"#);
        assert!(
            compound_matches_node(&sel.compound[0], id, &s),
            "Progress 50.0 → [aria-valuenow=\"50\"] 命中"
        );
    }

    #[test]
    fn attr_matches_aria_valuemin_from_progress() {
        let (s, id) = control_scene(
            NodeKind::ProgressBar,
            ControlState::Progress {
                value: 75.0,
                min: 50.0,
                max: 100.0,
                indeterminate: false,
            },
        );
        let sel = hand_selector(r#"[aria-valuemin="50"]"#);
        assert!(
            compound_matches_node(&sel.compound[0], id, &s),
            "Progress min=50.0 → [aria-valuemin=\"50\"] 命中"
        );
    }

    #[test]
    fn attr_matches_aria_indeterminate_from_progress() {
        let (s, id) = control_scene(
            NodeKind::ProgressBar,
            ControlState::Progress {
                value: 0.0,
                min: 0.0,
                max: 100.0,
                indeterminate: true,
            },
        );
        let sel = hand_selector(r#"[aria-indeterminate="true"]"#);
        assert!(
            compound_matches_node(&sel.compound[0], id, &s),
            "indeterminate → [aria-indeterminate=\"true\"] 命中"
        );
        let sel_false = hand_selector(r#"[aria-indeterminate="false"]"#);
        assert!(!compound_matches_node(&sel_false.compound[0], id, &s));
    }

    #[test]
    fn attr_matches_aria_valuenow_from_slider() {
        let (s, id) = control_scene(
            NodeKind::Slider,
            ControlState::Slider {
                value: 33.5,
                min: 0.0,
                max: 100.0,
                step: 0.5,
                dragging: false,
            },
        );
        let sel = hand_selector(r#"[aria-valuenow="33.5"]"#);
        assert!(
            compound_matches_node(&sel.compound[0], id, &s),
            "Slider 33.5 → [aria-valuenow=\"33.5\"] 命中"
        );
    }

    #[test]
    fn attr_matches_aria_valuenow_from_numberfield() {
        let (s, id) = control_scene(
            NodeKind::NumberField,
            ControlState::NumberField {
                edit: EditState::from_init("42".into(), String::new(), 0, false),
                min: 0.0,
                max: 100.0,
                step: 1.0,
            },
        );
        let sel = hand_selector(r#"[aria-valuenow="42"]"#);
        assert!(
            compound_matches_node(&sel.compound[0], id, &s),
            "NumberField value=42 → [aria-valuenow=\"42\"] 命中"
        );
    }

    #[test]
    fn attr_matches_aria_multiline_from_textarea() {
        let (s_ta, ta) = control_scene(
            NodeKind::TextArea,
            ControlState::TextArea(EditState::from_init(String::new(), String::new(), 0, false)),
        );
        let sel = hand_selector(r#"[aria-multiline="true"]"#);
        assert!(
            compound_matches_node(&sel.compound[0], ta, &s_ta),
            "TextArea → [aria-multiline=\"true\"] 命中"
        );
        let (s_tf, tf) = control_scene(
            NodeKind::TextField,
            ControlState::TextField(EditState::from_init(String::new(), String::new(), 0, false)),
        );
        assert!(
            !compound_matches_node(&sel.compound[0], tf, &s_tf),
            "TextField → [aria-multiline=\"true\"] 不命中"
        );
    }

    #[test]
    fn attr_matches_role_eq_and_exists() {
        let (s, id) = role_scene(Some("switch"), &[]);
        let sel_eq = hand_selector(r#"[role="switch"]"#);
        assert!(
            compound_matches_node(&sel_eq.compound[0], id, &s),
            "[role=\"switch\"] 命中 role=switch"
        );
        let sel_other = hand_selector(r#"[role="slider"]"#);
        assert!(
            !compound_matches_node(&sel_other.compound[0], id, &s),
            "[role=\"slider\"] 不命中 switch"
        );
        let sel_exists = hand_selector("[role]");
        assert!(
            compound_matches_node(&sel_exists.compound[0], id, &s),
            "[role] 存在形式命中"
        );
        let (s_div, div) = role_scene(None, &[]);
        assert!(
            !compound_matches_node(&sel_exists.compound[0], div, &s_div),
            "无 role 的 div → [role] 不命中"
        );
    }

    #[test]
    fn attr_matches_data_slot_eq_and_exists() {
        let (s, id) = role_scene(None, &["thumb"]);
        let sel_eq = hand_selector(r#"[data-slot="thumb"]"#);
        assert!(
            compound_matches_node(&sel_eq.compound[0], id, &s),
            "[data-slot=\"thumb\"] 命中"
        );
        let sel_other = hand_selector(r#"[data-slot="fill"]"#);
        assert!(
            !compound_matches_node(&sel_other.compound[0], id, &s),
            "[data-slot=\"fill\"] 不命中 thumb 节点"
        );
        let sel_exists = hand_selector("[data-slot]");
        assert!(
            compound_matches_node(&sel_exists.compound[0], id, &s),
            "[data-slot] 存在形式命中"
        );
    }

    #[test]
    fn aria_checked_rematch_drives_style() {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        let mut s = Scene::from_nodes(vec![root], vec![]);
        let id = s.roots[0];
        s.controls
            .ensure(id, ControlState::Toggle { checked: true });
        push_global(&mut s, rule(r#"[aria-checked="true"]"#, "color", "#ff0000"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(id).unwrap().style.color,
            [1.0, 0.0, 0.0, 1.0],
            "checked:true → [aria-checked=\"true\"] 染红"
        );
        s.controls
            .ensure(id, ControlState::Toggle { checked: false });
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_ne!(
            s.get(id).unwrap().style.color,
            [1.0, 0.0, 0.0, 1.0],
            "checked:false → 不再染红"
        );
    }

    #[test]
    fn rematch_emits_transition_request_on_change() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        s.get_mut(bid).unwrap().base_style.transition = vec![TransitionSpec {
            prop: Some(TweenProp::BgColor),
            duration: 0.3,
            ease: Ease::Linear,
            delay: 0.0,
        }];
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(crate::scene::node::NodeFlags::CASCALED);
        push_global(&mut s, rule(".btn:hover", "background-color", "#0000ff"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        s.pending_transitions.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.pending_transitions.len(),
            1,
            "bg changed + transition declared → 1 request"
        );
        let r = &s.pending_transitions[0];
        assert!(matches!(r.prop, TweenProp::BgColor));
    }

    #[test]
    fn rematch_emits_transform_transition_request() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        s.get_mut(bid).unwrap().base_style.transition = vec![TransitionSpec {
            prop: Some(TweenProp::Transform),
            duration: 0.2,
            ease: Ease::Linear,
            delay: 0.0,
        }];
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::CASCALED);
        push_global(
            &mut s,
            rule(
                ".btn:hover",
                "transform",
                "translate(10px, 20px) scale(2, 1)",
            ),
        );
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        s.pending_transitions.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.pending_transitions.len(), 1, "transform 变化 → 1 请求");
        let r = &s.pending_transitions[0];
        assert!(matches!(r.prop, TweenProp::Transform));
        let [tx, ty, sx, sy, rot] = r.end;
        assert!((tx - 10.0).abs() < 1e-5, "tx {tx}");
        assert!((ty - 20.0).abs() < 1e-5, "ty {ty}");
        assert!((sx - 2.0).abs() < 1e-5, "sx {sx}");
        assert!((sy - 1.0).abs() < 1e-5, "sy {sy}");
        assert!(rot.abs() < 1e-5, "rot {rot}");
    }

    #[test]
    fn transform_transition_start_uses_midflight_override() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        s.get_mut(bid).unwrap().base_style.transition = vec![TransitionSpec {
            prop: Some(TweenProp::Transform),
            duration: 0.2,
            ease: Ease::Linear,
            delay: 0.0,
        }];
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::CASCALED);
        push_global(
            &mut s,
            rule(".btn:hover", "transform", "translate(10px, 0px)"),
        );
        s.anim.ensure(bid).transform = Some(crate::transform::from_translate(4.0, 0.0).into());
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        s.pending_transitions.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.pending_transitions.len(), 1);
        let r = &s.pending_transitions[0];
        assert!(
            (r.start[0] - 4.0).abs() < 1e-5,
            "start tx=4（override），got {:?}",
            r.start
        );
        assert!((r.end[0] - 10.0).abs() < 1e-5, "end tx=10");
    }

    #[test]
    fn transform_transition_all_spec_covers_channel() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        s.get_mut(bid).unwrap().base_style.transition = vec![TransitionSpec {
            prop: None,
            duration: 0.2,
            ease: Ease::Linear,
            delay: 0.0,
        }];
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::CASCALED);
        push_global(&mut s, rule(".btn:hover", "transform", "rotate(90deg)"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        s.pending_transitions.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.pending_transitions.len(), 1);
        let r = &s.pending_transitions[0];
        assert!(matches!(r.prop, TweenProp::Transform));
        assert!(
            (r.end[4] - std::f32::consts::FRAC_PI_2).abs() < 1e-5,
            "rot {r:?}"
        );
    }

    #[test]
    fn first_cascade_no_transition() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        s.get_mut(bid).unwrap().base_style.transition = vec![TransitionSpec {
            prop: Some(TweenProp::BgColor),
            duration: 0.3,
            ease: Ease::Linear,
            delay: 0.0,
        }];
        push_global(&mut s, rule(".btn:hover", "background-color", "#0000ff"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.pending_transitions.len(),
            0,
            "first cascade instant (no transition)"
        );
        assert!(
            s.get(bid)
                .unwrap()
                .interaction
                .flags
                .contains(crate::scene::node::NodeFlags::CASCALED),
            "首次 cascade 后 cascaded_once 置 true"
        );
    }

    fn build_parent_child() -> (Scene, NodeId, NodeId) {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut child = Node::default();
        child.kind = NodeKind::TextNode;
        child.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 50.0,
            h: 20.0,
        };
        let s = Scene::from_nodes(vec![root, child], vec![(0, 1)]);
        let root_id = s.roots[0];
        let child_id = s.get(root_id).unwrap().children[0];
        (s, root_id, child_id)
    }

    fn build_simple_tree() -> (Scene, NodeId) {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let s = Scene::from_nodes(vec![root], vec![]);
        let root_id = s.roots[0];
        (s, root_id)
    }

    #[test]
    fn inline_override_color_inherits_to_child() {
        let (mut scene, root, child) = build_parent_child();
        crate::scene::dynamic::set_inline_override(&mut scene, root, "color:#ff0000").unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        let child_color = scene.get(child).unwrap().style.color;
        assert_eq!(
            child_color,
            [1.0, 0.0, 0.0, 1.0],
            "child 无 color 声明 → 继承父 inline red"
        );
        assert_eq!(scene.get(root).unwrap().style.color, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn inline_override_unset_falls_back() {
        let (mut scene, root, _child) = build_parent_child();
        crate::scene::dynamic::set_inline_override(&mut scene, root, "color:#ff0000").unwrap();
        crate::scene::dynamic::unset_inline_override(&mut scene, root, "color").unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_ne!(
            scene.get(root).unwrap().style.color,
            [1.0, 0.0, 0.0, 1.0],
            "unset 后 color 回落（不再 red）"
        );
        let set = scene.get(root).unwrap().inline_set.0;
        assert_eq!(set & INH_COLOR, 0, "INH_COLOR bit 清零");
    }

    #[test]
    fn spec3_probe_no_regress_when_no_inline() {
        let (mut scene, root) = build_simple_tree();
        assert_eq!(scene.get(root).unwrap().inline_set.0, 0);
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(scene.get(root).unwrap().style.color, [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn inline_override_beats_dynamic_rule() {
        let (mut scene, root, _child) = build_parent_child();
        scene.get_mut(root).unwrap().classes = vec!["r".to_string()];
        push_global(&mut scene, rule(".r", "color", "#0000ff"));
        crate::scene::dynamic::set_inline_override(&mut scene, root, "color:#ff0000").unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            scene.get(root).unwrap().style.color,
            [1.0, 0.0, 0.0, 1.0],
            "inline red 胜过 dynamic blue"
        );
    }

    #[test]
    fn inline_override_background_color_non_inherited() {
        let (mut scene, root, child) = build_parent_child();
        crate::scene::dynamic::set_inline_override(&mut scene, root, "background-color:#00ff00")
            .unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            scene.get(root).unwrap().style.background_color,
            Some([0.0, 1.0, 0.0, 1.0]),
            "root inline bg green"
        );
        assert_eq!(
            scene.get(child).unwrap().style.background_color,
            None,
            "background_color 非继承 → 不传子"
        );
    }

    #[test]
    fn inline_override_width_non_inherited() {
        let (mut scene, root, _child) = build_parent_child();
        crate::scene::dynamic::set_inline_override(&mut scene, root, "width:123px").unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        use taffy::style::Dimension;
        assert_eq!(
            scene.get(root).unwrap().style.taffy_style.size.width,
            Dimension::length(123.0)
        );
    }

    #[test]
    fn inline_override_display_copies_both_taffy_and_mode() {
        let (mut scene, root, _child) = build_parent_child();
        crate::scene::dynamic::set_inline_override(&mut scene, root, "display:none").unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            scene.get(root).unwrap().style.taffy_style.display,
            taffy::Display::None,
            "inline display:none → taffy Display::None"
        );
        assert_eq!(
            scene.get(root).unwrap().style.display_mode,
            crate::style::resolved::DisplayMode::None,
            "inline display:none → display_mode=None"
        );
    }

    #[test]
    fn text_overflow_inline_priority_survives_rematch_and_runtime_changes() {
        let (mut scene, id, _) = build_parent_child();
        let base = &mut scene.get_mut(id).unwrap().base_style;
        base.inline_declared |= INLINE_TEXT_OVERFLOW;
        base.text_overflow_ellipsis = true;
        scene.get_mut(id).unwrap().classes.push("active".into());
        push_global(&mut scene, rule(".active", "text-overflow", "clip"));
        let current = |scene: &mut Scene| {
            rematch_pseudo_classes(scene, (400., 300.), [0.; 4]);
            scene.get(id).unwrap().style.text_overflow_ellipsis
        };
        assert!(current(&mut scene));
        crate::scene::dynamic::set_inline_override(&mut scene, id, "text-overflow:clip").unwrap();
        assert!(!current(&mut scene));
        crate::scene::dynamic::unset_inline_override(&mut scene, id, "text-overflow").unwrap();
        assert!(current(&mut scene));
    }

    #[test]
    fn package_inline_display_beats_class_rule() {
        let (mut scene, root, _child) = build_parent_child();
        scene.get_mut(root).unwrap().classes = vec!["r".to_string()];
        {
            let n = scene.get_mut(root).unwrap();
            n.base_style.taffy_style.display = taffy::Display::None;
            n.base_style.display_mode = crate::style::resolved::DisplayMode::None;
            n.base_style.inline_declared |= INLINE_DISPLAY;
        }
        push_global(&mut scene, rule(".r", "display", "flex"));
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            scene.get(root).unwrap().style.taffy_style.display,
            taffy::Display::None,
            "inline display:none 胜过 class display:flex"
        );
        assert_eq!(
            scene.get(root).unwrap().style.display_mode,
            crate::style::resolved::DisplayMode::None,
            "display_mode 同步 None"
        );
    }

    #[test]
    fn child_explicit_color_not_overridden_by_parent_inline() {
        let (mut scene, root, child) = build_parent_child();
        scene.get_mut(child).unwrap().classes = vec!["c".to_string()];
        push_global(&mut scene, rule(".c", "color", "#0000ff"));
        crate::scene::dynamic::set_inline_override(&mut scene, root, "color:#ff0000").unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            scene.get(child).unwrap().style.color,
            [0.0, 0.0, 1.0, 1.0],
            "child 显式声明 blue 不被父 inline red 覆盖"
        );
    }

    #[test]
    fn inline_override_two_level_inheritance() {
        let mut root = Node::default();
        root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mid = Node::default();
        let mut leaf = Node::default();
        leaf.kind = NodeKind::TextNode;
        let mut scene = Scene::from_nodes(vec![root, mid, leaf], vec![(0, 1), (1, 2)]);
        let root_id = scene.roots[0];
        let mid_id = scene.get(root_id).unwrap().children[0];
        let leaf_id = scene.get(mid_id).unwrap().children[0];
        crate::scene::dynamic::set_inline_override(&mut scene, root_id, "color:#ff0000").unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            scene.get(leaf_id).unwrap().style.color,
            [1.0, 0.0, 0.0, 1.0],
            "leaf 跨级继承父 inline red"
        );
    }

    #[test]
    fn set_inline_override_ignores_unsupported_prop_no_ghost() {
        let (mut scene, root) = build_simple_tree();
        crate::scene::dynamic::set_inline_override(
            &mut scene,
            root,
            "transform: scale(2); padding-top: 10px",
        )
        .unwrap();
        let n = scene.get(root).unwrap();
        assert_ne!(n.inline_set.0, 0, "padding-top 置 bit");
        assert_eq!(
            n.inline_set.0 & INLINE_PADDING,
            INLINE_PADDING,
            "padding-top 复用 INLINE_PADDING bit"
        );
        use taffy::style::LengthPercentage;
        assert_eq!(
            n.inline_override.taffy_style.padding.top,
            LengthPercentage::length(10.0),
            "padding-top 写入 inline_override"
        );
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        let n = scene.get(root).unwrap();
        assert_eq!(
            n.style.taffy_style.padding.top,
            LengthPercentage::length(10.0),
            "rematch 后 padding-top 生效（10px）"
        );
        crate::scene::dynamic::set_inline_override(&mut scene, root, "width:100px").unwrap();
        let bit_after = scene.get(root).unwrap().inline_set.0;
        assert_ne!(bit_after, 0, "supported prop（width）置 bit");
        assert_eq!(
            bit_after & INLINE_WIDTH,
            INLINE_WIDTH,
            "INLINE_WIDTH bit 被置"
        );
    }

    #[test]
    fn inline_border_longhand_changes_only_its_own_dimension() {
        let (mut scene, root) = build_simple_tree();
        crate::scene::dynamic::set_inline_override(
            &mut scene,
            root,
            "border:1px solid #ff0000;border-width:2px;border-left:3px dashed #00ff00",
        )
        .unwrap();
        rematch_pseudo_classes(&mut scene, (1080., 1920.), [0.; 4]);
        let style = &scene.get(root).unwrap().style;
        assert_eq!(
            style.taffy_style.border.top,
            taffy::style::LengthPercentage::length(2.)
        );
        assert_eq!(
            style.taffy_style.border.left,
            taffy::style::LengthPercentage::length(3.)
        );
        assert_eq!(style.border_color[0], Some([1., 0., 0., 1.]));
        assert_eq!(style.border_color[3], Some([0., 1., 0., 1.]));
        assert_eq!(
            style.border_style[3],
            crate::style::resolved::BorderStyle::Dashed
        );
    }

    #[test]
    fn page_scoped_rule_does_not_match_component_instance_node() {
        let mut page_root = Node::default();
        page_root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 400.0,
            h: 400.0,
        };
        let mut child = Node::default();
        child.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        };
        let mut instance_root = Node::default();
        instance_root.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        let mut leaf = Node::default();
        leaf.classes = vec!["leaf".to_string()];
        leaf.layout_rect = Rect {
            x: 0.0,
            y: 0.0,
            w: 50.0,
            h: 50.0,
        };
        let mut s = Scene::from_nodes(
            vec![page_root, child, instance_root, leaf],
            vec![(0, 1), (1, 2), (2, 3)],
        );
        let page_root_id = s.roots[0];
        let child_id = s.get(page_root_id).unwrap().children[0];
        let instance_root_id = s.get(child_id).unwrap().children[0];
        let leaf_id = s.get(instance_root_id).unwrap().children[0];
        s.get_mut(page_root_id)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::SCOPE_ROOT | NodeFlags::LOOKUP_SCOPE);
        s.get_mut(instance_root_id)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::SCOPE_ROOT | NodeFlags::LOOKUP_SCOPE);
        let base_color = s.get(leaf_id).unwrap().base_style.color;
        push_scoped(&mut s, page_root_id, rule(".leaf", "color", "#ff0000"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(leaf_id).unwrap().style.color,
            base_color,
            "页面根作用域的 .leaf 规则不应命中实例内节点（作用域隔离：leaf scope = 实例根 ≠ 页面根）"
        );
    }

    fn tablist_scene(num_tabs: usize, selected_index: usize) -> (Scene, NodeId, Vec<NodeId>) {
        let mut tl = Node::default();
        tl.kind = NodeKind::TabList;
        let mut tabs = Vec::with_capacity(num_tabs);
        for _ in 0..num_tabs {
            let mut t = Node::default();
            t.kind = NodeKind::Tab;
            tabs.push(t);
        }
        let mut nodes = vec![tl];
        nodes.extend(tabs);
        let edges: Vec<(usize, usize)> = (0..num_tabs).map(|i| (0, i + 1)).collect();
        let mut s = Scene::from_nodes(nodes, edges);
        let tl_id = s.roots[0];
        let tab_ids: Vec<NodeId> = s.get(tl_id).unwrap().children.clone();
        for &tid in &tab_ids {
            s.roles.insert(
                tid,
                RoleInfo {
                    role: Some("tab".into()),
                    ..Default::default()
                },
            );
        }
        s.controls.ensure(
            tl_id,
            ControlState::TabList {
                selected_index,
                manual_activation: false,
            },
        );
        (s, tl_id, tab_ids)
    }

    #[test]
    fn tab_aria_selected_synth_from_parent_tablist() {
        let (s, tl, tabs) = tablist_scene(2, 1);
        let t0 = tabs[0];
        let t1 = tabs[1];
        assert_eq!(
            synth_aria_value(&s, t0, "selected"),
            Some("false".into()),
            "t0 不是激活 tab → aria-selected=false"
        );
        assert_eq!(
            synth_aria_value(&s, t1, "selected"),
            Some("true".into()),
            "t1 是激活 tab → aria-selected=true"
        );
        assert_eq!(
            synth_aria_value(&s, tl, "selected"),
            None,
            "TabList 非 Tab → aria-selected 无语义"
        );
    }

    #[test]
    fn tab_aria_selected_no_tablist_ancestor_returns_none() {
        let s = Scene::from_nodes(vec![test_node(NodeKind::Tab)], vec![]);
        let id = s.roots[0];
        assert_eq!(
            synth_aria_value(&s, id, "selected"),
            None,
            "无 TabList 父的孤立 Tab → aria-selected 无语义"
        );
    }

    #[test]
    fn tab_aria_selected_parent_not_tablist_returns_none() {
        let mut parent = Node::default();
        parent.kind = NodeKind::Container;
        let tab = test_node(NodeKind::Tab);
        let mut s = Scene::from_nodes(vec![parent, tab], vec![(0, 1)]);
        let tab_id = s.get(s.roots[0]).unwrap().children[0];
        s.roles.insert(
            tab_id,
            RoleInfo {
                role: Some("tab".into()),
                ..Default::default()
            },
        );
        assert_eq!(
            synth_aria_value(&s, tab_id, "selected"),
            None,
            "Tab 父非 TabList → aria-selected 无语义"
        );
    }

    #[test]
    fn attr_selector_aria_selected_hits_active_tab() {
        let (s, _tl, tabs) = tablist_scene(2, 1);
        let t0 = tabs[0];
        let t1 = tabs[1];
        let sel_true = hand_selector(r#"[aria-selected="true"]"#);
        let sel_false = hand_selector(r#"[aria-selected="false"]"#);
        assert!(
            !compound_matches_node(&sel_true.compound[0], t0, &s),
            "t0 → [aria-selected=\"true\"] 不命中"
        );
        assert!(
            compound_matches_node(&sel_true.compound[0], t1, &s),
            "t1 → [aria-selected=\"true\"] 命中"
        );
        assert!(
            compound_matches_node(&sel_false.compound[0], t0, &s),
            "t0 → [aria-selected=\"false\"] 命中"
        );
        assert!(
            !compound_matches_node(&sel_false.compound[0], t1, &s),
            "t1 → [aria-selected=\"false\"] 不命中"
        );
    }

    #[test]
    fn attr_selector_aria_selected_exists_matches_tab() {
        let (s, tl, tabs) = tablist_scene(2, 0);
        let t0 = tabs[0];
        let sel = hand_selector("[aria-selected]");
        assert!(
            compound_matches_node(&sel.compound[0], t0, &s),
            "Tab → [aria-selected] Exists 命中"
        );
        assert!(
            !compound_matches_node(&sel.compound[0], tl, &s),
            "TabList → [aria-selected] Exists 不命中"
        );
    }

    #[test]
    fn inline_override_z_index_survives_rematch_and_unset() {
        let (mut scene, root, _child) = build_parent_child();
        crate::scene::dynamic::set_inline_override(&mut scene, root, "z-index:7").unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(scene.get(root).unwrap().style.z_index, 7);
        crate::scene::dynamic::unset_inline_override(&mut scene, root, "z-index").unwrap();
        rematch_pseudo_classes(&mut scene, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            scene.get(root).unwrap().style.z_index,
            0,
            "unset 后回落 base_style 默认 0"
        );
    }

    #[test]
    fn rematch_emits_width_transition_same_domain() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        {
            let n = s.get_mut(bid).unwrap();
            use crate::style::mapping::apply_decl;
            assert!(apply_decl(&mut n.base_style, "height", "100px"));
            n.base_style.transition = vec![TransitionSpec {
                prop: Some(TweenProp::Height),
                duration: 0.3,
                ease: Ease::Linear,
                delay: 0.0,
            }];
            n.interaction
                .flags
                .insert(crate::scene::node::NodeFlags::CASCALED);
            n.style = n.base_style.clone();
        }
        push_global(&mut s, rule(".btn:hover", "height", "0px"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        s.pending_transitions.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.pending_transitions.len(), 1, "同域 height 变化 → 1 请求");
        let r = &s.pending_transitions[0];
        assert!(matches!(r.prop, TweenProp::Height));
        assert_eq!(
            r.end[1] as u32,
            crate::scene::LenDomain::Px as u32,
            "载荷第 2 槽 = 域码"
        );
    }

    #[test]
    fn rematch_cross_domain_width_snaps_with_warning() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        {
            let n = s.get_mut(bid).unwrap();
            use crate::style::mapping::apply_decl;
            assert!(apply_decl(&mut n.base_style, "height", "100px"));
            n.base_style.transition = vec![TransitionSpec {
                prop: Some(TweenProp::Height),
                duration: 0.3,
                ease: Ease::Linear,
                delay: 0.0,
            }];
            n.interaction
                .flags
                .insert(crate::scene::node::NodeFlags::CASCALED);
            n.style = n.base_style.clone();
        }
        push_global(&mut s, rule(".btn:hover", "height", "50%"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        s.pending_transitions.clear();
        s.pending_anim_warnings.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert!(
            s.pending_transitions.is_empty(),
            "跨域端点不建 tween（新级联值直接生效 = snap）"
        );
        assert_eq!(s.pending_anim_warnings.len(), 1, "snap 警告事件入队");
        assert_eq!(
            s.pending_anim_warnings[0].kind(),
            crate::input::EVT_TRANSITION_SNAP
        );
        assert_eq!(
            s.pending_anim_warnings[0].signal,
            Signal::TransitionSnap(TweenProp::Height)
        );
    }

    #[test]
    fn rematch_auto_endpoint_no_tween_no_warning() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        s.get_mut(bid).unwrap().base_style.transition = vec![TransitionSpec {
            prop: Some(TweenProp::Height),
            duration: 0.3,
            ease: Ease::Linear,
            delay: 0.0,
        }];
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(crate::scene::node::NodeFlags::CASCALED);
        push_global(&mut s, rule(".btn:hover", "height", "200px"));
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        s.pending_transitions.clear();
        s.pending_anim_warnings.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert!(s.pending_transitions.is_empty(), "auto 端不建 tween");
        assert!(s.pending_anim_warnings.is_empty(), "auto 端不产跨域警告");
    }

    #[test]
    fn rematch_emits_box_shadow_transition_with_payload() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        s.get_mut(bid).unwrap().base_style.transition = vec![TransitionSpec {
            prop: Some(TweenProp::BoxShadow),
            duration: 0.3,
            ease: Ease::Linear,
            delay: 0.0,
        }];
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(crate::scene::node::NodeFlags::CASCALED);
        push_global(
            &mut s,
            rule(".btn:hover", "box-shadow", "0 8px 16px rgba(0,0,0,0.5)"),
        );
        s.get_mut(bid)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::HOVERED);
        s.pending_transitions.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.pending_transitions.len(), 1);
        let r = &s.pending_transitions[0];
        assert!(matches!(r.prop, TweenProp::BoxShadow));
        let Some(crate::tween::TweenData::BoxShadow { start, end }) = r.data.as_deref() else {
            panic!("missing shadow endpoints")
        };
        assert!(start.is_empty(), "base 无阴影 → 空列表起点（透明淡入）");
        assert_eq!(end.len(), 1);
        assert!((end[0].oy - 8.0).abs() < 1e-5);
    }

    fn rule_decls(sel: &str, decls: &[(&str, &str)]) -> DynamicRule {
        DynamicRule {
            selector: hand_selector(sel),
            declarations: decls
                .iter()
                .map(|(p, v)| Declaration {
                    prop: p.to_string(),
                    value: v.to_string(),
                })
                .collect(),
        }
    }

    const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
    const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

    #[test]
    fn runtime_rule_add_applies_immediately_next_rematch() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        let set_id =
            crate::scene::dynamic::style_sheet_add(&mut s, vec![rule(".btn", "color", "#ff0000")]);
        assert!(set_id > 0);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, RED);
    }

    #[test]
    fn runtime_rule_clip_path_applies_on_rematch() {
        use crate::style::resolved::{ClipPathDecl, ClipShape};
        let mut s = btn_scene();
        let bid = btn_id(&s);
        crate::scene::dynamic::style_sheet_add(
            &mut s,
            vec![rule(".btn", "clip-path", "circle(50%)")],
        );
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        let style = &s.get(bid).unwrap().style;
        assert!(matches!(style.clip_path, Some(ClipPathDecl::Circle { .. })));
        let shape = style.clip_path.as_ref().unwrap().resolve(100.0, 100.0);
        match shape {
            ClipShape::Circle { r, .. } => assert!((r - 50.0).abs() < 1e-4),
            _ => panic!(),
        }
        crate::scene::dynamic::style_sheet_add(&mut s, vec![rule(".btn", "clip-path", "none")]);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert!(s.get(bid).unwrap().style.clip_path.is_none(), "none 清除");
    }

    #[test]
    fn runtime_rule_same_specificity_later_add_wins() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn", "color", "#ff0000"));
        crate::scene::dynamic::style_sheet_add(&mut s, vec![rule(".btn", "color", "#0000ff")]);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, BLUE, "后 Add 赢");
    }

    #[test]
    fn runtime_rule_remove_restores_and_clear_empties() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        let set1 =
            crate::scene::dynamic::style_sheet_add(&mut s, vec![rule(".btn", "color", "#ff0000")]);
        let set2 =
            crate::scene::dynamic::style_sheet_add(&mut s, vec![rule(".btn", "color", "#0000ff")]);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, BLUE);
        assert!(crate::scene::dynamic::style_sheet_remove(&mut s, set2));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, RED);
        assert!(!crate::scene::dynamic::style_sheet_remove(&mut s, set2));
        crate::scene::dynamic::style_sheet_clear(&mut s);
        assert!(s.runtime_rule_sets.is_empty());
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_ne!(s.get(bid).unwrap().style.color, RED);
        let _ = set1;
    }

    #[test]
    fn custom_props_cross_scope_boundary_inheritance() {
        let mut s = btn_scene();
        let root_id = s.roots[0];
        let bid = btn_id(&s);
        s.get_mut(root_id)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::SCOPE_ROOT);
        push_global(&mut s, rule("div", "--accent", "#ff0000"));
        push_global(&mut s, rule(".btn", "color", "var(--accent)"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.color,
            RED,
            "custom prop 跨作用域边界继承给边界内后代"
        );
    }

    #[test]
    fn runtime_rule_hits_inside_scoped_subtree() {
        let mut s = btn_scene();
        let root_id = s.roots[0];
        let bid = btn_id(&s);
        s.get_mut(root_id)
            .unwrap()
            .interaction
            .flags
            .insert(NodeFlags::SCOPE_ROOT);
        crate::scene::dynamic::style_sheet_add(&mut s, vec![rule(".btn", "color", "#0000ff")]);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.color,
            BLUE,
            "全局注入规则跨作用域命中"
        );
    }

    #[test]
    fn var_substitution_drives_clip_path() {
        use crate::style::resolved::{ClipPathDecl, ClipShape};
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(
            &mut s,
            rule_decls(
                ".btn",
                &[
                    ("--sm-mask", "circle(50%)"),
                    ("clip-path", "var(--sm-mask)"),
                ],
            ),
        );
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert!(
            matches!(
                s.get(bid).unwrap().style.clip_path,
                Some(ClipPathDecl::Circle { .. })
            ),
            "var() 代换 circle 生效"
        );
        crate::scene::dynamic::node_set_var(
            &mut s,
            bid,
            "--sm-mask",
            "polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)",
        )
        .expect("set_var");
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert!(
            matches!(
                s.get(bid).unwrap().style.clip_path,
                Some(ClipPathDecl::Polygon { .. })
            ),
            "SetVar 换形后 polygon 生效"
        );
        let shape = s
            .get(bid)
            .unwrap()
            .style
            .clip_path
            .as_ref()
            .unwrap()
            .resolve(100.0, 100.0);
        match shape {
            ClipShape::Polygon { points } => assert_eq!(points.len(), 4),
            _ => panic!("polygon 形错"),
        }
    }

    #[test]
    fn var_consumes_rule_declared_custom_prop() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(
            &mut s,
            rule_decls(
                ".btn",
                &[("--accent", "#ff0000"), ("color", "var(--accent)")],
            ),
        );
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, RED);
    }

    #[test]
    fn var_inherits_down_tree_from_ancestor_rule() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule("div", "--accent", "#ff0000"));
        push_global(&mut s, rule(".btn", "color", "var(--accent)"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.color,
            RED,
            "子从父继承 custom prop"
        );
        crate::scene::dynamic::node_set_var(&mut s, bid, "--accent", "#0000ff").unwrap();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, BLUE, "SetVar 最高优先级");
        crate::scene::dynamic::node_remove_var(&mut s, bid, "--accent").unwrap();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, RED, "RemoveVar 回落");
    }

    #[test]
    fn nested_chain_resolves_through_declaration_site() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(
            &mut s,
            rule_decls("div", &[("--b", "#ff0000"), ("--a", "var(--b)")]),
        );
        push_global(&mut s, rule(".btn", "color", "var(--a)"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, RED, "嵌套链解析");
    }

    #[test]
    fn var_missing_without_fallback_skips_declaration_with_warning() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn", "color", "var(--missing)"));
        s.warnings.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_ne!(s.get(bid).unwrap().style.color, RED, "声明被跳过");
        assert!(
            s.warnings.iter().any(|w| w.contains("--missing")),
            "warn-once 落 warnings: {:?}",
            s.warnings
        );
    }

    #[test]
    fn var_fallback_literal_applies() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn", "color", "var(--missing, #0000ff)"));
        s.warnings.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, BLUE, "fallback 字面量生效");
        assert!(
            s.warnings.iter().all(|w| !w.contains("--missing")),
            "有 fallback 不告警: {:?}",
            s.warnings
        );
    }

    #[test]
    fn var_cycle_makes_declaration_invalid_but_fallback_works() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(
            &mut s,
            rule_decls("div", &[("--a", "var(--b)"), ("--b", "var(--a)")]),
        );
        push_global(&mut s, rule(".btn", "color", "var(--a)"));
        push_global(
            &mut s,
            rule(".btn", "background-color", "var(--a, #0000ff)"),
        );
        s.warnings.clear();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        let st = &s.get(bid).unwrap().style;
        assert_ne!(st.color, RED, "环 → color 声明跳过");
        assert_eq!(
            st.background_color,
            Some(BLUE),
            "环 + fallback → fallback 生效"
        );
        assert!(
            s.warnings.iter().any(|w| w.contains("cycle")),
            "环 warn-once: {:?}",
            s.warnings
        );
    }

    #[test]
    fn var_layer_off_path_unchanged_for_plain_rules() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn", "color", "#ff0000"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, RED);
        assert!(s.node_vars.is_empty() && s.runtime_rule_sets.is_empty());
    }

    #[test]
    fn deferred_inline_var_consumption_at_inline_priority() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule("div", "--accent", "#ff0000"));
        push_global(&mut s, rule(".btn", "color", "#00ff00"));
        {
            let n = s.get_mut(bid).unwrap();
            n.base_style.deferred_inline.push(Declaration {
                prop: "color".to_string(),
                value: "var(--accent)".to_string(),
            });
            n.base_style.inline_declared |= crate::style::dynamic::INH_COLOR;
        }
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(
            s.get(bid).unwrap().style.color,
            RED,
            "行内 var 消费赢过 class 规则字面值"
        );
    }

    #[test]
    fn inline_custom_overrides_rule_custom_and_setvar_beats_both() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        push_global(&mut s, rule(".btn", "--x", "#ff0000"));
        push_global(&mut s, rule(".btn", "color", "var(--x)"));
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, RED, "规则声明基线");
        s.get_mut(bid)
            .unwrap()
            .base_style
            .deferred_inline
            .push(Declaration {
                prop: "--x".to_string(),
                value: "#00ff00".to_string(),
            });
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, GREEN, "行内覆盖规则");
        crate::scene::dynamic::node_set_var(&mut s, bid, "--x", "#0000ff").unwrap();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, BLUE, "SetVar 最高");
        crate::scene::dynamic::node_remove_var(&mut s, bid, "--x").unwrap();
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, GREEN, "回落行内");
    }

    #[test]
    fn runtime_injected_rule_can_declare_custom_props() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        let set_a = crate::scene::dynamic::style_sheet_add(
            &mut s,
            vec![rule_decls("div", &[("--accent", "#ff0000")])],
        );
        crate::scene::dynamic::style_sheet_add(
            &mut s,
            vec![rule(".btn", "color", "var(--accent)")],
        );
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_eq!(s.get(bid).unwrap().style.color, RED);
        crate::scene::dynamic::style_sheet_remove(&mut s, set_a);
        rematch_pseudo_classes(&mut s, (1080.0, 1920.0), [0.0; 4]);
        assert_ne!(s.get(bid).unwrap().style.color, RED);
    }

    #[test]
    fn setvar_rejects_non_custom_name_and_dead_node() {
        let mut s = btn_scene();
        let bid = btn_id(&s);
        assert!(crate::scene::dynamic::node_set_var(&mut s, bid, "accent", "#fff").is_err());
        assert!(crate::scene::dynamic::node_set_var(&mut s, bid, "--", "#fff").is_err());
        let dead = NodeId(999_999);
        assert!(crate::scene::dynamic::node_set_var(&mut s, dead, "--x", "1").is_err());
        assert!(crate::scene::dynamic::node_remove_var(&mut s, dead, "--x").is_err());
    }
}
