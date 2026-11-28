pub use yio_core::style::vars::value_has_var;
use yio_core::style::vars::variable_references;

pub fn is_custom_prop(prop: &str) -> bool {
    match prop.strip_prefix("--") {
        Some(name) => !name.is_empty() && name.chars().all(is_ident_char),
        None => false,
    }
}

fn is_ident_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '-' || ch == '_'
}

pub fn var_shape_error(value: &str) -> Option<String> {
    variable_references(value).find_map(|reference| match reference {
        Err(_) => Some(format!("value \"{value}\" has an unbalanced var() — expected `var(--name)` or `var(--name, fallback)`")),
        Ok(name) if !is_custom_prop(name) => Some(format!("value \"{value}\": var() name \"{name}\" is not a custom property — custom property names start with `--` (e.g. var(--accent))")),
        Ok(_) => None,
    })
}

/// 只检查同一批声明能确定的引用环。运行时注入的变量可能影响最终取值。
pub fn custom_prop_cycle_warnings<'a>(
    decls: impl Iterator<Item = (&'a str, &'a str)>,
) -> Vec<String> {
    use std::collections::{HashMap, HashSet};
    let mut declared: HashSet<&str> = HashSet::new();
    let mut raw: Vec<(&str, &str)> = Vec::new();
    for (prop, value) in decls {
        if is_custom_prop(prop) {
            declared.insert(prop);
            raw.push((prop, value));
        }
    }
    if declared.is_empty() {
        return Vec::new();
    }
    let mut graph: HashMap<&str, Vec<&str>> = HashMap::new();
    for (prop, value) in &raw {
        for target in var_refs(value) {
            if let Some(key) = declared.get(target.as_str()) {
                graph.entry(prop).or_default().push(key);
            }
        }
    }
    let mut reported: HashSet<Vec<&str>> = HashSet::new();
    let mut out = Vec::new();
    for start in graph.keys().copied().collect::<Vec<_>>() {
        let mut stack: Vec<&str> = vec![start];
        let mut visited: std::collections::HashSet<&str> = std::collections::HashSet::new();
        while let Some(&cur) = stack.last() {
            let mut descended = false;
            if let Some(nexts) = graph.get(cur) {
                for &n in nexts {
                    if n == start {
                        // 将环旋转到最小的名字开头，让不同起点只生成一条诊断。
                        let mut cycle = stack.clone();
                        let min_idx = cycle
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, s)| **s)
                            .map(|(i, _)| i)
                            .unwrap_or(0);
                        cycle.rotate_left(min_idx);
                        if reported.insert(cycle.clone()) {
                            out.push(format!(
                                "custom property cycle {} — every property on the cycle is \
                                 invalid at runtime (declarations using them fall back); break \
                                 the cycle",
                                cycle
                                    .iter()
                                    .map(|n| format!("var({n})"))
                                    .collect::<Vec<_>>()
                                    .join(" -> ")
                            ));
                        }
                    } else if visited.insert(n) {
                        stack.push(n);
                        descended = true;
                        break;
                    }
                }
            }
            if !descended {
                stack.pop();
            }
        }
    }
    out
}

pub fn var_refs(value: &str) -> Vec<String> {
    variable_references(value)
        .map_while(Result::ok)
        .filter(|name| is_custom_prop(name))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_prop_identification() {
        assert!(is_custom_prop("--accent"));
        assert!(is_custom_prop("--a-b_c1"));
        assert!(!is_custom_prop("--"));
        assert!(!is_custom_prop("-single"));
        assert!(!is_custom_prop("color"));
        assert!(!is_custom_prop("--bad name"));
        assert!(!is_custom_prop("--bad.name"));
    }

    #[test]
    fn var_shape_valid_and_invalid() {
        assert!(var_shape_error("#ff0000").is_none());
        assert!(var_shape_error("var(--accent)").is_none());
        assert!(var_shape_error("VAR(--Accent)").is_none());
        assert!(var_shape_error("1px solid var(--line, #888)").is_none());
        assert!(var_shape_error("var(--a, var(--b, #fff))").is_none());
        assert!(var_shape_error("var(--a) var(--b)").is_none());
        assert!(var_shape_error("var(accent)").is_some());
        assert!(var_shape_error("var(--").is_some());
        assert!(var_shape_error("var()").is_some());
        assert!(var_shape_error("var(--a, rgb(1,2,3").is_some());
    }

    #[test]
    fn var_refs_extraction() {
        assert_eq!(var_refs("var(--a)"), vec!["--a".to_string()]);
        assert_eq!(
            var_refs("1px solid var(--line, #888) var(--x)"),
            vec!["--line".to_string(), "--x".to_string()]
        );
        assert!(var_refs("#fff").is_empty());
        assert!(var_refs("var(bad)").is_empty());
    }

    #[test]
    fn references_after_unicode_and_inside_fallbacks_are_checked() {
        let value = "文字 VAR(--主色, var(--备用))";
        assert_eq!(var_shape_error(value), None);
        assert_eq!(var_refs(value), ["--主色", "--备用"]);
        assert!(var_shape_error("文字 var(--有效, var(坏))")
            .unwrap()
            .contains("坏"));
    }

    #[test]
    fn cycle_detection_finds_and_dedups() {
        let decls = [
            ("--a", "var(--b)"),
            ("--b", "var(--a)"),
            ("--c", "var(--c)"),
            ("--d", "var(--missing)"),
            ("color", "var(--a)"),
        ];
        let warns = custom_prop_cycle_warnings(decls.iter().map(|(p, v)| (*p, *v)));
        assert_eq!(warns.len(), 2, "{warns:?}");
        assert!(warns.iter().any(|w| w.contains("--a") && w.contains("--b")));
        assert!(warns.iter().any(|w| w.contains("--c")));
    }

    #[test]
    fn cycle_detection_empty_when_no_customs() {
        let decls = [("color", "#fff"), ("width", "10px")];
        assert!(custom_prop_cycle_warnings(decls.iter().map(|(p, v)| (*p, *v))).is_empty());
    }
}
