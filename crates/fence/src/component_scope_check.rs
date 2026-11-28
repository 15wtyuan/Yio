//! 组件样式可以命中模板和投影到该组件的内容。只在其他作用域出现的类名会触发警告。

use crate::diagnostic::{Diagnostic, DiagnosticCode, SourceLocation};
use crate::ir::{IrNodeKind, IrTree};
use crate::schema::tag::SemanticKind;
use std::collections::{HashMap, HashSet};
use yio_core::style::dynamic::DynamicRule;

#[derive(Default)]
pub struct ScopeClassBuckets {
    /// 按宿主标签收集投影内容的类名，嵌套宿主计入各自的祖先。
    pub projected_by_host: HashMap<String, HashSet<String>>,
    /// 页面作用域包含组件宿主自身。
    pub page_scope: HashSet<String>,
}

impl ScopeClassBuckets {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_page_tree(&mut self, tree: &IrTree) {
        let mut stack: Vec<(usize, Vec<String>)> =
            tree.roots.iter().map(|r| (r.0, Vec::new())).collect();
        while let Some((idx, hosts)) = stack.pop() {
            let node = &tree.nodes[idx];
            if let IrNodeKind::Element(el) = &node.kind {
                let is_host = matches!(el.semantic, Some(SemanticKind::CustomElement));
                if let Some(class_attr) = el.attributes.iter().find(|a| a.name == "class") {
                    if hosts.is_empty() {
                        self.page_scope
                            .extend(class_attr.value.split_whitespace().map(str::to_string));
                    } else {
                        for host in &hosts {
                            self.projected_by_host
                                .entry(host.clone())
                                .or_default()
                                .extend(class_attr.value.split_whitespace().map(str::to_string));
                        }
                    }
                }
                let mut child_hosts = hosts.clone();
                if is_host {
                    child_hosts.push(el.tag.clone());
                }
                for child in &node.children {
                    stack.push((child.0, child_hosts.clone()));
                }
            } else {
                for child in &node.children {
                    stack.push((child.0, hosts.clone()));
                }
            }
        }
    }
}

pub struct ComponentScopeInput<'a> {
    pub name: &'a str,
    pub html_rel: &'a str,
    pub tree: &'a IrTree,
    pub rules: &'a [DynamicRule],
}

/// 只报告能在组件作用域外找到静态证据的类。游戏可以在运行时添加类名。
pub fn warn_component_rules_out_of_scope(
    components: &[ComponentScopeInput<'_>],
    buckets: &ScopeClassBuckets,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for comp in components {
        let mut reachable: HashSet<String> = collect_template_classes(comp.tree);
        if let Some(projected) = buckets.projected_by_host.get(comp.name) {
            reachable.extend(projected.iter().cloned());
        }
        for rule in comp.rules {
            let sel = &rule.selector.compound;
            if sel.len() != 1
                || sel[0].tag.is_some()
                || sel[0].id.is_some()
                || !sel[0].attrs.is_empty()
                || sel[0].pseudo_hover
                || sel[0].pseudo_active
                || sel[0].pseudo_disabled
                || sel[0].pseudo_focus
                || sel[0].pseudo_nth_child.is_some()
                || sel[0].classes.is_empty()
            {
                continue;
            }
            if sel[0].classes.iter().any(|c| reachable.contains(c)) {
                continue;
            }
            let unreachable_here = |c: &str| {
                buckets.page_scope.contains(c)
                    || buckets
                        .projected_by_host
                        .iter()
                        .any(|(host, classes)| host != comp.name && classes.contains(c))
            };
            let outside: Vec<&str> = sel[0]
                .classes
                .iter()
                .map(String::as_str)
                .filter(|c| unreachable_here(c))
                .collect();
            if outside.is_empty() {
                continue;
            }
            diagnostics.push(Diagnostic::warning(
                DiagnosticCode::FenceComponentRuleOutOfScope,
                format!(
                    "rule \"{}\" in component \"{}\" can never match at runtime: class(es) \
                     [{}] only appear outside this component's style universe (page-scope \
                     elements or content projected into other components), and component CSS \
                     does not cross the host boundary (browser previews show it working). \
                     Move the rule to the page <style>, or the element into the component \
                     template",
                    rule.selector.raw,
                    comp.name,
                    outside.join(", ")
                ),
                file_level_location(comp.html_rel),
            ));
        }
    }
}

fn collect_template_classes(tree: &IrTree) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut stack: Vec<usize> = tree.roots.iter().map(|r| r.0).collect();
    while let Some(idx) = stack.pop() {
        let node = &tree.nodes[idx];
        if let IrNodeKind::Element(el) = &node.kind {
            if let Some(class_attr) = el.attributes.iter().find(|a| a.name == "class") {
                out.extend(class_attr.value.split_whitespace().map(str::to_string));
            }
            for child in &node.children {
                stack.push(child.0);
            }
        } else {
            for child in &node.children {
                stack.push(child.0);
            }
        }
    }
    out
}

/// 规则没有保留源位置，作用域警告定位到组件 HTML 的开头。
fn file_level_location(html_rel: &str) -> SourceLocation {
    SourceLocation {
        file: html_rel.to_string(),
        offset: 0,
        line: 1,
        column: 1,
        source_text: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::parse_template;

    #[test]
    fn page_scope_rule_in_component_warns() {
        let comp = parse_template(
            "<style>.tip-stem { width: 10px }</style><div class=\"panel\"><slot></slot></div>",
            "ui/game/components/tip-panel.html",
        );
        let page = parse_template("<div class=\"tip-stem\"></div>", "ui/game/battle.html");
        let mut buckets = ScopeClassBuckets::new();
        buckets.add_page_tree(&page.tree);
        let components = [ComponentScopeInput {
            name: "tip-panel",
            html_rel: "ui/game/components/tip-panel.html",
            tree: &comp.tree,
            rules: &comp.dynamic_rules,
        }];
        let mut diags = Vec::new();
        warn_component_rules_out_of_scope(&components, &buckets, &mut diags);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(matches!(
            diags[0].code,
            DiagnosticCode::FenceComponentRuleOutOfScope
        ));
        assert!(diags[0].message.contains("tip-stem"));
    }

    #[test]
    fn runtime_only_class_silent() {
        let comp = parse_template(
            "<style>.is-hover { opacity: 0.5 }</style><div class=\"slot\"></div>",
            "c/tip-panel.html",
        );
        let page = parse_template("<div class=\"x\"></div>", "p.html");
        let mut buckets = ScopeClassBuckets::new();
        buckets.add_page_tree(&page.tree);
        let components = [ComponentScopeInput {
            name: "tip-panel",
            html_rel: "c/tip-panel.html",
            tree: &comp.tree,
            rules: &comp.dynamic_rules,
        }];
        let mut diags = Vec::new();
        warn_component_rules_out_of_scope(&components, &buckets, &mut diags);
        assert!(diags.is_empty(), "无静态证据不断死: {diags:?}");
    }

    #[test]
    fn template_hit_silent() {
        let comp = parse_template(
            "<style>.stem { width: 10px }</style><div class=\"stem\"></div>",
            "c/tip-panel.html",
        );
        let page = parse_template("<div class=\"stem\"></div>", "p.html");
        let mut buckets = ScopeClassBuckets::new();
        buckets.add_page_tree(&page.tree);
        let components = [ComponentScopeInput {
            name: "tip-panel",
            html_rel: "c/tip-panel.html",
            tree: &comp.tree,
            rules: &comp.dynamic_rules,
        }];
        let mut diags = Vec::new();
        warn_component_rules_out_of_scope(&components, &buckets, &mut diags);
        assert!(diags.is_empty(), "模板有命中: {diags:?}");
    }

    #[test]
    fn projected_into_own_host_live_but_other_host_dead() {
        let comp = parse_template(
            "<style>.own-proj { width: 1px } .other-proj { width: 2px }</style>\
             <div class=\"panel\"><slot></slot></div>",
            "c/tip-panel.html",
        );
        let page = parse_template(
            "<tip-panel><span class=\"own-proj\"></span></tip-panel>\
             <skill-slot><span class=\"other-proj\"></span></skill-slot>",
            "p.html",
        );
        let mut buckets = ScopeClassBuckets::new();
        buckets.add_page_tree(&page.tree);
        let components = [ComponentScopeInput {
            name: "tip-panel",
            html_rel: "c/tip-panel.html",
            tree: &comp.tree,
            rules: &comp.dynamic_rules,
        }];
        let mut diags = Vec::new();
        warn_component_rules_out_of_scope(&components, &buckets, &mut diags);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(
            diags[0].message.contains("other-proj"),
            "投进别家 host 的规则对本组件是死规则: {:?}",
            diags[0].message
        );
    }

    #[test]
    fn descendant_rule_skipped() {
        let comp = parse_template(
            "<style>.act.is-hover .slot { opacity: 1 } .page-only { width: 3px }</style>\
             <div class=\"slot\"></div>",
            "c/tip-panel.html",
        );
        let page = parse_template("<div class=\"act page-only\"></div>", "p.html");
        let mut buckets = ScopeClassBuckets::new();
        buckets.add_page_tree(&page.tree);
        let components = [ComponentScopeInput {
            name: "tip-panel",
            html_rel: "c/tip-panel.html",
            tree: &comp.tree,
            rules: &comp.dynamic_rules,
        }];
        let mut diags = Vec::new();
        warn_component_rules_out_of_scope(&components, &buckets, &mut diags);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("page-only"));
    }
}
