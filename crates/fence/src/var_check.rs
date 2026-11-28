//! Fence diagnostics for CSS custom properties and their references.

pub use yio_core::style::vars::value_has_var;
use yio_core::style::vars::variable_references;

/// prop 名是否为 CSS 自定义属性（`--` 前缀 + 至少一个合法名字符）。
/// `--` 本身（空前缀无名字）不算——CSS 要求 `--` 后有 ident。
pub fn is_custom_prop(prop: &str) -> bool {
    match prop.strip_prefix("--") {
        Some(name) => !name.is_empty() && name.chars().all(is_ident_char),
        None => false,
    }
}

/// custom prop 名字字符集（CSS ident 的围栏收窄：字母/数字/`-`/`_`）。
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

/// 同一声明集内的 custom prop 引用环检测（打包期 warning 用）。
///
/// 输入 = 一批 `(prop, value)` 声明（一个 `<style>` 块的全部规则，或一个元素的行内
/// 声明）。对每个引用图 `--a → --b`（value 含 `var(--b)` 且 `--b` 在本批声明过）找环，
/// 每个环出一条 warning 消息（列环上属性名）。跨批/跨源的环查不到（运行时 SetVar
/// 可动态拼出）——运行时解析另有 visiting 集兜底（invalid 回退）。
///
/// 注意保守性：不同选择器命中的声明可能落在不同节点上、运行时根本不成环——
/// warning 非阻断，误报可忽略；真环几乎必是作者 bug，静默会让「为什么这条声明
/// 没生效」无从查起。
pub fn custom_prop_cycle_warnings<'a>(
    decls: impl Iterator<Item = (&'a str, &'a str)>,
) -> Vec<String> {
    use std::collections::{HashMap, HashSet};
    // 名字 → 引用的目标名集合（只记本批声明过的目标）。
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
            // 声明侧键是 &str，引用侧 String——按内容查找回 &str 键（目标必在 declared 集）。
            if let Some(key) = declared.get(target.as_str()) {
                graph.entry(prop).or_default().push(key);
            }
        }
    }
    // DFS 找环（每个起点，visiting 栈含起点）；环去重（每环只报一次，按最小名旋转）。
    let mut reported: HashSet<Vec<&str>> = HashSet::new();
    let mut out = Vec::new();
    for start in graph.keys().copied().collect::<Vec<_>>() {
        let mut stack: Vec<&str> = vec![start];
        let mut visited: std::collections::HashSet<&str> = std::collections::HashSet::new();
        // 迭代 DFS（环 = 从 start 回到 start 的路径）。
        while let Some(&cur) = stack.last() {
            let mut descended = false;
            if let Some(nexts) = graph.get(cur) {
                for &n in nexts {
                    if n == start {
                        // 找到环：栈即路径。规范成最小起点旋转去重。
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

/// 取值里全部 `var(--x)` 引用的目标名（大小写不敏感找 `var(`，名字按原样返回）。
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
        assert!(!is_custom_prop("--")); // 空名字不算
        assert!(!is_custom_prop("-single"));
        assert!(!is_custom_prop("color"));
        assert!(!is_custom_prop("--bad name")); // 空格非法
        assert!(!is_custom_prop("--bad.name")); // 点非法（CSS ident 转义围栏不收）
    }

    #[test]
    fn var_shape_valid_and_invalid() {
        // 合法形
        assert!(var_shape_error("#ff0000").is_none());
        assert!(var_shape_error("var(--accent)").is_none());
        assert!(var_shape_error("VAR(--Accent)").is_none()); // 大小写不敏感
        assert!(var_shape_error("1px solid var(--line, #888)").is_none());
        assert!(var_shape_error("var(--a, var(--b, #fff))").is_none()); // 嵌套 fallback
        assert!(var_shape_error("var(--a) var(--b)").is_none());
        // 非法形
        assert!(var_shape_error("var(accent)").is_some()); // 名字缺 -- 前缀
        assert!(var_shape_error("var(--").is_some()); // 未闭合
        assert!(var_shape_error("var()").is_some()); // 空名
        assert!(var_shape_error("var(--a, rgb(1,2,3").is_some()); // fallback 括号不配平
    }

    #[test]
    fn var_refs_extraction() {
        assert_eq!(var_refs("var(--a)"), vec!["--a".to_string()]);
        assert_eq!(
            var_refs("1px solid var(--line, #888) var(--x)"),
            vec!["--line".to_string(), "--x".to_string()]
        );
        assert!(var_refs("#fff").is_empty());
        // 名字不合法（缺 --）不进引用集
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
            ("--c", "var(--c)"),       // 自环
            ("--d", "var(--missing)"), // 目标未声明：无环
            ("color", "var(--a)"),     // 非 custom prop 声明：忽略
        ];
        let warns = custom_prop_cycle_warnings(decls.iter().map(|(p, v)| (*p, *v)));
        assert_eq!(warns.len(), 2, "{warns:?}"); // a↔b 一环 + c 自环
        assert!(warns.iter().any(|w| w.contains("--a") && w.contains("--b")));
        assert!(warns.iter().any(|w| w.contains("--c")));
    }

    #[test]
    fn cycle_detection_empty_when_no_customs() {
        let decls = [("color", "#fff"), ("width", "10px")];
        assert!(custom_prop_cycle_warnings(decls.iter().map(|(p, v)| (*p, *v))).is_empty());
    }
}
