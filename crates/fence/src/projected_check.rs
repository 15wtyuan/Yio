//! 检查页面选择器是否引用了只出现在组件投影内容中的类名。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrNodeKind, IrTree};
use crate::schema::tag::SemanticKind;
use std::collections::HashSet;

pub(crate) fn warn_projected_only_rules(
    tree: &IrTree,
    dynamic_rules: &[yio_core::style::dynamic::DynamicRule],
    file: &str,
    line_map: &LineMap,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut projected_classes: HashSet<String> = HashSet::new();
    let mut page_classes: HashSet<String> = HashSet::new();
    let mut stack: Vec<(usize, bool)> = tree.roots.iter().map(|r| (r.0, false)).collect();
    while let Some((idx, under_host)) = stack.pop() {
        let node = &tree.nodes[idx];
        if let IrNodeKind::Element(el) = &node.kind {
            let is_host = matches!(el.semantic, Some(SemanticKind::CustomElement));
            if let Some(class_attr) = el.attributes.iter().find(|a| a.name == "class") {
                let bucket = if under_host {
                    &mut projected_classes
                } else {
                    &mut page_classes
                };
                bucket.extend(class_attr.value.split_whitespace().map(str::to_string));
            }
            for child in &node.children {
                stack.push((child.0, under_host || is_host));
            }
        } else {
            for child in &node.children {
                stack.push((child.0, under_host));
            }
        }
    }
    let only_projected: HashSet<&str> = projected_classes
        .iter()
        .map(String::as_str)
        .filter(|c| !page_classes.contains(*c))
        .collect();
    if only_projected.is_empty() {
        return;
    }

    for rule in dynamic_rules {
        // 多段选择器的类名可能指向页面上的祖先，不能据此判断投影内容。
        let comp = &rule.selector.compound;
        if comp.len() != 1
            || comp[0].tag.is_some()
            || comp[0].id.is_some()
            || !comp[0].attrs.is_empty()
            || comp[0].pseudo_hover
            || comp[0].pseudo_active
            || comp[0].pseudo_disabled
            || comp[0].pseudo_focus
            || comp[0].pseudo_nth_child.is_some()
            || comp[0].classes.is_empty()
        {
            continue;
        }
        if comp[0]
            .classes
            .iter()
            .any(|c| only_projected.contains(c.as_str()))
        {
            diagnostics.push(Diagnostic::warning(
                DiagnosticCode::FencePageRuleProjectedOnly,
                format!(
                    "rule \"{}\" only matches content projected into component slots — \
                     page CSS does not cross the component style wall, so it never applies \
                     at runtime (browser previews show it working). Style projected content \
                     in the component's own <style>",
                    rule.selector.raw
                ),
                line_map.source_location(0, file.to_string()),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::parse_template;

    #[test]
    fn page_rule_matching_only_projected_content_warns() {
        let out = parse_template(
            "<style>.qis { width: 10px }</style>\
             <my-widget><span slot=\"cost\" class=\"qis\"></span></my-widget>",
            "page.html",
        );
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FencePageRuleProjectedOnly),
            "应出 W5 警告: {:?}",
            out.diagnostics
        );
    }

    #[test]
    fn shared_class_rule_does_not_warn() {
        let out = parse_template(
            "<style>.qis { width: 10px }</style>\
             <div class=\"qis\"></div>\
             <my-widget><span slot=\"cost\" class=\"qis\"></span></my-widget>",
            "page.html",
        );
        assert!(
            out.diagnostics
                .iter()
                .all(|d| d.code != DiagnosticCode::FencePageRuleProjectedOnly),
            "共享类规则不应警告: {:?}",
            out.diagnostics
        );
    }

    #[test]
    fn unimplemented_transition_is_a_build_error() {
        let out = parse_template(
            "<style>.a { transition: margin 0.3s }</style><div class=\"a\">x</div>",
            "page.html",
        );
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceTransitionUnsupportedProp
                    && d.severity == crate::diagnostic::Severity::Error),
            "{:?}",
            out.diagnostics
        );
    }

    #[test]
    fn transition_transform_is_supported() {
        let out = parse_template(
            "<style>.a { transition: transform 0.15s ease-out } .a:hover { transform: translateY(-2px) }</style><div class=\"a\">x</div>",
            "page.html",
        );
        assert!(
            out.diagnostics
                .iter()
                .all(|d| d.code != DiagnosticCode::FenceTransitionUnsupportedProp),
            "transform transition 不应警告: {:?}",
            out.diagnostics
        );
    }

    #[test]
    fn inline_sizing_in_rich_subtree_warns() {
        let out = parse_template(
            "<style>.dot { width: 10px; height: 10px }</style>\
             <div>hi <span class=\"dot\"></span></div>",
            "page.html",
        );
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceInlineSizing),
            "应出 inline sizing 警告: {:?}",
            out.diagnostics
        );
    }

    #[test]
    fn flex_item_span_does_not_warn() {
        let out = parse_template(
            "<style>.row { display: flex } .dot { width: 10px }</style>\
             <div class=\"row\"><span class=\"dot\"></span></div>",
            "page.html",
        );
        assert!(
            out.diagnostics
                .iter()
                .all(|d| d.code != DiagnosticCode::FenceInlineSizing),
            "flex item 不应警告: {:?}",
            out.diagnostics
        );
    }
}
