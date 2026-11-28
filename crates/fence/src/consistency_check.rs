//! 检查会引起预览差异的默认样式，以及宿主能表示的裁剪范围。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrNodeKind, IrTree};
use yio_core::style::resolved::{BackgroundSize, BorderStyle, OverflowMode, ResolvedStyle};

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

fn has_background_image(s: &ResolvedStyle) -> bool {
    match &s.background_image {
        Some(img) => !img.is_empty() && img != "none",
        None => false,
    }
}

fn is_default_bg_size(s: &ResolvedStyle) -> bool {
    matches!(s.background_size, BackgroundSize::Stretch)
}

pub fn check_consistency(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        if !matches!(node.kind, IrNodeKind::Element(_)) {
            continue;
        }
        let Some(s) = styles.get(idx) else {
            continue;
        };

        if has_border_width(s) && s.border_style == BorderStyle::None {
            diags.push(Diagnostic::warning(
                DiagnosticCode::FenceBorderWithoutStyle,
                "border-width declared without border-style — the CSS initial value \
                 `border-style:none` means browsers render NO border, but Yio \
                 draws one, so the browser preview will not match the runtime. \
                 Add `border-style:solid` (or use the `border:2px solid <color>` \
                 shorthand) so both render the border consistently."
                    .to_string(),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }

        if has_background_image(s) && is_default_bg_size(s) {
            diags.push(Diagnostic::warning(
                DiagnosticCode::FenceBgImageWithoutSize,
                "background-image declared without background-size — the CSS initial \
                 value is `auto` (natural image size), but Yio defaults to \
                 `stretch` (fill the box), so the browser preview will not match the \
                 runtime. Add explicit `background-size` (cover/contain/stretch) so \
                 both render identically."
                    .to_string(),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }

        if s.clip_path.is_some()
            && (s.overflow_x == OverflowMode::Scroll || s.overflow_y == OverflowMode::Scroll)
        {
            diags.push(Diagnostic::error(
                DiagnosticCode::FenceClipPathScrollCombo,
                "clip-path on a scroll container (overflow:scroll/auto) is not supported — the scroll viewport clip is a rect translated by scroll position and has no shape equivalent. Use overflow:hidden if you only need clipping, or clip the content inside the scroller.".to_string(),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }

        if s.clip_path.is_some()
            || s.overflow_x != OverflowMode::Visible
            || s.overflow_y != OverflowMode::Visible
        {
            let mut depth = 1usize;
            let mut cur = node.parent;
            while let Some(pid) = cur {
                let pnode = &tree.nodes[pid.0];
                let is_clipper = styles.get(pid.0).is_some_and(|ps| {
                    ps.clip_path.is_some()
                        || ps.overflow_x != OverflowMode::Visible
                        || ps.overflow_y != OverflowMode::Visible
                });
                if is_clipper {
                    depth += 1;
                }
                cur = pnode.parent;
            }
            if depth > MAX_CLIP_CHAIN {
                diags.push(Diagnostic::error(
                    DiagnosticCode::FenceClipChainTooDeep,
                    format!(
                        "clip chain too deep: {} nested clippers (overflow + clip-path) along the ancestor chain — the backend reserves clip slots for at most {} levels. Flatten a layer or remove one clip.",
                        depth, MAX_CLIP_CHAIN
                    ),
                    line_map.source_location(node.span.start, file.to_string()),
                ));
            }
        }
    }
    diags
}

/// 与渲染器的 MAX_CLIP_CHAIN 保持一致，每层裁剪占一个着色器槽位。
const MAX_CLIP_CHAIN: usize = 4;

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
    fn w2_bg_image_without_size_warns() {
        let html = r#"<div style="background-image:url(a.png)"></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            has_warning(&r, DiagnosticCode::FenceBgImageWithoutSize),
            "background-image 无 background-size 应发 W2 warning: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w2_bg_image_with_size_no_warn() {
        let html = r#"<div style="background-image:url(a.png);background-size:cover"></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has_diag(&r, DiagnosticCode::FenceBgImageWithoutSize),
            "background-image + size 不应发 W2: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn w2_no_bg_image_no_warn() {
        let html = r#"<div style="background-color:#fff"></div>"#;
        let r = parse_template(html, "t.html");
        assert!(
            !has_diag(&r, DiagnosticCode::FenceBgImageWithoutSize),
            "无 background-image 不应发 W2: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn helpers_detect_declared_values() {
        let mut s = ResolvedStyle::default();
        assert!(!has_border_width(&s), "默认无 border-width");
        assert!(!has_background_image(&s), "默认无 background-image");
        assert!(is_default_bg_size(&s), "默认 background-size=Stretch");

        s.taffy_style.border = taffy::geometry::Rect::length(3.0_f32);
        assert!(has_border_width(&s), "四边 3px 应判为有 border-width");

        s.background_image = Some("x.png".into());
        assert!(has_background_image(&s), "有 url 应判为有 background-image");

        s.background_size = BackgroundSize::Cover;
        assert!(!is_default_bg_size(&s), "Cover 非默认");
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
