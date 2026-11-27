use crate::preview_comp_style::{absolutize_urls, resolve_ws_rel, rewrite_component_css};
use serde_json::json;
use std::{fs, path::Path};
use yio_compiler::expand::ComponentRegistry;
use yio_fence::tree_builder::{StyleSource, parse_html_to_ir_named};

pub fn rewrite_part_pseudo(css: &str) -> String {
    if !css.contains("::part(") {
        return css.to_string();
    }
    let bytes = css.as_bytes();
    let mut out = String::with_capacity(css.len() + 16);
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"::part(") {
            let start = i + b"::part(".len();
            let close = css[start..].find(')').map(|o| start + o);
            match close {
                Some(end) if end > start => {
                    let name = &css[start..end];
                    // name 必须是合法 ident（字母/数字/-/_）——防把 prose 里的 ::part( 误重写
                    let ok = !name.is_empty()
                        && name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                    if ok {
                        out.push_str(&format!(" [part=\"{name}\"]"));
                        i = end + 1;
                        continue;
                    }
                }
                _ => {}
            }
            out.push_str("::part(");
            i += b"::part(".len();
            continue;
        }
        let ch = css[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

const PROGRESS: &str = include_str!("../templates/progress.js");
const EXPAND: &str = include_str!("../templates/components.js");

pub fn render(
    source: &str,
    file: &str,
    root: &Path,
    registry: &ComponentRegistry,
) -> Result<(String, String, String), String> {
    if registry.entries().next().is_none() {
        return Ok((
            source.to_owned(),
            String::new(),
            if source.contains("progressbar") {
                format!("<script>(()=>{{{PROGRESS}\nwireProgressbars();}})();</script>")
            } else {
                String::new()
            },
        ));
    }
    let source_dir = root.join(file).parent().unwrap().to_path_buf();
    let prefix = format!("{}/", crate::file_reference(root, &source_dir));
    let parent = |file: &str| {
        file.rsplit_once('/')
            .map_or(String::new(), |(p, _)| p.to_owned())
    };
    let mut definitions = serde_json::Map::new();
    let mut head = String::new();
    let mut entries: Vec<_> = registry.entries().collect();
    entries.sort_by_key(|(tag, _)| *tag);
    for (tag, def) in entries {
        let path = root.join(&def.html_rel);
        let content = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let raw = parse_html_to_ir_named(&content, def.html_rel.clone());
        let mut css = String::new();
        for sheet in raw.stylesheets {
            let part = match sheet {
                StyleSource::Embedded(span) => {
                    rewrite_component_css(tag, &content[span.start..span.end], &def.html_rel)
                }
                StyleSource::Linked(href, _) => {
                    let rel = resolve_ws_rel(&parent(&def.html_rel), &href)
                        .ok_or_else(|| format!("invalid stylesheet {href}"))?;
                    rewrite_component_css(
                        tag,
                        &fs::read_to_string(root.join(&rel)).map_err(|e| e.to_string())?,
                        &rel,
                    )
                }
            };
            css.push_str(&part.replace("/ws/", &prefix));
        }
        head.push_str(&format!(
            "<style data-yio-comp-style=\"{tag}\">{css}</style>\n"
        ));
        definitions.insert(
            tag.to_owned(),
            json!({"src":content,"url":crate::file_reference(&path,&source_dir)}),
        );
    }
    let raw = parse_html_to_ir_named(source, file.to_owned());
    let mut source = source.to_owned();
    for sheet in raw.stylesheets.into_iter().rev() {
        match sheet {
            StyleSource::Embedded(span) => {
                let css = rewrite_part_pseudo(&source[span.start..span.end]);
                source.replace_range(span.start..span.end, &css);
            }
            StyleSource::Linked(href, span) => {
                let rel = resolve_ws_rel(&parent(file), &href)
                    .ok_or_else(|| format!("invalid stylesheet {href}"))?;
                let css = fs::read_to_string(root.join(&rel)).map_err(|e| e.to_string())?;
                if css.contains("::part(") {
                    let css = absolutize_urls(&rewrite_part_pseudo(&css), &parent(&rel))
                        .replace("/ws/", &prefix);
                    source.replace_range(span.start..span.end, &format!("<style>{css}</style>"));
                }
            }
        }
    }
    let data = serde_json::to_string(&definitions)
        .unwrap()
        .replace('<', "\\u003c");
    let body = format!(
        "<script>(()=>{{{EXPAND}\nexpandComponents({data});{PROGRESS}\nwireProgressbars();}})();</script>"
    );
    Ok((source, head, body))
}
