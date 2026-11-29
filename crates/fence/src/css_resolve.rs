use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrNodeKind, IrTree};
use crate::schema::css::{
    find_css_prop, find_shorthand, parse_animation_value, validate_animation_value, CssValueParser,
};
use crate::schema::tag::{find_tag, DisplayDefault, SemanticKind};
use yio_core::style::mapping::apply_decl;
use yio_core::style::resolved::{DisplayMode, ResolvedStyle, TextAlign, TextDecoration};
use yio_core::style::syntax::DeclarationList;

pub(crate) fn unsupported_hint(prop: &str) -> Option<&'static str> {
    Some(match prop {
        "visibility" => "Yio has no visibility:hidden. To hide an element use `display:none` (removes layout space) or `opacity:0` (keeps space).",
        "cursor" | "outline" | "user-select" => {
            "not supported by fence — remove this declaration."
        }
        _ => return None,
    })
}

pub fn resolve_inline_styles(tree: &IrTree) -> Vec<ResolvedStyle> {
    resolve_inline_styles_with_diags(tree, "<inline>", &LineMap::new("")).0
}

pub fn resolve_inline_styles_with_diags(
    tree: &IrTree,
    file: &str,
    line_map: &LineMap,
) -> (Vec<ResolvedStyle>, Vec<Diagnostic>) {
    let mut styles: Vec<ResolvedStyle> = (0..tree.nodes.len())
        .map(|_| ResolvedStyle::default())
        .collect();
    let mut diagnostics = Vec::new();

    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };

        let spec = find_tag(&el.tag);
        let display_default = match (spec, el.tag.contains('-')) {
            (Some(spec), _) => Some(spec.display),
            (None, true) => Some(DisplayDefault::Block),
            (None, false) => None,
        };
        if let Some(display_default) = display_default {
            match display_default {
                DisplayDefault::Block => {
                    styles[idx].display_mode = DisplayMode::Block;
                    styles[idx].taffy_style.display = taffy::Display::Block;
                }
                DisplayDefault::Inline => {
                    styles[idx].display_mode = DisplayMode::Flex;
                    // 行内元素使用内部 flex 布局，文本折叠由后续分类决定。
                }
                DisplayDefault::None => {
                    styles[idx].display_mode = DisplayMode::None;
                    // 布局器和绘制器都需要看到相同的隐藏状态。
                    styles[idx].taffy_style.display = taffy::Display::None;
                }
            }
            if spec.is_some_and(|s| s.semantic == SemanticKind::Button) {
                styles[idx].text_align = TextAlign::Center;
                if let Some(bit) = yio_core::style::dynamic::inherited_bit("text-align") {
                    styles[idx].inherited_set.0 |= bit;
                }
                styles[idx].taffy_style.justify_content = Some(taffy::JustifyContent::CENTER);
                styles[idx].taffy_style.align_items = Some(taffy::AlignItems::CENTER);
            }
            if spec.is_some_and(|s| s.semantic == SemanticKind::Link) {
                styles[idx].color = [0.0, 0.0, 238.0 / 255.0, 1.0];
                if let Some(bit) = yio_core::style::dynamic::inherited_bit("color") {
                    styles[idx].inherited_set.0 |= bit;
                }
                styles[idx].text_decoration = TextDecoration::Underline;
            }
        }

        if el.tag == "img" {
            // HTML 尺寸是低优先级的呈现提示，因此不设置 inline_declared。
            let size = &mut styles[idx].taffy_style.size;
            for (name, axis) in [("width", &mut size.width), ("height", &mut size.height)] {
                let Some(attr) = el.attributes.iter().find(|a| a.name == name) else {
                    continue;
                };
                let value = attr.value.trim_ascii();
                if let Some(pixels) = value
                    .parse::<u32>()
                    .ok()
                    .filter(|_| value.bytes().all(|b| b.is_ascii_digit()))
                {
                    *axis = taffy::Dimension::length(pixels as f32);
                } else {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::FenceBadAttrValue,
                        format!("<img {name}> expects a nonnegative integer in CSS pixels; use CSS {name} for lengths with units"),
                        line_map.source_location(attr.span.start, file.to_string()),
                    ));
                }
            }
        }
        if el.attributes.iter().any(|a| a.name == "hidden")
            && !el
                .attributes
                .iter()
                .any(|a| a.name == "role" && a.value == "dialog")
        {
            styles[idx].display_mode = DisplayMode::None;
            styles[idx].taffy_style.display = taffy::Display::None;
        }
        if let Some(style_attr) = el.attributes.iter().find(|a| a.name == "style") {
            let mut el_customs: Vec<(String, String)> = Vec::new();
            let mut deferred_overflow = false;
            for decl in DeclarationList::new(&style_attr.value).iter() {
                let Some(value) = decl.value else { continue };
                let prop = decl.name;
                let is_overflow = matches!(prop, "overflow" | "overflow-x" | "overflow-y");

                // 自定义属性由运行时按继承关系求值，打包时保留原声明。
                if crate::var_check::is_custom_prop(prop) {
                    if let Some(msg) = crate::var_check::var_shape_error(value) {
                        diagnostics.push(Diagnostic::error(
                            DiagnosticCode::FenceBadCssValue,
                            msg,
                            line_map.source_location(node.span.start, file.to_string()),
                        ));
                    } else {
                        styles[idx]
                            .deferred_inline
                            .push(yio_core::style::dynamic::Declaration {
                                prop: prop.to_string(),
                                value: value.to_string(),
                            });
                        el_customs.push((prop.to_string(), value.to_string()));
                    }
                    continue;
                }

                let is_known = find_css_prop(prop).is_some() || find_shorthand(prop).is_some();
                if !is_known {
                    let hint = unsupported_hint(prop).unwrap_or(
                        "not supported by fence — remove or replace with a supported property.",
                    );
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::FenceUnknownCssProp,
                        format!("CSS property \"{}\": {}", prop, hint),
                        line_map.source_location(node.span.start, file.to_string()),
                    ));
                    continue;
                }

                if crate::var_check::value_has_var(value) {
                    if let Some(msg) = crate::var_check::var_shape_error(value) {
                        diagnostics.push(Diagnostic::error(
                            DiagnosticCode::FenceBadCssValue,
                            msg,
                            line_map.source_location(node.span.start, file.to_string()),
                        ));
                        continue;
                    }
                    styles[idx]
                        .deferred_inline
                        .push(yio_core::style::dynamic::Declaration {
                            prop: prop.to_string(),
                            value: value.to_string(),
                        });
                    if let Some(bit) = yio_core::style::dynamic::inline_bit(prop) {
                        styles[idx].inline_declared |= bit;
                    }
                    deferred_overflow |= is_overflow;
                    continue;
                }

                if let Some(msg) = crate::value_check::value_error(prop, value) {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::FenceBadCssValue,
                        msg,
                        line_map.source_location(node.span.start, file.to_string()),
                    ));
                    continue;
                }
                if let Some(note) = crate::value_check::display_inline_warning(value) {
                    diagnostics.push(Diagnostic::warning(
                        DiagnosticCode::FenceDisplayInline,
                        format!("CSS property \"display\": {note}"),
                        line_map.source_location(node.span.start, file.to_string()),
                    ));
                }

                if let Some(spec) = find_css_prop(prop) {
                    match &spec.parser {
                        CssValueParser::Keyword(_) => {
                            if let Some(message) = crate::value_check::keyword_error(prop, value) {
                                diagnostics.push(Diagnostic::error(
                                    DiagnosticCode::FenceBadCssValue,
                                    message,
                                    line_map.source_location(node.span.start, file.to_string()),
                                ));
                                continue;
                            }
                        }
                        CssValueParser::Animation => {
                            if !validate_animation_value(value) {
                                diagnostics.push(Diagnostic::error(
                                    DiagnosticCode::FenceBadCssValue,
                                    format!(
                                        "value \"{}\" is not valid for CSS property \"{}\"",
                                        value, prop
                                    ),
                                    line_map.source_location(node.span.start, file.to_string()),
                                ));
                            } else {
                                styles[idx].animation = parse_animation_value(value);
                            }
                            continue;
                        }
                        CssValueParser::Transition => {
                            if let Some((code, message)) =
                                crate::value_check::transition_error(value)
                            {
                                diagnostics.push(Diagnostic::error(
                                    code,
                                    message,
                                    line_map.source_location(node.span.start, file.to_string()),
                                ));
                                continue;
                            }
                            styles[idx]
                                .deferred_inline
                                .retain(|d| d.prop != "transition");
                        }
                        _ => {}
                    }
                }

                // 解析器对非法整数会回退为零，围栏需要在这个回退之前报告错误。
                if matches!(prop, "z-index" | "order") && value.parse::<i32>().is_err() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::FenceBadCssValue,
                        format!(
                            "value \"{}\" is not valid for CSS property \"{}\" (integer required)",
                            value, prop
                        ),
                        line_map.source_location(node.span.start, file.to_string()),
                    ));
                    continue;
                }

                if !apply_decl(&mut styles[idx], prop, value) {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::FenceBadCssValue,
                        format!(
                            "value \"{}\" is not valid for CSS property \"{}\"",
                            value, prop
                        ),
                        line_map.source_location(node.span.start, file.to_string()),
                    ));
                } else {
                    // 含变量的简写在运行时展开，后续轴声明须按原顺序重放。
                    if (deferred_overflow && is_overflow)
                        || matches!(
                            prop,
                            "font-effect"
                                | "caret-color"
                                | "placeholder-color"
                                | "selection-color"
                                | "selection-background"
                                | "-webkit-text-security"
                                | "clip-path"
                                | "text-shadow"
                                | "-webkit-text-stroke"
                                | "background-clip"
                                | "-webkit-background-clip"
                        )
                    {
                        styles[idx]
                            .deferred_inline
                            .push(yio_core::style::dynamic::Declaration {
                                prop: prop.to_string(),
                                value: value.to_string(),
                            });
                    }
                    // 记录行内声明的来源，供运行时重算层叠时保持优先级。
                    if let Some(bit) = yio_core::style::dynamic::inline_bit(prop) {
                        styles[idx].inline_declared |= bit;
                    }
                    // 继承属性还需要标记显式赋值，避免父级覆盖。
                    if let Some(bit) = yio_core::style::dynamic::inherited_bit(prop) {
                        styles[idx].inherited_set.0 |= bit;
                    }
                }
            }
            for msg in crate::var_check::custom_prop_cycle_warnings(
                el_customs.iter().map(|(p, v)| (p.as_str(), v.as_str())),
            ) {
                diagnostics.push(Diagnostic::warning(
                    DiagnosticCode::FenceCustomPropCycle,
                    msg,
                    line_map.source_location(node.span.start, file.to_string()),
                ));
            }
        }
    }

    (styles, diagnostics)
}

#[cfg(test)]
fn resolve_for_test(tree: &IrTree) -> Vec<ResolvedStyle> {
    resolve_inline_styles_with_diags(tree, "<inline>", &LineMap::new("")).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree_builder::parse_html_to_ir;

    #[test]
    fn image_dimensions_are_overridable_presentation_hints() {
        let (tree, _) = parse_html_to_ir(r#"<img width="0" height="42" style="height:21px">"#);
        let style = &resolve_for_test(&tree)[tree.roots[0].0];
        assert_eq!(style.taffy_style.size.width, taffy::Dimension::length(0.0));
        assert_eq!(
            style.taffy_style.size.height,
            taffy::Dimension::length(21.0)
        );
        assert_eq!(
            style.inline_declared,
            yio_core::style::dynamic::INLINE_HEIGHT
        );
    }

    #[test]
    fn invalid_image_dimension_reports_the_attribute() {
        for value in ["", "-2", "+2", "2.5", "12px", "50%", "auto", "4294967296"] {
            let html = format!("<img\n width=\"{value}\">");
            let (tree, _) = parse_html_to_ir(&html);
            let (_, diagnostics) =
                resolve_inline_styles_with_diags(&tree, "size.html", &LineMap::new(&html));
            assert!(
                diagnostics
                    .iter()
                    .any(|d| d.code == DiagnosticCode::FenceBadAttrValue
                        && d.message.contains("width")
                        && d.location.line == 2),
                "{value:?}: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn inline_style_applies_color() {
        let (tree, _) = parse_html_to_ir(r#"<div style="color:#ff0000"></div>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(styles[id.0].color, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn display_block_overrides_default() {
        let (tree, _) = parse_html_to_ir(r#"<div style="display:block"></div>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(styles[id.0].display_mode, DisplayMode::Block);
    }

    #[test]
    fn display_grid_reports_error() {
        let (tree, _) = parse_html_to_ir(r#"<div style="display:grid"></div>"#);
        let (_, diags) = resolve_inline_styles_with_diags(&tree, "test.html", &LineMap::new(""));
        assert!(diags
            .iter()
            .any(|d| d.code == DiagnosticCode::FenceBadCssValue));
    }

    #[test]
    fn flex_defaults_to_row_direction() {
        let (tree, _) = parse_html_to_ir(r#"<div style="display:flex"></div>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(
            styles[id.0].taffy_style.flex_direction,
            taffy::FlexDirection::Row
        );
    }

    #[test]
    fn explicit_flex_direction_preserved() {
        let (tree, _) =
            parse_html_to_ir(r#"<div style="display:flex; flex-direction:column"></div>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(
            styles[id.0].taffy_style.flex_direction,
            taffy::FlexDirection::Column
        );
    }

    #[test]
    fn inline_inherited_sets_bit() {
        let (tree, _) = parse_html_to_ir(r#"<span style="color:#0000ff"></span>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        let color_bit = yio_core::style::dynamic::inherited_bit("color").unwrap();
        assert!(
            styles[id.0].inherited_set.0 & color_bit != 0,
            "inline color must set inherited_set COLOR bit"
        );
    }

    #[test]
    fn inline_non_inherited_sets_no_bit() {
        let (tree, _) = parse_html_to_ir(r#"<div style="width:100px"></div>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(
            styles[id.0].inherited_set.0, 0,
            "non-inherited width must not set any inherited bit"
        );
    }

    #[test]
    fn inline_font_size_sets_bit() {
        let (tree, _) = parse_html_to_ir(r#"<div style="font-size:20px"></div>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        let fs_bit = yio_core::style::dynamic::inherited_bit("font-size").unwrap();
        assert_eq!(
            styles[id.0].inherited_set.0 & fs_bit,
            fs_bit,
            "inline font-size must set inherited_set FONT_SIZE bit"
        );
    }

    #[test]
    fn button_default_text_align_is_center() {
        let (tree, _) = parse_html_to_ir(r#"<button>Buy</button>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(
            styles[id.0].text_align,
            yio_core::style::resolved::TextAlign::Center,
            "button UA 默认 text-align: center"
        );
        let ta_bit = yio_core::style::dynamic::inherited_bit("text-align").unwrap();
        assert_eq!(
            styles[id.0].inherited_set.0 & ta_bit,
            ta_bit,
            "button UA text-align 必须置 INH_TEXT_ALIGN bit 防 propagate 覆盖"
        );
    }

    #[test]
    fn explicit_text_align_overrides_button_default() {
        let (tree, _) = parse_html_to_ir(r#"<button style="text-align:left">Buy</button>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(
            styles[id.0].text_align,
            yio_core::style::resolved::TextAlign::Left,
            "显式 text-align:left 覆盖 button UA center"
        );
    }

    #[test]
    fn non_button_keeps_default_text_align() {
        let (tree, _) = parse_html_to_ir(r#"<div>hi</div>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(
            styles[id.0].text_align,
            yio_core::style::resolved::TextAlign::Left,
            "div UA 无 text-align 默认（保持 Left）"
        );
    }

    #[test]
    fn button_default_flex_centering() {
        let (tree, _) = parse_html_to_ir(r#"<button>Buy</button>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(
            styles[id.0].taffy_style.justify_content,
            Some(taffy::JustifyContent::CENTER),
            "button UA justify-content: center"
        );
        assert_eq!(
            styles[id.0].taffy_style.align_items,
            Some(taffy::AlignItems::CENTER),
            "button UA align-items: center"
        );
    }

    #[test]
    fn explicit_justify_align_overrides_button_default() {
        let (tree, _) = parse_html_to_ir(
            r#"<button style="justify-content:flex-start; align-items:flex-end">x</button>"#,
        );
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_eq!(
            styles[id.0].taffy_style.justify_content,
            Some(taffy::JustifyContent::FLEX_START),
            "显式 justify-content 覆盖 button UA center"
        );
        assert_eq!(
            styles[id.0].taffy_style.align_items,
            Some(taffy::AlignItems::FLEX_END),
            "显式 align-items 覆盖 button UA center"
        );
    }

    #[test]
    fn non_button_keeps_default_justify_align() {
        let (tree, _) = parse_html_to_ir(r#"<div>hi</div>"#);
        let styles = resolve_for_test(&tree);
        let id = tree.roots[0];
        assert_ne!(
            styles[id.0].taffy_style.justify_content,
            Some(taffy::JustifyContent::CENTER),
            "div 不沾 button UA center"
        );
    }

    #[test]
    fn inline_animation_valid_no_diagnostic() {
        let (tree, _) = parse_html_to_ir(r#"<div style="animation:fadeIn .4s both"></div>"#);
        let (_styles, diags) =
            resolve_inline_styles_with_diags(&tree, "test.html", &LineMap::new(""));
        assert!(diags.is_empty(), "合法 animation 值不应报诊断: {diags:?}");
    }

    #[test]
    fn inline_animation_invalid_reports_diagnostic() {
        let (tree, _) = parse_html_to_ir(r#"<div style="animation:bogusKeyword"></div>"#);
        let (_styles, diags) =
            resolve_inline_styles_with_diags(&tree, "test.html", &LineMap::new(""));
        assert!(
            diags
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceBadCssValue
                    && d.message.contains("animation")),
            "非法 animation 值应报 FenceBadCssValue: {diags:?}"
        );
    }

    #[test]
    fn box_sizing_reports_unsupported_values() {
        let r = crate::parse_template(r#"<div style="box-sizing:padding-box"></div>"#, "t.html");
        let d = r
            .diagnostics
            .iter()
            .find(|d| d.code == DiagnosticCode::FenceBadCssValue)
            .expect("should error");
        assert!(d.message.contains("content-box") && d.message.contains("border-box"));
    }

    #[test]
    fn visibility_error_guides_to_display_none() {
        let r = crate::parse_template(r#"<div style="visibility:hidden"></div>"#, "t.html");
        let d = r
            .diagnostics
            .iter()
            .find(|d| d.code == DiagnosticCode::FenceUnknownCssProp)
            .expect("should error");
        assert!(
            d.message.contains("display:none"),
            "msg should suggest display:none: {}",
            d.message
        );
    }

    #[test]
    fn z_index_integer_accepted_and_auto_rejected() {
        let ok = crate::parse_template(
            r#"<div style="position:relative;z-index:5"></div><div style="position:relative;z-index:-3"></div>"#,
            "t.html",
        );
        assert!(
            ok.diagnostics.is_empty(),
            "integer z-index should pass: {:?}",
            ok.diagnostics
        );
        let bad = crate::parse_template(
            r#"<div style="position:relative;z-index:auto"></div>"#,
            "t.html",
        );
        assert!(
            bad.diagnostics.iter().any(
                |d| d.code == DiagnosticCode::FenceBadCssValue && d.message.contains("z-index")
            ),
            "z-index:auto should error: {:?}",
            bad.diagnostics
        );
    }

    #[test]
    fn animation_longhands_accepted_and_list_rejected() {
        let ok = crate::parse_template(
            r#"<div style="animation-name:fade; animation-duration:.4s; animation-delay:.1s; animation-timing-function:ease-in; animation-iteration-count:3; animation-direction:alternate; animation-fill-mode:forwards; animation-play-state:running"></div>"#,
            "t.html",
        );
        assert!(
            ok.diagnostics.is_empty(),
            "longhands should pass: {:?}",
            ok.diagnostics
        );
        let bad = crate::parse_template(
            r#"<div style="animation-duration:.4s, .8s"></div>"#,
            "t.html",
        );
        assert!(
            bad.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceBadCssValue),
            "comma list in longhand should error: {:?}",
            bad.diagnostics
        );
    }

    #[test]
    fn flex_wrap_reverse_rejected() {
        let r = crate::parse_template(r#"<div style="flex-wrap:wrap-reverse"></div>"#, "t.html");
        assert!(
            r.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceBadCssValue
                    && d.message.contains("wrap-reverse")),
            "wrap-reverse should error: {:?}",
            r.diagnostics
        );
    }

    #[test]
    fn link_ua_defaults_blue_and_underline() {
        let (tree, _) = parse_html_to_ir(r#"<div>看<a href="x">商店</a></div>"#);
        let styles = resolve_for_test(&tree);
        let a_idx = tree
            .nodes
            .iter()
            .position(|n| matches!(&n.kind, IrNodeKind::Element(e) if e.tag == "a"))
            .expect("a element");
        assert_eq!(styles[a_idx].color, [0.0, 0.0, 238.0 / 255.0, 1.0]);
        assert_eq!(styles[a_idx].text_decoration, TextDecoration::Underline);
        let color_bit = yio_core::style::dynamic::inherited_bit("color").unwrap();
        assert_eq!(
            styles[a_idx].inherited_set.0 & color_bit,
            color_bit,
            "UA 链接色须烙 INH_COLOR bit 防 propagate 覆盖"
        );
    }

    #[test]
    fn author_overrides_link_ua() {
        let r = crate::parse_template(
            r#"<div>看<a href="x" style="color:#ff0000; text-decoration:none">商店</a></div>"#,
            "t.html",
        );
        assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
        let a_idx = r
            .tree
            .nodes
            .iter()
            .position(|n| matches!(&n.kind, IrNodeKind::Element(e) if e.tag == "a"))
            .expect("a element");
        assert_eq!(
            r.styles[a_idx].color,
            [1.0, 0.0, 0.0, 1.0],
            "作者色覆盖 UA 蓝"
        );
        assert_eq!(
            r.styles[a_idx].text_decoration,
            TextDecoration::None,
            "作者 text-decoration:none 覆盖 UA underline"
        );
    }

    #[test]
    fn text_decoration_value_domain() {
        let ok = crate::parse_template(
            r#"<div>看<a href="x" style="text-decoration:underline">商店</a> <span style="text-decoration:none">普通</span></div>"#,
            "t.html",
        );
        assert!(ok.diagnostics.is_empty(), "{:?}", ok.diagnostics);
        let bad = crate::parse_template(
            r#"<div><span style="text-decoration:line-through">划线</span></div>"#,
            "t.html",
        );
        assert!(
            bad.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceBadCssValue
                    && d.message.contains("line-through")),
            "line-through 应按值域外报错: {:?}",
            bad.diagnostics
        );
    }
}
