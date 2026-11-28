//! CSS 自定义属性先选定当前节点的声明，再在继承的变量环境中求值。

use std::collections::{HashMap, HashSet};

/// `Invalid` 表示变量已有声明，但循环或缺失引用使它无法求值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarVal {
    Val(String),
    Invalid,
}

pub type VarEnv = HashMap<String, VarVal>;

pub fn value_has_var(value: &str) -> bool {
    next_var_at(value, 0).is_some()
}

fn next_var_at(value: &str, start: usize) -> Option<usize> {
    value.as_bytes()[start..]
        .windows(4)
        .position(|word| word.eq_ignore_ascii_case(b"var("))
        .map(|offset| start + offset)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnclosedVar;

pub fn variable_references(value: &str) -> impl Iterator<Item = Result<&str, UnclosedVar>> {
    variable_calls(value).map(|call| call.map(|(name, _)| name))
}

pub fn variable_calls(
    value: &str,
) -> impl Iterator<Item = Result<(&str, Option<&str>), UnclosedVar>> {
    let mut offset = 0;
    std::iter::from_fn(move || {
        let start = next_var_at(value, offset)?;
        // 验证时也要访问未被选用的 fallback 内的引用。
        offset = start + 4;
        Some(
            parse_var_call(value, start)
                .map(|(name, fallback, _)| (name, fallback))
                .ok_or(UnclosedVar),
        )
    })
}

/// `start` 指向 `var(` 首字节。返回值含结束括号后的字节偏移。
fn parse_var_call(value: &str, start: usize) -> Option<(&str, Option<&str>, usize)> {
    let b = value.as_bytes();
    let mut depth = 1usize;
    let mut j = start + 4;
    let mut comma_at = None;
    while j < b.len() {
        match b[j] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    let name = value[start + 4..comma_at.unwrap_or(j)].trim();
                    let fallback = comma_at.map(|c| value[c + 1..j].trim());
                    return Some((name, fallback, j + 1));
                }
            }
            b',' if depth == 1 && comma_at.is_none() => comma_at = Some(j),
            _ => {}
        }
        j += 1;
    }
    None
}

/// 合并到父环境时，同名变量以此层最后一个声明为准，声明间可以前向引用。
pub fn merge_env_layer(
    parent: &VarEnv,
    layer: &[(String, String)],
    on_invalid: &mut dyn FnMut(&str),
) -> VarEnv {
    if layer.is_empty() {
        return parent.clone();
    }
    let mut raws: HashMap<&str, &str> = HashMap::with_capacity(layer.len());
    for (p, v) in layer {
        raws.insert(p.as_str(), v.as_str());
    }
    let mut resolver = Resolver {
        raws,
        parent,
        resolved: HashMap::with_capacity(layer.len()),
        visiting: HashSet::new(),
    };
    let names: Vec<String> = resolver.raws.keys().map(|k| k.to_string()).collect();
    let mut env = parent.clone();
    for name in names {
        if let Some(v) = resolver.resolve_name(&name, on_invalid) {
            env.insert(name, v);
        }
    }
    env
}

/// 无法解析变量且没有可用 fallback 时返回 None。
pub fn substitute_value(value: &str, env: &VarEnv) -> Option<String> {
    substitute_with(value, &mut |name| env.get(name).cloned())
}

fn substitute_with(value: &str, lookup: &mut dyn FnMut(&str) -> Option<VarVal>) -> Option<String> {
    if !value_has_var(value) {
        return Some(value.to_string());
    }
    let mut out = String::with_capacity(value.len());
    let mut i = 0usize;
    loop {
        let Some(var_at) = next_var_at(value, i) else {
            out.push_str(&value[i..]);
            return Some(out);
        };
        out.push_str(&value[i..var_at]);
        let (name, fallback, after) = parse_var_call(value, var_at)?;
        let piece = match lookup(name) {
            Some(VarVal::Val(s)) => s,
            _ => substitute_with(fallback?, lookup)?,
        };
        out.push_str(&piece);
        i = after;
    }
}

struct Resolver<'a> {
    raws: HashMap<&'a str, &'a str>,
    parent: &'a VarEnv,
    resolved: HashMap<String, VarVal>,
    visiting: HashSet<String>,
}

impl Resolver<'_> {
    /// 无效声明也会被子节点继承。只有在本层和父层都未声明时才返回 None。
    fn resolve_name(&mut self, name: &str, on_invalid: &mut dyn FnMut(&str)) -> Option<VarVal> {
        if let Some(v) = self.resolved.get(name) {
            return Some(v.clone());
        }
        let raw = match self.raws.get(name) {
            Some(r) => *r,
            None => return self.parent.get(name).cloned(),
        };
        if !self.visiting.insert(name.to_string()) {
            on_invalid(&format!(
                "custom property cycle: var({name}) resolves back to itself — every property \
                 on the cycle is invalid"
            ));
            return Some(VarVal::Invalid);
        }
        let sub = substitute_with(raw, &mut |name| self.resolve_name(name, on_invalid));
        self.visiting.remove(name);
        let v = match sub {
            Some(s) => VarVal::Val(s),
            None => {
                on_invalid(&format!(
                    "custom property var({name}) is invalid (broken reference chain) — \
                     declarations using it fall back"
                ));
                VarVal::Invalid
            }
        };
        self.resolved.insert(name.to_string(), v.clone());
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> VarEnv {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), VarVal::Val(v.to_string())))
            .collect()
    }

    #[test]
    fn plain_value_passthrough() {
        assert_eq!(
            substitute_value("#fff", &VarEnv::new()),
            Some("#fff".to_string())
        );
        assert!(!value_has_var("#fff"));
        assert!(value_has_var("var(--x)"));
        assert!(value_has_var("1px solid VAR(--x)"));
        assert!(!value_has_var("vari(--x)"));
        assert!(!value_has_var("--x"));
    }

    #[test]
    fn substitute_basic_fallback_and_missing() {
        let e = env(&[("--accent", "#f00")]);
        assert_eq!(
            substitute_value("var(--accent)", &e),
            Some("#f00".to_string())
        );
        assert_eq!(
            substitute_value("1px solid var(--line, #888)", &e),
            Some("1px solid #888".to_string())
        );
        assert_eq!(substitute_value("var(--missing)", &e), None);
        assert_eq!(
            substitute_value("var(--accent) var(--accent)", &e),
            Some("#f00 #f00".to_string())
        );
    }

    #[test]
    fn invalid_val_consumes_fallback() {
        let mut e = VarEnv::new();
        e.insert("--bad".to_string(), VarVal::Invalid);
        assert_eq!(
            substitute_value("var(--bad, #123)", &e),
            Some("#123".to_string())
        );
        assert_eq!(substitute_value("var(--bad)", &e), None);
    }

    #[test]
    fn nested_fallback_resolves_vars() {
        let e = env(&[("--a", "#111"), ("--b", "#222")]);
        assert_eq!(
            substitute_value("var(--missing, var(--a))", &e),
            Some("#111".to_string())
        );
        assert_eq!(
            substitute_value("var(--missing, var(--missing2, var(--b)))", &e),
            Some("#222".to_string())
        );
    }

    #[test]
    fn merge_layer_overrides_and_inherits() {
        let parent = env(&[("--accent", "#f00"), ("--keep", "#0f0")]);
        let layer = vec![
            ("--accent".to_string(), "#00f".to_string()),
            ("--new".to_string(), "10px".to_string()),
        ];
        let mut warnings = Vec::new();
        let child = merge_env_layer(&parent, &layer, &mut |m| warnings.push(m.to_string()));
        assert_eq!(child.get("--accent"), Some(&VarVal::Val("#00f".into())));
        assert_eq!(child.get("--keep"), Some(&VarVal::Val("#0f0".into())));
        assert_eq!(child.get("--new"), Some(&VarVal::Val("10px".into())));
        assert!(warnings.is_empty());
    }

    #[test]
    fn merge_layer_same_node_reference_ignores_declaration_order() {
        let layer = vec![
            ("--a".to_string(), "var(--b)".to_string()),
            ("--b".to_string(), "red".to_string()),
        ];
        let mut warnings = Vec::new();
        let e = merge_env_layer(&VarEnv::new(), &layer, &mut |m| {
            warnings.push(m.to_string())
        });
        assert_eq!(e.get("--a"), Some(&VarVal::Val("red".into())));
        assert!(warnings.is_empty());
    }

    #[test]
    fn merge_layer_cycle_makes_both_invalid_with_warning() {
        let layer = vec![
            ("--a".to_string(), "var(--b)".to_string()),
            ("--b".to_string(), "var(--a)".to_string()),
        ];
        let mut warnings = Vec::new();
        let e = merge_env_layer(&VarEnv::new(), &layer, &mut |m| {
            warnings.push(m.to_string())
        });
        assert_eq!(e.get("--a"), Some(&VarVal::Invalid));
        assert_eq!(e.get("--b"), Some(&VarVal::Invalid));
        assert!(!warnings.is_empty());
        assert_eq!(
            substitute_value("var(--a, #abc)", &e),
            Some("#abc".to_string())
        );
    }

    #[test]
    fn merge_layer_later_same_name_wins() {
        let layer = vec![
            ("--x".to_string(), "1px".to_string()),
            ("--x".to_string(), "2px".to_string()),
        ];
        let mut warnings = Vec::new();
        let e = merge_env_layer(&VarEnv::new(), &layer, &mut |m| {
            warnings.push(m.to_string())
        });
        assert_eq!(e.get("--x"), Some(&VarVal::Val("2px".into())));
    }

    #[test]
    fn merge_layer_broken_chain_invalid() {
        let layer = vec![("--a".to_string(), "var(--missing)".to_string())];
        let mut warnings = Vec::new();
        let e = merge_env_layer(&VarEnv::new(), &layer, &mut |m| {
            warnings.push(m.to_string())
        });
        assert_eq!(e.get("--a"), Some(&VarVal::Invalid));
        assert!(!warnings.is_empty());
        assert_eq!(substitute_value("var(--a)", &e), None);
    }

    #[test]
    fn merge_layer_invalid_inherits_to_child() {
        let mut parent = VarEnv::new();
        parent.insert("--bad".to_string(), VarVal::Invalid);
        let mut warnings = Vec::new();
        let child = merge_env_layer(&parent, &[], &mut |m| warnings.push(m.to_string()));
        assert_eq!(substitute_value("var(--bad)", &child), None);
        assert_eq!(
            substitute_value("var(--bad, #fff)", &child),
            Some("#fff".to_string())
        );
    }

    #[test]
    fn merge_layer_empty_layer_returns_parent() {
        let parent = env(&[("--x", "1")]);
        let mut warnings = Vec::new();
        let child = merge_env_layer(&parent, &[], &mut |m| warnings.push(m.to_string()));
        assert_eq!(child, parent);
    }
}
