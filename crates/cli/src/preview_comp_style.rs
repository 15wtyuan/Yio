//! 为浏览器预览重写组件选择器，使其同时匹配模板根和后代。

/// 组件文件的位置决定样式表中相对资源的 URL。
pub(crate) fn rewrite_component_css(name: &str, css: &str, comp_rel: &str) -> String {
    let base_dir = parent_dir(comp_rel);
    let mut out = String::new();
    for seg in scan_segments(css) {
        match seg {
            Segment::Block { prelude, block } => {
                let prelude = prelude.trim();
                if let Some(at) = at_keyword(prelude) {
                    if at == "@keyframes" || at == "@-webkit-keyframes" {
                        out.push_str(prelude);
                        out.push_str(" {");
                        out.push_str(&block);
                        out.push_str("}\n");
                    } else {
                        out.push_str(&format!(
                            "/* preview: at-rule `{at}` dropped — the fence only supports \
                             @keyframes; `yio build` errors on it */\n"
                        ));
                    }
                    continue;
                }
                rewrite_rule(name, prelude, &block, &base_dir, &mut out);
            }
            Segment::Statement { prelude } => {
                out.push_str(&format!(
                    "/* preview: blockless at-rule `{}` dropped */\n",
                    prelude.trim()
                ));
            }
        }
    }
    out
}

enum Segment {
    Block { prelude: String, block: String },
    Statement { prelude: String },
}

/// 只在顶层识别块边界，字符串和括号内的符号属于选择器本身。
fn scan_segments(css: &str) -> Vec<Segment> {
    let chars: Vec<char> = css.chars().collect();
    let mut segs = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let mut prelude = String::new();
        let mut depth = 0i32;
        let mut terminated = None;
        while i < chars.len() {
            let c = chars[i];
            match c {
                '/' if i + 1 < chars.len() && chars[i + 1] == '*' => {
                    i = skip_comment(&chars, i);
                }
                '"' | '\'' => {
                    let end = skip_string(&chars, i);
                    prelude.extend(&chars[i..end]);
                    i = end;
                }
                '(' => {
                    depth += 1;
                    prelude.push(c);
                    i += 1;
                }
                ')' => {
                    depth -= 1;
                    prelude.push(c);
                    i += 1;
                }
                '{' if depth <= 0 => {
                    terminated = Some('{');
                    i += 1;
                    break;
                }
                ';' if depth <= 0 => {
                    terminated = Some(';');
                    i += 1;
                    break;
                }
                _ => {
                    prelude.push(c);
                    i += 1;
                }
            }
        }
        match terminated {
            Some('{') => {
                let mut block = String::new();
                let mut bdepth = 1i32;
                while i < chars.len() {
                    let c = chars[i];
                    match c {
                        '/' if i + 1 < chars.len() && chars[i + 1] == '*' => {
                            let end = skip_comment(&chars, i);
                            block.extend(&chars[i..end]);
                            i = end;
                        }
                        '"' | '\'' => {
                            let end = skip_string(&chars, i);
                            block.extend(&chars[i..end]);
                            i = end;
                        }
                        '{' => {
                            bdepth += 1;
                            block.push(c);
                            i += 1;
                        }
                        '}' => {
                            bdepth -= 1;
                            if bdepth == 0 {
                                i += 1;
                                break;
                            }
                            block.push(c);
                            i += 1;
                        }
                        _ => {
                            block.push(c);
                            i += 1;
                        }
                    }
                }
                segs.push(Segment::Block { prelude, block });
            }
            Some(';') | None | Some(_) => {
                if !prelude.trim().is_empty() {
                    segs.push(Segment::Statement { prelude });
                }
            }
        }
    }
    segs
}

fn skip_comment(chars: &[char], i: usize) -> usize {
    let mut j = i + 2;
    while j + 1 < chars.len() && !(chars[j] == '*' && chars[j + 1] == '/') {
        j += 1;
    }
    (j + 2).min(chars.len())
}

fn skip_string(chars: &[char], i: usize) -> usize {
    let q = chars[i];
    let mut j = i + 1;
    while j < chars.len() {
        if chars[j] == '\\' {
            j += 2;
            continue;
        }
        if chars[j] == q {
            return j + 1;
        }
        j += 1;
    }
    chars.len()
}

fn at_keyword(prelude: &str) -> Option<String> {
    let rest = prelude.trim_start();
    let rest = rest.strip_prefix('@')?;
    let word: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if word.is_empty() {
        None
    } else {
        Some(format!("@{}", word.to_ascii_lowercase()))
    }
}

fn rewrite_rule(name: &str, prelude: &str, block: &str, base_dir: &str, out: &mut String) {
    let attr = format!("[data-yio-comp=\"{name}\"]");
    let mut branches: Vec<String> = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    for part in split_commas(prelude) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let stripped = strip_host_led(name, part);
        if stripped.is_empty() {
            // 宿主自身不受组件内部样式影响。
            branches.push(attr.clone());
            continue;
        }
        // 去掉宿主标签后，开头的子组合子仍以模板根为父级。
        if stripped.starts_with('>') {
            if yio_fence::css_rules::parse_selector(part).is_none() {
                dropped.push(part.to_string());
                continue;
            }
            branches.push(format!("{attr} {stripped}"));
            continue;
        }
        if yio_fence::css_rules::parse_selector(stripped).is_none() {
            dropped.push(part.to_string());
            continue;
        }
        branches.push(format!("{attr} {stripped}"));
        let compounds = split_compounds(stripped);
        let mut root = insert_attr_in_compound(&attr, compounds[0]);
        for c in &compounds[1..] {
            root.push(' ');
            root.push_str(c);
        }
        branches.push(root);
    }
    for d in &dropped {
        out.push_str(&format!(
            "/* preview: selector `{d}` dropped — outside the fence; `yio build` errors on it */\n"
        ));
    }
    if branches.is_empty() {
        return;
    }
    out.push_str(&branches.join(", "));
    out.push_str(" {");
    out.push_str(&absolutize_urls(block, base_dir));
    out.push_str("}\n");
}

/// 模板根带有宿主的类，移除宿主标签后仍须保留其类条件。
fn strip_host_led<'a>(name: &str, part: &'a str) -> &'a str {
    if let Some(rest) = part.strip_prefix(name) {
        match rest.chars().next() {
            None | Some('.') | Some('#') | Some('[') | Some(':') => return rest.trim_start(),
            Some(c) if c.is_whitespace() => return rest.trim_start(),
            _ => {}
        }
    }
    part
}

fn split_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '"' | '\'' => {
                i = skip_string(&chars, i);
            }
            '(' => {
                depth += 1;
                i += 1;
            }
            ')' => {
                depth -= 1;
                i += 1;
            }
            ',' if depth <= 0 => {
                parts.push(&s[start..i]);
                i += 1;
                start = i;
            }
            _ => i += 1,
        }
    }
    parts.push(&s[start..]);
    parts
}

fn split_compounds(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        match chars[i] {
            '(' => {
                depth += 1;
                i += 1;
            }
            ')' => {
                depth -= 1;
                i += 1;
            }
            c if c.is_whitespace() && depth <= 0 => {
                if i > start {
                    parts.push(&s[start..i]);
                }
                i += 1;
                start = i;
            }
            _ => i += 1,
        }
    }
    if start < s.len() {
        parts.push(&s[start..]);
    }
    parts
}

/// 类型选择器必须位于复合选择器开头，作用域属性插在它之后。
fn insert_attr_in_compound(attr: &str, compound: &str) -> String {
    let mut tag_end = 0usize;
    for (i, c) in compound.char_indices() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            tag_end = i + c.len_utf8();
        } else {
            break;
        }
    }
    let mut out = String::with_capacity(compound.len() + attr.len());
    out.push_str(&compound[..tag_end]);
    out.push_str(attr);
    out.push_str(&compound[tag_end..]);
    out
}

pub(crate) fn absolutize_urls(block: &str, base_dir: &str) -> String {
    let lower = block.to_ascii_lowercase();
    let mut out = String::new();
    let mut i = 0usize;
    while let Some(off) = lower[i..].find("url(") {
        let at = i + off;
        out.push_str(&block[i..at + 4]);
        let open = at + 4;
        let Some(close_rel) = block[open..].find(')') else {
            out.push_str(&block[open..]);
            return out;
        };
        let close = open + close_rel;
        let token = block[open..close].trim();
        out.push_str(&rewrite_url_token(token, base_dir).unwrap_or_else(|| token.to_string()));
        out.push(')');
        i = close + 1;
    }
    out.push_str(&block[i..]);
    out
}

fn rewrite_url_token(token: &str, base_dir: &str) -> Option<String> {
    let (quote, inner) = match token.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some(s) => (Some('"'), s),
        None => match token.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
            Some(s) => (Some('\''), s),
            None => (None, token),
        },
    };
    if inner.is_empty()
        || inner.starts_with('/')
        || inner.starts_with('#')
        || inner.contains(':')
        || inner.contains('?')
        || inner.contains('#')
    {
        return None;
    }
    let resolved = resolve_ws_rel(base_dir, inner)?;
    let ws = format!("/ws/{resolved}");
    Some(match quote {
        Some(q) => format!("{q}{ws}{q}"),
        None => ws,
    })
}

/// 解析结果供 /ws/ 路由读取，必须位于工作区内并避开隐藏文件。
pub(crate) fn resolve_ws_rel(base_dir: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for seg in base_dir.split('/') {
        if !seg.is_empty() && seg != "." {
            parts.push(seg);
        }
    }
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s if s.starts_with('.') => return None,
            s => parts.push(s),
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn parent_dir(rel: &str) -> String {
    match rel.rfind('/') {
        Some(i) => rel[..i].to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "tip-panel";
    const REL: &str = "showcase/components/tip-panel.html";
    const ATTR: &str = "[data-yio-comp=\"tip-panel\"]";

    fn rw(css: &str) -> String {
        rewrite_component_css(NAME, css, REL)
    }

    #[test]
    fn root_class_rule_gets_root_branch() {
        let out = rw(".tip { background: #eee; width: 320px; }");
        assert!(out.contains(&format!("{ATTR} .tip, {ATTR}.tip {{")));
        assert!(out.contains("width: 320px"));
    }

    #[test]
    fn tag_led_rule_inserts_attr_after_tag() {
        let out = rw("div { color: red }");
        assert!(out.contains(&format!("{ATTR} div, div{ATTR} {{ color: red }}")));
    }

    #[test]
    fn comma_list_each_part_dual_branch() {
        let out = rw(".a, .b { x: 1 }");
        assert!(out.contains(&format!(
            "{ATTR} .a, {ATTR}.a, {ATTR} .b, {ATTR}.b {{ x: 1 }}"
        )));
    }

    #[test]
    fn host_led_chain_strips_tag() {
        let out = rw("tip-panel.is-press .slot { color: red }");
        assert!(out.contains(&format!("{ATTR} .is-press .slot, {ATTR}.is-press .slot {{")));
    }

    #[test]
    fn bare_host_selector_lands_on_root() {
        let out = rw("tip-panel { border: 1px }");
        assert!(out.contains(&format!("{ATTR} {{ border: 1px }}")));
        let out2 = rw("tip-panel-x { border: 1px }");
        assert!(out2.contains(&format!("{ATTR} tip-panel-x, tip-panel-x{ATTR} {{")));
    }

    #[test]
    fn chain_with_root_first_compound() {
        let out = rw(".a .b { x: 1 }");
        assert!(out.contains(&format!("{ATTR} .a .b, {ATTR}.a .b {{ x: 1 }}")));
    }

    #[test]
    fn pseudo_and_nth_child_keep_parens_intact() {
        let out = rw(".x:hover { x: 1 }");
        assert!(out.contains(&format!("{ATTR} .x:hover, {ATTR}.x:hover {{")));
        let out2 = rw(":nth-child(2n + 1) { x: 1 }");
        assert!(out2.contains(&format!(
            "{ATTR} :nth-child(2n + 1), {ATTR}:nth-child(2n + 1) {{"
        )));
    }

    #[test]
    fn out_of_fence_selector_dropped_with_comment() {
        let out = rw(".a + .b { color: red }");
        assert!(!out.contains("color: red"));
        assert!(out.contains("selector `.a + .b` dropped"));
        let out2 = rw(".a, .b + .c { x: 1 }");
        assert!(out2.contains(&format!("{ATTR} .a, {ATTR}.a {{ x: 1 }}")));
        assert!(out2.contains("`.b + .c` dropped"));
    }

    #[test]
    fn child_combinator_passes_through_both_branches() {
        let out = rw(".a > .b { color: red }");
        assert!(out.contains(&format!("{ATTR} .a > .b, {ATTR}.a > .b {{ color: red }}")));
        let out2 = rw(".a>.b { x: 1 }");
        assert!(out2.contains(&format!("{ATTR} .a>.b, {ATTR}.a>.b {{ x: 1 }}")));
    }

    #[test]
    fn host_led_child_chain_keeps_direct_child_of_root() {
        let out = rw("tip-panel > .slot { x: 1 }");
        assert!(out.contains(&format!("{ATTR} > .slot {{ x: 1 }}")));
        assert!(!out.contains("> >"));
    }

    #[test]
    fn keyframes_pass_through_verbatim() {
        let css =
            "@keyframes spin { from { transform: rotate(0deg) } to { transform: rotate(360deg) } }";
        let out = rw(css);
        assert!(out.contains(css));
        assert!(!out.contains(&format!("{ATTR} from")));
    }

    #[test]
    fn media_and_blockless_at_rules_dropped() {
        let out = rw("@media (max-width: 600px) { .a { color: red } }");
        assert!(!out.contains("color: red"));
        assert!(out.contains("at-rule `@media` dropped"));
        let out2 = rw("@charset \"utf-8\";\n.a { x: 1 }");
        assert!(out2.contains("blockless at-rule `@charset \"utf-8\"` dropped"));
        assert!(out2.contains(&format!("{ATTR} .a,")));
    }

    #[test]
    fn braces_inside_comments_and_strings_survive() {
        let out = rw("/* } { */\n[data-x=\"a{b\"] { x: 1 }");
        assert!(out.contains(&format!(
            "{ATTR} [data-x=\"a{{b\"], {ATTR}[data-x=\"a{{b\"] {{ x: 1 }}"
        )));
    }

    #[test]
    fn url_relativized_against_component_dir() {
        let out = rw(".bg { background-image: url(img/bg.png) }");
        assert!(out.contains("url(/ws/showcase/components/img/bg.png)"));
        let out2 = rw(".b { background-image: url(\"img/q.png\") }");
        assert!(out2.contains("url(\"/ws/showcase/components/img/q.png\")"));
        let out3 = rw(".c { background-image: url(https://x/y.png) }");
        assert!(out3.contains("url(https://x/y.png)"));
        let out4 = rw(".d { background-image: url(data:image/png;base64,AAAA) }");
        assert!(out4.contains("url(data:image/png;base64,AAAA)"));
    }

    #[test]
    fn resolve_ws_rel_basics() {
        assert_eq!(
            resolve_ws_rel("showcase/components", "img/bg.png").as_deref(),
            Some("showcase/components/img/bg.png")
        );
        assert_eq!(
            resolve_ws_rel("showcase/components", "../res/x.png").as_deref(),
            Some("showcase/res/x.png")
        );
        assert_eq!(
            resolve_ws_rel("showcase/components", "../../x.png").as_deref(),
            Some("x.png")
        );
        assert_eq!(
            resolve_ws_rel("showcase/components", "../../../x.png"),
            None
        );
        assert_eq!(resolve_ws_rel("showcase/components", ".hidden.png"), None);
    }
}
