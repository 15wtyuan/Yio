use crate::ir::{IrNodeId, IrTree};
use crate::schema::SemanticKind;
use crate::selector::{selector_matches_in_scope, unconditional};
use std::collections::HashMap;
use taffy::Display;
use yio_core::style::dynamic::{DynamicRule, DynamicRuleTable, ParsedSelector, INLINE_DISPLAY};
use yio_core::style::resolved::ResolvedStyle;

#[derive(Clone, Copy)]
pub(crate) struct NodeDisplay {
    pub layout: Display,
    // 普通 span 在布局器内部也是 flex，只有作者声明 flex 才会阻止它折叠为富文本。
    pub explicit_flex: bool,
    pub children_pending_projection: bool,
}

pub(crate) fn resolve(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[DynamicRule],
) -> Vec<NodeDisplay> {
    let mut display = resolve_scoped(tree, styles.iter(), rules, &[]);
    let mut inside_projection = Vec::with_capacity(tree.nodes.len());
    for (idx, node) in tree.nodes.iter().enumerate() {
        let semantic = tree.element(IrNodeId(idx)).and_then(|el| el.semantic);
        let pending = matches!(
            semantic,
            Some(SemanticKind::Slot | SemanticKind::CustomElement)
        ) || node.parent.is_some_and(|p| inside_projection[p.0]);
        inside_projection.push(pending);
        display[idx].children_pending_projection = pending;
        if semantic == Some(SemanticKind::Slot) {
            if let Some(parent) = node.parent {
                display[parent.0].children_pending_projection = true;
            }
        }
    }
    display
}

fn display_rules(rules: &[DynamicRule]) -> Vec<(&ParsedSelector, Option<Display>)> {
    let mut display_rules: Vec<_> = rules
        .iter()
        .filter(|rule| unconditional(rule))
        .filter_map(|rule| {
            let decl = rule
                .declarations
                .iter()
                .rev()
                .find(|d| d.prop == "display")?;
            let display = match decl.value.trim() {
                "block" => Some(Display::Block),
                "flex" | "inline" => Some(Display::Flex),
                "none" => Some(Display::None),
                _ => None,
            };
            Some((&rule.selector, display))
        })
        .collect();
    display_rules.sort_by_key(|(selector, _)| selector.specificity);
    display_rules
}

pub(crate) fn resolve_scoped<'a>(
    tree: &IrTree,
    styles: impl Iterator<Item = &'a ResolvedStyle>,
    rules: &[DynamicRule],
    scopes: &[(usize, DynamicRuleTable)],
) -> Vec<NodeDisplay> {
    let page_rules = display_rules(rules);
    let scope_rules: HashMap<_, _> = scopes
        .iter()
        .map(|(host, table)| (*host, display_rules(&table.rules)))
        .collect();
    let mut owners = Vec::with_capacity(tree.nodes.len());
    styles
        .take(tree.nodes.len())
        .enumerate()
        .map(|(idx, style)| {
            let owner = tree.nodes[idx].parent.and_then(|p| {
                if scope_rules.contains_key(&p.0) {
                    Some(p.0)
                } else {
                    owners[p.0]
                }
            });
            owners.push(owner);
            let declared = if let Some(d) = style
                .deferred_inline
                .iter()
                .rev()
                .find(|d| d.prop == "display")
            {
                (!crate::var_check::value_has_var(&d.value)).then_some(style.taffy_style.display)
            } else if style.inline_declared & INLINE_DISPLAY != 0 {
                Some(style.taffy_style.display)
            } else {
                owner
                    .map(|host| &scope_rules[&host])
                    .unwrap_or(&page_rules)
                    .iter()
                    .rev()
                    .find(|(selector, _)| selector_matches_in_scope(selector, tree, idx, owner))
                    .and_then(|(_, display)| *display)
            };
            NodeDisplay {
                layout: declared.unwrap_or(style.taffy_style.display),
                explicit_flex: declared == Some(Display::Flex),
                children_pending_projection: false,
            }
        })
        .collect()
}
