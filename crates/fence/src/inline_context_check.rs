//! 检查行内元素的布局上下文。富文本、flex 子项和投影内容各有自己的布局规则。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrNodeKind, IrTree};
use crate::schema::tag::{find_tag, DisplayDefault, SemanticKind};
use crate::static_display::{self, NodeDisplay};
use yio_core::style::dynamic::DynamicRule;
use yio_core::style::resolved::ResolvedStyle;

const TEXT_LEVEL_SEMANTICS: &[SemanticKind] = &[SemanticKind::TextElement, SemanticKind::Slot];

pub fn check_inline_context(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    dynamic_rules: &[DynamicRule],
    rich_text_blocks: &[usize],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let display = static_display::resolve(tree, styles, dynamic_rules);
    check_with_display(tree, &display, rich_text_blocks, file, line_map)
}

pub(crate) fn check_with_display(
    tree: &IrTree,
    display: &[NodeDisplay],
    rich_text_blocks: &[usize],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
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

        if display[idx].layout == taffy::Display::Block {
            continue;
        }

        let Some(parent_id) = node.parent else {
            continue;
        };
        let IrNodeKind::Element(parent_el) = &tree.nodes[parent_id.0].kind else {
            continue;
        };

        if display[parent_id.0].layout == taffy::Display::Flex {
            continue;
        }

        // 投影内容的实际父级由组件的 slot 决定。
        if parent_el.semantic == Some(SemanticKind::CustomElement) {
            continue;
        }

        if matches!(
            el.semantic,
            Some(SemanticKind::Image | SemanticKind::LineBreak)
        ) && rich_text_blocks.contains(&parent_id.0)
        {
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
    fn display_rules_only_apply_in_their_matching_ancestor_chain() {
        let out = parse_template(
            r#"<style>.toolbar > .row { display:flex } .toolbar .wide { display:block }</style>
            <div><div class="toolbar"><div class="row"><button>OK</button></div></div>
            <div class="row"><button class="wide">Outside</button></div></div>"#,
            "menu.html",
        );
        let errors: Vec<_> = out
            .diagnostics
            .iter()
            .filter(|d| d.code == DiagnosticCode::FenceInlineElementInBlockContext)
            .collect();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].location.line, 3);
    }

    #[test]
    fn layout_uses_inline_priority_specificity_and_source_order() {
        let result = parse_template(
            r#"<style>.panel {display:flex} #plain {display:block} .panel {display:block} .row {display:flex}</style>
            <div><div id="plain" class="row"><button>ID wins</button></div>
            <div class="panel"><button>Last wins</button></div>
            <div class="panel" style="display:flex"><button>Inline wins</button></div></div>"#,
            "menu.html",
        );
        let lines: Vec<_> = result
            .diagnostics
            .iter()
            .filter(|d| d.code == DiagnosticCode::FenceInlineElementInBlockContext)
            .map(|d| d.location.line)
            .collect();
        assert_eq!(lines, [2, 3]);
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
