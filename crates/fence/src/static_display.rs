use crate::ir::IrTree;
use crate::selector::{selector_matches_node, unconditional};
use taffy::Display;
use yio_core::style::dynamic::{DynamicRule, INLINE_DISPLAY};
use yio_core::style::resolved::ResolvedStyle;

#[derive(Clone, Copy)]
pub(crate) struct NodeDisplay {
    pub layout: Display,
    // 普通 span 在布局器内部也是 flex，只有作者声明 flex 才会阻止它折叠为富文本。
    pub explicit_flex: bool,
}

pub(crate) fn resolve(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[DynamicRule],
) -> Vec<NodeDisplay> {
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
    styles
        .iter()
        .take(tree.nodes.len())
        .enumerate()
        .map(|(idx, style)| {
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
                display_rules
                    .iter()
                    .rev()
                    .find(|(selector, _)| selector_matches_node(selector, tree, idx))
                    .and_then(|(_, display)| *display)
            };
            NodeDisplay {
                layout: declared.unwrap_or(style.taffy_style.display),
                explicit_flex: declared == Some(Display::Flex),
            }
        })
        .collect()
}
