mod variable_values;

use self::variable_values::{uses_variable, variable_errors};
use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap, SourceLocation};
use crate::ir::{IrElement, IrNodeId, IrTree};
use crate::selector::MUTABLE_ATTRIBUTES;
use std::collections::{BTreeMap, BTreeSet};
use yio_core::render::MAX_CLIP_CHAIN;
use yio_core::style::dynamic::{Combinator, Compound, Declaration, DynamicRule, DynamicRuleTable};
use yio_core::style::mapping::{parse_overflow_axes, parse_overflow_axis};
use yio_core::style::resolved::OverflowMode;
use yio_core::style::syntax::DeclarationList;
use yio_core::style::vars::{merge_env_layer, substitute_value, variable_calls, VarEnv};

type Key = (usize, String);
type Facts = BTreeMap<Key, Option<String>>;
type Domains = BTreeMap<Key, BTreeSet<Option<String>>>;

#[derive(Clone)]
struct Test {
    key: Key,
    equals: Option<String>,
}

type Guard = Vec<Test>;
struct Rule<'a> {
    alternatives: Vec<Guard>,
    declarations: &'a [Declaration],
    locations: &'a [Option<SourceLocation>],
}

fn attr<'a>(el: &'a IrElement, name: &str) -> Option<&'a str> {
    el.attributes
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.value.as_str())
}

fn guard(
    tree: &IrTree,
    idx: usize,
    part: &Compound,
    ancestor: bool,
    classes: &BTreeSet<&str>,
) -> Option<Guard> {
    let el = tree.element(IrNodeId(idx))?;
    if part
        .tag
        .as_ref()
        .is_some_and(|t| !t.eq_ignore_ascii_case(&el.tag))
        || part
            .id
            .as_ref()
            .is_some_and(|id| attr(el, "id") != Some(id.as_str()))
    {
        return None;
    }
    if let Some(nth) = part.pseudo_nth_child {
        let parent = tree.nodes[idx].parent?;
        let i = tree.nodes[parent.0]
            .children
            .iter()
            .filter(|id| tree.element(**id).is_some())
            .position(|id| id.0 == idx)? as i32
            + 1;
        if !nth.matches(i) {
            return None;
        }
    }
    let local: Vec<_> = attr(el, "class").unwrap_or("").split_whitespace().collect();
    let anchored = ancestor
        || part.part.is_some()
        || part.id.is_some()
        || part.tag.is_some()
        || !part.attrs.is_empty()
        || part.classes.iter().any(|c| local.contains(&c.as_str()));
    let mut result = Vec::new();
    let mut add = |node, field: &str, value: Option<&str>| {
        result.push(Test {
            key: (node, field.to_owned()),
            equals: value.map(str::to_owned),
        })
    };
    for class in &part.classes {
        if !local.contains(&class.as_str()) {
            if !anchored || classes.contains(class.as_str()) {
                return None;
            }
            add(idx, &format!(".{class}"), Some("true"));
        }
    }
    for a in &part.attrs {
        if MUTABLE_ATTRIBUTES.contains(&a.name.as_str()) {
            add(idx, &a.name, a.value.as_deref());
        } else if !a.matches_value(attr(el, &a.name)) {
            return None;
        }
    }
    for (flag, name) in [
        (part.pseudo_hover, ":hover"),
        (part.pseudo_active, ":active"),
        (part.pseudo_disabled, "aria-disabled"),
    ] {
        if flag {
            add(idx, name, Some("true"));
        }
    }
    // 一个舞台同时只能有一个键盘焦点。
    if part.pseudo_focus {
        add(usize::MAX, ":focus", Some(&idx.to_string()));
    }
    Some(result)
}

fn alternatives(
    tree: &IrTree,
    idx: usize,
    parts: &[Compound],
    ancestor: bool,
    classes: &BTreeSet<&str>,
    bound: Option<usize>,
) -> Vec<Guard> {
    let Some((part, prefix)) = parts.split_last() else {
        return Vec::new();
    };
    let Some(local) = guard(tree, idx, part, ancestor, classes) else {
        return Vec::new();
    };
    if prefix.is_empty() {
        return vec![local];
    }
    let mut result = Vec::new();
    let mut parent = tree.nodes[idx].parent.filter(|_| Some(idx) != bound);
    while let Some(p) = parent {
        for mut path in alternatives(tree, p.0, prefix, true, classes, bound) {
            path.extend_from_slice(&local);
            if path.is_empty() {
                return vec![path];
            }
            result.push(path);
        }
        if part.combinator == Combinator::Child || Some(p.0) == bound {
            break;
        }
        parent = tree.nodes[p.0].parent;
    }
    result
}

#[derive(PartialEq)]
enum Match {
    Yes,
    No,
    Pending(Key),
}

fn matches(rule: &Rule, facts: &Facts) -> Match {
    let mut pending = None;
    for guard in &rule.alternatives {
        let mut missing = None;
        let applies = guard.iter().all(|test| match facts.get(&test.key) {
            Some(value) => match &test.equals {
                Some(expected) => value.as_ref() == Some(expected),
                None => value.is_some(),
            },
            None => {
                missing = Some(&test.key);
                true
            }
        });
        if applies {
            if missing.is_none() {
                return Match::Yes;
            }
            pending = missing;
        }
    }
    pending.map_or(Match::No, |key| Match::Pending(key.clone()))
}

fn clipping_property(prop: &str) -> bool {
    matches!(prop, "clip-path" | "overflow" | "overflow-x" | "overflow-y")
}

#[derive(Default)]
struct Clip {
    shape: bool,
    x: bool,
    y: bool,
    scroll_x: bool,
    scroll_y: bool,
}
impl Clip {
    fn apply(&mut self, prop: &str, value: Option<&str>, conditional: bool) {
        let set = |slot: &mut bool, new| *slot = new || (conditional && *slot);
        if prop == "clip-path" {
            match value.map(str::trim) {
                Some("none") => set(&mut self.shape, false),
                Some(raw) if yio_core::style::mapping::parse_clip_path(raw).is_some() => {
                    set(&mut self.shape, true)
                }
                None => set(&mut self.shape, true),
                _ => {}
            }
            return;
        }
        let axis = |clips: &mut bool, scroll: &mut bool, mode: Option<OverflowMode>| {
            if value.is_some() && mode.is_none() {
                return;
            }
            set(clips, mode != Some(OverflowMode::Visible));
            set(scroll, mode.is_none_or(yio_core::scroll::capable));
        };
        match prop {
            "overflow" => {
                let axes = value.and_then(parse_overflow_axes);
                axis(&mut self.x, &mut self.scroll_x, axes.map(|pair| pair.0));
                axis(&mut self.y, &mut self.scroll_y, axes.map(|pair| pair.1));
            }
            "overflow-x" => axis(
                &mut self.x,
                &mut self.scroll_x,
                value.and_then(parse_overflow_axis),
            ),
            "overflow-y" => axis(
                &mut self.y,
                &mut self.scroll_y,
                value.and_then(parse_overflow_axis),
            ),
            _ => {}
        }
    }
}

// 未决定的选择器只能扩大候选范围。按特异性及源码顺序覆盖后仍可能违规，才分支检验同一组状态。
fn inspect(
    path: &[usize],
    rules: &[Vec<Rule>],
    domains: &Domains,
    facts: &mut Facts,
    need: [bool; 2],
) -> [bool; 2] {
    let mut env = VarEnv::new();
    let mut uncertain_vars = false;
    let mut branch = None;
    let mut depth = 0;
    let mut last = Clip::default();
    for &id in path {
        let mut layer = Vec::new();
        let mut properties = Vec::new();
        for rule in &rules[id] {
            let condition = matches(rule, facts);
            if condition == Match::No {
                continue;
            }
            let conditional = condition != Match::Yes;
            if let Match::Pending(key) = condition {
                branch = Some(key);
            }
            for d in rule.declarations {
                if d.prop.starts_with("--") {
                    if conditional {
                        uncertain_vars = true;
                    } else {
                        layer.push((d.prop.clone(), d.value.clone()));
                    }
                } else {
                    properties.push((d, conditional));
                }
            }
        }
        env = merge_env_layer(&env, &layer, &mut |_| {});
        last = Clip::default();
        for (d, conditional) in properties {
            if d.value.contains("var(") {
                if uncertain_vars {
                    last.apply(&d.prop, None, conditional);
                } else if let Some(value) = substitute_value(&d.value, &env) {
                    last.apply(&d.prop, Some(&value), conditional);
                }
            } else {
                last.apply(&d.prop, Some(&d.value), conditional);
            }
        }
        if last.shape || last.x || last.y {
            depth += 1;
        }
    }
    let possible = [
        need[0] && last.shape && (last.scroll_x || last.scroll_y),
        need[1] && (last.shape || last.x || last.y) && depth > MAX_CLIP_CHAIN,
    ];
    if possible == [false, false] {
        return possible;
    }
    let Some(key) = branch else { return possible };
    let mut found = [false, false];
    for value in &domains[&key] {
        facts.insert(key.clone(), value.clone());
        let observed = inspect(
            path,
            rules,
            domains,
            facts,
            [possible[0] && !found[0], possible[1] && !found[1]],
        );
        found[0] |= observed[0];
        found[1] |= observed[1];
        if found == possible {
            break;
        }
    }
    facts.remove(&key);
    found
}

/// 组件展开之后，父子仍共享裁剪链，规则只匹配其所属作用域与显式导出的部件。
pub fn check_scoped(
    tree: &IrTree,
    rules: &[DynamicRule],
    scopes: &[(usize, DynamicRuleTable)],
    file: &str,
    lines: &LineMap,
    variable_images: &mut Vec<(String, SourceLocation)>,
) -> Vec<Diagnostic> {
    let mut diagnostics = with_relevant_rules(
        tree,
        rules,
        scopes,
        |d| clipping_property(&d.prop),
        |matched, domains| clip_errors(tree, matched, domains, file, lines),
    );
    diagnostics.extend(with_relevant_rules(
        tree,
        rules,
        scopes,
        uses_variable,
        |matched, domains| variable_errors(tree, matched, domains, file, lines, variable_images),
    ));
    diagnostics
}

fn with_relevant_rules(
    tree: &IrTree,
    rules: &[DynamicRule],
    scopes: &[(usize, DynamicRuleTable)],
    interested: impl Fn(&Declaration) -> bool,
    check: impl FnOnce(&[Vec<Rule>], &Domains) -> Vec<Diagnostic>,
) -> Vec<Diagnostic> {
    let sheets = std::iter::once((None, rules)).chain(
        scopes
            .iter()
            .map(|(owner, table)| (Some(*owner), table.rules.as_slice())),
    );
    let inline: Vec<Vec<Declaration>> = tree
        .nodes
        .iter()
        .enumerate()
        .map(|(idx, _)| {
            tree.element(IrNodeId(idx))
                .and_then(|el| attr(el, "style"))
                .map(|style| {
                    DeclarationList::new(style)
                        .iter()
                        .filter_map(|d| {
                            Some(Declaration {
                                prop: d.name.to_owned(),
                                value: d.value?.to_owned(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    let all = sheets
        .clone()
        .flat_map(|(_, rules)| rules)
        .flat_map(|r| &r.declarations)
        .chain(inline.iter().flatten());
    if !all.clone().any(&interested) {
        return Vec::new();
    }
    let mut needed = BTreeSet::new();
    loop {
        let before = needed.len();
        for d in all.clone() {
            if interested(d) || needed.contains(d.prop.as_str()) {
                needed.extend(variable_calls(&d.value).flatten().map(|(name, _)| name));
            }
        }
        if needed.len() == before {
            break;
        }
    }
    let select = |declarations: &[Declaration], locations: Option<&Vec<SourceLocation>>| {
        declarations
            .iter()
            .enumerate()
            .filter(|(_, d)| interested(d) || needed.contains(d.prop.as_str()))
            .map(|(i, d)| (d.clone(), locations.and_then(|l| l.get(i)).cloned()))
            .unzip::<_, _, Vec<_>, Vec<_>>()
    };
    let mut ranked: Vec<_> = sheets
        .flat_map(|(owner, rules)| {
            rules
                .iter()
                .enumerate()
                .map(move |(index, rule)| (owner, index, rule))
        })
        .filter_map(|(owner, index, r)| {
            let sheet = match owner {
                Some(host) => tree.scoped_rule_locations.get(&host),
                None => Some(&tree.rule_locations),
            };
            let (decls, locations) = select(&r.declarations, sheet.and_then(|s| s.get(index)));
            (!decls.is_empty()).then_some((owner, &r.selector, decls, locations))
        })
        .collect();
    ranked.sort_by_key(|(_, selector, _, _)| selector.specificity);
    let local: Vec<_> = inline
        .iter()
        .enumerate()
        .map(|(node, v)| select(v, tree.inline_locations.get(&node)))
        .collect();
    let classes = (0..tree.nodes.len())
        .filter_map(|i| tree.element(IrNodeId(i)).and_then(|el| attr(el, "class")))
        .flat_map(str::split_whitespace)
        .collect();
    let mut domains = Domains::new();
    let hosts: BTreeSet<_> = (0..tree.nodes.len())
        .filter(|&idx| {
            tree.element(IrNodeId(idx))
                .is_some_and(|el| el.semantic == Some(crate::schema::SemanticKind::CustomElement))
        })
        .collect();
    let mut owners = vec![None; tree.nodes.len()];
    let mut matched = Vec::new();
    for (idx, (declarations, locations)) in local.iter().enumerate() {
        let mut list = Vec::new();
        let owner = tree.nodes[idx].parent.and_then(|p| {
            if hosts.contains(&p.0) {
                Some(p.0)
            } else {
                owners[p.0]
            }
        });
        owners[idx] = owner;
        // 投影节点要在组件展开之后才能确定父链、继承变量和 CSS 作用域。
        if scopes.is_empty() && owner.is_some() {
            matched.push(list);
            continue;
        }
        for (scope, selector, declarations, locations) in &ranked {
            let (target, applicable_scope) =
                match selector.compound.last().and_then(|p| p.part.as_deref()) {
                    Some(part) => {
                        let Some(host) = owner else { continue };
                        if tree.element(IrNodeId(idx)).and_then(|el| attr(el, "part")) != Some(part)
                        {
                            continue;
                        }
                        (host, owners[host])
                    }
                    None => (idx, owner),
                };
            if *scope != applicable_scope {
                continue;
            }
            let alternatives =
                alternatives(tree, target, &selector.compound, false, &classes, *scope);
            if alternatives.is_empty() {
                continue;
            }
            for test in alternatives.iter().flatten() {
                let domain = domains.entry(test.key.clone()).or_default();
                domain.insert(None);
                domain.insert(Some(test.equals.clone().unwrap_or_default()));
            }
            list.push(Rule {
                alternatives,
                declarations,
                locations,
            });
        }
        if !declarations.is_empty() {
            list.push(Rule {
                alternatives: vec![Vec::new()],
                declarations,
                locations,
            });
        }
        matched.push(list);
    }
    check(&matched, &domains)
}

fn clip_errors(
    tree: &IrTree,
    matched: &[Vec<Rule>],
    domains: &Domains,
    file: &str,
    lines: &LineMap,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (idx, rules) in matched.iter().enumerate() {
        if !rules
            .iter()
            .any(|r| r.declarations.iter().any(|d| clipping_property(&d.prop)))
        {
            continue;
        }
        let mut path: Vec<_> =
            std::iter::successors(Some(IrNodeId(idx)), |id| tree.nodes[id.0].parent)
                .map(|id| id.0)
                .collect();
        path.reverse();
        let errors = inspect(&path, matched, domains, &mut Facts::new(), [true, true]);
        let location = || lines.source_location(tree.nodes[idx].span.start, file.to_owned());
        if errors[0] {
            diagnostics.push(Diagnostic::error(DiagnosticCode::FenceClipPathScrollCombo,
                "clip-path and overflow:scroll/auto can apply to this element together. Put the shape on a child or use overflow:hidden.",location()));
        }
        if errors[1] {
            diagnostics.push(Diagnostic::error(DiagnosticCode::FenceClipChainTooDeep,
                format!("clip chain too deep: more than {MAX_CLIP_CHAIN} nested clippers can apply together. Remove one overflow or clip-path layer."),location()));
        }
    }
    diagnostics
}

#[cfg(test)]
mod tests {
    use crate::{diagnostic::DiagnosticCode as C, parse_template, parse_template_with_css};

    fn check(css: &str, body: &str, code: C, expected: bool) {
        let html = format!("<style>{css}</style>{body}");
        let p = parse_template(&html, "artifact.html");
        assert_eq!(
            p.diagnostics.iter().any(|d| d.code == code),
            expected,
            "{html}: {:?}",
            p.diagnostics
        );
    }

    #[test]
    fn resolved_overflow_and_clip_share_a_node_and_state() {
        let panel = r#"<div class="outer"><div id="p" class="panel"></div></div>"#;
        let code = C::FenceClipPathScrollCombo;
        check(
            ".panel {overflow-x:auto} .outer > .panel:hover {clip-path:circle(40%)}",
            panel,
            code,
            true,
        );
        check(
            ".panel {overflow-y:auto} #p.active {clip-path:circle(40%)}",
            panel,
            code,
            true,
        );
        check(
            ".outer.active .panel {overflow:auto;clip-path:circle(40%)}",
            panel,
            code,
            true,
        );
        check(
            ".absent > #p {overflow:auto} .panel {clip-path:circle(40%)}",
            r#"<div id="p" class="panel"></div>"#,
            code,
            false,
        );
        check(
            ".left {overflow:auto} .right {clip-path:circle(40%)}",
            r#"<div class="left"></div><div class="right"></div>"#,
            code,
            false,
        );
        check(
            ".panel {overflow:auto;clip-path:circle(40%)} #p {overflow:visible hidden}",
            panel,
            code,
            false,
        );
        check("#p:hover {overflow:auto} #p:hover {overflow-x:hidden; overflow-y:visible} #p {clip-path:circle(40%)}",panel,code,false);
        check(
            "#p {overflow:auto;clip-path:circle(40%)}",
            r#"<div id="p" style="clip-path:none"></div>"#,
            code,
            false,
        );
        check(
            "[aria-expanded=true] {overflow:auto} [aria-expanded=false] {clip-path:circle(40%)}",
            panel,
            code,
            false,
        );
        check(
            ".panel {overflow:auto} .panel:nth-child(2) {clip-path:circle(40%)}",
            panel,
            code,
            false,
        );
    }

    #[test]
    fn clipped_scrollers_resolve_variables_through_real_ancestors() {
        let panel = r#"<div class="theme"><div id="p"></div></div><div class="unrelated"></div>"#;
        let code = C::FenceClipPathScrollCombo;
        check(".theme {--mode:hidden} .theme:hover {--mode:auto} #p {overflow:var(--mode);clip-path:circle(20%)}",panel,code,true);
        check(".theme {--mode:hidden} .unrelated {--mode:auto} #p {overflow:var(--mode);clip-path:circle(20%)}",panel,code,false);
        check(".theme:hover {--mode:auto} #p {--mode:hidden; overflow:var(--mode);clip-path:circle(20%)}",panel,code,false);
        check(
            "#p {overflow:var(--absent,auto);clip-path:circle(20%)}",
            panel,
            code,
            true,
        );
    }

    #[test]
    fn four_nested_clippers_are_allowed_but_a_fifth_in_a_reachable_state_is_not() {
        let tree = r#"<div id="root"><div class="cut"><div class="cut"><div class="cut"><div class="cut"><div id="last"></div></div></div></div></div></div>"#;
        let code = C::FenceClipChainTooDeep;
        check(
            ".cut {overflow:hidden} #root:hover #last {clip-path:circle(45%)}",
            tree,
            code,
            true,
        );
        check(
            ".cut {overflow:hidden;clip-path:circle(45%)} #last {overflow:visible}",
            tree,
            code,
            false,
        );
        check(
            ".cut {overflow:hidden} #last {clip-path:circle(45%)} #last {clip-path:none}",
            tree,
            code,
            false,
        );
        check("#root[aria-expanded=true] .cut {overflow:hidden} #root[aria-expanded=false] #last {clip-path:circle(45%)}",tree,code,false);
    }

    #[test]
    fn linked_styles_participate_in_source_order() {
        let html = r#"<link rel="stylesheet" href="theme.css"><style>#p {overflow:visible}</style><div id="p"></div>"#;
        let sheet = |_: &str| Some("#p {overflow:auto; clip-path:circle(40%)}".to_owned());
        let p = parse_template_with_css(html, "page.html", &sheet);
        assert!(!p
            .diagnostics
            .iter()
            .any(|d| d.code == C::FenceClipPathScrollCombo));
        let p = parse_template_with_css(
            &html.replace("overflow:visible", "overflow-y:auto"),
            "page.html",
            &sheet,
        );
        assert!(p
            .diagnostics
            .iter()
            .any(|d| d.code == C::FenceClipPathScrollCombo));
    }
}
