//! 解析围栏支持的选择器、声明和关键帧，供打包器与运行时样式注入使用。
use crate::css_resolve::unsupported_hint;
use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap, SourceLocation};
use crate::schema::css::{find_css_prop, find_shorthand};
use yio_core::style::dynamic::{
    AttrOp, AttrSelector, Combinator, Compound, Declaration, DynamicRule, NthChildExpr,
    ParsedSelector, Specificity,
};
use yio_core::style::syntax::{
    block_end, comment_ranges, delimiter_offset, without_comments, DeclarationList,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyframeStopSelector {
    From,
    To,
    /// 只接受 0 到 100 之间的整数百分比。
    Percent(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyframeStop {
    pub selector: KeyframeStopSelector,
    pub declarations: Vec<Declaration>,
    /// 由 stop 内或紧随其后的 @yio-hook 注释指定。
    pub hook: Option<String>,
}

/// 关键帧按源文件中的顺序保留。
#[derive(Debug, Clone, PartialEq)]
pub struct KeyframesRule {
    pub name: String,
    pub stops: Vec<KeyframeStop>,
}

/// 解析单个选择器并计算优先级，遇到围栏外的语法返回 None。
pub fn parse_selector(raw: &str) -> Option<ParsedSelector> {
    parse_selector_with_reason(raw).ok()
}

/// 遇到不支持的语法时返回可供诊断显示的原因。
pub fn parse_selector_with_reason(raw: &str) -> Result<ParsedSelector, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("empty selector".to_string());
    }
    if let Some(ch) = out_of_subset_combinator(raw) {
        return Err(format!(
            "combinator \"{ch}\" is outside the fence (only descendant \" \" and child \">\" combinators)"
        ));
    }

    let mut specificity_a = 0u32;
    let mut specificity_b = 0u32;
    let mut specificity_c = 0u32;
    let mut compounds: Vec<Compound> = Vec::new();

    let mut parts: Vec<&str> = Vec::new();
    let mut depth: i32 = 0;
    let mut start = 0usize;
    for (idx, ch) in raw.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            '>' if depth == 0 => {
                if idx > start {
                    parts.push(&raw[start..idx]);
                }
                parts.push(">");
                start = idx + 1;
            }
            _ if ch.is_whitespace() && depth == 0 => {
                if idx > start {
                    parts.push(&raw[start..idx]);
                }
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    if start < raw.len() {
        parts.push(&raw[start..]);
    }

    let mut pending_child = false;
    for part in parts {
        if part == ">" {
            if compounds.is_empty() {
                return Err("selector must not start with a \">\" combinator".to_string());
            }
            if pending_child {
                return Err("duplicate \">\" combinator (missing compound between)".to_string());
            }
            pending_child = true;
            continue;
        }
        let (c, a, b, cc) = parse_compound_detailed(part)?;
        specificity_a += a;
        specificity_b += b;
        specificity_c += cc;
        // 每段存储它与前一段的组合关系，首段的组合子没有前驱。
        let mut c = c;
        c.combinator = if pending_child {
            Combinator::Child
        } else {
            Combinator::Descendant
        };
        pending_child = false;
        compounds.push(c);
    }
    if pending_child {
        return Err("selector must not end with a \">\" combinator".to_string());
    }

    if compounds.is_empty() {
        return Err("empty selector".to_string());
    }
    if compounds[..compounds.len() - 1]
        .iter()
        .any(|c| c.part.is_some())
    {
        return Err("::part(name) must be the final compound".to_string());
    }
    Ok(ParsedSelector {
        raw: raw.to_string(),
        compound: compounds,
        specificity: Specificity(specificity_a, specificity_b, specificity_c),
    })
}

fn out_of_subset_combinator(raw: &str) -> Option<char> {
    let mut depth: i32 = 0;
    for ch in raw.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' | '+' | '~' if depth == 0 => return Some(ch),
            _ => {}
        }
    }
    None
}

fn parse_compound_detailed(part: &str) -> Result<(Compound, u32, u32, u32), String> {
    let mut c = Compound {
        tag: None,
        classes: Vec::new(),
        id: None,
        combinator: Combinator::Descendant,
        pseudo_hover: false,
        pseudo_active: false,
        pseudo_disabled: false,
        pseudo_focus: false,
        pseudo_nth_child: None,
        attrs: Vec::new(),
        part: None,
    };
    let mut a = 0u32;
    let mut b = 0u32;
    let mut cc = 0u32;
    let mut rest = part;
    let mut consumed_tag = false;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('.') {
            let (name, next) = take_ident(r);
            if name.is_empty() {
                return Err(format!("empty class name in \"{part}\""));
            }
            c.classes.push(name.to_string());
            b += 1;
            rest = next;
        } else if let Some(r) = rest.strip_prefix('#') {
            let (name, next) = take_ident(r);
            if name.is_empty() {
                return Err(format!("empty id name in \"{part}\""));
            }
            c.id = Some(name.to_string());
            a += 1;
            rest = next;
        } else if let Some(r) = rest.strip_prefix("::") {
            // ::part 前的选择条件匹配宿主，part 名匹配宿主暴露的部件。
            let (name, next) = take_ident(r);
            if name != "part" {
                return Err(format!(
                    "pseudo-element \"::{name}\" is outside the fence (only ::part(name))"
                ));
            }
            let after = next
                .strip_prefix('(')
                .ok_or("::part requires an argument: ::part(name)")?;
            let close = after
                .find(')')
                .ok_or("::part requires an argument: ::part(name)")?;
            let (pname, pnext) = take_ident(&after[..close]);
            if pname.is_empty() || !pnext.trim_start().is_empty() {
                return Err("::part takes exactly one non-empty name: ::part(name)".to_string());
            }
            c.part = Some(pname.to_string());
            b += 1; // part 名计入属性选择器权重。
            cc += 1; // 伪元素本身计入标签权重。
            rest = &after[close + 1..];
            if !rest.is_empty() {
                return Err(
                    "::part(name) must end the compound — nothing may follow a pseudo-element"
                        .to_string(),
                );
            }
        } else if let Some(r) = rest.strip_prefix(':') {
            let (name, next) = take_ident(r);
            match name {
                "hover" => {
                    c.pseudo_hover = true;
                    rest = next;
                }
                "active" => {
                    c.pseudo_active = true;
                    rest = next;
                }
                "disabled" => {
                    c.pseudo_disabled = true;
                    rest = next;
                }
                "focus" => {
                    c.pseudo_focus = true;
                    rest = next;
                }
                "checked" => {
                    return Err(
                        ":checked requires a native checkable control; use [aria-checked=\"true\"] for Yio role controls"
                            .to_string(),
                    );
                }
                "nth-child" => {
                    let after = next.strip_prefix('(').ok_or_else(|| {
                        "invalid :nth-child(...) argument (An+B | odd | even | N)".to_string()
                    })?;
                    let close = after.find(')').ok_or_else(|| {
                        "invalid :nth-child(...) argument (An+B | odd | even | N)".to_string()
                    })?;
                    let (a, b) = parse_nth_arg(&after[..close]).ok_or_else(|| {
                        "invalid :nth-child(...) argument (An+B | odd | even | N)".to_string()
                    })?;
                    c.pseudo_nth_child = Some(NthChildExpr { a, b });
                    rest = &after[close + 1..];
                }
                "" => {
                    return Err(
                        "pseudo-elements (\"::before\" etc.) are outside the fence".to_string()
                    );
                }
                other => {
                    return Err(format!(
                        "pseudo-class \":{other}\" is outside the fence \
                         (supported: :hover, :active, :focus, :disabled, :nth-child)"
                    ));
                }
            }
            b += 1;
        } else if let Some(r) = rest.strip_prefix('[') {
            let close = r
                .find(']')
                .ok_or_else(|| "attribute selector is missing \"]\"".to_string())?;
            let inner = r[..close].trim();
            let after = &r[close + 1..];
            let (name, op, value) = match inner.find('=') {
                Some(eq_pos) => {
                    let name_part = inner[..eq_pos].trim();
                    if let Some(modifier) = name_part
                        .chars()
                        .last()
                        .filter(|ch| ['~', '^', '$', '*', '|'].contains(ch))
                    {
                        return Err(format!(
                            "attribute operator \"{modifier}=\" is outside the fence \
                             (only [attr] and [attr=\"value\"])"
                        ));
                    }
                    if name_part.is_empty() {
                        return Err(format!("empty attribute name in \"{part}\""));
                    }
                    let val = inner[eq_pos + 1..]
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'');
                    (
                        name_part.to_ascii_lowercase(),
                        AttrOp::Eq,
                        Some(val.to_string()),
                    )
                }
                None => {
                    if inner.is_empty() {
                        return Err(format!("empty attribute name in \"{part}\""));
                    }
                    (inner.to_ascii_lowercase(), AttrOp::Exists, None)
                }
            };
            c.attrs.push(AttrSelector { name, op, value });
            b += 1;
            rest = after;
        } else {
            if consumed_tag {
                return Err(format!(
                    "invalid token \"{rest}\" — a compound is tag + classes/ids/pseudos/attrs"
                ));
            }
            if rest.starts_with('*') {
                return Err("universal selector \"*\" is outside the fence".to_string());
            }
            let (name, next) = take_ident(rest);
            if name.is_empty() {
                return Err(format!("invalid token \"{rest}\""));
            }
            if name.eq_ignore_ascii_case("html") || name.eq_ignore_ascii_case("body") {
                return Err(format!(
                    "<{name}> is a document wrapper; select the root UI element"
                ));
            }
            c.tag = Some(name.to_string());
            cc += 1;
            consumed_tag = true;
            rest = next;
        }
    }
    Ok((c, a, b, cc))
}

fn parse_nth_arg(arg: &str) -> Option<(i32, i32)> {
    let t = arg.trim();
    if t.eq_ignore_ascii_case("odd") {
        return Some((2, 1));
    }
    if t.eq_ignore_ascii_case("even") {
        return Some((2, 0));
    }
    if let Ok(n) = t.parse::<i32>() {
        return Some((0, n));
    }
    let lower = t.to_ascii_lowercase();
    let n_pos = lower.find('n')?;
    let a_part = lower[..n_pos].trim();
    let a: i32 = match a_part {
        "" | "+" => 1,
        "-" => -1,
        digits => digits.parse().ok()?,
    };
    let b_rest = lower[n_pos + 1..].trim();
    let b: i32 = if b_rest.is_empty() {
        0
    } else {
        // An 后的常量项必须带正负号。
        let signed = b_rest
            .strip_prefix('+')
            .or_else(|| b_rest.strip_prefix('-'))
            .filter(|d| !d.trim().is_empty())?;
        let digits = signed.trim();
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let magnitude = digits.parse::<i64>().ok()?;
        let signed = if b_rest.starts_with('-') {
            -magnitude
        } else {
            magnitude
        };
        signed.try_into().ok()?
    };
    Some((a, b))
}

fn take_ident(s: &str) -> (&str, &str) {
    let end = s
        .find(|ch: char| !ch.is_alphanumeric() && ch != '-' && ch != '_')
        .unwrap_or(s.len());
    (&s[..end], &s[end..])
}

pub fn parse_style_block(css: &str) -> (Vec<DynamicRule>, Vec<KeyframesRule>, Vec<Diagnostic>) {
    parse_style_block_named(css, "<style>")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParseMode {
    Pack,
    Runtime,
}

/// 诊断位置使用传入的样式表路径。
pub fn parse_style_block_named(
    css: &str,
    source_file: &str,
) -> (Vec<DynamicRule>, Vec<KeyframesRule>, Vec<Diagnostic>) {
    let mut uses = Vec::new();
    let (rules, frames, mut diagnostics) = parse_block(
        css,
        source_file,
        ParseMode::Pack,
        &mut uses,
        &mut Vec::new(),
    );
    crate::transition_vars::check(
        uses,
        rules.iter().flat_map(|r| &r.declarations),
        &mut diagnostics,
    );
    (rules, frames, diagnostics)
}

pub(crate) fn parse_template_sheet(
    css: &str,
    file: &str,
    uses: &mut crate::transition_vars::VariableUses,
    rule_locations: &mut Vec<Vec<SourceLocation>>,
) -> (Vec<DynamicRule>, Vec<KeyframesRule>, Vec<Diagnostic>) {
    parse_block(css, file, ParseMode::Pack, uses, rule_locations)
}

/// 运行时注入只接受样式规则，失败时返回第一条错误诊断。
pub fn parse_runtime_css(css: &str) -> Result<Vec<DynamicRule>, Diagnostic> {
    let (rules, _keyframes, diags) = parse_block(
        css,
        "<runtime-css>",
        ParseMode::Runtime,
        &mut Vec::new(),
        &mut Vec::new(),
    );
    if let Some(err) = diags
        .iter()
        .find(|d| d.severity == crate::diagnostic::Severity::Error)
    {
        return Err(err.clone());
    }
    Ok(rules)
}

fn parse_block(
    css: &str,
    source_file: &str,
    mode: ParseMode,
    uses: &mut crate::transition_vars::VariableUses,
    rule_locations: &mut Vec<Vec<SourceLocation>>,
) -> (Vec<DynamicRule>, Vec<KeyframesRule>, Vec<Diagnostic>) {
    let stripped = strip_comments(css);
    let line_map = LineMap::new(css);
    let mut rules = Vec::new();
    let mut keyframes = Vec::new();
    let mut diagnostics = Vec::new();
    let mut custom_decl_locs: Vec<(String, String, SourceLocation)> = Vec::new();
    let mut pos = 0;
    while pos < stripped.len() {
        let Some(brace_open_rel) = delimiter_offset(&stripped[pos..], b'{') else {
            if !stripped[pos..].trim().is_empty() {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    "expected a CSS rule with a declaration block",
                    line_map.source_location(pos, source_file.to_owned()),
                ));
            }
            break;
        };
        let brace_open = pos + brace_open_rel;
        let (prelude, _) = remove_hook_markers(&stripped[pos..brace_open]);
        let sel_start = pos + (prelude.len() - prelude.trim_start().len());
        let prelude = prelude.trim();
        let after_open = brace_open + 1;

        if prelude.starts_with('@') {
            let loc = line_map.source_location(sel_start, source_file.to_string());
            if mode == ParseMode::Runtime {
                let at_name = prelude
                    .trim_start_matches('@')
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    format!(
                        "at-rule @{at_name} is rejected by runtime stylesheet injection — \
                         StyleSheet.Add accepts selector rules only (no @keyframes / @media; \
                         declare them in the package CSS instead)"
                    ),
                    loc,
                ));
                if let Some((_, end_pos)) = find_matching_brace(&stripped, after_open) {
                    pos = end_pos;
                } else {
                    break;
                }
                continue;
            }
            let Some((body, end_pos)) = find_matching_brace(&stripped, after_open) else {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    format!("missing }} after {prelude}"),
                    loc,
                ));
                break;
            };
            pos = end_pos;
            let at_body = body;
            let at_kw_str = prelude.trim_start_matches('@').trim_start();
            let (at_name, at_rest) = split_at_keyword(at_kw_str);
            match at_name.as_str() {
                "keyframes" => match parse_keyframes_rule(&at_rest, at_body, &loc, &|offset| {
                    line_map.source_location(after_open + offset, source_file.to_owned())
                }) {
                    Ok(kf) => {
                        validate_keyframes_layout_endpoints(&kf, &loc, &mut diagnostics);
                        keyframes.push(kf);
                    }
                    Err(d) => diagnostics.push(d),
                },
                _ => diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    format!("unsupported at-rule @{at_name} in {source_file}"),
                    loc,
                )),
            }
            continue;
        }

        let Some((body, end_pos)) = find_matching_brace(&stripped, after_open) else {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceBadCssValue,
                "missing } after declarations",
                line_map.source_location(brace_open, source_file.to_owned()),
            ));
            break;
        };
        let (body, _) = remove_hook_markers(body);
        pos = end_pos;

        if prelude.is_empty() {
            continue;
        }
        let loc = line_map.source_location(sel_start, source_file.to_string());
        let mut locations = Vec::new();
        let declarations = parse_declarations(
            &body,
            &|offset| line_map.source_location(after_open + offset, source_file.to_owned()),
            &mut diagnostics,
            uses,
            &mut locations,
        );
        if declarations.is_empty() {
            continue;
        }
        for d in &declarations {
            if d.prop.starts_with("--") {
                custom_decl_locs.push((d.prop.clone(), d.value.clone(), loc.clone()));
            }
        }
        for sel_raw in prelude.split(',') {
            let sel_raw = sel_raw.trim();
            if sel_raw.is_empty() {
                continue;
            }
            match parse_selector_with_reason(sel_raw) {
                Ok(selector) => {
                    rule_locations.push(locations.clone());
                    rules.push(DynamicRule {
                        selector,
                        declarations: declarations.clone(),
                    });
                }
                Err(reason) => diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    format!("unsupported selector \"{sel_raw}\" in <style>: {reason}"),
                    loc.clone(),
                )),
            }
        }
    }
    if mode == ParseMode::Pack
        && custom_decl_locs
            .iter()
            .any(|(p, _, _): &(String, String, SourceLocation)| p.starts_with("--"))
    {
        for msg in crate::var_check::custom_prop_cycle_warnings(
            custom_decl_locs
                .iter()
                .map(|(p, v, _)| (p.as_str(), v.as_str())),
        ) {
            let first_name = msg
                .split("var(")
                .nth(1)
                .and_then(|rest| rest.split(')').next())
                .unwrap_or("");
            let loc = custom_decl_locs
                .iter()
                .find(|(p, _, _)| p == first_name)
                .map(|(_, _, l)| l.clone())
                .unwrap_or_else(|| line_map.source_location(0, source_file.to_string()));
            diagnostics.push(Diagnostic::warning(
                DiagnosticCode::FenceCustomPropCycle,
                msg,
                loc,
            ));
        }
    }
    (rules, keyframes, diagnostics)
}

fn find_matching_brace(s: &str, start: usize) -> Option<(&str, usize)> {
    let end = start + block_end(&s[start..])?;
    Some((&s[start..end], end + 1))
}

fn split_at_keyword(s: &str) -> (String, String) {
    let s = s.trim();
    let end = s.find(|ch: char| ch.is_whitespace()).unwrap_or(s.len());
    (s[..end].to_string(), s[end..].trim().to_string())
}

fn parse_keyframes_rule(
    name: &str,
    body: &str,
    loc: &SourceLocation,
    locate: &dyn Fn(usize) -> SourceLocation,
) -> Result<KeyframesRule, Diagnostic> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Diagnostic::error(
            DiagnosticCode::FenceBadCssValue,
            "@keyframes 缺少 name",
            loc.clone(),
        ));
    }
    let mut stops: Vec<KeyframeStop> = Vec::new();
    let mut pending_hooks: Vec<String> = Vec::new();
    let mut pos = 0;
    while pos < body.len() {
        let Some(brace_open_rel) = delimiter_offset(&body[pos..], b'{') else {
            break;
        };
        let brace_open = pos + brace_open_rel;
        let (stop_sel_clean, leading_hooks) = remove_hook_markers(&body[pos..brace_open]);
        if !leading_hooks.is_empty() {
            if let Some(previous) = stops.last_mut() {
                previous.hook = leading_hooks.last().cloned();
            } else {
                // 首个 stop 之前的标记关联首个 stop。
                pending_hooks.extend(leading_hooks);
            }
        }
        let stop_sel_raw = stop_sel_clean.trim();
        let after_open = brace_open + 1;
        let Some((inner, end_pos)) = find_matching_brace(body, after_open) else {
            break;
        };
        pos = end_pos;
        if stop_sel_raw.is_empty() {
            continue;
        }
        let mut sel_parsed: Vec<KeyframeStopSelector> = Vec::new();
        for raw in stop_sel_raw.split(',') {
            let s = parse_stop_selector(raw.trim(), loc)?;
            sel_parsed.push(s);
        }
        let (inner_clean, inner_hooks) = remove_hook_markers(inner);
        for decl in DeclarationList::new(&inner_clean).iter() {
            let prop = decl.name;
            let reason = if !matches!(
                prop,
                "opacity"
                    | "transform"
                    | "color"
                    | "background-color"
                    | "width"
                    | "height"
                    | "flex-grow"
                    | "box-shadow"
                    | "animation-timing-function"
            ) {
                Some("property is outside the keyframe channels")
            } else if decl.value.is_some_and(crate::var_check::value_has_var) {
                Some("variable endpoints cannot be resolved inside keyframes")
            } else {
                None
            };
            if let Some(reason) = reason {
                return Err(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    format!("@keyframes {name}, {prop}: {reason}"),
                    locate(after_open + decl.offset),
                ));
            }
        }
        let mut stop_diagnostics = Vec::new();
        let decls = parse_declarations(
            &inner_clean,
            &|offset| locate(after_open + offset),
            &mut stop_diagnostics,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        if let Some(error) = stop_diagnostics
            .into_iter()
            .find(|d| d.severity == crate::diagnostic::Severity::Error)
        {
            return Err(error);
        }
        let hook = inner_hooks.last().cloned().or_else(|| pending_hooks.pop());
        for sel in sel_parsed {
            stops.push(KeyframeStop {
                selector: sel,
                declarations: decls.clone(),
                hook: hook.clone(),
            });
        }
    }
    // 最后一个 stop 后的标记仍属于该 stop。
    let (_, trailing_hooks) = remove_hook_markers(&body[pos..]);
    if let (Some(previous), Some(hook)) = (stops.last_mut(), trailing_hooks.last()) {
        previous.hook = Some(hook.clone());
    }
    if stops.is_empty() {
        return Err(Diagnostic::error(
            DiagnosticCode::FenceBadCssValue,
            format!("@keyframes {name} 缺少 stop（from/to/N% 块）"),
            loc.clone(),
        ));
    }
    Ok(KeyframesRule {
        name: name.to_string(),
        stops,
    })
}

fn parse_stop_selector(
    raw: &str,
    loc: &SourceLocation,
) -> Result<KeyframeStopSelector, Diagnostic> {
    match raw {
        "from" => Ok(KeyframeStopSelector::From),
        "to" => Ok(KeyframeStopSelector::To),
        _ => {
            let Some(num_str) = raw.strip_suffix('%') else {
                return Err(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    format!("@keyframes stop \"{}\" 不合法（应为 from / to / N%）", raw),
                    loc.clone(),
                ));
            };
            let pct: u32 = num_str.parse().map_err(|_| {
                Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    format!("@keyframes stop \"{}\" 百分比非数字", raw),
                    loc.clone(),
                )
            })?;
            if pct > 100 {
                return Err(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    format!("@keyframes stop \"{}\" 超过 100%", raw),
                    loc.clone(),
                ));
            }
            Ok(KeyframeStopSelector::Percent(pct as u8))
        }
    }
}

const YIO_HOOK_MARKER_START: char = '\u{1}';
const YIO_HOOK_MARKER_END: char = '\u{2}';

/// 普通注释填为空格，保留行号和字节偏移。动画标记留给关键帧解析器。
fn strip_comments(css: &str) -> std::borrow::Cow<'_, str> {
    let mut clean = without_comments(css);
    if css.contains("@yio-hook") {
        for range in comment_ranges(css) {
            let body = &css[range.start + 2..range.end];
            if let Some(name) = body.strip_suffix("*/").and_then(parse_yio_hook_comment) {
                let first = name.as_ptr() as usize - css.as_ptr() as usize;
                let marker = format!("{YIO_HOOK_MARKER_START}{name}{YIO_HOOK_MARKER_END}");
                clean
                    .to_mut()
                    .replace_range(first - 1..first + name.len() + 1, &marker);
            }
        }
    }
    clean
}

fn parse_yio_hook_comment(comment: &str) -> Option<&str> {
    let comment = comment.trim();
    let rest = comment.strip_prefix("@yio-hook")?;
    if !rest.chars().next().is_some_and(char::is_whitespace) {
        return None;
    }
    let mut tokens = rest.split_whitespace();
    let name = tokens.next()?;
    tokens.next().is_none().then_some(name)
}

fn remove_hook_markers(s: &str) -> (std::borrow::Cow<'_, str>, Vec<String>) {
    if !s.contains(YIO_HOOK_MARKER_START) {
        return (std::borrow::Cow::Borrowed(s), Vec::new());
    }
    let mut clean = String::with_capacity(s.len());
    let mut hooks = Vec::new();
    let mut rest = s;
    loop {
        let Some(start) = rest.find(YIO_HOOK_MARKER_START) else {
            clean.push_str(rest);
            break;
        };
        clean.push_str(&rest[..start]);
        let after_start = start + YIO_HOOK_MARKER_START.len_utf8();
        let Some(end_rel) = rest[after_start..].find(YIO_HOOK_MARKER_END) else {
            clean.push_str(&rest[start..]);
            break;
        };
        let name = &rest[after_start..after_start + end_rel];
        if !name.is_empty() && !name.chars().any(char::is_whitespace) {
            hooks.push(name.to_string());
        }
        let end = after_start + end_rel + YIO_HOOK_MARKER_END.len_utf8();
        clean.extend(std::iter::repeat_n(' ', end - start));
        rest = &rest[end..];
    }
    (std::borrow::Cow::Owned(clean), hooks)
}

fn parse_declarations(
    body: &str,
    locate: &dyn Fn(usize) -> SourceLocation,
    diagnostics: &mut Vec<Diagnostic>,
    uses: &mut crate::transition_vars::VariableUses,
    locations: &mut Vec<SourceLocation>,
) -> Vec<Declaration> {
    let mut decls = Vec::new();
    for decl in DeclarationList::new(body).iter() {
        let raw_decl = decl.raw;
        let loc = locate(decl.offset);
        let Some(value) = decl.value else {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceBadCssValue,
                format!("expected property: value, found {raw_decl}"),
                loc,
            ));
            continue;
        };
        let prop = decl.name;
        if let Some(message) = crate::value_check::priority_error(value) {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceBadCssValue,
                message,
                loc,
            ));
            continue;
        }
        if prop.is_empty() || value.is_empty() {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceBadCssValue,
                format!("incomplete CSS declaration {raw_decl}"),
                loc,
            ));
            continue;
        }
        if crate::var_check::is_custom_prop(prop) {
            if let Some(msg) = crate::var_check::var_shape_error(value) {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    msg,
                    loc.clone(),
                ));
            } else {
                locations.push(loc);
                decls.push(Declaration {
                    prop: prop.to_string(),
                    value: value.to_string(),
                });
            }
            continue;
        }
        if find_css_prop(prop).is_none() && find_shorthand(prop).is_none() {
            let hint = unsupported_hint(prop)
                .unwrap_or("not supported by fence — remove or replace with a supported property.");
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceUnknownCssProp,
                format!("CSS property \"{}\": {}", prop, hint),
                loc.clone(),
            ));
            continue;
        }
        // var() 的最终值取决于运行时作用域，此处只校验结构。
        if crate::var_check::value_has_var(value) {
            if let Some(msg) = crate::var_check::var_shape_error(value) {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::FenceBadCssValue,
                    msg,
                    loc.clone(),
                ));
            } else {
                if prop == "transition" {
                    uses.push((value.to_owned(), loc.clone()));
                }
                locations.push(loc);
                decls.push(Declaration {
                    prop: prop.to_string(),
                    value: value.to_string(),
                });
            }
            continue;
        }
        if let Some(msg) = crate::value_check::value_error(prop, value) {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceBadCssValue,
                msg,
                loc.clone(),
            ));
            continue;
        }
        if let Some(msg) = crate::value_check::keyword_error(prop, value) {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceBadCssValue,
                msg,
                loc.clone(),
            ));
            continue;
        }
        if let Some(note) = (prop == "display")
            .then(|| crate::value_check::display_inline_warning(value))
            .flatten()
        {
            diagnostics.push(Diagnostic::warning(
                DiagnosticCode::FenceDisplayInline,
                format!("CSS property \"display\": {note}"),
                loc.clone(),
            ));
        }
        if prop == "transition" {
            if let Some((code, message)) = crate::value_check::transition_error(value) {
                diagnostics.push(Diagnostic::error(code, message, loc.clone()));
                continue;
            }
        }
        if (prop == "background-image" || prop == "background")
            && value.contains("-gradient(")
            && yio_core::style::mapping::parse_gradient(value).is_none()
        {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceBadCssValue,
                format!(
                    "value \"{}\" is not valid for CSS property \"{}\" (gradient subset: \
                     `linear-gradient` / `radial-gradient` only, up to 8 stops — the \
                     background section of fence.md lists the accepted forms)",
                    value, prop
                ),
                loc.clone(),
            ));
            continue;
        }
        if matches!(prop, "z-index" | "order") && value.parse::<i32>().is_err() {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceBadCssValue,
                format!(
                    "value \"{}\" is not valid for CSS property \"{}\" (integer required)",
                    value, prop
                ),
                loc.clone(),
            ));
            continue;
        }
        if !yio_core::style::mapping::apply_decl(&mut Default::default(), prop, value) {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceBadCssValue,
                format!("value \"{value}\" is not valid for CSS property \"{prop}\""),
                loc,
            ));
            continue;
        }
        locations.push(loc);
        decls.push(Declaration {
            prop: prop.to_string(),
            value: value.to_string(),
        });
    }
    decls
}

/// 宽高关键帧必须使用可插值的同类单位。
fn validate_keyframes_layout_endpoints(
    kf: &KeyframesRule,
    loc: &crate::diagnostic::SourceLocation,
    diagnostics: &mut Vec<Diagnostic>,
) {
    use crate::layout_transition_check::endpoint_domain_of;
    use crate::layout_transition_check::EndpointDomain;
    for prop in ["width", "height"] {
        let mut seen: Vec<(usize, String, EndpointDomain)> = Vec::new();
        for (i, stop) in kf.stops.iter().enumerate() {
            for d in &stop.declarations {
                if d.prop == prop {
                    seen.push((i, d.value.clone(), endpoint_domain_of(&d.value)));
                }
            }
        }
        if seen.is_empty() {
            continue;
        }
        let mut domains: Vec<EndpointDomain> = seen.iter().map(|(_, _, d)| *d).collect();
        domains.sort_by_key(|d| d.label());
        domains.dedup();
        let values = seen
            .iter()
            .map(|(i, v, d)| format!("stop#{i} `{v}` ({})", d.label()))
            .collect::<Vec<_>>()
            .join(", ");
        if domains.len() > 1 {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceLayoutTransitionEndpoint,
                format!(
                    "@keyframes {name}: {prop} endpoints mix domains — layout animation \
                     endpoints must stay in ONE domain (px↔px, %↔%, vw↔vw). Endpoints: \
                     {values}. Mixed-domain endpoints jump instantly instead of animating, \
                     so the fence rejects them.",
                    name = kf.name
                ),
                loc.clone(),
            ));
        } else if matches!(domains[0], EndpointDomain::Auto | EndpointDomain::Other) {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::FenceLayoutTransitionEndpoint,
                format!(
                    "@keyframes {name}: {prop} endpoint {} is not animatable — use explicit \
                     px / % / vw / vh / vmin / vmax values. `auto` and non-length values \
                     jump instantly instead of animating (browsers animate them), so the \
                     fence rejects them. Endpoints: {values}.",
                    domains[0].label(),
                    name = kf.name
                ),
                loc.clone(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(raw: &str) -> ParsedSelector {
        parse_selector(raw).unwrap_or_else(|| panic!("parse_selector({raw:?}) 返回 None"))
    }

    #[test]
    fn part_selector_parses_with_host_fields_and_specificity() {
        let s = parse_selector(".card::part(title)").unwrap();
        assert_eq!(s.compound.len(), 1);
        assert_eq!(s.compound[0].classes, vec!["card".to_string()]);
        assert_eq!(s.compound[0].part.as_deref(), Some("title"));
        assert_eq!(s.specificity, Specificity(0, 2, 1));

        let s2 = parse_selector(".list .card::part(t)").unwrap();
        assert_eq!(s2.compound.len(), 2);
        assert_eq!(s2.compound[1].part.as_deref(), Some("t"));
        assert!(s2.compound[0].part.is_none());

        let s3 = parse_selector("::part(title)").unwrap();
        assert_eq!(s3.compound[0].part.as_deref(), Some("title"));

        let s4 = parse_selector(".card:hover::part(title)").unwrap();
        assert!(s4.compound[0].pseudo_hover);
        assert_eq!(s4.compound[0].part.as_deref(), Some("title"));
    }

    #[test]
    fn part_selector_rejects_malformed_forms() {
        assert!(
            parse_selector(".a::part(x).b").is_none(),
            "伪元素后不可再缀"
        );
        assert!(
            parse_selector(".a::part(x) .b").is_none(),
            "part 必须是最后一个 compound"
        );
        assert!(parse_selector("::part()").is_none(), "空 name");
        assert!(parse_selector("::part(a b)").is_none(), "多参数");
        assert!(parse_selector(".a::part").is_none(), "无括号");
        assert!(parse_selector("::before").is_none(), "其他伪元素仍越界");
        assert!(parse_selector(".a::after").is_none());
        assert!(parse_selector(".a::partX(x)").is_none(), "非 part 伪元素");
    }

    #[test]
    fn selector_errors_name_the_culprit() {
        let cases: &[(&str, &str)] = &[
            (".btn:hover:not(.x)", "pseudo-class \":not\""),
            (".btn::before", "only ::part(name)"),
            ("*:hover", "universal selector \"*\""),
            (".a + .b", "combinator \"+\""),
            ("[data-x^=\"y\"]", "attribute operator \"^=\""),
            (".a:nth-child(bad)", ":nth-child"),
        ];
        for (raw, expected) in cases {
            let err = match parse_selector_with_reason(raw) {
                Err(e) => e,
                Ok(_) => panic!("{raw:?} 应失败"),
            };
            assert!(
                err.contains(expected),
                "{raw:?} 报错应点名 {expected:?}，实得 {err:?}"
            );
        }
    }

    #[test]
    fn unterminated_at_rules_block_the_package_at_the_authored_rule() {
        for css in [
            "@media screen { .a { color:#fff }",
            "@keyframes fade { to { opacity:0 }",
        ] {
            let html = format!("<style>\n{css}</style><div></div>");
            let page = crate::parse_template(&html, "screen.html");
            assert!(page.diagnostics.iter().any(|diagnostic| diagnostic.code
                == DiagnosticCode::FenceBadCssValue
                && diagnostic.message.contains("missing }")
                && diagnostic.location.line == 2));
            let page = crate::parse_template_with_css(
                r#"<link rel="stylesheet" href="theme.css"><div></div>"#,
                "ui/screen.html",
                &|_| Some(format!(".ok {{ opacity:1 }}\n{css}")),
            );
            assert!(page.diagnostics.iter().any(|diagnostic| diagnostic.code
                == DiagnosticCode::FenceBadCssValue
                && diagnostic.location.file == "ui/theme.css"
                && diagnostic.location.line == 2));
        }
    }

    #[test]
    fn hover_alone_parses() {
        let s = spec(".btn:hover");
        assert!(s.compound[0].pseudo_hover);
    }

    #[test]
    fn negative_nth_coefficient_selects_a_prefix() {
        let expr = spec(".child:nth-child(-n+2)").compound[0]
            .pseudo_nth_child
            .unwrap();
        assert!(expr.matches(1) && expr.matches(2) && !expr.matches(3));
        assert!(parse_selector(":nth-child(n+-2)").is_none());
    }

    #[test]
    fn class_selector() {
        let s = spec(".foo");
        assert_eq!(s.compound.len(), 1);
        assert_eq!(s.compound[0].classes, vec!["foo".to_string()]);
        assert_eq!(s.specificity.0, 0);
        assert_eq!(s.specificity.1, 1);
        assert_eq!(s.specificity.2, 0);
    }

    #[test]
    fn tag_selector() {
        let s = spec("div");
        assert_eq!(s.compound[0].tag.as_deref(), Some("div"));
        assert_eq!(
            s.specificity,
            yio_core::style::dynamic::Specificity(0, 0, 1)
        );
    }

    #[test]
    fn id_selector() {
        let s = spec("#bar");
        assert_eq!(s.compound[0].id.as_deref(), Some("bar"));
        assert_eq!(s.specificity.1, 0);
        assert_eq!(s.specificity.0, 1);
    }

    #[test]
    fn compound_class_tag_id() {
        let s = spec("div.foo#bar");
        assert_eq!(s.compound[0].tag.as_deref(), Some("div"));
        assert_eq!(s.compound[0].classes, vec!["foo".to_string()]);
        assert_eq!(s.compound[0].id.as_deref(), Some("bar"));
        assert_eq!(
            s.specificity,
            yio_core::style::dynamic::Specificity(1, 1, 1)
        );
    }

    #[test]
    fn descendant_combinator() {
        let s = spec(".a .b");
        assert_eq!(s.compound.len(), 2);
        assert_eq!(s.compound[1].combinator, Combinator::Descendant);
        assert_eq!(s.specificity.1, 2);
    }

    #[test]
    fn pseudo_class_sets_flag_and_specificity() {
        let s = spec(".btn:hover");
        assert!(s.compound[0].pseudo_hover);
        assert_eq!(s.specificity.1, 2);
    }

    #[test]
    fn out_of_subset_returns_none() {
        assert!(parse_selector(r#"[type="text"]"#).is_some());
        assert!(parse_selector(".a, .b").is_none());
        assert!(parse_selector(".a + .b").is_none());
        assert!(parse_selector(":nth-of-type(2)").is_none());
        assert!(parse_selector("[a^=b]").is_none());
        assert!(parse_selector("[a~=b]").is_none());
        assert!(parse_selector("[=x]").is_none());
        assert!(parse_selector("[]").is_none());
        assert!(parse_selector("[a=b").is_none());
    }

    #[test]
    fn child_combinator() {
        let s = spec(".a > .b");
        assert_eq!(s.compound.len(), 2);
        assert_eq!(s.compound[0].classes, vec!["a".to_string()]);
        assert_eq!(s.compound[1].combinator, Combinator::Child);
        assert_eq!(s.compound[1].classes, vec!["b".to_string()]);
        assert_eq!(s.specificity.1, 2);
    }

    #[test]
    fn child_combinator_whitespace_variants() {
        for raw in [".a>.b", ".a >.b", ".a> .b", ".a  >  .b"] {
            let s = parse_selector(raw).unwrap_or_else(|| panic!("{raw} should parse"));
            assert_eq!(s.compound.len(), 2, "{raw}");
            assert_eq!(s.compound[1].combinator, Combinator::Child, "{raw}");
        }
    }

    #[test]
    fn child_combinator_chain() {
        let s = spec(".a > .b .c");
        assert_eq!(s.compound.len(), 3);
        assert_eq!(s.compound[1].combinator, Combinator::Child);
        assert_eq!(s.compound[2].combinator, Combinator::Descendant);
    }

    #[test]
    fn child_combinator_malformed_rejected() {
        assert!(parse_selector("> .a").is_none());
        assert!(parse_selector(".a >").is_none());
        assert!(parse_selector(".a > > .b").is_none());
    }

    #[test]
    fn child_combinator_does_not_leak_inside_parens() {
        let s = spec(".a:nth-child(2n+1)");
        assert!(s.compound[0].pseudo_nth_child.is_some());
    }

    #[test]
    fn child_combinator_specificity_unchanged() {
        assert_eq!(spec(".a > .b").specificity, spec(".a .b").specificity);
    }

    #[test]
    fn parse_attr_selector_eq() {
        let s = parse_selector(r#"input[type="text"]"#).unwrap();
        assert_eq!(s.compound[0].tag.as_deref(), Some("input"));
        assert_eq!(s.compound[0].attrs.len(), 1);
        let a = &s.compound[0].attrs[0];
        assert_eq!(a.name, "type");
        assert_eq!(a.op, AttrOp::Eq);
        assert_eq!(a.value.as_deref(), Some("text"));
        assert_eq!(s.specificity, Specificity(0, 1, 1));
    }

    #[test]
    fn parse_attr_selector_unquoted_and_exists() {
        assert_eq!(
            parse_selector(r#"input[type=password]"#).unwrap().compound[0].attrs[0]
                .value
                .as_deref(),
            Some("password")
        );
        let s = parse_selector(r#"[disabled]"#).unwrap();
        assert_eq!(s.compound[0].attrs[0].op, AttrOp::Exists);
        assert!(s.compound[0].attrs[0].value.is_none());
    }

    use yio_core::style::dynamic::Declaration;

    #[test]
    fn parse_style_block_basic() {
        let css = ".foo { color: #ff0000; font-size: 24px }\ndiv.bar { width: 100px }";
        let (rules, _kf, diags) = parse_style_block(css);
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].selector.raw, ".foo");
        assert_eq!(rules[0].declarations.len(), 2);
        assert_eq!(
            rules[0].declarations[0],
            Declaration {
                prop: "color".into(),
                value: "#ff0000".into()
            }
        );
        assert_eq!(rules[0].declarations[1].prop, "font-size");
        assert_eq!(rules[1].selector.raw, "div.bar");
        assert_eq!(rules[1].declarations[0].prop, "width");
    }

    #[test]
    fn declaration_errors_point_to_each_original_occurrence() {
        let css = ".a { --note: '字/* text */; }'; width: 12px;\n /* 注 */ width: ;\n malformed; unlisted: yes }";
        let (rules, _, diags) = parse_style_block_named(css, "theme.css");
        assert_eq!(rules[0].declarations[0].value, "'字/* text */; }'");
        assert_eq!(diags.len(), 3, "{diags:?}");
        let expected = [
            (
                DiagnosticCode::FenceBadCssValue,
                css.rfind("width").unwrap(),
            ),
            (
                DiagnosticCode::FenceBadCssValue,
                css.find("malformed").unwrap(),
            ),
            (
                DiagnosticCode::FenceUnknownCssProp,
                css.find("unlisted").unwrap(),
            ),
        ];
        for (diag, (code, offset)) in diags.iter().zip(expected) {
            assert_eq!(diag.code, code);
            assert_eq!(diag.location.offset, offset);
            assert_eq!(
                (diag.location.line, diag.location.column),
                LineMap::new(css).locate(offset)
            );
        }
        let keyframes = "@keyframes glow {\n to { opacity:1; opacity: }\n}";
        let (_, _, errors) = parse_style_block_named(keyframes, "theme.css");
        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].location.offset,
            keyframes.rfind("opacity").unwrap()
        );
        let injected =
            parse_runtime_css(".a { background-image:url('icons/a;b.png'); opacity:0.4 }").unwrap();
        assert_eq!(injected[0].declarations[0].value, "url('icons/a;b.png')");
    }

    #[test]
    fn parse_style_block_skips_unparseable_selector() {
        let (rules, _kf, diags) =
            parse_style_block(".a + .b { color: #ff0000 }\n.ok { color: #0000ff }");
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].selector.raw, ".ok");
        assert!(
            diags.iter().any(|d| d.message.contains(".a + .b")),
            "越界选择器应报错: {diags:?}"
        );
    }

    #[test]
    fn parse_comma_selector_list_expands_to_shared_declarations() {
        let (rules, _, diags) = parse_style_block("input, select, textarea { color: #ff0000 }");
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(rules.len(), 3, "逗号 list 展开为 3 条规则");
        assert_eq!(rules[0].declarations, rules[1].declarations);
        assert_eq!(rules[1].declarations, rules[2].declarations);
    }

    #[test]
    fn parse_style_block_ignores_comments() {
        let (rules, _kf, _diags) = parse_style_block("/* c */ .x { color: #ff0000 } /* tail */");
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].selector.raw, ".x");
    }

    #[test]
    fn parse_style_block_preserves_cjk_and_strips_comment() {
        let (rules, _kf, diags) = parse_style_block("/* 注释 */ .x { font-family: \"微软雅黑\" }");
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].selector.raw, ".x");
        assert_eq!(rules[0].declarations.len(), 1);
        assert_eq!(rules[0].declarations[0].prop, "font-family");
        assert_eq!(rules[0].declarations[0].value, "\"微软雅黑\"");
    }

    #[test]
    fn parse_style_block_keyframes_from_to() {
        let css = "@keyframes charge { from{opacity:.7} to{opacity:1} }";
        let (_rules, keyframes, diags) = parse_style_block(css);
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(keyframes.len(), 1, "应解析出 1 个 @keyframes");
        let kf = &keyframes[0];
        assert_eq!(kf.name, "charge");
        assert_eq!(kf.stops.len(), 2, "from + to → 2 stops");
        assert_eq!(kf.stops[0].selector, KeyframeStopSelector::From);
        assert_eq!(kf.stops[1].selector, KeyframeStopSelector::To);
        assert_eq!(kf.stops[0].declarations.len(), 1);
        assert_eq!(kf.stops[0].declarations[0].prop, "opacity");
    }

    #[test]
    fn parse_style_block_keyframes_multi_percent_stops() {
        let css = "@keyframes fade { 0%{opacity:0} 50%{opacity:.5} 100%{opacity:1} }";
        let (_rules, keyframes, diags) = parse_style_block(css);
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(keyframes.len(), 1);
        let kf = &keyframes[0];
        assert_eq!(kf.name, "fade");
        assert_eq!(kf.stops.len(), 3);
        assert_eq!(kf.stops[0].selector, KeyframeStopSelector::Percent(0));
        assert_eq!(kf.stops[1].selector, KeyframeStopSelector::Percent(50));
        assert_eq!(kf.stops[2].selector, KeyframeStopSelector::Percent(100));
    }

    #[test]
    fn parse_style_block_keyframes_comma_stop_selector_expands() {
        let css = "@keyframes breathe { 0%,100%{opacity:1} 50%{opacity:.4} }";
        let (_rules, keyframes, diags) = parse_style_block(css);
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(keyframes.len(), 1);
        let kf = &keyframes[0];
        assert_eq!(kf.name, "breathe");
        assert_eq!(kf.stops.len(), 3, "0%,100% 展开为 2 + 1 = 3 stops");
        assert_eq!(kf.stops[0].selector, KeyframeStopSelector::Percent(0));
        assert_eq!(kf.stops[1].selector, KeyframeStopSelector::Percent(100));
        assert_eq!(kf.stops[2].selector, KeyframeStopSelector::Percent(50));
        assert_eq!(kf.stops[0].declarations, kf.stops[1].declarations);
    }

    #[test]
    fn parse_style_block_keyframes_with_other_rules_interleaved() {
        let css =
            "@keyframes fadeIn { from{opacity:0} to{opacity:1} }\n.nav-card { color:#ff0000 }";
        let (rules, keyframes, diags) = parse_style_block(css);
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(keyframes.len(), 1, "@keyframes 解析");
        assert_eq!(keyframes[0].name, "fadeIn");
        assert_eq!(rules.len(), 1, "普通 selector 规则照常解析");
        assert_eq!(rules[0].selector.raw, ".nav-card");
    }

    #[test]
    fn hook_comment_outside_keyframes_is_inert_in_declarations() {
        let (rules, keyframes, diags) =
            parse_style_block(".card { /* @yio-hook x */ color:#ff0000 }");
        assert!(keyframes.is_empty());
        assert!(
            diags.is_empty(),
            "normal-rule hook comment must not create diagnostics: {diags:?}"
        );
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].selector.raw, ".card");
        assert_eq!(rules[0].declarations.len(), 1);
        assert_eq!(rules[0].declarations[0].prop, "color");
        assert_eq!(rules[0].declarations[0].value, "#ff0000");
    }

    #[test]
    fn hook_comment_before_normal_rule_is_inert_in_selector() {
        let (rules, keyframes, diags) =
            parse_style_block("/* @yio-hook x */\n.card{color:#ff0000}");
        assert!(keyframes.is_empty());
        assert!(
            diags.is_empty(),
            "leading normal-rule hook comment must not create diagnostics: {diags:?}"
        );
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].selector.raw, ".card");
        assert_eq!(rules[0].declarations[0].prop, "color");
    }

    #[test]
    fn parse_style_block_keyframes_hook_after_stop_attaches_to_previous_stop() {
        let css = "@keyframes slideIn{from{opacity:0}/* @yio-hook start */ to{opacity:1}}";
        let (_rules, keyframes, diags) = parse_style_block(css);
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(keyframes.len(), 1);
        assert_eq!(keyframes[0].stops[0].hook.as_deref(), Some("start"));
        assert_eq!(keyframes[0].stops[1].hook, None);
    }

    #[test]
    fn parse_style_block_keyframes_hook_inside_stop_attaches_to_current_stop() {
        let css = "@keyframes slideIn{from{/* @yio-hook start */ opacity:0}to{opacity:1}}";
        let (_rules, keyframes, diags) = parse_style_block(css);
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(keyframes[0].stops[0].hook.as_deref(), Some("start"));
        assert_eq!(keyframes[0].stops[0].declarations[0].prop, "opacity");
    }

    #[test]
    fn parse_style_block_ignores_non_hook_comments() {
        let css = "@keyframes slideIn{from{opacity:0}/* ordinary */to{opacity:1}}";
        let (_rules, keyframes, diags) = parse_style_block(css);
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(keyframes[0].stops[0].hook, None);
        assert_eq!(keyframes[0].stops[1].hook, None);
    }

    #[test]
    fn parse_style_block_keyframes_single_to_stop() {
        let css = "@keyframes fade { to { opacity:0.5; } }";
        let (_rules, keyframes, diags) = parse_style_block(css);
        assert!(diags.is_empty(), "diags: {diags:?}");
        assert_eq!(keyframes.len(), 1);
        assert_eq!(keyframes[0].stops.len(), 1);
        assert_eq!(keyframes[0].stops[0].selector, KeyframeStopSelector::To);
    }

    #[test]
    fn parse_style_block_unknown_at_rule_errors() {
        let (_rules, _kf, diags) = parse_style_block("@media screen { .x { color:#ff0000 } }");
        assert!(
            diags.iter().any(|d| d.message.contains("@media")),
            "未知 at-rule 应报错: {diags:?}"
        );
    }

    #[test]
    fn parse_style_block_keyframes_missing_name_errors() {
        let (_rules, _kf, diags) = parse_style_block("@keyframes { from{opacity:0} }");
        assert!(!diags.is_empty(), "无名 @keyframes 应报错");
    }

    #[test]
    fn parse_style_block_keyframes_over_100_pct_errors() {
        let (_rules, _kf, diags) = parse_style_block("@keyframes x { 150%{opacity:0} }");
        assert!(!diags.is_empty(), "百分比 > 100 应报错");
    }

    #[test]
    fn parse_custom_prop_declarations_in_rules() {
        let (rules, _kf, diags) =
            parse_style_block(".theme { --accent: #ff0000; color: var(--accent) }");
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].declarations.len(), 2);
        assert_eq!(rules[0].declarations[0].prop, "--accent");
        assert_eq!(rules[0].declarations[1].value, "var(--accent)");
    }

    #[test]
    fn parse_var_bad_shape_errors() {
        let (_r, _k, diags) = parse_style_block(".x { color: var(accent) }");
        assert!(
            diags.iter().any(|d| d.message.contains("custom property")),
            "{diags:?}"
        );
        let (_r, _k, diags) = parse_style_block(".x { color: var(--a }");
        assert!(
            diags.iter().any(|d| d.message.contains("unbalanced")),
            "{diags:?}"
        );
    }

    #[test]
    fn parse_custom_prop_block_cycle_warns() {
        let (rules, _kf, diags) = parse_style_block("div { --a: var(--b) } div { --b: var(--a) }");
        assert_eq!(rules.len(), 2, "环是 warning 不拦规则");
        assert!(
            diags
                .iter()
                .any(|d| d.severity == crate::diagnostic::Severity::Warning
                    && d.code == DiagnosticCode::FenceCustomPropCycle),
            "{diags:?}"
        );
    }

    #[test]
    fn runtime_css_parse_ok_and_at_rules_rejected() {
        let rules = parse_runtime_css(
            ".rt { --accent: #ff0000 } .rt .target { color: var(--accent, #888) }",
        )
        .expect("合法注入应 Ok");
        assert_eq!(rules.len(), 2);
        for bad in [
            "@keyframes fade { from{opacity:0} to{opacity:1} }",
            "@media screen { .x { color:#fff } }",
        ] {
            let err = parse_runtime_css(bad).expect_err("at-rule 应被注入通道拒绝");
            assert!(
                err.message.contains("runtime stylesheet"),
                "{}",
                err.message
            );
            assert!(err.location.line >= 1, "行列信息在场");
        }
    }

    #[test]
    fn runtime_css_parse_bad_selector_and_prop_error_with_location() {
        let err = parse_runtime_css(".a + .b { color: #fff }").expect_err("越界选择器");
        assert!(err.message.contains(".a + .b"));
        let err = parse_runtime_css(".a { colr: #fff }").expect_err("未知 prop");
        assert!(err.message.contains("colr"));
    }

    #[test]
    fn checked_selector_never_becomes_an_unconditional_rule() {
        let css = "[role=switch]:checked { color: #ff0000 }";
        let (rules, _, diagnostics) = parse_style_block(css);
        assert!(rules.is_empty());
        assert!(diagnostics
            .iter()
            .any(|d| d.message.contains("aria-checked")
                && d.severity == crate::diagnostic::Severity::Error));
        assert!(parse_runtime_css(css).is_err());
        assert!(parse_runtime_css("[aria-checked=true] { color: #ff0000 }").is_ok());
    }

    #[test]
    fn runtime_css_empty_rules_ok() {
        assert!(parse_runtime_css("").unwrap().is_empty());
        assert!(parse_runtime_css("/* note */").unwrap().is_empty());
    }
}
