//! 连续的行内子节点可以折叠为同一段富文本。缩进空白不参与行内与块级分类。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::inline_context_check::{collect_flex_class_rules, is_flex_context};
use crate::ir::{IrNodeKind, IrTree};
use crate::schema::tag::SemanticKind;
use yio_core::style::resolved::ResolvedStyle;

fn span_declares_flex(
    el: &crate::ir::IrElement,
    single_compound_flex_rules: &[&yio_core::style::dynamic::Compound],
    has_multi_compound_flex_rule: bool,
) -> bool {
    has_explicit_display_flex(el)
        || crate::inline_context_check::statically_declares_display(
            el,
            single_compound_flex_rules,
            has_multi_compound_flex_rule,
        )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChildRole {
    Inline,
    Block,
    Neutral,
}

fn classify_child(
    kind: &IrNodeKind,
    single_compound_flex_rules: &[&yio_core::style::dynamic::Compound],
    has_multi_compound_flex_rule: bool,
) -> ChildRole {
    match kind {
        IrNodeKind::Text(t) => {
            if t.trim().is_empty() {
                ChildRole::Neutral
            } else {
                ChildRole::Inline
            }
        }
        IrNodeKind::Element(el) => match el.semantic {
            Some(SemanticKind::Image) => ChildRole::Inline,
            Some(SemanticKind::TextElement) => {
                if span_declares_flex(el, single_compound_flex_rules, has_multi_compound_flex_rule)
                {
                    ChildRole::Block
                } else {
                    ChildRole::Inline
                }
            }
            Some(SemanticKind::Link) => {
                if span_declares_flex(el, single_compound_flex_rules, has_multi_compound_flex_rule)
                {
                    ChildRole::Block
                } else {
                    ChildRole::Inline
                }
            }
            _ => ChildRole::Block,
        },
        IrNodeKind::Comment(_) | IrNodeKind::Doctype { .. } => ChildRole::Neutral,
    }
}

/// 显式使用 flex 的文本容器保留子节点，供布局和交互使用。
fn is_block_container(
    idx: usize,
    tree: &IrTree,
    styles: &[ResolvedStyle],
    single_compound_flex_rules: &[&yio_core::style::dynamic::Compound],
    has_multi_compound_flex_rule: bool,
) -> bool {
    let IrNodeKind::Element(el) = &tree.nodes[idx].kind else {
        return false;
    };
    if matches!(el.semantic, Some(SemanticKind::TextElement)) {
        return !span_declares_flex(el, single_compound_flex_rules, has_multi_compound_flex_rule);
    }
    // 自定义组件的投影内容要等 slot 展开后才有实际的布局上下文。
    if matches!(el.semantic, Some(SemanticKind::CustomElement)) {
        return false;
    }
    if styles[idx].taffy_style.display != taffy::Display::Block {
        return false;
    }
    !is_flex_context(
        el,
        &styles[idx],
        single_compound_flex_rules,
        has_multi_compound_flex_rule,
    )
}

fn has_explicit_display_flex(el: &crate::ir::IrElement) -> bool {
    let Some(style) = el.attributes.iter().find(|a| a.name == "style") else {
        return false;
    };
    for decl in style.value.split(';') {
        let mut parts = decl.split(':');
        if parts
            .next()
            .map(|p| p.trim().eq_ignore_ascii_case("display"))
            .unwrap_or(false)
        {
            if let Some(v) = parts.next() {
                if v.trim().eq_ignore_ascii_case("flex") {
                    return true;
                }
            }
        }
    }
    false
}

pub fn classify_rich_text(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    dynamic_rules: &[yio_core::style::dynamic::DynamicRule],
    file: &str,
    line_map: &LineMap,
) -> (Vec<usize>, Vec<Diagnostic>) {
    let (single_compound_flex_rules, has_multi_compound_flex_rule) =
        collect_flex_class_rules(dynamic_rules);

    let mut rich = Vec::new();
    let mut diagnostics = Vec::new();

    for (idx, node) in tree.nodes.iter().enumerate() {
        if !is_block_container(
            idx,
            tree,
            styles,
            &single_compound_flex_rules,
            has_multi_compound_flex_rule,
        ) {
            continue;
        }

        // slot 可以投影块级内容，折叠成文本会丢失结构。
        if let IrNodeKind::Element(el) = &node.kind {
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
        }

        let mut inline_cnt = 0usize;
        let mut block_cnt = 0usize;
        for child in &node.children {
            match classify_child(
                &tree.nodes[child.0].kind,
                &single_compound_flex_rules,
                has_multi_compound_flex_rule,
            ) {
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
            let IrNodeKind::Element(el) = &node.kind else {
                continue;
            };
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
pub(crate) fn check_links(
    tree: &IrTree,
    rich_text_blocks: &[usize],
    dynamic_rules: &[yio_core::style::dynamic::DynamicRule],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let (single_compound_flex_rules, has_multi_compound_flex_rule) =
        collect_flex_class_rules(dynamic_rules);
    let mut diagnostics = Vec::new();
    for node in tree.nodes.iter() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        if el.semantic != Some(SemanticKind::Link) {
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

        let outside = match node.parent {
            None => true,
            Some(parent_id) => {
                let parent = &tree.nodes[parent_id.0];
                let parent_legal = match &parent.kind {
                    IrNodeKind::Element(pel) => {
                        (matches!(pel.semantic, Some(SemanticKind::TextElement))
                            && !span_declares_flex(
                                pel,
                                &single_compound_flex_rules,
                                has_multi_compound_flex_rule,
                            ))
                            || rich_text_blocks.contains(&parent_id.0)
                    }
                    _ => false,
                };
                !parent_legal
                    && !matches!(
                        &parent.kind,
                        IrNodeKind::Element(p) if p.semantic == Some(SemanticKind::Link)
                    )
            }
        };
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
                && !span_declares_flex(
                    cel,
                    &single_compound_flex_rules,
                    has_multi_compound_flex_rule,
                );
            if !legal_span {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceLinkInvalidChild,
                    format!(
                        "<{}> is not allowed inside <a> — links are text-level: nest only \
                         text and non-flex <span>. Nested links (<a><a>) and image links \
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

const SIZING_PROPS: &[&str] = &[
    "width",
    "height",
    "min-width",
    "min-height",
    "max-width",
    "max-height",
];
fn collect_sizing_class_rules(
    dynamic_rules: &[yio_core::style::dynamic::DynamicRule],
) -> Vec<&yio_core::style::dynamic::Compound> {
    dynamic_rules
        .iter()
        .filter(|r| {
            r.selector.compound.len() == 1
                && r.declarations
                    .iter()
                    .any(|d| SIZING_PROPS.contains(&d.prop.as_str()))
        })
        .map(|r| &r.selector.compound[0])
        .collect()
}

fn el_declares_sizing(
    el: &crate::ir::IrElement,
    sizing_rules: &[&yio_core::style::dynamic::Compound],
) -> bool {
    if let Some(style) = el.attributes.iter().find(|a| a.name == "style") {
        if style.value.split(';').any(|d| {
            d.split(':')
                .next()
                .is_some_and(|p| SIZING_PROPS.contains(&p.trim()))
        }) {
            return true;
        }
    }
    sizing_rules
        .iter()
        .any(|c| crate::inline_context_check::compound_statically_matches(c, el))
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
    dynamic_rules: &[yio_core::style::dynamic::DynamicRule],
    file: &str,
    line_map: &LineMap,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let sizing_rules = collect_sizing_class_rules(dynamic_rules);
    let mut stack: Vec<usize> = Vec::new();
    for &root_idx in rich {
        if under_custom_host(root_idx, tree) {
            continue;
        }
        stack.extend(tree.nodes[root_idx].children.iter().map(|c| c.0));
        while let Some(idx) = stack.pop() {
            if let IrNodeKind::Element(el) = &tree.nodes[idx].kind {
                if matches!(el.semantic, Some(SemanticKind::TextElement))
                    && el_declares_sizing(el, &sizing_rules)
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
