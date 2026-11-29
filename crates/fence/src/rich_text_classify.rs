//! 连续的行内子节点可以折叠为同一段富文本。缩进空白不参与行内与块级分类。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrNodeKind, IrTree};
use crate::schema::tag::{find_tag, DisplayDefault, SemanticKind};
use crate::selector::{selector_matches_node, unconditional};
use crate::static_display::{self, NodeDisplay};
use yio_core::style::dynamic::{DynamicRule, DynamicRuleTable, ParsedSelector};
use yio_core::style::resolved::ResolvedStyle;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChildRole {
    Inline,
    Block,
    Neutral,
}

fn classify_child(kind: &IrNodeKind, display: NodeDisplay) -> ChildRole {
    match kind {
        IrNodeKind::Text(t) if !t.trim().is_empty() => ChildRole::Inline,
        IrNodeKind::Element(el) => match el.semantic {
            Some(SemanticKind::Image | SemanticKind::LineBreak) => ChildRole::Inline,
            Some(SemanticKind::TextElement | SemanticKind::Link) if !display.explicit_flex => {
                ChildRole::Inline
            }
            _ => ChildRole::Block,
        },
        _ => ChildRole::Neutral,
    }
}

pub fn classify_rich_text(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    dynamic_rules: &[DynamicRule],
    file: &str,
    line_map: &LineMap,
) -> (Vec<usize>, Vec<Diagnostic>) {
    let display = static_display::resolve(tree, styles, dynamic_rules);
    classify_with_display(tree, &display, file, line_map)
}

pub(crate) fn classify_with_display(
    tree: &IrTree,
    display: &[NodeDisplay],
    file: &str,
    line_map: &LineMap,
) -> (Vec<usize>, Vec<Diagnostic>) {
    let mut rich = Vec::new();
    let mut diagnostics = Vec::new();

    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        let container = match el.semantic {
            Some(SemanticKind::TextElement) => !display[idx].explicit_flex,
            Some(SemanticKind::CustomElement) => false,
            // 隐藏的块容器仍需为日后显示的链接保留富文本结构。
            _ if display[idx].layout == taffy::Display::None => {
                find_tag(&el.tag).is_some_and(|tag| tag.display == DisplayDefault::Block)
            }
            _ => display[idx].layout == taffy::Display::Block,
        };
        if !container {
            continue;
        }

        // slot 可以投影块级内容，折叠成文本会丢失结构。
        if el.semantic == Some(SemanticKind::TextElement)
            && node.children.iter().any(|c| {
                matches!(
                    &tree.nodes[c.0].kind,
                    IrNodeKind::Element(ce) if ce.semantic == Some(SemanticKind::Slot)
                )
            })
        {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceSlotInInlineContext,
                format!(
                    "<{}> hosts <slot> without display:flex: slot-projected children \
                         land in an inline context and cannot participate in host layout \
                         with their own display (block children fold into one inline line \
                         or get skipped). Fix: move the slot into a <div>, or declare \
                         display:flex on the span",
                    el.tag
                ),
                line_map.source_location(node.span.start, file.to_string()),
            ));
            continue;
        }

        if display[idx].children_pending_projection {
            continue;
        }
        let mut inline_cnt = 0usize;
        let mut block_cnt = 0usize;
        for child in &node.children {
            match classify_child(&tree.nodes[child.0].kind, display[child.0]) {
                ChildRole::Inline => inline_cnt += 1,
                ChildRole::Block => block_cnt += 1,
                ChildRole::Neutral => {}
            }
        }

        if inline_cnt == 0 {
            continue;
        }
        if block_cnt == 0 {
            rich.push(idx);
        } else {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceMixedInlineBlock,
                format!(
                    "<{tag}> mixes inline children (text/span/img) with block children \
                     (div/controls/template/slot). Yio rich-text inline flow requires the \
                     direct children to be ALL inline; a mix is undefined (some want horizontal \
                     flow, some want to fill width and stack). Fix (pick one): \
                     (1) wrap the inline children inside a single child <div> so this container's \
                     direct children are all block-level; \
                     (2) set display:flex on this container so every child becomes a flex item. \
                     For decorated frames (absolute-positioned background image behind foreground \
                     content), the canonical pattern is display:flex + align-items:center + \
                     justify-content:center on the frame.",
                    tag = el.tag
                ),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }
    }

    (rich, diagnostics)
}

/// 链接需要非空 href，且只能出现在能生成文本片段的上下文中。
pub(crate) fn check_inline_content(
    tree: &IrTree,
    rich_text_blocks: &[usize],
    display: &[NodeDisplay],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for node in tree.nodes.iter() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        if !matches!(
            el.semantic,
            Some(SemanticKind::Link | SemanticKind::LineBreak)
        ) {
            continue;
        }
        let outside = match node.parent {
            None => true,
            Some(parent_id) => {
                let parent = &tree.nodes[parent_id.0];
                let parent_legal = match &parent.kind {
                    IrNodeKind::Element(pel) => {
                        (matches!(pel.semantic, Some(SemanticKind::TextElement))
                            && !display[parent_id.0].explicit_flex)
                            || rich_text_blocks.contains(&parent_id.0)
                    }
                    _ => false,
                };
                !display[parent_id.0].children_pending_projection
                    && !parent_legal
                    && !matches!(
                        &parent.kind,
                        IrNodeKind::Element(p) if p.semantic == Some(SemanticKind::Link)
                    )
            }
        };
        if el.semantic == Some(SemanticKind::LineBreak) {
            if outside {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBreakOutsideRich,
                    "<br> requires an inline paragraph. Put it inside a span or a block containing only text and inline children.".to_owned(),
                    line_map.source_location(node.span.start, file.to_string()),
                ));
            }
            continue;
        }
        let href_ok = el
            .attributes
            .iter()
            .find(|a| a.name == "href")
            .is_some_and(|a| !a.value.trim().is_empty());
        if !href_ok {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceLinkHrefRequired,
                "<a> requires a non-empty href attribute (opaque link id; no URI \
                 semantics). An <a> without href is a dead element that can never \
                 raise a link event — write the target id, e.g. <a href=\"open-shop\">"
                    .to_string(),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }

        if outside {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceLinkOutsideRich,
                "<a> is only valid inside a rich-text-block context (a block \
                 container whose direct children are all inline: text/span/img, or a \
                 non-flex <span>). Yio folds the <a> subtree into the parent's \
                 inline flow there; anywhere else it renders as a plain block child \
                 and raises no link semantics. Fix: move the <a> into a block \
                 container holding only inline children"
                    .to_string(),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }

        for child in &node.children {
            let IrNodeKind::Element(cel) = &tree.nodes[child.0].kind else {
                continue;
            };
            let legal_span = matches!(cel.semantic, Some(SemanticKind::TextElement))
                && (!display[child.0].explicit_flex
                    || display[child.0].children_pending_projection);
            if !legal_span && cel.semantic != Some(SemanticKind::LineBreak) {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceLinkInvalidChild,
                    format!(
                        "<{}> is not allowed inside <a> — links are text-level: nest only \
                         text, <br> and non-flex <span>. Nested links (<a><a>) and image links \
                         (<a><img>) are both rejected; the hit model resolves link runs to \
                         the <a> node and only defines text runs",
                        cel.tag
                    ),
                    line_map.source_location(tree.nodes[child.0].span.start, file.to_string()),
                ));
            }
        }
    }
    diagnostics
}

pub fn check_expanded<'a>(
    tree: &IrTree,
    styles: impl Iterator<Item = &'a ResolvedStyle>,
    rules: &[DynamicRule],
    scopes: &[(usize, DynamicRuleTable)],
    file: &str,
    lines: &LineMap,
) -> (Vec<usize>, Vec<Diagnostic>) {
    let display = static_display::resolve_scoped(tree, styles, rules, scopes);
    check_layout(tree, &display, file, lines)
}

pub(crate) fn check_layout(
    tree: &IrTree,
    display: &[NodeDisplay],
    file: &str,
    lines: &LineMap,
) -> (Vec<usize>, Vec<Diagnostic>) {
    let (rich, mut diagnostics) = classify_with_display(tree, display, file, lines);
    diagnostics.extend(check_inline_content(tree, &rich, display, file, lines));
    diagnostics.extend(crate::inline_context_check::check_with_display(
        tree, display, &rich, file, lines,
    ));
    (rich, diagnostics)
}

const SIZING_PROPS: &[&str] = &[
    "width",
    "height",
    "min-width",
    "min-height",
    "max-width",
    "max-height",
];
fn el_declares_sizing(
    tree: &IrTree,
    idx: usize,
    el: &crate::ir::IrElement,
    sizing_rules: &[&ParsedSelector],
) -> bool {
    if let Some(style) = el.attributes.iter().find(|a| a.name == "style") {
        if yio_core::style::syntax::DeclarationList::new(&style.value)
            .iter()
            .any(|decl| SIZING_PROPS.contains(&decl.name))
        {
            return true;
        }
    }
    sizing_rules
        .iter()
        .any(|sel| selector_matches_node(sel, tree, idx))
}

fn under_custom_host(mut idx: usize, tree: &IrTree) -> bool {
    while let Some(p) = tree.nodes[idx].parent {
        if matches!(
            tree.nodes[p.0].kind,
            IrNodeKind::Element(ref el)
                if matches!(el.semantic, Some(SemanticKind::CustomElement))
        ) {
            return true;
        }
        idx = p.0;
    }
    false
}

/// 只有确定被折叠的行内内容才提示尺寸无效。投影子树的布局由组件决定。
pub(crate) fn warn_inline_sizing(
    tree: &IrTree,
    rich: &[usize],
    dynamic_rules: &[DynamicRule],
    file: &str,
    line_map: &LineMap,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let sizing_rules: Vec<_> = dynamic_rules
        .iter()
        .filter(|rule| {
            unconditional(rule)
                && rule
                    .declarations
                    .iter()
                    .any(|d| SIZING_PROPS.contains(&d.prop.as_str()))
        })
        .map(|rule| &rule.selector)
        .collect();
    let mut stack: Vec<usize> = Vec::new();
    for &root_idx in rich {
        if under_custom_host(root_idx, tree) {
            continue;
        }
        stack.extend(tree.nodes[root_idx].children.iter().map(|c| c.0));
        while let Some(idx) = stack.pop() {
            if let IrNodeKind::Element(el) = &tree.nodes[idx].kind {
                if matches!(el.semantic, Some(SemanticKind::TextElement))
                    && el_declares_sizing(tree, idx, el, &sizing_rules)
                {
                    diagnostics.push(Diagnostic::warning(
                        DiagnosticCode::FenceInlineSizing,
                        format!(
                            "<span class=\"{}\"> declares width/height inside a rich-text \
                             inline flow — inline elements have no box of their own and the \
                             declaration has no effect (same as browsers). Size it as a flex \
                             item (a div child of a display:flex container) or use <img>.",
                            el.attributes
                                .iter()
                                .find(|a| a.name == "class")
                                .map(|a| a.value.as_str())
                                .unwrap_or("")
                        ),
                        line_map.source_location(tree.nodes[idx].span.start, file.to_string()),
                    ));
                }
            }
            stack.extend(tree.nodes[idx].children.iter().map(|c| c.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::parse_template;

    #[test]
    fn all_inline_classified() {
        let out = parse_template(r#"<div>Hello <span>x</span></div>"#, "t.html");
        let root = out.tree.roots[0].0;
        assert!(out.rich_text_blocks.contains(&root));
        assert!(out
            .diagnostics
            .iter()
            .all(|d| d.code != DiagnosticCode::FenceMixedInlineBlock));
    }

    #[test]
    fn unrelated_flex_and_state_rules_keep_inline_links() {
        let html = r#"<style>.tools > .row {display:flex} .copy:hover span {display:flex}</style>
            <div class="copy">Read <a href="details"><span>details</span></a></div>"#;
        let out = parse_template(html, "page.html");
        let root = out.tree.roots[0].0;
        assert!(out.rich_text_blocks.contains(&root));
        assert!(!out.diagnostics.iter().any(|d| matches!(
            d.code,
            DiagnosticCode::FenceLinkOutsideRich | DiagnosticCode::FenceLinkInvalidChild
        )));
    }

    #[test]
    fn a_hidden_block_keeps_its_link_runs_for_when_it_is_shown() {
        let out = parse_template(
            r#"<style>.closed {display:none}</style><div class="closed"><a href="item">Item</a></div>"#,
            "panel.html",
        );
        assert!(out.rich_text_blocks.contains(&out.tree.roots[0].0));
        assert!(!out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::FenceLinkOutsideRich));
    }

    #[test]
    fn whitespace_only_text_is_neutral() {
        let out = parse_template(
            "<div>\n    <div>a</div>\n    <div>b</div>\n</div>",
            "t.html",
        );
        let root = out.tree.roots[0].0;
        assert!(
            !out.rich_text_blocks.contains(&root),
            "全 block 子（含装饰空白）不应标 rich-text-block"
        );
        assert!(
            out.diagnostics
                .iter()
                .all(|d| d.code != DiagnosticCode::FenceMixedInlineBlock),
            "块间装饰空白不应触发 mixed: {:?}",
            out.diagnostics
        );
    }

    #[test]
    fn explicit_flex_span_is_block_child() {
        let out = parse_template(
            r#"<div>
    <span style="display:flex;flex-direction:column"><span>a</span></span>
</div>"#,
            "t.html",
        );
        let root = out.tree.roots[0].0;
        assert!(
            !out.rich_text_blocks.contains(&root),
            "flex-span 是 block 子，父不得标 rich-text-block"
        );
        assert!(
            out.diagnostics
                .iter()
                .all(|d| d.code != DiagnosticCode::FenceMixedInlineBlock),
            "无 inline 子不应报 mixed: {:?}",
            out.diagnostics
        );

        let out2 = parse_template(
            r#"<div>名字 <span style="display:flex">a</span></div>"#,
            "t.html",
        );
        let root2 = out2.tree.roots[0].0;
        assert!(
            !out2.rich_text_blocks.contains(&root2),
            "mixed 容器不得标 rich-text-block"
        );
        assert!(
            out2.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceMixedInlineBlock),
            "text + flex-span 须按 mixed 报错（修前 flex-span 被算 inline、静默折一行）: {:?}",
            out2.diagnostics
        );

        let out3 = parse_template(r#"<div>Hello <span>x</span></div>"#, "t.html");
        let root3 = out3.tree.roots[0].0;
        assert!(out3.rich_text_blocks.contains(&root3));
    }

    #[test]
    fn class_flex_span_is_block_child() {
        let out = parse_template(
            r#"<style>.tip-desc { display: flex; flex-direction: column }</style>
<div>
    <span class="tip-desc"><span>a</span><span>b</span></span>
</div>"#,
            "t.html",
        );
        let root = out.tree.roots[0].0;
        assert!(
            !out.rich_text_blocks.contains(&root),
            "class-flex span 是 block 子，父不得标 rich-text-block"
        );
        assert!(out
            .diagnostics
            .iter()
            .all(|d| d.code != DiagnosticCode::FenceMixedInlineBlock));
    }

    #[test]
    fn slot_in_plain_span_errors() {
        let bad = parse_template(
            r#"<div><span class="tip-desc"><slot name="desc"></slot></span></div>"#,
            "t.html",
        );
        assert!(
            bad.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceSlotInInlineContext),
            "纯 span 包 slot 须报错（投影块级子无法按自身 display 布局）: {:?}",
            bad.diagnostics
        );

        let flex_ok = parse_template(
            r#"<div><span class="tip-desc" style="display:flex;flex-direction:column"><slot name="desc"></slot></span></div>"#,
            "t.html",
        );
        assert!(
            flex_ok
                .diagnostics
                .iter()
                .all(|d| d.code != DiagnosticCode::FenceSlotInInlineContext),
            "显式 flex 的 span 包 slot 合法: {:?}",
            flex_ok.diagnostics
        );

        let div_ok = parse_template(
            r#"<div><div class="tip-desc"><slot name="desc"></slot></div></div>"#,
            "t.html",
        );
        assert!(
            div_ok
                .diagnostics
                .iter()
                .all(|d| d.code != DiagnosticCode::FenceSlotInInlineContext),
            "div 包 slot 合法: {:?}",
            div_ok.diagnostics
        );
    }

    #[test]
    fn link_in_rich_block_is_legal() {
        let out = parse_template(r#"<div>看<a href="open-shop">商店</a></div>"#, "t.html");
        assert!(
            out.diagnostics.is_empty(),
            "合法链接不应报错: {:?}",
            out.diagnostics
        );
        let root = out.tree.roots[0].0;
        assert!(
            out.rich_text_blocks.contains(&root),
            "含 a 的全 inline 容器应分类进 rich_text_blocks"
        );
        let nested = parse_template(
            r#"<div>看<a href="x">商<span>店</span></a></div>"#,
            "t.html",
        );
        assert!(
            nested.diagnostics.is_empty(),
            "a 内嵌非 flex span 合法: {:?}",
            nested.diagnostics
        );
    }

    #[test]
    fn link_missing_or_blank_href_errors() {
        for html in [
            r#"<div>看<a>商店</a></div>"#,
            r#"<div>看<a href="">商店</a></div>"#,
            r#"<div>看<a href="   ">商店</a></div>"#,
        ] {
            let out = parse_template(html, "t.html");
            assert!(
                out.diagnostics
                    .iter()
                    .any(|d| d.code == DiagnosticCode::FenceLinkHrefRequired),
                "缺/空 href 应报 FenceLinkHrefRequired（{html}）: {:?}",
                out.diagnostics
            );
        }
    }

    #[test]
    fn link_outside_rich_errors() {
        let flex = parse_template(
            r#"<div style="display:flex"><a href="x">商店</a></div>"#,
            "t.html",
        );
        assert!(
            flex.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceLinkOutsideRich),
            "flex 容器里的 a 应报 FenceLinkOutsideRich: {:?}",
            flex.diagnostics
        );
        let mixed = parse_template(r#"<div><a href="x">商店</a><div>块</div></div>"#, "t.html");
        assert!(
            mixed
                .diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceLinkOutsideRich),
            "mixed 容器里的 a 应报 FenceLinkOutsideRich: {:?}",
            mixed.diagnostics
        );
        let root = parse_template(r#"<a href="x">孤立链接</a>"#, "t.html");
        assert!(
            root.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceLinkOutsideRich),
            "根级 a 应报 FenceLinkOutsideRich: {:?}",
            root.diagnostics
        );
    }

    #[test]
    fn link_invalid_children_error() {
        for html in [
            r#"<div>看<a href="a"><a href="b">双层</a></a></div>"#,
            r#"<div>看<a href="x"><img src="i.png"></a></div>"#,
            r#"<div>看<a href="x"><button>按钮</button></a></div>"#,
        ] {
            let out = parse_template(html, "t.html");
            let d = out
                .diagnostics
                .iter()
                .find(|d| d.code == DiagnosticCode::FenceLinkInvalidChild)
                .unwrap_or_else(|| {
                    panic!(
                        "非法子应报 FenceLinkInvalidChild（{html}）: {:?}",
                        out.diagnostics
                    )
                });
            assert!(
                d.message.contains("<a><a>") && d.message.contains("<a><img>"),
                "报错文案须点名 a-in-a 与 img-in-a 写法: {}",
                d.message
            );
        }
    }
}
