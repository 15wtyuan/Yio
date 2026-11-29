use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrNodeKind, IrTree};
use std::collections::{BTreeMap, BTreeSet};
use yio_core::style::dynamic::{Declaration, DynamicRule};
use yio_core::style::resolved::ResolvedStyle;
use yio_core::style::syntax::DeclarationList;

pub(crate) fn check(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[DynamicRule],
    file: &str,
    lines: &LineMap,
) -> Vec<Diagnostic> {
    let inline: Vec<Vec<Declaration>> = tree
        .nodes
        .iter()
        .map(|node| {
            let IrNodeKind::Element(el) = &node.kind else {
                return Vec::new();
            };
            let Some(attr) = el.attributes.iter().find(|a| a.name == "style") else {
                return Vec::new();
            };
            DeclarationList::new(&attr.value)
                .iter()
                .filter_map(|d| {
                    Some(Declaration {
                        prop: d.name.to_owned(),
                        value: d.value?.to_owned(),
                    })
                })
                .collect()
        })
        .collect();
    let all = rules
        .iter()
        .flat_map(|r| &r.declarations)
        .chain(inline.iter().flatten());
    let is_clip = |p: &str| matches!(p, "background-clip" | "-webkit-background-clip");
    if !all.clone().any(|d| is_clip(&d.prop)) {
        return Vec::new();
    }
    let mut defs: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for d in all.filter(|d| d.prop.starts_with("--")) {
        defs.entry(&d.prop).or_default().insert(&d.value);
    }
    let authored_classes: BTreeSet<&str> = tree
        .nodes
        .iter()
        .filter_map(|node| {
            let IrNodeKind::Element(el) = &node.kind else {
                return None;
            };
            el.attributes.iter().find(|attr| attr.name == "class")
        })
        .flat_map(|attr| attr.value.split_whitespace())
        .collect();
    let mut out = Vec::new();
    for (index, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(_) = &node.kind else {
            continue;
        };
        let mut clip = styles[index].background_clip_text;
        let mut image = styles[index].background_image.is_some();
        let applicable = rules
            .iter()
            .filter(|rule| {
                let mut selector = rule.selector.clone();
                let last = selector.compound.len().saturating_sub(1);
                for (i, part) in selector.compound.iter_mut().enumerate() {
                    part.attrs.retain(|a| {
                        !matches!(
                            a.name.as_str(),
                            "hidden"
                                | "aria-selected"
                                | "aria-checked"
                                | "aria-disabled"
                                | "aria-expanded"
                                | "aria-pressed"
                                | "aria-valuenow"
                        )
                    });
                    if i < last || part.id.is_some() {
                        part.classes.clear();
                    } else {
                        // Classes absent from the whole template may be introduced by game state.
                        part.classes
                            .retain(|class| authored_classes.contains(class.as_str()));
                    }
                }
                crate::selector::selector_matches_node(&selector, tree, index)
            })
            .flat_map(|r| &r.declarations)
            .chain(&inline[index]);
        for d in applicable {
            if !is_clip(&d.prop) && !matches!(d.prop.as_str(), "background" | "background-image") {
                continue;
            }
            let matches = |value: &str| {
                if is_clip(&d.prop) {
                    value.trim() == "text"
                } else {
                    value.contains("url(")
                }
            };
            let possible = if d.value.contains("var(") {
                crate::transition_vars::possible_values(&d.value, &defs)
                    .map_or(true, |set| set.iter().any(|v| matches(v)))
            } else {
                matches(&d.value)
            };
            if is_clip(&d.prop) {
                clip |= possible;
            } else {
                image |= possible;
            }
        }
        if clip && image {
            out.push(Diagnostic::error(DiagnosticCode::FenceBadCssValue,
                "background-clip:text on this element can coincide with a bitmap background. Use a solid color or a gradient for clipped text, or put the bitmap on a separate element.",
                lines.source_location(node.span.start, file.to_owned())));
        }
    }
    out
}
