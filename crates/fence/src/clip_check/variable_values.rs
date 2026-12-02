use super::{matches, Domains, Facts, Key, Match, Rule};
use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap, SourceLocation};
use crate::ir::{IrNodeId, IrTree};
use std::collections::BTreeSet;
use yio_core::style::dynamic::Declaration;
use yio_core::style::vars::{merge_env_layer, substitute_value, variable_calls, VarEnv};

pub(super) fn uses_variable(d: &Declaration) -> bool {
    !d.prop.starts_with("--") && d.prop != "transition" && crate::var_check::value_has_var(&d.value)
}

pub(super) fn variable_errors(
    tree: &IrTree,
    matched: &[Vec<Rule>],
    domains: &Domains,
    file: &str,
    lines: &LineMap,
    images: &mut Vec<(String, SourceLocation)>,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (idx, local) in matched.iter().enumerate() {
        if !local
            .iter()
            .any(|r| r.declarations.iter().any(uses_variable))
        {
            continue;
        }
        let mut path: Vec<_> =
            std::iter::successors(Some(IrNodeId(idx)), |id| tree.nodes[id.0].parent)
                .map(|id| id.0)
                .collect();
        path.reverse();
        for rule in local {
            for (index, d) in rule
                .declarations
                .iter()
                .enumerate()
                .filter(|(_, d)| uses_variable(d))
            {
                let mut needed: BTreeSet<_> = variable_calls(&d.value)
                    .flatten()
                    .map(|(name, _)| name)
                    .collect();
                loop {
                    let before = needed.len();
                    for definition in path
                        .iter()
                        .flat_map(|&node| &matched[node])
                        .flat_map(|r| r.declarations)
                    {
                        if needed.contains(definition.prop.as_str()) {
                            needed.extend(
                                variable_calls(&definition.value)
                                    .flatten()
                                    .map(|(name, _)| name),
                            );
                        }
                    }
                    if needed.len() == before {
                        break;
                    }
                }
                let layers: Vec<Vec<_>> = path
                    .iter()
                    .map(|&node| {
                        matched[node]
                            .iter()
                            .filter(|r| {
                                r.declarations
                                    .iter()
                                    .any(|def| needed.contains(def.prop.as_str()))
                            })
                            .collect()
                    })
                    .collect();
                let usage = VariableUse {
                    rule,
                    declaration: d,
                    needed: &needed,
                    layers: &layers,
                    domains,
                };
                let location = || {
                    rule.locations[index].clone().unwrap_or_else(|| {
                        lines.source_location(tree.nodes[idx].span.start, file.to_owned())
                    })
                };
                let mut urls = BTreeSet::new();
                let mut inspect = |value: String| {
                    if let Some(url) = crate::pipeline::image_url(&d.prop, &value) {
                        urls.insert(url);
                    }
                    (crate::value_check::value_error(&d.prop, &value).is_some()
                        || crate::value_check::keyword_error(&d.prop, &value).is_some()
                        || !yio_core::style::mapping::apply_decl(
                            &mut Default::default(),
                            &d.prop,
                            &value,
                        ))
                    .then_some(value)
                };
                if let Some(value) = usage.inspect(&mut Facts::new(), &mut inspect) {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::FenceBadCssValue,
                        format!(
                            "{}: {} resolves to an unsupported value: {value}",
                            d.prop, d.value
                        ),
                        location(),
                    ));
                }
                images.extend(urls.into_iter().map(|url| (url, location())));
            }
        }
    }
    diagnostics
}

struct VariableUse<'a> {
    rule: &'a Rule<'a>,
    declaration: &'a Declaration,
    needed: &'a BTreeSet<&'a str>,
    layers: &'a [Vec<&'a Rule<'a>>],
    domains: &'a Domains,
}

impl VariableUse<'_> {
    fn inspect(
        &self,
        facts: &mut Facts,
        resolved: &mut impl FnMut(String) -> Option<String>,
    ) -> Option<String> {
        let mut branch = |key: Key, facts: &mut Facts| {
            let invalid = self.domains[&key].iter().find_map(|value| {
                facts.insert(key.clone(), value.clone());
                self.inspect(facts, resolved)
            });
            facts.remove(&key);
            invalid
        };
        match matches(self.rule, facts) {
            Match::No => return None,
            Match::Pending(key) => return branch(key, facts),
            Match::Yes => {}
        }
        let mut env = VarEnv::new();
        for rules in self.layers {
            let mut layer = Vec::new();
            for rule in rules {
                match matches(rule, facts) {
                    Match::No => continue,
                    Match::Pending(key) => return branch(key, facts),
                    Match::Yes => {}
                }
                layer.extend(
                    rule.declarations
                        .iter()
                        .filter(|d| self.needed.contains(d.prop.as_str()))
                        .map(|d| (d.prop.clone(), d.value.clone())),
                );
            }
            env = merge_env_layer(&env, &layer, &mut |_| {});
        }
        // SDK-only variables remain deferred. A concrete authored value must obey the property's fence.
        let d = self.declaration;
        substitute_value(&d.value, &env).and_then(resolved)
    }
}
