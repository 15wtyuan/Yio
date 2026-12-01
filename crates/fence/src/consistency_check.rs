//! 检查会引起预览差异的默认样式，以及宿主能表示的裁剪范围。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap, SourceLocation};
use crate::ir::{IrNodeKind, IrTree};
use yio_core::style::resolved::{BorderStyle, ResolvedStyle};

fn resolve_lp(lp: taffy::style::LengthPercentage) -> f32 {
    let cl = lp.into_raw();
    if cl.tag() == taffy::style::CompactLength::LENGTH_TAG {
        cl.value()
    } else {
        0.0
    }
}

fn has_border_width(s: &ResolvedStyle) -> bool {
    let bw = &s.taffy_style.border;
    resolve_lp(bw.top) > 0.0
        || resolve_lp(bw.right) > 0.0
        || resolve_lp(bw.bottom) > 0.0
        || resolve_lp(bw.left) > 0.0
}

pub fn check_consistency(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[yio_core::style::dynamic::DynamicRule],
    file: &str,
    line_map: &LineMap,
    variable_images: &mut Vec<(String, SourceLocation)>,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        if !matches!(node.kind, IrNodeKind::Element(_)) {
            continue;
        }
        let Some(s) = styles.get(idx) else {
            continue;
        };

        if has_border_width(s) && s.border_style == [BorderStyle::None; 4] {
            diags.push(Diagnostic::warning(
                DiagnosticCode::FenceBorderWithoutStyle,
                "border-width has no visible effect while border-style is none. Add border-style:solid or dashed to show the stroke."
                    .to_string(),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }
    }
    diags.extend(crate::clip_check::check_scoped(
        tree,
        rules,
        &[],
        file,
        line_map,
        variable_images,
    ));
    diags
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Severity;
    use crate::pipeline::parse_template;

    fn has_diag(result: &crate::pipeline::ParsedTemplate, code: DiagnosticCode) -> bool {
        result.diagnostics.iter().any(|d| d.code == code)
    }

    fn has_warning(result: &crate::pipeline::ParsedTemplate, code: DiagnosticCode) -> bool {
        result
            .diagnostics
            .iter()
            .any(|d| d.code == code && d.severity == Severity::Warning)
    }

    #[test]
    fn w1_border_width_without_style_warns() {
        let html = r#"<div style="border-width:2px;border-color:#ff0000"></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has_warning(&r, DiagnosticCode::FenceBorderWithoutStyle),
            "border-width 无 border-style 应发 W1 warning: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w1_border_with_style_no_warn() {
        let html = r#"<div style="border:2px solid #ff0000"></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has_diag(&r, DiagnosticCode::FenceBorderWithoutStyle),
            "border 简写带 style 不应发 W1: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w1_border_style_longhand_no_warn() {
        let html = r#"<div style="border-width:2px;border-style:solid"></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has_diag(&r, DiagnosticCode::FenceBorderWithoutStyle),
            "border-style longhand 已声明不应发 W1: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w1_no_border_no_warn() {
        let html = r#"<div style="background-color:#fff"></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has_diag(&r, DiagnosticCode::FenceBorderWithoutStyle),
            "无 border 声明不应发 W1: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn e1_clip_path_on_scroll_container_errors() {
        let html = r#"<div style="overflow:scroll;clip-path:circle(50%)"></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has_diag(&r, DiagnosticCode::FenceClipPathScrollCombo),
            "scroll + clip-path 应发 E1 error: {:?}",
            r.diagnostics
        );
        let ok = parse_template(
            r#"<div style="overflow:hidden;clip-path:circle(50%)"></div>"#,
            "t.html",
        );
        assert!(
            !has_diag(&ok, DiagnosticCode::FenceClipPathScrollCombo),
            "hidden + clip-path 合法"
        );
    }

    #[test]
    fn e2_clip_chain_depth_gate() {
        let deep = r#"
            <div style="overflow:hidden"><div style="overflow:hidden">
            <div style="overflow:hidden"><div style="overflow:hidden">
            <div style="clip-path:circle(50%)"></div></div></div></div></div>"#;
        let r = parse_template(deep, "t.html");
        assert!(
            has_diag(&r, DiagnosticCode::FenceClipChainTooDeep),
            "5 层裁剪链应发 E2 error: {:?}",
            r.diagnostics
        );
        let four = r#"
            <div style="overflow:hidden"><div style="overflow:hidden">
            <div style="clip-path:circle(50%)"><div style="overflow:hidden">
            </div></div></div></div>"#;
        let ok = parse_template(four, "t.html");
        assert!(
            !has_diag(&ok, DiagnosticCode::FenceClipChainTooDeep),
            "4 层合法"
        );
    }
}
