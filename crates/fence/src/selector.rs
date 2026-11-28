use crate::ir::{IrElement, IrNodeId, IrTree};
use yio_core::style::dynamic::{AttrOp, Combinator, Compound, DynamicRule, ParsedSelector};

pub(crate) const MUTABLE_ATTRIBUTES: &[&str] = &[
    "aria-checked",
    "aria-expanded",
    "aria-selected",
    "aria-disabled",
    "aria-pressed",
    "aria-valuenow",
    "aria-activedescendant",
    "hidden",
    "aria-modal",
    "data-open-dialog",
    "data-close-dialog",
    "tabindex",
];

pub(crate) fn selector_has_runtime_mutable_attr(rule: &DynamicRule) -> bool {
    rule.selector
        .compound
        .iter()
        .flat_map(|part| &part.attrs)
        .any(|attr| MUTABLE_ATTRIBUTES.contains(&attr.name.as_str()))
}

pub(crate) fn unconditional(rule: &DynamicRule) -> bool {
    !selector_has_runtime_mutable_attr(rule)
        && rule.selector.compound.iter().all(|c| {
            !c.pseudo_hover
                && !c.pseudo_active
                && !c.pseudo_focus
                && !c.pseudo_disabled
                && c.pseudo_nth_child.is_none()
                && c.part.is_none()
        })
}

pub(crate) fn compound_matches_element(c: &Compound, el: &IrElement) -> bool {
    let attr = |name: &str| {
        el.attributes
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name))
            .map(|a| a.value.as_str())
    };
    c.tag
        .as_ref()
        .is_none_or(|t| t.eq_ignore_ascii_case(&el.tag))
        && c.id
            .as_ref()
            .is_none_or(|id| attr("id") == Some(id.as_str()))
        && c.classes.iter().all(|class| {
            attr("class").is_some_and(|value| value.split_whitespace().any(|word| word == class))
        })
        && c.attrs.iter().all(|test| match test.op {
            AttrOp::Exists => attr(&test.name).is_some(),
            AttrOp::Eq => attr(&test.name) == Some(test.value.as_deref().unwrap_or("")),
        })
}

/// 检查标签、属性和祖先关系。控件外观可以来自状态规则，固定布局只接受无条件规则。
pub(crate) fn selector_matches_node(
    selector: &ParsedSelector,
    tree: &IrTree,
    index: usize,
) -> bool {
    fn matches(tree: &IrTree, id: IrNodeId, chain: &[Compound]) -> bool {
        let Some((current, prefix)) = chain.split_last() else {
            return false;
        };
        if !tree
            .element(id)
            .is_some_and(|el| compound_matches_element(current, el))
        {
            return false;
        }
        if prefix.is_empty() {
            return true;
        }
        let parent = tree.nodes[id.0].parent;
        match current.combinator {
            Combinator::Child => parent.is_some_and(|p| matches(tree, p, prefix)),
            Combinator::Descendant => std::iter::successors(parent, |p| tree.nodes[p.0].parent)
                .any(|p| matches(tree, p, prefix)),
        }
    }
    matches(tree, IrNodeId(index), &selector.compound)
}
