//! 检查行内元素的布局上下文。富文本、flex 子项和投影内容各有自己的布局规则。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrElement, IrNodeKind, IrTree};
use crate::schema::tag::{find_tag, DisplayDefault, SemanticKind};
use yio_core::style::dynamic::{AttrOp, Compound, DynamicRule};
use yio_core::style::resolved::ResolvedStyle;

const TEXT_LEVEL_SEMANTICS: &[SemanticKind] = &[SemanticKind::TextElement, SemanticKind::Slot];

pub(crate) fn collect_display_class_rules<'a>(
    dynamic_rules: &'a [DynamicRule],
    value: &str,
) -> (Vec<&'a Compound>, bool) {
    let mut single_compound_rules: Vec<&Compound> = Vec::new();
    let mut has_multi_compound_rule = false;
    for rule in dynamic_rules {
        let declares = rule
            .declarations
            .iter()
            .any(|d| d.prop == "display" && d.value.trim() == value);
        if !declares {
            continue;
        }
        if rule.selector.compound.len() == 1 {
            single_compound_rules.push(&rule.selector.compound[0]);
        } else {
            has_multi_compound_rule = true;
        }
    }
    (single_compound_rules, has_multi_compound_rule)
}

pub(crate) fn collect_flex_class_rules(dynamic_rules: &[DynamicRule]) -> (Vec<&Compound>, bool) {
    collect_display_class_rules(dynamic_rules, "flex")
}

/// 含可变状态属性的选择器只能在运行时确定，不能证明元素始终使用某种布局。
pub(crate) const RUNTIME_MUTABLE_ATTRS: &[&str] = &[
    "aria-checked",
    "aria-expanded",
    "aria-selected",
    "aria-disabled",
    "aria-pressed",
    "aria-valuenow",
    "aria-activedescendant",
    "hidden",
    "tabindex",
];

pub(crate) fn compound_statically_matches(comp: &Compound, el: &IrElement) -> bool {
    let tag_ok = comp
        .tag
        .as_ref()
        .is_none_or(|t| t.eq_ignore_ascii_case(&el.tag));
    let no_pseudo = !comp.pseudo_hover
        && !comp.pseudo_active
        && !comp.pseudo_disabled
        && !comp.pseudo_focus
        && comp.pseudo_nth_child.is_none();
    if !tag_ok || !no_pseudo {
        return false;
    }
    if let Some(id) = &comp.id {
        let el_id = el
            .attributes
            .iter()
            .find(|a| a.name == "id")
            .map(|a| a.value.as_str());
        if el_id != Some(id.as_str()) {
            return false;
        }
    }
    let classes: Vec<&str> = el
        .attributes
        .iter()
        .find(|a| a.name == "class")
        .map(|a| a.value.split_whitespace().collect())
        .unwrap_or_default();
    if !comp.classes.iter().all(|c| classes.contains(&c.as_str())) {
        return false;
    }
    comp.attrs.iter().all(|a| {
        if RUNTIME_MUTABLE_ATTRS.contains(&a.name.as_str()) {
            return false;
        }
        let node_attr = el
            .attributes
            .iter()
            .find(|na| na.name.eq_ignore_ascii_case(&a.name));
        match a.op {
            AttrOp::Exists => node_attr.is_some(),
            AttrOp::Eq => {
                matches!(node_attr, Some(na) if na.value == a.value.as_deref().unwrap_or(""))
            }
        }
    })
}

/// 单段规则按元素匹配。遇到声明该 display 的多段选择器时，按可能匹配处理，避免误报。
pub(crate) fn statically_declares_display(
    el: &IrElement,
    rules: &[&Compound],
    has_multi_compound_rule: bool,
) -> bool {
    if rules
        .iter()
        .any(|comp| compound_statically_matches(comp, el))
    {
        return true;
    }
    has_multi_compound_rule
}

pub(crate) fn is_flex_context(
    parent_el: &IrElement,
    parent_style: &ResolvedStyle,
    single_compound_flex_rules: &[&Compound],
    has_multi_compound_flex_rule: bool,
) -> bool {
    if parent_style.taffy_style.display == taffy::Display::Flex {
        return true;
    }
    statically_declares_display(
        parent_el,
        single_compound_flex_rules,
        has_multi_compound_flex_rule,
    )
}

pub fn check_inline_context(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    dynamic_rules: &[DynamicRule],
    rich_text_blocks: &[usize],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let (single_compound_flex_rules, has_multi_compound_flex_rule) =
        collect_flex_class_rules(dynamic_rules);
    let (single_compound_block_rules, has_multi_compound_block_rule) =
        collect_display_class_rules(dynamic_rules, "block");

    let mut diagnostics = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };

        let Some(spec) = find_tag(&el.tag) else {
            continue;
        };
        if spec.display != DisplayDefault::Inline {
            continue;
        }

        if el
            .semantic
            .is_some_and(|s| TEXT_LEVEL_SEMANTICS.contains(&s))
        {
            continue;
        }

        if el.semantic == Some(SemanticKind::Link) {
            continue;
        }

        if styles[idx].taffy_style.display == taffy::Display::Block
            || statically_declares_display(
                el,
                &single_compound_block_rules,
                has_multi_compound_block_rule,
            )
        {
            continue;
        }

        let Some(parent_id) = node.parent else {
            continue;
        };
        let IrNodeKind::Element(parent_el) = &tree.nodes[parent_id.0].kind else {
            continue;
        };

        if is_flex_context(
            parent_el,
            &styles[parent_id.0],
            &single_compound_flex_rules,
            has_multi_compound_flex_rule,
        ) {
            continue;
        }

        // 投影内容的实际父级由组件的 slot 决定。
        if parent_el.semantic == Some(SemanticKind::CustomElement) {
            continue;
        }

        // 富文本中的图片按字形同行排版。
        if el.semantic == Some(SemanticKind::Image) && rich_text_blocks.contains(&parent_id.0) {
            continue;
        }

        diagnostics.push(Diagnostic::error(
            DiagnosticCode::FenceInlineElementInBlockContext,
            format!(
                "inline element <{tag}> is directly inside a block container — \
                 Yio renders it block-level (fills width + stacks vertically), \
                 which differs from the browser's inline behavior (shrink-to-fit + horizontal flow). \
                 Yio has no inline flow outside flex. \
                 Fix (pick one): \
                 (1) make the parent a flex container (add display:flex; add flex-wrap:wrap for multi-element rows); \
                 (2) set display:block on the element if you intentionally want it to fill width / behave as a block.",
                tag = el.tag
            ),
            line_map.source_location(node.span.start, file.to_string()),
        ));
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::parse_template;

    fn has_block_context_diag(result: &crate::pipeline::ParsedTemplate, tag: &str) -> bool {
        result.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::FenceInlineElementInBlockContext
                && d.message.contains(&format!("<{tag}>"))
        })
    }

    #[test]
    fn bare_inline_in_block_errors() {
        let result = parse_template(r#"<div><button>Buy</button></div>"#, "t.html");
        assert!(
            has_block_context_diag(&result, "button"),
            "block div 里的裸 button 应报错: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn inline_in_flex_ok() {
        let result = parse_template(
            r#"<div style="display:flex"><button>Buy</button></div>"#,
            "t.html",
        );
        assert!(
            !has_block_context_diag(&result, "button"),
            "flex 容器里的 button 不应报错: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn inline_in_class_flex_ok() {
        let result = parse_template(
            r#"<style>.row { display:flex; flex-wrap:wrap }</style><div class="row"><button>x</button></div>"#,
            "t.html",
        );
        assert!(
            !has_block_context_diag(&result, "button"),
            "class 规则 flex 容器里的 button 不应报错: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn inline_in_attr_selector_flex_ok() {
        let result = parse_template(
            r#"<style>[role="tablist"] { display:flex }</style><div role="tablist"><button role="tab">a</button><button role="tab">b</button></div>"#,
            "t.html",
        );
        assert!(
            !has_block_context_diag(&result, "button"),
            "属性选择器 flex 容器里的 button 不应报错: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn inline_in_id_selector_flex_ok() {
        let result = parse_template(
            r#"<style>#tabs { display:flex }</style><div id="tabs"><button>x</button></div>"#,
            "t.html",
        );
        assert!(
            !has_block_context_diag(&result, "button"),
            "id 选择器 flex 容器里的 button 不应报错: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn conditional_state_selector_flex_still_errors() {
        let result = parse_template(
            r#"<style>[aria-checked="true"] { display:flex }</style><div role="switch" aria-checked="true"><button>x</button></div>"#,
            "t.html",
        );
        assert!(
            has_block_context_diag(&result, "button"),
            "条件化 flex（状态属性选择器）不应静态放行: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn explicit_display_block_ok() {
        let result = parse_template(
            r#"<div><button style="display:block">Full-width</button></div>"#,
            "t.html",
        );
        assert!(
            !has_block_context_diag(&result, "button"),
            "显式 display:block 的 button 不应报错（有意块级）: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn class_display_block_ok() {
        let result = parse_template(
            r#"<style>.blk { display: block }</style><div><button class="blk">Full-width</button></div>"#,
            "t.html",
        );
        assert!(
            !has_block_context_diag(&result, "button"),
            "class 规则 display:block 的 button 不应报错: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn text_level_semantic_in_block_ok() {
        let result = parse_template(r#"<div><span>x</span></div>"#, "t.html");
        assert!(
            !has_block_context_diag(&result, "span"),
            "block div 里的 span 不应报错（文本级语义豁免）: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn multiple_inlines_each_error() {
        let result = parse_template(
            r#"<div><button>A</button><button>B</button></div>"#,
            "t.html",
        );
        let count = result
            .diagnostics
            .iter()
            .filter(|d| d.code == DiagnosticCode::FenceInlineElementInBlockContext)
            .count();
        assert_eq!(count, 2, "两个裸 button 各报一次，got {count}");
    }

    #[test]
    fn block_element_not_flagged() {
        let result = parse_template(r#"<div><div>inner</div></div>"#, "t.html");
        assert!(
            !has_block_context_diag(&result, "div"),
            "block div 不应报 inline 上下文错: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn inline_in_block_inside_flex_still_errors() {
        let result = parse_template(
            r#"<div style="display:flex"><div><button>x</button></div></div>"#,
            "t.html",
        );
        assert!(
            has_block_context_diag(&result, "button"),
            "button 的直接父是 block div（即使外层 flex）→ 仍报错: {:?}",
            result.diagnostics
        );
    }
}
