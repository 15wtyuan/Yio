//! 吸附轴需要可滚动的容器及至少一个在该轴上对齐的子项。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrNodeKind, IrTree};
use yio_core::style::dynamic::DynamicRule;
use yio_core::style::resolved::{OverflowMode, ResolvedStyle, SnapAlign, SnapTypeMode};

#[derive(Debug, Clone, Copy)]
struct SnapFlags {
    snap_type: SnapTypeMode,
    child_align_declared: bool,
    snap_axis_scrollable: bool,
}

fn snap_flags(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[DynamicRule],
    idx: usize,
) -> SnapFlags {
    let s = &styles[idx];
    let mut snap_type = s.scroll_snap_type;
    // 匹配规则可能在不同状态下生效。只要一种状态可滚动，就不报告缺少滚动能力。
    let mut x_capable = capable(s.overflow_x);
    let mut y_capable = capable(s.overflow_y);
    for r in rules {
        if selector_has_runtime_mutable_attr(r)
            || !crate::control_css_check::selector_matches_node(&r.selector, tree, idx)
        {
            continue;
        }
        for d in &r.declarations {
            match d.prop.as_str() {
                "scroll-snap-type" => {
                    if let Some(m) = yio_core::style::mapping::parse_scroll_snap_type(&d.value) {
                        if m != SnapTypeMode::None && snap_type == SnapTypeMode::None {
                            snap_type = m;
                        }
                    }
                }
                "overflow-x" if capable(parse_overflow_decl(&d.value)) => x_capable = true,
                "overflow-y" if capable(parse_overflow_decl(&d.value)) => y_capable = true,
                _ => {}
            }
        }
    }
    let snap_axis_scrollable = match snap_type {
        SnapTypeMode::XMandatory => x_capable,
        SnapTypeMode::YMandatory => y_capable,
        SnapTypeMode::None => false,
    };
    let mut child_align_declared = false;
    for &c in &tree.nodes[idx].children {
        let node = &tree.nodes[c.0];
        if !matches!(node.kind, IrNodeKind::Element(_)) || styles.get(c.0).is_none() {
            continue;
        }
        if styles[c.0].scroll_snap_align != SnapAlign::None {
            child_align_declared = true;
            break;
        }
        let from_rule = rules.iter().any(|r| {
            !selector_has_runtime_mutable_attr(r)
                && crate::control_css_check::selector_matches_node(&r.selector, tree, c.0)
                && r.declarations.iter().any(|d| {
                    d.prop == "scroll-snap-align"
                        && yio_core::style::mapping::parse_scroll_snap_align(&d.value)
                            .is_some_and(|a| a != SnapAlign::None)
                })
        });
        if from_rule {
            child_align_declared = true;
            break;
        }
    }
    SnapFlags {
        snap_type,
        child_align_declared,
        snap_axis_scrollable,
    }
}

fn capable(m: OverflowMode) -> bool {
    matches!(m, OverflowMode::Scroll | OverflowMode::Auto)
}

fn parse_overflow_decl(v: &str) -> OverflowMode {
    match v.trim() {
        "scroll" => OverflowMode::Scroll,
        "auto" => OverflowMode::Auto,
        "hidden" => OverflowMode::Hidden,
        _ => OverflowMode::Visible,
    }
}

fn selector_has_runtime_mutable_attr(rule: &DynamicRule) -> bool {
    use crate::inline_context_check::RUNTIME_MUTABLE_ATTRS;
    rule.selector.compound.iter().any(|c| {
        c.attrs
            .iter()
            .any(|a| RUNTIME_MUTABLE_ATTRS.contains(&a.name.as_str()))
    })
}

pub fn check_snap(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[DynamicRule],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        if !matches!(node.kind, IrNodeKind::Element(_)) || styles.get(idx).is_none() {
            continue;
        }
        let f = snap_flags(tree, styles, rules, idx);
        if f.snap_type == SnapTypeMode::None {
            continue;
        }
        let loc = line_map.source_location(node.span.start, file.to_string());
        if !f.snap_axis_scrollable {
            diags.push(Diagnostic::warning(
                DiagnosticCode::FenceSnapNoEffect,
                "scroll-snap-type declared on an element whose snap axis has no \
                     overflow:scroll/auto — snapping only applies to scroll containers. \
                     The declaration is inert (matching browser behavior, no snap \
                     happens); add overflow (e.g. `overflow-x:scroll`) or move \
                     scroll-snap-type to the scroll container."
                    .to_string(),
                loc,
            ));
        } else if !f.child_align_declared {
            diags.push(Diagnostic::warning(
                DiagnosticCode::FenceSnapNoEffect,
                "scroll-snap-type declared but no direct child declares \
                     scroll-snap-align — children default to `none` (no snap area), \
                     so the container will not snap (matching browser behavior). \
                     Add `scroll-snap-align:start|center|end` to the page children."
                    .to_string(),
                loc,
            ));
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
    fn w1_snap_without_overflow_warns() {
        let html = r#"<div style="scroll-snap-type:x mandatory">
  <div style="scroll-snap-align:start"></div>
</div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has(&r, DiagnosticCode::FenceSnapNoEffect, Severity::Warning),
            "无 overflow 的 snap-type 应 warning: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w2_no_aligned_children_warns() {
        let html = r#"<div style="overflow-x:scroll;scroll-snap-type:x mandatory">
  <div></div>
</div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has(&r, DiagnosticCode::FenceSnapNoEffect, Severity::Warning),
            "无 align 子应 warning: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn healthy_banner_no_warning() {
        let html = r#"<div style="overflow-x:scroll;scroll-snap-type:x mandatory">
  <div style="scroll-snap-align:start"></div>
  <div style="scroll-snap-align:start"></div>
</div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceSnapNoEffect, Severity::Warning),
            "健康 banner 不该警告: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn class_rule_declarations_counted() {
        let html = r#"<style>
.carousel { overflow-x: scroll; scroll-snap-type: x mandatory; }
.page { scroll-snap-align: start; }
</style>
<div class="carousel"><div class="page"></div></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has(&r, DiagnosticCode::FenceSnapNoEffect, Severity::Warning),
            "class 规则声明的 banner 不该警告: {:?}",
            r.diagnostics
        );
    }
}
