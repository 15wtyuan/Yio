//! 宽高过渡要求显式端点使用同类单位。打包时检查行内声明和结构匹配的样式规则。

use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap};
use crate::ir::{IrNodeKind, IrTree};
use crate::selector::selector_has_runtime_mutable_attr;
use yio_core::style::dynamic::DynamicRule;
use yio_core::style::mapping::parse_transition;
use yio_core::style::resolved::ResolvedStyle;
use yio_core::tween::TweenProp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EndpointDomain {
    Px,
    Pct,
    Vw,
    Vh,
    Vmin,
    Vmax,
    Auto,
    Other,
}

impl EndpointDomain {
    pub(crate) fn label(self) -> &'static str {
        match self {
            EndpointDomain::Px => "px",
            EndpointDomain::Pct => "%",
            EndpointDomain::Vw => "vw",
            EndpointDomain::Vh => "vh",
            EndpointDomain::Vmin => "vmin",
            EndpointDomain::Vmax => "vmax",
            EndpointDomain::Auto => "auto",
            EndpointDomain::Other => "unsupported value",
        }
    }
}

pub(crate) fn endpoint_domain_of(value: &str) -> EndpointDomain {
    let v = value.trim();
    if v.is_empty() {
        return EndpointDomain::Other;
    }
    for (suffix, dom) in [
        ("px", EndpointDomain::Px),
        ("%", EndpointDomain::Pct),
        ("vw", EndpointDomain::Vw),
        ("vh", EndpointDomain::Vh),
        ("vmin", EndpointDomain::Vmin),
        ("vmax", EndpointDomain::Vmax),
    ] {
        if let Some(stripped) = v.strip_suffix(suffix) {
            let stripped = stripped.trim();
            if !stripped.is_empty() && stripped.parse::<f32>().is_ok() {
                return dom;
            }
        }
    }
    if v.eq_ignore_ascii_case("auto") {
        return EndpointDomain::Auto;
    }
    if v.parse::<f32>().is_ok() {
        return EndpointDomain::Px;
    }
    EndpointDomain::Other
}

fn specs_cover(specs: &[yio_core::style::resolved::TransitionSpec], prop: TweenProp) -> bool {
    specs
        .iter()
        .any(|ts| ts.duration > 0.0 && (ts.prop.is_none() || ts.prop == Some(prop)))
}

pub(crate) fn check_layout_transition_endpoints(
    tree: &IrTree,
    styles: &[ResolvedStyle],
    rules: &[DynamicRule],
    expansions: &crate::transition_vars::Expansions,
    file: &str,
    line_map: &LineMap,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        let Some(style) = styles.get(idx) else {
            continue;
        };
        // 伪类可能切换端点。依赖运行时属性的规则在这里跳过，以免误报。
        let matched: Vec<&DynamicRule> = rules
            .iter()
            .filter(|r| {
                !selector_has_runtime_mutable_attr(r)
                    && crate::selector::selector_matches_node(&r.selector, tree, idx)
            })
            .collect();
        for (prop, prop_name) in [(TweenProp::Width, "width"), (TweenProp::Height, "height")] {
            let rule_side = matched
                .iter()
                .flat_map(|r| &r.declarations)
                .chain(&style.deferred_inline)
                .filter(|d| d.prop == "transition")
                .any(|d| match expansions.get(&d.value) {
                    Some(values) => values
                        .iter()
                        .any(|v| specs_cover(&parse_transition(v), prop)),
                    None => specs_cover(&parse_transition(&d.value), prop),
                });
            if !rule_side && !specs_cover(&style.transition, prop) {
                continue;
            }
            let mut endpoints: Vec<(EndpointDomain, String)> = Vec::new();
            if let Some(attr) = el.attributes.iter().find(|a| a.name == "style") {
                for decl in yio_core::style::syntax::DeclarationList::new(&attr.value).iter() {
                    if decl.name == prop_name {
                        let value = decl.value.unwrap_or("");
                        endpoints.push((endpoint_domain_of(value), value.to_string()));
                    }
                }
            }
            for r in &matched {
                for d in &r.declarations {
                    if d.prop == prop_name {
                        endpoints.push((endpoint_domain_of(&d.value), d.value.clone()));
                    }
                }
            }
            check_endpoint_set(prop_name, &endpoints, node, file, line_map, &mut out);
        }
    }
    out
}

fn check_endpoint_set(
    prop_name: &str,
    endpoints: &[(EndpointDomain, String)],
    node: &crate::ir::IrNode,
    file: &str,
    line_map: &LineMap,
    out: &mut Vec<Diagnostic>,
) {
    if endpoints.is_empty() {
        return;
    }
    let mut domains: Vec<EndpointDomain> = endpoints.iter().map(|(d, _)| *d).collect();
    domains.sort_by_key(|d| d.label());
    domains.dedup();
    let values: Vec<String> = endpoints.iter().map(|(_, v)| format!("`{v}`")).collect();
    let loc = line_map.source_location(node.span.start, file.to_string());
    if domains.len() > 1 {
        out.push(Diagnostic::error(
            DiagnosticCode::FenceLayoutTransitionEndpoint,
            format!(
                "transition {prop_name}: endpoint domains differ ({}) — layout animation \
                 endpoints must stay in ONE domain (px↔px, %↔%, vw↔vw). Values seen: {}. \
                 Mixed-domain endpoints jump instantly instead of animating (browsers \
                 animate them), so the fence rejects them.",
                domains
                    .iter()
                    .map(|d| d.label())
                    .collect::<Vec<_>>()
                    .join(" vs "),
                values.join(", ")
            ),
            loc,
        ));
        return;
    }
    let d = domains[0];
    if matches!(d, EndpointDomain::Auto | EndpointDomain::Other) {
        out.push(Diagnostic::error(
            DiagnosticCode::FenceLayoutTransitionEndpoint,
            format!(
                "transition {prop_name}: endpoint {} is not animatable ({}) — use explicit \
                 px / % / vw / vh / vmin / vmax values. `auto` and non-length values jump \
                 instantly instead of animating (browsers animate to auto via natural-size \
                 measurement, which Yio does not do yet), so the fence rejects them.",
                d.label(),
                values.join(", ")
            ),
            loc,
        ));
    }
}
