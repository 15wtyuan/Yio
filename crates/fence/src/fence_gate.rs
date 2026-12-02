use crate::css_resolve::unsupported_hint;
use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap, SourceLocation};
use crate::ir::{IrElement, IrNode, IrNodeKind, IrTree, Span};
use crate::schema::attr::{
    find_structural_attr, is_content_attr, is_global_attr, is_semantic_content_attr,
    AttrValueDomain, GLOBAL_ATTR_ENUMS,
};
use crate::schema::css::{find_css_prop, find_shorthand};
use crate::schema::tag::{
    find_tag, is_known_role, is_shell_tag, known_roles_list, resolve_semantic, SemanticKind,
};

pub fn run_fence_gate(tree: &IrTree, file: &str, line_map: &LineMap) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for id in tree.all_element_ids() {
        let node = &tree.nodes[id.0];
        if let IrNodeKind::Element(el) = &node.kind {
            validate_element(el, node, file, line_map, &mut diagnostics);
        }
    }
    diagnostics
}

fn loc(file: &str, offset: usize, line_map: &LineMap) -> SourceLocation {
    line_map.source_location(offset, file.to_string())
}

fn validate_element(
    element: &IrElement,
    node: &IrNode,
    file: &str,
    line_map: &LineMap,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let tag = element.tag.as_str();

    if !is_shell_tag(tag) && find_tag(tag).is_none() && !tag.contains('-') {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::FenceUnknownTag,
            format!("<{}> is not a recognized fence tag", tag),
            loc(file, node.span.start, line_map),
        ));
        return;
    }

    let tag_spec = find_tag(tag);
    let role = element
        .attributes
        .iter()
        .find(|a| a.name == "role")
        .map(|a| a.value.as_str());
    let semantic = resolve_semantic(tag, role);
    for attr in &element.attributes {
        if matches!(tag, "input" | "textarea") {
            let invalid = match attr.name.as_str() {
                "type" if tag == "input" && !attr.value.eq_ignore_ascii_case("text") => {
                    Some("only <input type=\"text\"> is supported")
                }
                "type" if tag == "textarea" => Some("<textarea> has no type attribute"),
                "maxlength"
                    if attr
                        .value
                        .parse::<u32>()
                        .ok()
                        .filter(|n| *n <= i32::MAX as u32)
                        .is_none() =>
                {
                    Some("maxlength must be a nonnegative integer up to 2147483647")
                }
                "role" if attr.value != "textbox" => {
                    Some("native text fields cannot change control type")
                }
                _ => None,
            };
            if let Some(message) = invalid {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadAttrValue,
                    message,
                    loc(file, attr.span.start, line_map),
                ));
                continue;
            }
            if attr.name == "role" && attr.value == "textbox" {
                continue;
            }
        }
        if is_global_attr(&attr.name) {
            if attr.name == "style" {
                validate_inline_style(attr, file, line_map, diagnostics);
            } else if attr.name == "role" && !is_known_role(&attr.value) {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceUnknownRole,
                    format!(
                        "role \"{}\" is not recognized. Known roles: {}. A misspelled role \
                         would silently turn the element into a plain container and skip all \
                         control validations, so the fence rejects it here.",
                        attr.value,
                        known_roles_list()
                    ),
                    loc(file, attr.span.start, line_map),
                ));
            } else if let Some((name, allowed)) = GLOBAL_ATTR_ENUMS
                .iter()
                .find(|(name, _)| *name == attr.name)
            {
                if !allowed.contains(&attr.value.as_str()) {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::FenceBadAttrValue,
                        format!(
                            "value \"{}\" for attribute \"{}\" is not allowed (expected one of: \
                             {}). The browser-default value \"auto\" has no self-drawn \
                             equivalent — set \"true\" or \"false\" explicitly.",
                            attr.value,
                            name,
                            allowed.join(" | ")
                        ),
                        loc(file, attr.span.start, line_map),
                    ));
                }
            } else if semantic == Some(SemanticKind::TabList)
                && attr.name == "data-activation"
                && attr.value != "manual"
                && attr.value != "automatic"
            {
                // data-* 通常可透传，只有被控件消费的属性才在对应位置校验取值。
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadAttrValue,
                    format!(
                        "value \"{}\" for attribute \"data-activation\" is not allowed on a \
                         tablist (expected \"manual\" | \"automatic\"); manual = arrow keys move \
                         focus only, Enter/Space commits the selection",
                        attr.value
                    ),
                    loc(file, attr.span.start, line_map),
                ));
            }
            continue;
        }

        if let Some(spec) = tag_spec.and_then(|ts| find_structural_attr(ts, &attr.name)) {
            validate_attr_value(
                &attr.name,
                &attr.value,
                &spec.values,
                attr.span,
                file,
                line_map,
                diagnostics,
            );
            continue;
        }

        if let Some(ts) = tag_spec {
            if is_content_attr(ts, &attr.name) {
                continue;
            }
        }

        if let Some(kind) = semantic {
            if is_semantic_content_attr(kind, &attr.name) {
                continue;
            }
        }

        diagnostics.push(Diagnostic::error(
            DiagnosticCode::FenceUnknownAttr,
            format!("attribute \"{}\" is not recognized on <{}>", attr.name, tag),
            loc(file, attr.span.start, line_map),
        ));
    }
}

fn validate_attr_value(
    name: &str,
    value: &str,
    domain: &AttrValueDomain,
    span: Span,
    file: &str,
    line_map: &LineMap,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match domain {
        AttrValueDomain::Enum(allowed) => {
            if !allowed.contains(&value) {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadAttrValue,
                    format!(
                        "value \"{}\" for attribute \"{}\" is not allowed",
                        value, name
                    ),
                    loc(file, span.start, line_map),
                ));
            }
        }
        AttrValueDomain::IdRef | AttrValueDomain::FreeText | AttrValueDomain::Number => {
            // ID 引用等整棵树的节点收齐后再检查。
        }
    }
}

fn validate_inline_style(
    attr: &crate::ir::IrAttribute,
    file: &str,
    line_map: &LineMap,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for decl in yio_core::style::syntax::DeclarationList::new(&attr.value).iter() {
        let prop = decl.name;
        if prop.is_empty() {
            continue;
        }
        if crate::var_check::is_custom_prop(prop) {
            continue;
        }
        if find_css_prop(prop).is_none() && find_shorthand(prop).is_none() {
            let hint = unsupported_hint(prop)
                .unwrap_or("not supported by fence — remove or replace with a supported property.");
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceUnknownCssProp,
                format!("CSS property \"{}\": {}", prop, hint),
                loc(file, line_map.inline_offset(attr, decl.offset), line_map),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::LineMap;
    use crate::tree_builder::{parse_html_to_ir_named, RawParse};

    fn gate(html: &str) -> Vec<Diagnostic> {
        let RawParse { tree, .. } = parse_html_to_ir_named(html, "test.html".into());
        let lm = LineMap::new(html);
        run_fence_gate(&tree, "test.html", &lm)
    }

    #[test]
    fn valid_tags_pass() {
        let diags = gate(r#"<div><span>ok</span></div>"#);
        let errors: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == crate::diagnostic::Severity::Error)
            .collect();
        assert!(
            errors.is_empty(),
            "valid tags should produce no errors: {:?}",
            errors
        );
    }

    #[test]
    fn unknown_tag_reported() {
        let diags = gate(r#"<video></video>"#);
        assert!(diags
            .iter()
            .any(|d| d.code == DiagnosticCode::FenceUnknownTag && d.message.contains("video")));
    }

    #[test]
    fn unknown_attr_reported() {
        let diags = gate(r#"<div bogus-attr="x"></div>"#);
        assert!(diags.iter().any(
            |d| d.code == DiagnosticCode::FenceUnknownAttr && d.message.contains("bogus-attr")
        ));
    }

    #[test]
    fn unknown_role_value_reported() {
        let diags = gate(r#"<div role="silder"><div data-slot="thumb"></div></div>"#);
        assert!(diags
            .iter()
            .any(|d| d.code == DiagnosticCode::FenceUnknownRole && d.message.contains("silder")));
    }

    #[test]
    fn known_roles_pass_gate() {
        let html = "<div role=\"tabpanel\"></div>\
                    <div role=\"dialog\"></div>\
                    <textarea></textarea>\
                    <div role=\"combobox\"><div role=\"listbox\">\
                    <div role=\"option\" value=\"en\">English</div></div></div>\
                    <div role=\"slider\"><div data-slot=\"thumb\"></div></div>";
        let diags = gate(html);
        let role_errors: Vec<_> = diags
            .iter()
            .filter(|d| d.code == DiagnosticCode::FenceUnknownRole)
            .collect();
        assert!(
            role_errors.is_empty(),
            "known roles must pass the gate: {:?}",
            role_errors
        );
    }

    #[test]
    fn option_value_attr_accepted_on_role_option_only() {
        let ok = gate(
            r#"<div role="combobox"><div role="listbox"><div role="option" value="en">English</div></div></div>"#,
        );
        let value_errors: Vec<_> = ok
            .iter()
            .filter(|d| {
                d.severity == crate::diagnostic::Severity::Error
                    && d.code == DiagnosticCode::FenceUnknownAttr
                    && d.message.contains("value")
            })
            .collect();
        assert!(
            value_errors.is_empty(),
            "value on role=option must pass: {value_errors:?}"
        );

        let bad = gate(r#"<div value="x"></div>"#);
        assert!(bad
            .iter()
            .any(|d| d.code == DiagnosticCode::FenceUnknownAttr && d.message.contains("value")));
    }

    #[test]
    fn global_attr_accepted() {
        let diags = gate(r#"<div id="x" class="y" data-z="w" style="color:red"></div>"#);
        let errors: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == crate::diagnostic::Severity::Error)
            .collect();
        assert!(
            errors.is_empty(),
            "global attrs should be accepted: {:?}",
            errors
        );
    }

    #[test]
    fn draggable_true_false_pass() {
        let ok = gate(r#"<div draggable="true" id="d1"></div><span draggable="false"></span>"#);
        let errors: Vec<_> = ok
            .iter()
            .filter(|d| d.severity == crate::diagnostic::Severity::Error)
            .collect();
        assert!(errors.is_empty(), "draggable=true/false: {errors:?}");
    }

    #[test]
    fn draggable_auto_and_bad_values_rejected() {
        for bad in ["auto", "TRUE", "1", ""] {
            let diags = gate(&format!(r#"<div draggable="{bad}"></div>"#));
            assert!(
                diags
                    .iter()
                    .any(|d| d.code == DiagnosticCode::FenceBadAttrValue
                        && d.message.contains("draggable")),
                "draggable=\"{bad}\" must be rejected"
            );
        }
    }

    #[test]
    fn data_activation_validated_on_tablist_only() {
        let ok = gate(
            r#"<div role="tablist" data-activation="manual"><button role="tab">a</button></div>"#,
        );
        let errors: Vec<_> = ok
            .iter()
            .filter(|d| d.severity == crate::diagnostic::Severity::Error)
            .collect();
        assert!(errors.is_empty(), "manual passes: {errors:?}");

        let bad = gate(
            r#"<div role="tablist" data-activation="auto"><button role="tab">a</button></div>"#,
        );
        assert!(bad
            .iter()
            .any(|d| d.code == DiagnosticCode::FenceBadAttrValue
                && d.message.contains("data-activation")));

        let elsewhere = gate(r#"<div data-activation="whatever"></div>"#);
        assert!(
            elsewhere.is_empty(),
            "free-form data-* elsewhere: {elsewhere:?}"
        );
    }
}
