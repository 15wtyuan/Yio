//! 将 HTML 节点和计算样式转换为可实例化的模板。

use yio_core::asset::{ControlInit, EditInit, TemplateNode};
use yio_core::scene::{
    AnimLen, AnimatableProps, KeyframeStopSelector, KeyframesRule, LenDomain, NodeKind,
};
use yio_core::style::mapping::{parse_box_shadow, parse_color, parse_ease, TransformList};
use yio_fence::css_rules::{
    KeyframeStopSelector as FenceKeyframeStopSelector, KeyframesRule as FenceKeyframesRule,
};
use yio_fence::ir::{IrElement, IrNodeKind, IrTree};
use yio_fence::schema::tag::SemanticKind;
use yio_fence::ParsedTemplate;

/// 模板必须有一个根元素。
pub fn bridge(parsed: &ParsedTemplate) -> Result<Vec<TemplateNode>, String> {
    if parsed.tree.roots.len() != 1 {
        return Err(format!(
            "组件 HTML 需要单一根元素，当前有 {} 个根",
            parsed.tree.roots.len()
        ));
    }
    validate_template_children(&parsed.tree)?;
    let mut indices = vec![None; parsed.tree.nodes.len()];
    let mut nodes = Vec::new();
    for (index, node) in parsed.tree.nodes.iter().enumerate() {
        let parent = node.parent.and_then(|p| indices[p.0]);
        if node
            .parent
            .is_some_and(|p| textarea_element(&parsed.tree.nodes[p.0].kind))
        {
            continue;
        }
        if let Some(template) = lower_node(parsed, index, parent)? {
            indices[index] = Some(nodes.len());
            nodes.push(template);
        }
    }
    if nodes.is_empty() {
        return Err("组件无可实例化节点".into());
    }
    Ok(nodes)
}

pub(crate) fn textarea_element(kind: &IrNodeKind) -> bool {
    matches!(kind, IrNodeKind::Element(el) if el.tag == "textarea")
}

pub(crate) fn lower_node(
    parsed: &ParsedTemplate,
    index: usize,
    parent_idx: Option<usize>,
) -> Result<Option<TemplateNode>, String> {
    let node = &parsed.tree.nodes[index];
    let style = parsed.styles.get(index).cloned().unwrap_or_default();
    let template = match &node.kind {
        IrNodeKind::Comment(_) | IrNodeKind::Doctype { .. } => return Ok(None),
        IrNodeKind::Text(text) => TemplateNode {
            kind: NodeKind::TextNode,
            parent_idx,
            style,
            content: Some(text.clone()),
            ..TemplateNode::default()
        },
        IrNodeKind::Element(el) => {
            let kind = map_semantic(el)?;
            let href = (kind == NodeKind::Link)
                .then(|| attr(el, "href"))
                .flatten()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
            TemplateNode {
                kind,
                parent_idx,
                style,
                href,
                src: if kind == NodeKind::Image {
                    attr(el, "src")
                } else {
                    None
                },
                id_attr: attr(el, "id"),
                classes: extract_classes(el),
                role: attr(el, "role"),
                custom_tag: attr(el, "role").map(|_| el.tag.clone()),
                data_slot: attr(el, "data-slot"),
                attrs: extract_attrs(el),
                tabindex: attr(el, "tabindex").and_then(|s| s.parse().ok()),
                disabled: attr(el, "disabled").is_some(),
                draggable: attr(el, "draggable").as_deref() == Some("true"),
                rich_text_block: el.tag != "textarea" && parsed.rich_text_blocks.contains(&index),
                control_init: extract_control_init(kind, el, index, &parsed.tree),
                ..TemplateNode::default()
            }
        }
    };
    Ok(Some(template))
}

/// 仅将运行时能够插值的声明写入关键帧。
pub fn translate_keyframes(fence_kfs: &[FenceKeyframesRule]) -> Vec<KeyframesRule> {
    fence_kfs
        .iter()
        .map(|fence_kf| KeyframesRule {
            name: fence_kf.name.clone(),
            stops: fence_kf
                .stops
                .iter()
                .map(|fence_stop| {
                    let mut props = AnimatableProps::default();
                    let mut timing = None;
                    for declaration in &fence_stop.declarations {
                        match declaration.prop.as_str() {
                            "opacity" => {
                                props.opacity =
                                    yio_core::style::mapping::parse_opacity(&declaration.value);
                            }
                            "transform" => {
                                props.transform = TransformList::parse(&declaration.value);
                            }
                            "background-color" => {
                                props.bg_color = parse_color(&declaration.value);
                            }
                            "color" => {
                                props.text_color = parse_color(&declaration.value);
                            }
                            "width" => props.width = parse_anim_len(&declaration.value),
                            "height" => props.height = parse_anim_len(&declaration.value),
                            "flex-grow" => {
                                props.flex_grow = declaration.value.parse::<f32>().ok();
                            }
                            "box-shadow" => {
                                props.box_shadow = parse_box_shadow(&declaration.value);
                            }
                            // 缓动曲线作用于当前关键帧到下一个关键帧之间。
                            "animation-timing-function" => {
                                timing = parse_ease(&declaration.value);
                            }
                            _ => {}
                        }
                    }
                    yio_core::scene::KeyframeStop {
                        selector: match fence_stop.selector {
                            FenceKeyframeStopSelector::From => KeyframeStopSelector::From,
                            FenceKeyframeStopSelector::To => KeyframeStopSelector::To,
                            FenceKeyframeStopSelector::Percent(pct) => {
                                KeyframeStopSelector::Percent(pct)
                            }
                        },
                        props,
                        timing,
                        hook: fence_stop.hook.clone(),
                    }
                })
                .collect(),
        })
        .collect()
}

fn parse_anim_len(value: &str) -> Option<AnimLen> {
    let v = value.trim();
    for (suffix, domain) in [
        ("px", LenDomain::Px),
        ("%", LenDomain::Pct),
        ("vw", LenDomain::Vw),
        ("vh", LenDomain::Vh),
        ("vmin", LenDomain::Vmin),
        ("vmax", LenDomain::Vmax),
    ] {
        if let Some(stripped) = v.strip_suffix(suffix) {
            let stripped = stripped.trim();
            if !stripped.is_empty() {
                if let Ok(n) = stripped.parse::<f32>() {
                    return Some(AnimLen { domain, value: n });
                }
            }
        }
    }
    v.parse::<f32>().ok().map(|n| AnimLen {
        domain: LenDomain::Px,
        value: n,
    })
}

/// 列表项模板必须恰好包含一个列表项根元素。
pub(crate) fn validate_template_children(tree: &IrTree) -> Result<(), String> {
    for node in &tree.nodes {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        if el.semantic != Some(SemanticKind::Template) {
            continue;
        }
        let element_children: Vec<&IrElement> = node
            .children
            .iter()
            .filter_map(|c| match &tree.nodes[c.0].kind {
                IrNodeKind::Element(cel) => Some(cel),
                _ => None,
            })
            .collect();
        if element_children.len() != 1
            || element_children[0].semantic != Some(SemanticKind::ListItem)
        {
            return Err(format!(
                "<template> 根必须恰好一个 ListItem（<div role=\"listitem\">）（当前 {} 个元素）",
                element_children.len()
            ));
        }
    }
    Ok(())
}

pub fn semantic_to_kind(s: SemanticKind) -> NodeKind {
    match s {
        SemanticKind::Container => NodeKind::Container,
        SemanticKind::TextElement => NodeKind::TextElement,
        SemanticKind::LineBreak => NodeKind::LineBreak,
        SemanticKind::Button => NodeKind::Button,
        SemanticKind::Image => NodeKind::Image,
        SemanticKind::TextField => NodeKind::TextField,
        SemanticKind::NumberField => NodeKind::NumberField,
        SemanticKind::Slider => NodeKind::Slider,
        SemanticKind::Toggle => NodeKind::Toggle,
        SemanticKind::RadioButton => NodeKind::RadioButton,
        SemanticKind::TextArea => NodeKind::TextArea,
        SemanticKind::Dropdown => NodeKind::Dropdown,
        SemanticKind::OptionItem => NodeKind::OptionItem,
        SemanticKind::ProgressBar => NodeKind::ProgressBar,
        SemanticKind::ListView => NodeKind::ListView,
        SemanticKind::ListItem => NodeKind::ListItem,
        SemanticKind::TabList => NodeKind::TabList,
        SemanticKind::Tab => NodeKind::Tab,
        SemanticKind::Tree => NodeKind::Tree,
        SemanticKind::TreeItem => NodeKind::TreeItem,
        SemanticKind::Link => NodeKind::Link,
        SemanticKind::Slot => NodeKind::Slot,
        SemanticKind::CustomElement => NodeKind::CustomElement,
        SemanticKind::Template => NodeKind::Template,
    }
}

pub(crate) fn map_semantic(el: &IrElement) -> Result<NodeKind, String> {
    match el.semantic {
        Some(s) => Ok(semantic_to_kind(s)),
        None => Err(format!(
            "未识别标签 <{}>（semantic=None；围栏门应已挡）",
            el.tag
        )),
    }
}

pub(crate) fn attr(el: &IrElement, name: &str) -> Option<String> {
    el.attributes
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.value.clone())
}

/// 按属性名排序，让相同输入产生相同的包字节。
pub(crate) fn extract_attrs(el: &IrElement) -> Vec<(String, String)> {
    let mut attrs: Vec<_> = el
        .attributes
        .iter()
        .filter(|attr| {
            let name = attr.name.as_str();
            name.starts_with("data-")
                || name.starts_with("aria-")
                || name.starts_with("--")
                || matches!(
                    name,
                    "hidden" | "part" | "readonly" | "type" | "placeholder" | "maxlength" | "value"
                )
        })
        .map(|a| (a.name.clone(), a.value.clone()))
        .collect();
    attrs.sort_by(|a, b| a.0.cmp(&b.0));
    attrs
}

pub(crate) fn extract_control_init(
    kind: NodeKind,
    el: &IrElement,
    ir_idx: usize,
    tree: &IrTree,
) -> Option<ControlInit> {
    match kind {
        NodeKind::ProgressBar => {
            // 缺少 value 表示不确定进度，显式的零表示已知进度。
            let value_attr = attr(el, "aria-valuenow");
            let indeterminate = value_attr.is_none();
            let value = value_attr
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.0);
            let max = attr(el, "aria-valuemax")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(100.0);
            let min = attr(el, "aria-valuemin")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.0);
            Some(ControlInit::Progress {
                value,
                min,
                max,
                indeterminate,
            })
        }
        NodeKind::Slider => attr(el, "aria-valuenow")
            .and_then(|v| v.parse::<f32>().ok())
            .map(|value| {
                let min = attr(el, "aria-valuemin")
                    .and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or(0.0);
                let max = attr(el, "aria-valuemax")
                    .and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or(100.0);
                let step = attr(el, "data-step")
                    .and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or(1.0);
                ControlInit::Slider {
                    value,
                    min,
                    max,
                    step,
                }
            }),
        NodeKind::Toggle => Some(ControlInit::Toggle {
            checked: bool_attr(el, "aria-checked"),
        }),
        NodeKind::RadioButton => Some(ControlInit::Radio {
            checked: bool_attr(el, "aria-checked"),
            name: attr(el, "data-name").unwrap_or_default(),
        }),
        NodeKind::TextField | NodeKind::TextArea => {
            let value = if kind == NodeKind::TextField {
                attr(el, "value")
                    .unwrap_or_default()
                    .replace(['\r', '\n'], "")
            } else {
                // HTML discards the first LF immediately following the textarea start tag.
                let text = collect_element_text(ir_idx, tree);
                text.strip_prefix('\n').unwrap_or(&text).to_owned()
            };
            let edit = EditInit {
                value,
                placeholder: attr(el, "placeholder").unwrap_or_default(),
                max_length: attr(el, "maxlength").and_then(|v| v.parse().ok()),
                readonly: attr(el, "readonly").is_some(),
            };
            Some(if kind == NodeKind::TextField {
                ControlInit::TextField(edit)
            } else {
                ControlInit::TextArea(edit)
            })
        }
        NodeKind::Dropdown => Some(ControlInit::Dropdown {
            selected_index: dropdown_selected_index(ir_idx, tree),
            option_values: dropdown_option_values(ir_idx, tree),
        }),
        NodeKind::TabList => Some(ControlInit::TabList {
            selected_index: tab_children(ir_idx, tree)
                .iter()
                .position(|t| bool_attr(t, "aria-selected"))
                .unwrap_or(0) as u32,
            manual: attr(el, "data-activation").is_some_and(|v| v == "manual"),
        }),
        // 初始选中项按文档顺序编号，必须与运行时树控件的遍历顺序一致。
        NodeKind::Tree => Some(ControlInit::Tree {
            selected_item: tree_selected_item(ir_idx, tree),
        }),
        NodeKind::TreeItem => Some(ControlInit::TreeItem {
            expanded: has_nested_treeitem(ir_idx, tree) && bool_attr(el, "aria-expanded"),
        }),
        NodeKind::NumberField => {
            let edit =
                extract_edit_init_with_value(el, attr(el, "aria-valuenow").unwrap_or_default());
            let min = attr(el, "aria-valuemin")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(f32::MIN);
            let max = attr(el, "aria-valuemax")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(f32::MAX);
            let step = attr(el, "data-step")
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.0);
            Some(ControlInit::NumberField {
                edit,
                min,
                max,
                step,
            })
        }
        _ => None,
    }
}

fn bool_attr(el: &IrElement, aria: &str) -> bool {
    attr(el, aria).is_some_and(|v| v == "true")
}

fn extract_edit_init_with_value(el: &IrElement, value: String) -> EditInit {
    EditInit {
        value,
        placeholder: attr(el, "aria-placeholder").unwrap_or_default(),
        max_length: attr(el, "data-maxlength")
            .and_then(|v| v.parse().ok())
            .filter(|&n| n != 0),
        readonly: bool_attr(el, "aria-readonly"),
    }
}

/// 文本域的初值来自直接子文本。
fn collect_element_text(ir_idx: usize, tree: &IrTree) -> String {
    let mut out = String::new();
    for child_id in &tree.nodes[ir_idx].children {
        if let IrNodeKind::Text(s) = &tree.nodes[child_id.0].kind {
            out.push_str(s);
        }
    }
    out
}

fn dropdown_selected_index(dropdown_idx: usize, tree: &IrTree) -> u32 {
    let mut selected: Option<u32> = None;
    let mut option_index: u32 = 0;
    visit_options(dropdown_idx, tree, |el| {
        if selected.is_none() && bool_attr(el, "aria-selected") {
            selected = Some(option_index);
        }
        option_index += 1;
    });
    selected.unwrap_or(0)
}

/// 缺少 value 的选项保留空值，使索引仍与选项列表对齐。
fn dropdown_option_values(dropdown_idx: usize, tree: &IrTree) -> Vec<Option<String>> {
    let mut values = Vec::new();
    visit_options(dropdown_idx, tree, |el| values.push(attr(el, "value")));
    values
}

fn visit_options(root: usize, tree: &IrTree, mut visit: impl FnMut(&IrElement)) {
    let mut stack: Vec<usize> = tree.nodes[root]
        .children
        .iter()
        .rev()
        .map(|c| c.0)
        .collect();
    while let Some(idx) = stack.pop() {
        if let IrNodeKind::Element(el) = &tree.nodes[idx].kind {
            if el.semantic == Some(SemanticKind::OptionItem) {
                visit(el);
            }
            stack.extend(tree.nodes[idx].children.iter().rev().map(|c| c.0));
        }
    }
}

fn tab_children(parent_idx: usize, tree: &IrTree) -> Vec<&IrElement> {
    tree.nodes[parent_idx]
        .children
        .iter()
        .filter_map(|c| match &tree.nodes[c.0].kind {
            IrNodeKind::Element(el) if attr(el, "role").as_deref() == Some("tab") => Some(el),
            _ => None,
        })
        .collect()
}

fn tree_items_preorder(root_idx: usize, tree: &IrTree, out: &mut Vec<usize>) {
    for c in &tree.nodes[root_idx].children {
        let idx = c.0;
        if let IrNodeKind::Element(el) = &tree.nodes[idx].kind {
            if attr(el, "role").as_deref() == Some("treeitem") {
                out.push(idx);
            }
        }
        tree_items_preorder(idx, tree, out);
    }
}

fn tree_selected_item(root_idx: usize, tree: &IrTree) -> u32 {
    let mut items = Vec::new();
    tree_items_preorder(root_idx, tree, &mut items);
    items
        .iter()
        .position(|&i| match &tree.nodes[i].kind {
            IrNodeKind::Element(el) => bool_attr(el, "aria-selected"),
            _ => false,
        })
        .unwrap_or(0) as u32
}

/// 与运行时使用同一项定义，有直接 treeitem 子项时才是分支。
fn has_nested_treeitem(root_idx: usize, tree: &IrTree) -> bool {
    tree.nodes[root_idx].children.iter().any(|c| {
        matches!(&tree.nodes[c.0].kind, IrNodeKind::Element(el)
            if attr(el, "role").as_deref() == Some("treeitem"))
    })
}

pub(crate) fn extract_classes(el: &IrElement) -> Vec<String> {
    attr(el, "class")
        .map(|c| c.split_whitespace().map(String::from).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bridged(html: &str) -> Vec<TemplateNode> {
        let parsed = yio_fence::parse_template(html, "test.html");
        assert!(
            parsed.diagnostics.is_empty(),
            "diags: {:?}",
            parsed.diagnostics
        );
        bridge(&parsed).unwrap()
    }

    #[test]
    fn part_attr_stored_and_part_rule_kept_dynamic() {
        let nodes = bridged(
            r#"<style>.hot::part(title) { color:#f39c12; }</style>
            <div><span part="title">T</span><span>NoMark</span></div>"#,
        );
        let title = nodes
            .iter()
            .find(|n| n.attrs.iter().any(|(k, _)| k == "part"))
            .expect("part attr bridged into attrs store");
        assert_eq!(
            title
                .attrs
                .iter()
                .find(|(k, _)| k == "part")
                .map(|(_, v)| v.as_str()),
            Some("title")
        );
        assert!(
            nodes.iter().filter(|n| n.attrs.is_empty()).count() >= 1,
            "无 part 标记的兄弟不带属性条目"
        );
    }

    #[test]
    fn template_subtree_enters_pkg() {
        let nodes = bridged(
            r#"<style>[role="listitem"]{background:#ccc}</style><div role="list" data-fill="3"><template><div role="listitem" class="row"><span class="title">x</span></div></template></div>"#,
        );
        assert!(nodes.iter().any(|n| n.kind == NodeKind::Template));
        assert!(nodes.iter().any(|n| n.kind == NodeKind::ListItem));
    }

    #[test]
    fn template_root_not_listitem_errors() {
        let parsed = yio_fence::parse_template(
            r#"<div role="list"><template><div>x</div></template></div>"#,
            "test.html",
        );
        assert!(bridge(&parsed).is_err(), "template 根必须是单个 ListItem");
    }

    #[test]
    fn template_root_role_listitem_ok() {
        let parsed = yio_fence::parse_template(
            r#"<style>[role="listitem"]{background:#ccc}</style><div role="list" data-fill="3"><template><div role="listitem" class="item"><span>x</span></div></template></div>"#,
            "test.html",
        );
        assert!(
            parsed.diagnostics.is_empty(),
            "no fence diags: {:?}",
            parsed.diagnostics
        );
        let nodes = bridge(&parsed).expect("role=listitem template root is valid ListItem");
        assert!(
            nodes.iter().any(|n| n.kind == NodeKind::ListItem),
            "ListItem node present: {:?}",
            nodes.iter().map(|n| n.kind).collect::<Vec<_>>()
        );
        assert!(
            nodes.iter().any(|n| n.kind == NodeKind::ListView),
            "ListView node present"
        );
    }

    #[test]
    fn template_with_two_listitem_errors() {
        let parsed = yio_fence::parse_template(
            r#"<div role="list"><template><div role="listitem">a</div><div role="listitem">b</div></template></div>"#,
            "test.html",
        );
        assert!(bridge(&parsed).is_err(), "template 根不能是两个 ListItem");
    }

    #[test]
    fn template_with_only_text_errors() {
        let parsed = yio_fence::parse_template(
            r#"<div role="list"><template>just text</template></div>"#,
            "test.html",
        );
        assert!(bridge(&parsed).is_err(), "template 根不能是纯文本");
    }

    #[test]
    fn div_container_text_img_mapping_and_structure() {
        let nodes = bridged(
            r#"<div class="root" id="r" style="display:flex"><div class="t">hi</div><img src="a.png" style="display:block"></div>"#,
        );
        assert_eq!(nodes[0].kind, NodeKind::Container);
        assert_eq!(nodes[0].parent_idx, None);
        assert!(nodes[0].classes.contains(&"root".to_string()));
        assert_eq!(nodes[0].id_attr.as_deref(), Some("r"));
        assert_eq!(nodes[1].kind, NodeKind::Container);
        assert_eq!(nodes[1].parent_idx, Some(0));
        assert_eq!(nodes[2].kind, NodeKind::TextNode);
        assert_eq!(nodes[2].parent_idx, Some(1));
        assert_eq!(nodes[2].content.as_deref(), Some("hi"));
        assert_eq!(nodes[3].kind, NodeKind::Image);
        assert_eq!(nodes[3].parent_idx, Some(0));
        assert_eq!(nodes[3].src.as_deref(), Some("a.png"));
    }

    #[test]
    fn multi_root_errors() {
        let parsed = yio_fence::parse_template(r#"<div>a</div><div>b</div>"#, "t.html");
        assert!(bridge(&parsed).is_err(), "multi-root should error");
    }

    #[test]
    fn template_element_enters_nodes() {
        let nodes = bridged(r#"<div><template><div role="listitem">x</div></template></div>"#);
        assert_eq!(nodes[0].kind, NodeKind::Container);
        assert_eq!(nodes[1].kind, NodeKind::Template);
        assert_eq!(nodes[1].parent_idx, Some(0));
        assert_eq!(nodes[2].kind, NodeKind::ListItem);
        assert_eq!(nodes[2].parent_idx, Some(1));
        assert_eq!(
            nodes[1].style.display_mode,
            yio_core::style::resolved::DisplayMode::None
        );
        assert_eq!(nodes[1].style.taffy_style.display, taffy::Display::None);
    }

    #[test]
    fn tabindex_parsed() {
        let nodes = bridged(r#"<div><button tabindex="2" style="display:block">b</button></div>"#);
        let btn = nodes.iter().find(|n| n.kind == NodeKind::Button).unwrap();
        assert_eq!(btn.tabindex, Some(2));
    }

    #[test]
    fn draggable_mapped_from_html_attr() {
        let nodes = bridged(
            r#"<div><div draggable="true" id="d">drag me</div><div draggable="false" id="n"></div><div id="dft"></div></div>"#,
        );
        let on = nodes
            .iter()
            .find(|n| n.id_attr.as_deref() == Some("d"))
            .unwrap();
        let off = nodes
            .iter()
            .find(|n| n.id_attr.as_deref() == Some("n"))
            .unwrap();
        let default = nodes
            .iter()
            .find(|n| n.id_attr.as_deref() == Some("dft"))
            .unwrap();
        assert!(on.draggable);
        assert!(!off.draggable);
        assert!(!default.draggable);
    }

    #[test]
    fn role_and_data_slot_extracted_into_template_node() {
        let nodes = bridged(
            r#"<style>[role="slider"]{background:#ddd}[data-slot="thumb"]{background:#444}</style><div role="slider"><div data-slot="thumb"></div></div>"#,
        );
        let root = &nodes[0];
        assert_eq!(root.role.as_deref(), Some("slider"));
        assert!(root.data_slot.is_none(), "root has no data-slot");
        let thumb = nodes
            .iter()
            .find(|n| n.data_slot.as_deref() == Some("thumb"))
            .expect("data-slot=thumb node bridged");
        assert!(thumb.role.is_none(), "thumb has no role");
    }

    #[test]
    fn template_as_root_produces_template_node() {
        let nodes = bridged(r#"<template><div role="listitem">x</div></template>"#);
        assert_eq!(nodes[0].kind, NodeKind::Template);
        assert_eq!(nodes[0].parent_idx, None);
    }

    #[test]
    fn tablist_aria_controls_and_initial_selected_extracted() {
        let nodes = bridged(
            r#"<style>[role="tab"]{color:#888}[role="tab"][aria-selected="true"]{color:#ff0000}</style>
            <div>
              <div role="tablist" style="display:flex">
                <button role="tab" aria-controls="pa" aria-selected="false">A</button>
                <button role="tab" aria-controls="pb" aria-selected="true">B</button>
              </div>
              <div id="pa"></div><div id="pb"></div>
            </div>"#,
        );
        let tablist = nodes
            .iter()
            .find(|n| n.kind == NodeKind::TabList)
            .expect("TabList node bridged");
        assert_eq!(
            tablist.control_init,
            Some(ControlInit::TabList {
                selected_index: 1,
                manual: false
            })
        );
        fn attr_of<'a>(n: &'a yio_core::asset::TemplateNode, name: &str) -> Option<&'a str> {
            n.attrs
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        }
        let tab_a = nodes
            .iter()
            .find(|n| n.kind == NodeKind::Tab && attr_of(n, "aria-controls") == Some("pa"))
            .expect("tab A bridged with aria-controls=pa");
        assert_eq!(tab_a.role.as_deref(), Some("tab"));
        let tab_b = nodes
            .iter()
            .find(|n| n.kind == NodeKind::Tab && attr_of(n, "aria-controls") == Some("pb"))
            .expect("tab B bridged with aria-controls=pb");
        assert_eq!(tab_b.role.as_deref(), Some("tab"));
    }

    #[test]
    fn tree_init_extracts_selected_ordinal_and_branch_expansion() {
        let nodes = bridged(
            r#"<style>[role="treeitem"]{color:#888}</style>
            <div role="tree">
              <div role="treeitem" aria-expanded="true">
                <div>武器</div>
                <div role="treeitem">剑</div>
                <div role="treeitem" aria-selected="true">弓</div>
              </div>
              <div role="treeitem">
                <div>防具</div>
                <div role="treeitem">盾</div>
              </div>
            </div>"#,
        );
        let tree = nodes
            .iter()
            .find(|n| n.kind == NodeKind::Tree)
            .expect("Tree node bridged");
        assert_eq!(
            tree.control_init,
            Some(ControlInit::Tree { selected_item: 2 }),
            "aria-selected=true 的 treeitem 文档序序号进初始选中"
        );
        let inits: Vec<&yio_core::asset::TemplateNode> = nodes
            .iter()
            .filter(|n| matches!(n.control_init, Some(ControlInit::TreeItem { .. })))
            .collect();
        assert_eq!(
            inits.len(),
            5,
            "全部 5 条目（2 branch + 3 leaf）烘 TreeItem init"
        );
        assert!(inits
            .iter()
            .any(|n| n.control_init == Some(ControlInit::TreeItem { expanded: true })));
        assert!(inits
            .iter()
            .any(|n| n.control_init == Some(ControlInit::TreeItem { expanded: false })));
        let leaves = nodes
            .iter()
            .filter(|n| n.control_init == Some(ControlInit::TreeItem { expanded: false }))
            .count();
        assert_eq!(
            leaves, 4,
            "leaf 恒 false + 无 aria-expanded 的 branch（防具）同值"
        );
    }

    #[test]
    fn tree_init_selected_defaults_to_first_item() {
        let nodes = bridged(
            r#"<style>[role="treeitem"]{color:#888}</style>
            <div role="tree"><div role="treeitem">A</div><div role="treeitem">B</div></div>"#,
        );
        let tree = nodes
            .iter()
            .find(|n| n.kind == NodeKind::Tree)
            .expect("Tree node bridged");
        assert_eq!(
            tree.control_init,
            Some(ControlInit::Tree { selected_item: 0 })
        );
    }

    #[test]
    fn tablist_initial_selected_defaults_to_zero_when_none_marked_true() {
        let nodes = bridged(
            r#"<style>[role="tab"]{color:#ff0000}</style>
            <div>
              <div role="tablist" style="display:flex">
                <button role="tab" aria-controls="pa">A</button>
                <button role="tab" aria-controls="pb">B</button>
              </div>
              <div id="pa"></div><div id="pb"></div>
            </div>"#,
        );
        let tablist = nodes
            .iter()
            .find(|n| n.kind == NodeKind::TabList)
            .expect("TabList node bridged");
        assert_eq!(
            tablist.control_init,
            Some(ControlInit::TabList {
                selected_index: 0,
                manual: false
            })
        );
    }

    #[test]
    fn tablist_manual_activation_extracted() {
        let manual = bridged(
            r#"<style>[role="tab"]{color:#ff0000}</style>
            <div><div role="tablist" data-activation="manual" style="display:flex">
              <button role="tab" aria-selected="true">A</button>
              <button role="tab">B</button>
            </div></div>"#,
        );
        let manual_tl = manual
            .iter()
            .find(|n| n.kind == NodeKind::TabList)
            .expect("TabList bridged");
        assert_eq!(
            manual_tl.control_init,
            Some(ControlInit::TabList {
                selected_index: 0,
                manual: true
            })
        );

        let auto = bridged(
            r#"<style>[role="tab"]{color:#ff0000}</style>
            <div><div role="tablist" data-activation="automatic" style="display:flex">
              <button role="tab" aria-selected="true">A</button>
            </div></div>"#,
        );
        let auto_tl = auto
            .iter()
            .find(|n| n.kind == NodeKind::TabList)
            .expect("TabList bridged");
        assert_eq!(
            auto_tl.control_init,
            Some(ControlInit::TabList {
                selected_index: 0,
                manual: false
            })
        );
    }
}
