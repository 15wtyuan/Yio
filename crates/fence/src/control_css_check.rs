//! 控件外观由游戏的 CSS 提供，控件根节点及每个必需部件都需要命中样式。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrElement, IrNodeId, IrNodeKind, IrTree};
use yio_core::style::dynamic::{AttrOp, Combinator, Compound, DynamicRule, ParsedSelector};

const CONTROL_ROLES: &[&str] = &[
    "combobox",
    "slider",
    "spinbutton",
    "switch",
    "radio",
    "progressbar",
    "textbox",
];

fn node_role(el: &IrElement) -> Option<&str> {
    el.attributes
        .iter()
        .find(|a| a.name == "role")
        .map(|a| a.value.as_str())
}

fn is_control(el: &IrElement) -> bool {
    node_role(el).is_some_and(|r| CONTROL_ROLES.contains(&r))
}

/// 这里检查结构上的匹配可能性，伪类的当前状态由运行时决定。
fn compound_matches_element(c: &Compound, el: &IrElement) -> bool {
    if let Some(t) = &c.tag {
        if !t.eq_ignore_ascii_case(&el.tag) {
            return false;
        }
    }
    if let Some(id) = &c.id {
        let node_id = el
            .attributes
            .iter()
            .find(|a| a.name == "id")
            .map(|a| a.value.as_str());
        if node_id != Some(id.as_str()) {
            return false;
        }
    }
    if !c.classes.is_empty() {
        let node_classes: Vec<&str> = el
            .attributes
            .iter()
            .find(|a| a.name == "class")
            .map(|a| a.value.split_whitespace().collect())
            .unwrap_or_default();
        for cls in &c.classes {
            if !node_classes.contains(&cls.as_str()) {
                return false;
            }
        }
    }
    for a in &c.attrs {
        let node_attr = el
            .attributes
            .iter()
            .find(|na| na.name.eq_ignore_ascii_case(&a.name));
        match a.op {
            AttrOp::Exists => {
                if node_attr.is_none() {
                    return false;
                }
            }
            AttrOp::Eq => match node_attr {
                Some(na) => {
                    if na.value != a.value.as_deref().unwrap_or("") {
                        return false;
                    }
                }
                None => return false,
            },
        }
    }
    true
}

pub(crate) fn selector_matches_node(sel: &ParsedSelector, tree: &IrTree, node_idx: usize) -> bool {
    let comps = &sel.compound;
    if comps.is_empty() {
        return false;
    }
    let last = &comps[comps.len() - 1];
    let last_el = match &tree.nodes[node_idx].kind {
        IrNodeKind::Element(e) => e,
        _ => return false,
    };
    if !compound_matches_element(last, last_el) {
        return false;
    }
    if comps.len() == 1 {
        return true;
    }
    match_ancestor_chain(comps, comps.len() - 1, node_idx, tree)
}

fn match_ancestor_chain(
    comps: &[Compound],
    end_idx: usize,
    start_node: usize,
    tree: &IrTree,
) -> bool {
    if end_idx == 0 {
        return true;
    }
    let target_comp = &comps[end_idx - 1];
    let matched = |ancestor: IrNodeId| {
        matches!(&tree.nodes[ancestor.0].kind, IrNodeKind::Element(anc_el)
            if compound_matches_element(target_comp, anc_el))
            && match_ancestor_chain(comps, end_idx - 1, ancestor.0, tree)
    };
    match comps[end_idx].combinator {
        Combinator::Child => tree.nodes[start_node].parent.is_some_and(matched),
        Combinator::Descendant => {
            let mut cur = tree.nodes[start_node].parent;
            while let Some(ancestor) = cur {
                if matched(ancestor) {
                    return true;
                }
                cur = tree.nodes[ancestor.0].parent;
            }
            false
        }
    }
}

fn any_rule_matches(rules: &[DynamicRule], tree: &IrTree, node_idx: usize) -> bool {
    rules
        .iter()
        .any(|r| selector_matches_node(&r.selector, tree, node_idx))
}

fn any_rule_declares(
    rules: &[DynamicRule],
    tree: &IrTree,
    node_idx: usize,
    prop: &str,
    value: &str,
) -> bool {
    rules.iter().any(|r| {
        selector_matches_node(&r.selector, tree, node_idx)
            && r.declarations
                .iter()
                .any(|d| d.prop == prop && d.value.trim() == value)
    })
}

/// 弹层定位等行为依赖控件与子部件同时具备相应的 CSS 声明。
struct StructureCssContract {
    role: &'static str,
    control_decl: (&'static str, &'static str),
    popup_role: &'static str,
    popup_decl: (&'static str, &'static str),
    canonical: &'static str,
}

const STRUCTURE_CSS_CONTRACTS: &[StructureCssContract] = &[StructureCssContract {
    role: "combobox",
    control_decl: ("position", "relative"),
    popup_role: "listbox",
    popup_decl: ("position", "absolute"),
    canonical: "[role=\"combobox\"] { position:relative; }\n\
                [role=\"combobox\"] [role=\"listbox\"] { display:none; position:absolute; \
                left:0; top:100%; width:100%; }",
}];

fn find_descendant_by_role(tree: &IrTree, root_idx: usize, role: &str) -> Option<usize> {
    for &child in &tree.nodes[root_idx].children {
        if let IrNodeKind::Element(el) = &tree.nodes[child.0].kind {
            if node_role(el) == Some(role) {
                return Some(child.0);
            }
        }
        if let Some(found) = find_descendant_by_role(tree, child.0, role) {
            return Some(found);
        }
    }
    None
}

pub fn check_control_structure_css(
    tree: &IrTree,
    dynamic_rules: &[DynamicRule],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        let role = match node_role(el) {
            Some(r) => r,
            None => continue,
        };
        let Some(contract) = STRUCTURE_CSS_CONTRACTS.iter().find(|c| c.role == role) else {
            continue;
        };
        if !any_rule_declares(
            dynamic_rules,
            tree,
            idx,
            contract.control_decl.0,
            contract.control_decl.1,
        ) {
            let loc = line_map.source_location(node.span.start, file.to_string());
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceControlStructureCss,
                format!(
                    "Yio {role} control is missing `{}`:{} — the popup anchor. \
                     Without it the popup positions against an outer containing block and \
                     the viewport-flip placement breaks. Canonical form:\n{}",
                    contract.control_decl.0, contract.control_decl.1, contract.canonical
                ),
                loc,
            ));
        }
        if let Some(popup_idx) = find_descendant_by_role(tree, idx, contract.popup_role) {
            if !any_rule_declares(
                dynamic_rules,
                tree,
                popup_idx,
                contract.popup_decl.0,
                contract.popup_decl.1,
            ) {
                let popup_node = &tree.nodes[popup_idx];
                let loc = line_map.source_location(popup_node.span.start, file.to_string());
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceControlStructureCss,
                    format!(
                        "Yio {role} popup (`role=\"{}\"`) is missing `{}:{}` — \
                         without it the popup stays in flow and expands its container \
                         when opened. Canonical form:\n{}",
                        contract.popup_role,
                        contract.popup_decl.0,
                        contract.popup_decl.1,
                        contract.canonical
                    ),
                    loc,
                ));
            }
        }
    }
    diagnostics
}

/// 滑块位置由控件根据数值设置，作者仍可声明 position:absolute。
const THUMB_POSITIONED_PROPS: &[&str] = &[
    "top",
    "right",
    "bottom",
    "left",
    "margin",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
];

pub fn check_slider_thumb_positioning(
    tree: &IrTree,
    dynamic_rules: &[DynamicRule],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        let is_thumb = el
            .attributes
            .iter()
            .any(|a| a.name == "data-slot" && a.value == "thumb");
        if !is_thumb {
            continue;
        }
        for rule in dynamic_rules {
            if !selector_matches_node(&rule.selector, tree, idx) {
                continue;
            }
            let offenders: Vec<&str> = rule
                .declarations
                .iter()
                .filter_map(|d| {
                    let is_zero = matches!(d.value.trim(), "0" | "0px" | "0%");
                    THUMB_POSITIONED_PROPS
                        .iter()
                        .find(|p| d.prop.eq_ignore_ascii_case(p) && !is_zero)
                })
                .copied()
                .collect();
            if offenders.is_empty() {
                continue;
            }
            diagnostics.push(Diagnostic::warning(
                DiagnosticCode::FenceSliderThumbPositioned,
                format!(
                    "Slider thumb (`data-slot=\"thumb\"`) declares positioning ({}) — \
                     the control owns thumb placement: runtime drives horizontal offset by \
                     value and centers it vertically, zeroing inset/margin every frame. \
                     Author positioning silently shifts (browser preview centers, runtime \
                     is offset twice). Keep size/appearance here; for placement write \
                     `left:0; top:0` (the canonical anchor) or nothing at all.",
                    offenders.join(", "),
                ),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }
    }
    diagnostics
}

fn kind_name_for(el: &IrElement) -> &'static str {
    match node_role(el) {
        Some("combobox") => "dropdown (combobox)",
        Some("slider") => "slider",
        Some("spinbutton") => "number field (spinbutton)",
        Some("switch") => "toggle (switch)",
        Some("radio") => "radio button",
        Some("progressbar") => "progress bar",
        Some("textbox") => "text field",
        _ => "control",
    }
}

fn fix_hint_for(el: &IrElement) -> String {
    let tag = el.tag.as_str();
    match node_role(el) {
        Some("progressbar") => format!(
            "Provide CSS for <{tag}> (the track — e.g. a background/border) and for its \
             `data-slot=\"fill\"` child (the fill bar). Both elements need CSS; without it \
             the progress bar renders blank."
        ),
        Some("slider") => format!(
            "Provide CSS for <{tag}> (the track — e.g. a background/border) and for its \
             `data-slot=\"thumb\"` child (the draggable handle). A `data-slot=\"fill\"` \
             child is optional for the filled portion. All present elements need CSS."
        ),
        Some("combobox") => format!(
            "Provide CSS for <{tag}> (background/border so the box is visible), for its \
             `role=\"listbox\"` child (the popup list container), and for `role=\"option\"` \
             children (each list row). Yio dropdowns have NO built-in arrow indicator — \
             if you want one, draw it yourself via CSS (e.g. a background-image on the box, \
             or an extra child element)."
        ),
        Some("switch") | Some("radio") => format!(
            "Provide CSS for <{tag}> (background/border so the control is visible). Use the \
             `[aria-checked]` attribute selector to style checked/unchecked states — there is \
             no separate check-mark child element."
        ),
        Some("textbox") => format!(
            "Provide CSS for <{tag}> (background/border and caret-color so the text field is \
             visible). Add `aria-multiline=\"true\"` for a multi-line text area."
        ),
        Some("spinbutton") => format!(
            "Provide CSS for <{tag}> (background/border and caret-color so the number field is \
             visible)."
        ),
        _ => format!("Provide CSS for <{tag}> so the control is visible."),
    }
}

pub fn check_control_css(
    tree: &IrTree,
    dynamic_rules: &[DynamicRule],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        if !is_control(el) {
            continue;
        }
        if any_rule_matches(dynamic_rules, tree, idx) {
            continue;
        }

        let tag = el.tag.as_str();
        let kind_name = kind_name_for(el);
        let fix_hint = fix_hint_for(el);
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::FenceControlWithoutCss,
            format!(
                "Yio {kind_name} element <{tag}> has no matching CSS rule. \
                 Controls have NO built-in default style — without CSS they render blank. \
                 {fix_hint} See the control CSS examples in fence.md."
            ),
            line_map.source_location(node.span.start, file.to_string()),
        ));
    }
    diagnostics.extend(check_required_child_css(
        tree,
        dynamic_rules,
        file,
        line_map,
    ));
    diagnostics
}

fn check_required_child_css(
    tree: &IrTree,
    dynamic_rules: &[DynamicRule],
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        let Some(role) = node_role(el) else {
            continue;
        };
        let Some((_, specs)) = crate::control_structure_check::REQUIRED_CHILDREN
            .iter()
            .find(|(r, _)| *r == role)
        else {
            continue;
        };
        for &spec in *specs {
            for child_idx in
                crate::control_structure_check::required_child_instances(tree, idx, spec)
            {
                if any_rule_matches(dynamic_rules, tree, child_idx) {
                    continue;
                }
                let child = &tree.nodes[child_idx];
                let IrNodeKind::Element(child_el) = &child.kind else {
                    continue;
                };
                let parent_tag = el.tag.as_str();
                let label = match spec {
                    crate::control_structure_check::CheckSpec::Role(r) => {
                        format!("role=\"{r}\"")
                    }
                    crate::control_structure_check::CheckSpec::Slot(s) => {
                        format!("data-slot=\"{s}\"")
                    }
                };
                let child_tag = child_el.tag.as_str();
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceControlChildWithoutCss,
                    format!(
                        "Yio <{parent_tag} role=\"{role}\"> has a required \
                         <{child_tag} {label}> child with no matching CSS rule. \
                         Control children have NO built-in default style — without CSS \
                         they render invisible (e.g. a thumb without background is a \
                         draggable-but-invisible handle). Provide CSS for every \
                         {label} child. See the control CSS examples in fence.md."
                    ),
                    line_map.source_location(child.span.start, file.to_string()),
                ));
            }
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::parse_template;

    fn check(html: &str) -> Vec<Diagnostic> {
        let result = parse_template(html, "t.html");
        check_control_css(
            &result.tree,
            &result.dynamic_rules,
            "t.html",
            &crate::diagnostic::LineMap::new(html),
        )
    }

    fn check_structure(html: &str) -> Vec<Diagnostic> {
        let result = parse_template(html, "t.html");
        check_control_structure_css(
            &result.tree,
            &result.dynamic_rules,
            "t.html",
            &crate::diagnostic::LineMap::new(html),
        )
    }

    fn check_thumb_pos(html: &str) -> Vec<Diagnostic> {
        let result = parse_template(html, "t.html");
        check_slider_thumb_positioning(
            &result.tree,
            &result.dynamic_rules,
            "t.html",
            &crate::diagnostic::LineMap::new(html),
        )
    }

    #[test]
    fn thumb_nonzero_positioning_warns() {
        let diags = check_thumb_pos(
            "<div><div role=\"slider\"><div data-slot=\"thumb\"></div></div></div>\
             <style>[role=slider] [data-slot=thumb]{top:-9px;left:62%;margin-top:-12px;\
             width:24px;height:24px}</style>",
        );
        assert_eq!(diags.len(), 1, "diags: {diags:?}");
        assert_eq!(diags[0].code, DiagnosticCode::FenceSliderThumbPositioned);
        assert!(diags[0].message.contains("top"), "offender 应列出 prop");
    }

    #[test]
    fn thumb_canonical_zero_anchor_and_size_silent() {
        let diags = check_thumb_pos(
            "<div><div role=\"slider\"><div data-slot=\"thumb\"></div></div></div>\
             <style>[role=slider] [data-slot=thumb]{position:absolute;left:0;top:0;\
             width:16px;height:16px;border-radius:8px}</style>",
        );
        assert!(diags.is_empty(), "diags: {diags:?}");
    }

    #[test]
    fn thumb_positioning_on_unrelated_element_silent() {
        let diags = check_thumb_pos(
            "<div><div role=\"slider\"><div data-slot=\"thumb\"></div></div>\
             <div class=\"badge\"></div></div>\
             <style>[role=slider] [data-slot=thumb]{left:0;top:0}\
             .badge{top:-9px}</style>",
        );
        assert!(diags.is_empty(), "diags: {diags:?}");
    }

    #[test]
    fn structure_contract_compliant_combobox_passes() {
        let diags = check_structure(
            "<div><div role=\"combobox\"><div role=\"listbox\">\
             <div role=\"option\">a</div></div></div></div>\
             <style>[role=combobox]{position:relative} \
             [role=combobox] [role=listbox]{display:none;position:absolute}</style>",
        );
        assert!(diags.is_empty(), "diags: {diags:?}");
    }

    #[test]
    fn structure_contract_missing_both_declarations_errors() {
        let diags = check_structure(
            "<div><div role=\"combobox\"><div role=\"listbox\">\
             <div role=\"option\">a</div></div></div></div>\
             <style>[role=combobox]{background-color:#101c28;width:280px}</style>",
        );
        assert_eq!(diags.len(), 2, "diags: {diags:?}");
        assert!(diags
            .iter()
            .all(|d| d.code == DiagnosticCode::FenceControlStructureCss));
    }

    #[test]
    fn structure_contract_popup_absolute_without_anchor_errors_once() {
        let diags = check_structure(
            "<div><div role=\"combobox\"><div role=\"listbox\">\
             <div role=\"option\">a</div></div></div></div>\
             <style>[role=combobox] [role=listbox]{position:absolute}</style>",
        );
        assert_eq!(diags.len(), 1, "diags: {diags:?}");
        assert!(diags[0].message.contains("anchor"));
    }

    #[test]
    fn structure_contract_non_combobox_controls_untouched() {
        let diags = check_structure(
            "<div><div role=\"slider\"><div data-slot=\"thumb\"></div></div></div>\
             <style>[role=slider]{width:100px}</style>",
        );
        assert!(diags.is_empty(), "diags: {diags:?}");
    }

    #[test]
    fn compound_matches_by_tag() {
        let mut el = IrElement {
            tag: "div".into(),
            attributes: vec![],
            semantic: None,
        };
        let c = parse_compound("div");
        assert!(compound_matches_element(&c, &el));
        el.tag = "span".into();
        assert!(!compound_matches_element(&c, &el));
    }

    #[test]
    fn compound_matches_by_class() {
        let el = IrElement {
            tag: "div".into(),
            attributes: vec![attr("class", "hp big")],
            semantic: None,
        };
        assert!(compound_matches_element(&parse_compound(".hp"), &el));
        assert!(compound_matches_element(&parse_compound(".big"), &el));
        assert!(!compound_matches_element(&parse_compound(".x"), &el));
    }

    #[test]
    fn compound_matches_by_attr_eq() {
        let el = IrElement {
            tag: "div".into(),
            attributes: vec![attr("role", "slider")],
            semantic: None,
        };
        assert!(compound_matches_element(
            &parse_compound(r#"div[role="slider"]"#),
            &el
        ));
        assert!(!compound_matches_element(
            &parse_compound(r#"div[role="switch"]"#),
            &el
        ));
    }

    #[test]
    fn role_progressbar_without_css_errors() {
        let diags = check(r#"<div role="progressbar"></div>"#);
        assert_eq!(diags.len(), 1);
        assert!(
            diags[0].message.contains("data-slot=\"fill\""),
            "{}",
            diags[0].message
        );
        assert!(
            !diags[0].message.contains(".yio-"),
            "不应再引用 .yio-*: {}",
            diags[0].message
        );
    }

    #[test]
    fn role_slider_without_css_errors() {
        let diags = check(r#"<div role="slider"></div>"#);
        assert_eq!(diags.len(), 1);
        assert!(
            diags[0].message.contains("data-slot=\"thumb\""),
            "{}",
            diags[0].message
        );
        assert!(!diags[0].message.contains(".yio-"), "{}", diags[0].message);
    }

    #[test]
    fn role_combobox_without_css_errors() {
        let diags = check(
            r#"<div role="combobox"><div role="listbox"><div role="option">A</div></div></div>"#,
        );
        assert_eq!(diags.len(), 3, "{diags:?}");
        assert!(
            diags[0].message.contains("role=\"listbox\""),
            "{}",
            diags[0].message
        );
        assert!(
            diags[0].message.contains("NO built-in arrow"),
            "{}",
            diags[0].message
        );
        assert!(!diags[0].message.contains(".yio-"), "{}", diags[0].message);
        assert_eq!(diags[1].code, DiagnosticCode::FenceControlChildWithoutCss);
        assert_eq!(diags[2].code, DiagnosticCode::FenceControlChildWithoutCss);
    }

    #[test]
    fn role_switch_without_css_errors() {
        let diags = check(r#"<div role="switch"></div>"#);
        assert_eq!(diags.len(), 1);
        assert!(
            diags[0].message.contains("[aria-checked]"),
            "{}",
            diags[0].message
        );
    }

    #[test]
    fn role_textbox_without_css_errors() {
        let diags = check(r#"<div role="textbox"></div>"#);
        assert_eq!(diags.len(), 1);
        assert!(
            diags[0].message.contains("caret-color"),
            "{}",
            diags[0].message
        );
    }

    #[test]
    fn role_control_with_matching_attr_selector_passes() {
        let diags =
            check(r#"<style>[role="slider"]{background:#ddd}</style><div role="slider"></div>"#);
        assert!(diags.is_empty(), "{diags:?}");
    }

    fn attr(name: &str, value: &str) -> crate::ir::IrAttribute {
        crate::ir::IrAttribute {
            name: name.into(),
            value: value.into(),
            span: crate::ir::Span::default(),
        }
    }

    fn parse_compound(raw: &str) -> Compound {
        let sel = crate::css_rules::parse_selector(raw).unwrap_or_else(|| panic!("parse {raw:?}"));
        sel.compound.into_iter().next().expect("one compound")
    }
}
