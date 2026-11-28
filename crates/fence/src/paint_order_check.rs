//! 检查静态可见的定位、z-index 和兄弟元素绘制顺序。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrNodeKind, IrTree};
use yio_core::style::dynamic::DynamicRule;
use yio_core::style::resolved::{PositionDeclared, ResolvedStyle};

#[derive(Debug, Clone, Copy)]
struct StackingFlags {
    positioned: bool,
    z_declared: bool,
    rendered: bool,
}

/// 同一元素可能命中多条样式。只要其中一条允许定位，就避免报告确定无效的 z-index。
fn stacking_flags(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[DynamicRule],
    idx: usize,
) -> StackingFlags {
    let s = &styles[idx];
    let mut flags = StackingFlags {
        positioned: s.position_declared != PositionDeclared::Static,
        z_declared: s.z_declared,
        rendered: s.taffy_style.display != taffy::Display::None,
    };
    for r in rules {
        if selector_has_runtime_mutable_attr(r)
            || !crate::control_css_check::selector_matches_node(&r.selector, tree, idx)
        {
            continue;
        }
        for d in &r.declarations {
            match d.prop.as_str() {
                "position" => {
                    let v = d.value.trim().to_ascii_lowercase();
                    if v == "relative" || v == "absolute" {
                        flags.positioned = true;
                    }
                }
                "z-index" => flags.z_declared = true,
                "display" if d.value.trim().eq_ignore_ascii_case("none") => {
                    flags.rendered = false;
                }
                _ => {}
            }
        }
    }
    flags
}

/// flex 子项即使采用静态定位也支持 z-index。
fn is_flex_item(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[DynamicRule],
    idx: usize,
) -> bool {
    let Some(parent) = tree.nodes[idx].parent else {
        return false;
    };
    let p = &styles[parent.0];
    if p.taffy_style.display == taffy::Display::Flex {
        return true;
    }
    rules.iter().any(|r| {
        !selector_has_runtime_mutable_attr(r)
            && crate::control_css_check::selector_matches_node(&r.selector, tree, parent.0)
            && r.declarations
                .iter()
                .any(|d| d.prop == "display" && d.value.trim().eq_ignore_ascii_case("flex"))
    })
}

fn selector_has_runtime_mutable_attr(rule: &DynamicRule) -> bool {
    use crate::inline_context_check::RUNTIME_MUTABLE_ATTRS;
    rule.selector.compound.iter().any(|c| {
        c.attrs
            .iter()
            .any(|a| RUNTIME_MUTABLE_ATTRS.contains(&a.name.as_str()))
    })
}

pub fn check_paint_order(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[DynamicRule],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();

    for (idx, node) in tree.nodes.iter().enumerate() {
        if !matches!(node.kind, IrNodeKind::Element(_)) {
            continue;
        }
        if styles.get(idx).is_none() {
            continue;
        }
        let f = stacking_flags(tree, styles, rules, idx);
        if f.z_declared && !f.positioned && !is_flex_item(tree, styles, rules, idx) {
            diags.push(
                Diagnostic::error(
                    DiagnosticCode::FenceZIndexOnStatic,
                    "z-index declared on a non-positioned element outside a flex \
                     container — browsers ignore z-index there (the element stays \
                     in the static paint layer), but the Yio runtime honors it, \
                     so the browser preview will not match the runtime paint \
                     order. Add `position:relative` (or `absolute`), or declare \
                     z-index on a child of a `display:flex` container."
                        .to_string(),
                    line_map.source_location(node.span.start, file.to_string()),
                )
                .with_help(
                    "cross-stack-safe stacking recipe: `position:relative` + \
                     explicit `z-index` on the element that needs a specific \
                     paint order.",
                ),
            );
        }
    }

    // 隐藏节点不参与同级画序。
    let mut groups: Vec<Vec<usize>> = vec![Vec::new()];
    for (idx, node) in tree.nodes.iter().enumerate() {
        if !matches!(node.kind, IrNodeKind::Element(_)) {
            continue;
        }
        let group_idx = match node.parent {
            Some(p) => p.0 + 1,
            None => 0,
        };
        if groups.len() <= group_idx {
            groups.resize(group_idx + 1, Vec::new());
        }
        groups[group_idx].push(idx);
    }
    let flags: Vec<Option<StackingFlags>> = tree
        .nodes
        .iter()
        .enumerate()
        .map(|(idx, node)| {
            if matches!(node.kind, IrNodeKind::Element(_)) && styles.get(idx).is_some() {
                Some(stacking_flags(tree, styles, rules, idx))
            } else {
                None
            }
        })
        .collect();
    for group in &groups {
        let rendered: Vec<usize> = group
            .iter()
            .copied()
            .filter(|&i| flags[i].is_some_and(|f| f.rendered))
            .collect();
        let has_stacking_sibling = rendered
            .iter()
            .any(|&i| flags[i].is_some_and(|f| f.positioned || f.z_declared));
        if !has_stacking_sibling {
            continue;
        }
        for &i in &rendered {
            let f = flags[i].unwrap_or_else(|| stacking_flags(tree, styles, rules, i));
            if !f.positioned && !f.z_declared {
                diags.push(
                    Diagnostic::warning(
                        DiagnosticCode::FenceMixedPaintOrder,
                        "static element shares a parent with positioned/z \
                         siblings but declares no z-index — in CSS painting \
                         order, positioned elements always paint above static \
                         content regardless of tree order, so this element may \
                         be silently covered. If the overlap is intended, make \
                         it explicit: `position:relative; z-index:0` (same \
                         visual, declared intent); otherwise give this element \
                         a higher z-index."
                            .to_string(),
                        line_map.source_location(tree.nodes[i].span.start, file.to_string()),
                    )
                    .with_help(
                        "paint order is determined by stacking classes (static \
                         → z0 positioned/opacity/transform → positive z), not \
                         by DOM order — undeclared order only works by luck.",
                    ),
                );
            }
        }
    }

    diags
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Severity;
    use crate::pipeline::parse_template;

    fn has(result: &crate::pipeline::ParsedTemplate, code: DiagnosticCode, sev: Severity) -> bool {
        result
            .diagnostics
            .iter()
            .any(|d| d.code == code && d.severity == sev)
    }

    #[test]
    fn e1_z_on_static_block_child_errors() {
        let html = r#"<div><div style="z-index:5"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has(&r, DiagnosticCode::FenceZIndexOnStatic, Severity::Error),
            "static block 子声明 z 应 error: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn e1_explicit_zero_still_errors() {
        let html = r#"<div><div style="z-index:0"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has(&r, DiagnosticCode::FenceZIndexOnStatic, Severity::Error),
            "显式 z-index:0 应 error: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn e1_positioned_z_passes() {
        let html = r#"<div><div style="position:relative;z-index:5"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceZIndexOnStatic, Severity::Error),
            "positioned 元素声明 z 合法: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn e1_flex_item_z_passes() {
        let html = r#"<div style="display:flex"><div style="z-index:5"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceZIndexOnStatic, Severity::Error),
            "flex item 声明 z 合法: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn e1_class_rule_position_counts() {
        let html = r#"<html><head><style>.chip{position:absolute;width:50px}</style></head><body><div><div class="chip" style="z-index:3">a</div></div></body></html>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceZIndexOnStatic, Severity::Error),
            "class 规则的 position 必须计入: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn e1_class_rule_z_also_errors() {
        let html = r#"<html><head><style>.card{z-index:3}</style></head><body><div><div class="card">a</div></div></body></html>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has(&r, DiagnosticCode::FenceZIndexOnStatic, Severity::Error),
            "class 规则声明的 z 同样要拦: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn e1_class_rule_flex_parent_passes() {
        let html = r#"<html><head><style>.row{display:flex}</style></head><body><div class="row"><div style="z-index:2">a</div></div></body></html>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceZIndexOnStatic, Severity::Error),
            "class flex 父的子声明 z 合法: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn e1_no_z_no_error() {
        let html = r#"<div><div style="width:10px"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceZIndexOnStatic, Severity::Error),
            "无 z 声明不应 error: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w1_mixed_siblings_warn_static_side() {
        let html = r#"<div><div class="base"></div><div class="overlay" style="position:absolute"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has(&r, DiagnosticCode::FenceMixedPaintOrder, Severity::Warning),
            "static/positioned 混排应 warning: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w1_class_rule_positioned_triggers() {
        let html = r#"<html><head><style>.overlay{position:absolute}</style></head><body><div><div class="base"></div><div class="overlay"></div></div></body></html>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has(&r, DiagnosticCode::FenceMixedPaintOrder, Severity::Warning),
            "class 规则 positioned 兄弟应触发: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w1_declared_intent_silences() {
        let html = r#"<div><div class="base" style="position:relative;z-index:0"></div><div class="overlay" style="position:absolute"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceMixedPaintOrder, Severity::Warning),
            "显式声明画序意图后不应 warning: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w1_all_static_no_warn() {
        let html = r#"<div><div class="a"></div><div class="b"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceMixedPaintOrder, Severity::Warning),
            "无 positioned 兄弟不应 warning: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w1_z_declared_sibling_triggers() {
        let html = r#"<div style="display:flex"><div class="a"></div><div class="b" style="z-index:2"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has(&r, DiagnosticCode::FenceMixedPaintOrder, Severity::Warning),
            "声明 z 的兄弟应触发混排 warning: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w1_display_none_sibling_ignored() {
        let html = r#"<div><div class="hidden" style="display:none;position:absolute"></div><div class="base"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceMixedPaintOrder, Severity::Warning),
            "display:none 兄弟不构成混排: {:?}",
            r.diagnostics
        );
        let html2 = r#"<html><head><style>.hidden{display:none}</style></head><body><div><div class="hidden" style="position:absolute"></div><div class="base"></div></div></body></html>"#;
        let r2 = parse_template(html2, "t.html");
        assert!(
            !has(&r2, DiagnosticCode::FenceMixedPaintOrder, Severity::Warning),
            "class 规则 display:none 兄弟不构成混排: {:?}",
            r2.diagnostics
        );
    }

    #[test]
    fn w1_root_group_scanned() {
        let html =
            r#"<div class="base"></div><div class="overlay" style="position:absolute"></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has(&r, DiagnosticCode::FenceMixedPaintOrder, Severity::Warning),
            "根级兄弟组同样适用: {:?}",
            r.diagnostics
        );
    }
}
