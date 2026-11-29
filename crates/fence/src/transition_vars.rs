use crate::diagnostic::{Diagnostic, DiagnosticCode, SourceLocation};
use crate::value_check::transition_error;
use std::collections::{BTreeMap, BTreeSet};
use yio_core::style::dynamic::Declaration;
use yio_core::style::vars::{merge_env_layer, substitute_value, variable_calls, VarEnv};

pub(crate) type VariableUses = Vec<(String, SourceLocation)>;
pub(crate) type Expansions = BTreeMap<String, BTreeSet<String>>;

pub(crate) fn check<'a>(
    uses: VariableUses,
    declarations: impl Iterator<Item = &'a Declaration>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Expansions {
    let mut expansions = Expansions::new();
    if uses.is_empty() {
        return expansions;
    }
    let mut defs: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for d in declarations.filter(|d| d.prop.starts_with("--")) {
        defs.entry(&d.prop).or_default().insert(&d.value);
    }
    for (value, loc) in uses {
        let variants = match possible_values(&value, &defs) {
            Ok(set) => set,
            Err(reason) => {
                diagnostics.push(Diagnostic::error(DiagnosticCode::FenceBadCssValue,
                    format!("transition: {value} — {reason}; declare an explicit transition or provide a resolvable custom property"), loc));
                continue;
            }
        };
        if let Some((code, msg)) = variants.iter().find_map(|v| transition_error(v)) {
            diagnostics.push(Diagnostic::error(
                code,
                format!("transition: {value} — {msg}"),
                loc,
            ));
        }
        expansions.insert(value, variants);
    }
    expansions
}

pub(crate) fn possible_values(
    value: &str,
    defs: &BTreeMap<&str, BTreeSet<&str>>,
) -> Result<BTreeSet<String>, &'static str> {
    let mut pending = vec![value];
    let mut names = BTreeSet::new();
    let mut has_fallback = false;
    while let Some(raw) = pending.pop() {
        for (name, fallback) in variable_calls(raw).flatten() {
            has_fallback |= fallback.is_some();
            if names.insert(name) {
                if let Some(variants) = defs.get(name) {
                    pending.extend(variants);
                }
            }
        }
    }
    let mut layers = vec![Vec::new()];
    for name in names {
        let Some(choices) = defs.get(name) else {
            continue;
        };
        // A state or ancestor can leave the variable unset and select a fallback.
        let count = choices.len() + usize::from(has_fallback);
        if layers.len().saturating_mul(count) > 512 {
            return Err("too many possible variable combinations to verify");
        }
        let mut next = Vec::with_capacity(layers.len() * count);
        for layer in layers {
            for choice in choices {
                let mut candidate = layer.clone();
                candidate.push((name.to_owned(), (*choice).to_owned()));
                next.push(candidate);
            }
            if has_fallback {
                next.push(layer);
            }
        }
        layers = next;
    }
    let values: BTreeSet<_> = layers
        .iter()
        .filter_map(|layer| {
            let env = merge_env_layer(&VarEnv::new(), layer, &mut |_| {});
            substitute_value(value, &env)
        })
        .collect();
    if values.is_empty() {
        return Err("the variable has no available value or fallback at build time");
    }
    Ok(values)
}
