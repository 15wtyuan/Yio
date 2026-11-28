//! 有结构要求的控件从直接子节点寻找部件，也可通过 template 提供重复项的蓝图。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrElement, IrNodeKind, IrTree};

#[derive(Debug, Clone, Copy)]
pub enum CheckSpec {
    Role(&'static str),
    Slot(&'static str),
}

pub const REQUIRED_CHILDREN: &[(&str, &[CheckSpec])] = &[
    (
        "combobox",
        &[CheckSpec::Role("listbox"), CheckSpec::Slot("value")],
    ),
    ("listbox", &[CheckSpec::Role("option")]),
    ("slider", &[CheckSpec::Slot("thumb")]),
    ("progressbar", &[CheckSpec::Slot("fill")]),
    ("list", &[CheckSpec::Role("listitem")]),
    ("tablist", &[CheckSpec::Role("tab")]),
    ("tree", &[CheckSpec::Role("treeitem")]),
];

fn node_role(el: &IrElement) -> Option<&str> {
    el.attributes
        .iter()
        .find(|a| a.name == "role")
        .map(|a| a.value.as_str())
}

fn node_slot(el: &IrElement) -> Option<&str> {
    el.attributes
        .iter()
        .find(|a| a.name == "data-slot")
        .map(|a| a.value.as_str())
}

pub(crate) fn required_child_instances(
    tree: &IrTree,
    parent_idx: usize,
    spec: CheckSpec,
) -> Vec<usize> {
    let mut found = Vec::new();
    let matches_spec = |el: &IrElement| match spec {
        CheckSpec::Role(r) => node_role(el) == Some(r),
        CheckSpec::Slot(s) => node_slot(el) == Some(s),
    };
    for &child in &tree.nodes[parent_idx].children {
        let IrNodeKind::Element(el) = &tree.nodes[child.0].kind else {
            continue;
        };
        if matches_spec(el) {
            found.push(child.0);
        }
        // 重复项可以写在 template 内，运行时将实例化其中的首个元素。
        if el.tag == "template" {
            if let Some(&tpl_child) = tree.nodes[child.0]
                .children
                .iter()
                .find(|c| matches!(tree.nodes[c.0].kind, IrNodeKind::Element(_)))
            {
                if let IrNodeKind::Element(tpl_el) = &tree.nodes[tpl_child.0].kind {
                    if matches_spec(tpl_el) {
                        found.push(tpl_child.0);
                    }
                }
            }
        }
    }
    found
}

fn has_required_child(tree: &IrTree, parent_idx: usize, spec: CheckSpec) -> bool {
    !required_child_instances(tree, parent_idx, spec).is_empty()
}

fn spec_label(spec: CheckSpec) -> String {
    match spec {
        CheckSpec::Role(r) => format!("`role=\"{r}\"`"),
        CheckSpec::Slot(s) => format!("`data-slot=\"{s}\"`"),
    }
}

fn structure_hint(role: &str) -> Option<&'static str> {
    Some(match role {
        "combobox" => {
            "a `<div role=\"combobox\">` needs a `role=\"listbox\"` child (which in turn \
             contains one or more `role=\"option\"` children) and a `data-slot=\"value\"` \
             child (the selected-value display area)"
        }
        "listbox" => "a `<div role=\"listbox\">` needs at least one `role=\"option\"` child",
        "slider" => {
            "a `<div role=\"slider\">` needs a `data-slot=\"thumb\"` child \
            (the draggable handle); a `data-slot=\"fill\"` child is optional for the \
            filled portion"
        }
        "progressbar" => {
            "a `<div role=\"progressbar\">` needs a `data-slot=\"fill\"` child \
            (the fill bar); the progress element itself acts as the track"
        }
        "list" => "a `<div role=\"list\">` needs at least one `role=\"listitem\"` child",
        "tablist" => "a `<div role=\"tablist\">` needs at least one `role=\"tab\"` child (panels link via aria-controls)",
        "tree" => "a `<div role=\"tree\">` needs at least one `role=\"treeitem\"` child (items nest directly inside treeitem — no group wrapper)",
        _ => return None,
    })
}

pub fn check_control_structure(tree: &IrTree, file: &str, line_map: &LineMap) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        let Some(role) = node_role(el) else {
            continue;
        };
        let Some((_, specs)) = REQUIRED_CHILDREN.iter().find(|(r, _)| *r == role) else {
            continue;
        };
        for spec in *specs {
            if has_required_child(tree, idx, *spec) {
                continue;
            }
            let hint = structure_hint(role).unwrap_or("see the role registry in fence.md");
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceMissingControlChild,
                format!(
                    "Yio control `<{tag} role=\"{role}\">` is missing its required \
                     {label} child element. Controls have NO framework-injected children — \
                     the author writes the full structure. Expected: {hint}. \
                     Contract table: the role registry in the scaffolded yio-editor \
                     skill (`references/fence-schema.md`).",
                    tag = el.tag,
                    label = spec_label(*spec),
                ),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }
    }
    diagnostics
}

fn style_declares_display_none(style: &str) -> bool {
    yio_core::style::syntax::DeclarationList::new(style)
        .iter()
        .any(|decl| {
            decl.name.eq_ignore_ascii_case("display")
                && decl
                    .value
                    .is_some_and(|value| value.eq_ignore_ascii_case("none"))
        })
}

/// TabList 选中面板时会撤销自己的 display 覆盖，作者写的行内 `display:none` 仍会隐藏面板。
pub fn check_tabpanel_author_hidden(
    tree: &IrTree,
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for node in tree.nodes.iter() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        if node_role(el) != Some("tabpanel") {
            continue;
        }
        let Some(hidden) = el
            .attributes
            .iter()
            .find(|a| a.name == "style")
            .map(|a| style_declares_display_none(&a.value))
        else {
            continue;
        };
        if hidden {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceTabpanelHiddenByAuthor,
                format!(
                    "Yio `<{tag} role=\"tabpanel\">` declares inline `display:none`. \
                     The TabList runtime shows the ACTIVE panel by clearing its own inline \
                     display override and falling back to author styles — an author-baked \
                     display:none survives that (baked into the packed base style) and keeps \
                     the active panel permanently invisible. Hiding inactive panels is the \
                     control runtime's job (applied on the first frame) — remove the \
                     declaration. The `tabpanel` row of the role registry in fence.md states this rule.",
                    tag = el.tag,
                ),
                line_map.source_location(node.span.start, file.to_string()),
            ));
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::parse_template;

    fn struct_diags(html: &str) -> Vec<Diagnostic> {
        let result = parse_template(html, "t.html");
        result
            .diagnostics
            .iter()
            .filter(|d| d.code == DiagnosticCode::FenceMissingControlChild)
            .cloned()
            .collect()
    }

    #[test]
    fn combobox_missing_listbox_errors() {
        let diags = struct_diags(r#"<div role="combobox"></div>"#);
        assert_eq!(diags.len(), 2, "{diags:?}");
        assert!(diags.iter().any(|d| d.message.contains("listbox")));
    }

    #[test]
    fn combobox_missing_value_slot_errors() {
        let diags = struct_diags(
            r#"<div role="combobox"><div role="listbox"><div role="option">A</div></div></div>"#,
        );
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("value"));
    }

    #[test]
    fn combobox_with_option_but_no_listbox_errors() {
        let diags = struct_diags(r#"<div role="combobox"><div role="option">A</div></div>"#);
        assert_eq!(diags.len(), 2, "{diags:?}");
    }

    #[test]
    fn listbox_without_option_errors() {
        let diags = struct_diags(r#"<div role="listbox"></div>"#);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("option"));
    }

    #[test]
    fn slider_missing_thumb_errors() {
        let diags = struct_diags(r#"<div role="slider"></div>"#);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("thumb"));
    }

    #[test]
    fn progressbar_missing_fill_errors() {
        let diags = struct_diags(r#"<div role="progressbar"></div>"#);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("fill"));
    }

    #[test]
    fn list_missing_listitem_errors() {
        let diags = struct_diags(r#"<div role="list"></div>"#);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("listitem"));
    }

    #[test]
    fn tree_without_treeitem_child_is_error() {
        let diags = struct_diags(r#"<div role="tree"><div>placeholder</div></div>"#);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("treeitem"));
    }

    #[test]
    fn tree_with_treeitem_child_passes() {
        let diags = struct_diags(
            r#"<div role="tree"><div role="treeitem"><div>A</div><div role="treeitem">B</div></div></div>"#,
        );
        assert!(diags.is_empty(), "{diags:?}");
    }

    #[test]
    fn tablist_without_tab_child_is_error() {
        let diags = struct_diags(r#"<div role="tablist"></div>"#);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("tab"));
    }

    #[test]
    fn tablist_with_tab_child_passes() {
        let diags = struct_diags(
            r#"<div role="tablist"><button role="tab" aria-controls="p1">A</button></div><div id="p1"></div>"#,
        );
        assert!(
            diags.is_empty(),
            "tablist with tab child should pass: {diags:?}"
        );
    }

    #[test]
    fn combobox_with_full_structure_ok() {
        let diags = struct_diags(
            r#"<div role="combobox"><div data-slot="value">A</div><div role="listbox"><div role="option">A</div></div></div>"#,
        );
        assert!(diags.is_empty(), "{diags:?}");
    }

    #[test]
    fn slider_with_thumb_ok() {
        let diags = struct_diags(r#"<div role="slider"><div data-slot="thumb"></div></div>"#);
        assert!(diags.is_empty(), "{diags:?}");
    }

    #[test]
    fn progressbar_with_fill_ok() {
        let diags = struct_diags(r#"<div role="progressbar"><div data-slot="fill"></div></div>"#);
        assert!(diags.is_empty(), "{diags:?}");
    }

    #[test]
    fn list_with_listitem_ok() {
        let diags = struct_diags(r#"<div role="list"><div role="listitem">A</div></div>"#);
        assert!(diags.is_empty(), "{diags:?}");
    }

    #[test]
    fn list_with_template_listitem_ok() {
        let diags = struct_diags(
            r#"<div role="list" data-fill="3"><template><div role="listitem" class="item">A</div></template></div>"#,
        );
        assert!(
            diags.is_empty(),
            "template 蓝图模式应满足 list→listitem: {diags:?}"
        );
    }

    #[test]
    fn list_template_with_non_listitem_root_errors() {
        let diags = struct_diags(
            r#"<div role="list"><template><div class="wrong">A</div></template></div>"#,
        );
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("listitem"));
    }

    #[test]
    fn no_required_children_controls_not_checked() {
        let diags = struct_diags(
            r#"<div role="textbox"></div><div role="spinbutton"></div><div role="switch"></div><div role="radio"></div>"#,
        );
        assert!(diags.is_empty(), "{diags:?}");
    }

    #[test]
    fn required_child_must_be_direct() {
        let diags = struct_diags(
            r#"<div role="slider"><div class="wrap"><div data-slot="thumb"></div></div></div>"#,
        );
        assert_eq!(diags.len(), 1, "thumb 嵌在 wrapper 里不算直接子: {diags:?}");
    }

    #[test]
    fn diagnostic_severity_is_error() {
        let diags = struct_diags(r#"<div role="slider"></div>"#);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].severity, crate::diagnostic::Severity::Error);
    }

    fn panel_diags(html: &str) -> Vec<Diagnostic> {
        let result = parse_template(html, "t.html");
        result
            .diagnostics
            .iter()
            .filter(|d| d.code == DiagnosticCode::FenceTabpanelHiddenByAuthor)
            .cloned()
            .collect()
    }

    #[test]
    fn tabpanel_author_display_none_is_error() {
        let diags = panel_diags(
            r#"<div role="tablist"><button role="tab" aria-controls="p1">A</button></div><div role="tabpanel" id="p1" style="display:none"></div>"#,
        );
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].severity, crate::diagnostic::Severity::Error);
    }

    #[test]
    fn tabpanel_other_inline_styles_pass() {
        let diags = panel_diags(
            r#"<div role="tabpanel" style="padding:10px"></div><div role="tabpanel" style="display:flex"></div><div role="tabpanel"></div>"#,
        );
        assert!(diags.is_empty(), "{diags:?}");
    }

    #[test]
    fn tabpanel_display_none_variants_caught() {
        let diags = panel_diags(
            r#"<div role="tabpanel" style="DISPLAY:NONE"></div><div role="tabpanel" style="color:red; display : None;"></div><div style="display:none"></div>"#,
        );
        assert_eq!(diags.len(), 2, "{diags:?}");
    }
}
