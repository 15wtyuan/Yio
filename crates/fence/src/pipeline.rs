use crate::annotate::annotate;
use crate::consistency_check::check_consistency;
use crate::css_resolve::resolve_inline_styles_with_diags;
use crate::css_rules::{parse_template_sheet, KeyframesRule};
use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap, SourceLocation};
use crate::fence_gate::run_fence_gate;
use crate::ir::{IrNodeKind, IrTree};
use crate::rich_text_classify;
use crate::structural::run_structural;
use crate::tree_builder::parse_html_to_ir_named;
use yio_core::style::dynamic::DynamicRule;
use yio_core::style::mapping::parse_url;
use yio_core::style::resolved::ResolvedStyle;

pub struct ParsedTemplate {
    pub tree: IrTree,
    pub styles: Vec<ResolvedStyle>,
    pub dynamic_rules: Vec<DynamicRule>,
    pub keyframes: Vec<KeyframesRule>,
    /// 可以折叠为富文本的容器在 IR 中的索引。
    pub rich_text_blocks: Vec<usize>,
    pub diagnostics: Vec<Diagnostic>,
    pub referenced_sprites: Vec<(String, SourceLocation)>,
    /// URLs after variable substitution, relative to the declaration that consumes them.
    pub variable_images: Vec<(String, SourceLocation)>,
}

pub fn parse_template(html: &str, file: &str) -> ParsedTemplate {
    parse_template_with_css(html, file, &|_| None)
}

/// 读取链接的外部样式表，并将诊断归到该样式表。
pub fn parse_template_with_css(
    html: &str,
    file: &str,
    load_css: &dyn Fn(&str) -> Option<String>,
) -> ParsedTemplate {
    let line_map = LineMap::new(html);

    let raw = parse_html_to_ir_named(html, file.to_string());
    let mut tree = raw.tree;
    let mut diagnostics = raw.diagnostics;

    let gate_diags = run_fence_gate(&tree, file, &line_map);
    diagnostics.extend(gate_diags);

    let (styles, css_diags) = resolve_inline_styles_with_diags(&tree, file, &line_map);
    diagnostics.extend(css_diags);

    let mut dynamic_rules = Vec::new();
    let mut keyframes = Vec::new();
    let mut vars = Vec::new();
    for (idx, style) in styles.iter().enumerate() {
        if let Some(d) = style
            .deferred_inline
            .iter()
            .rev()
            .find(|d| d.prop == "transition")
            .filter(|d| crate::var_check::value_has_var(&d.value))
        {
            vars.push((
                d.value.clone(),
                line_map.source_location(tree.nodes[idx].span.start, file.to_owned()),
            ));
        }
    }
    for sheet in raw.stylesheets {
        let (mut rules, frames, errors) = match sheet {
            crate::tree_builder::StyleSource::Embedded(span) => {
                let start = vars.len();
                let rule_start = tree.rule_locations.len();
                let (rules, frames, mut errors) = parse_template_sheet(
                    &html[span.start..span.end],
                    file,
                    &mut vars,
                    &mut tree.rule_locations,
                );
                for loc in tree.rule_locations[rule_start..].iter_mut().flatten() {
                    *loc = line_map.source_location(span.start + loc.offset, file.to_owned());
                }
                for (_, loc) in &mut vars[start..] {
                    *loc = line_map.source_location(span.start + loc.offset, file.to_owned());
                }
                for error in &mut errors {
                    error.location = line_map
                        .source_location(span.start + error.location.offset, file.to_owned());
                }
                (rules, frames, errors)
            }
            crate::tree_builder::StyleSource::Linked(href, span) => {
                let css_rel = lexical_join(parent_dir(file), &href);
                let Some(css) = load_css(&css_rel) else {
                    diagnostics.push(Diagnostic::error(DiagnosticCode::FenceStylesheetNotFound,
                        format!("stylesheet `{href}` not found (resolved to `{css_rel}`, relative to {file})"),
                        line_map.source_location(span.start, file.to_owned())));
                    continue;
                };
                let (mut rules, frames, errors) =
                    parse_template_sheet(&css, &css_rel, &mut vars, &mut tree.rule_locations);
                rewrite_bg_urls_to_html_base(&mut rules, &css_rel, file);
                (rules, frames, errors)
            }
        };
        dynamic_rules.append(&mut rules);
        keyframes.extend(frames);
        diagnostics.extend(errors);
    }

    for (idx, node) in tree.nodes.iter().enumerate() {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        if let Some(style) = el.attributes.iter().find(|a| a.name == "style") {
            let decls = yio_core::style::syntax::DeclarationList::new(&style.value);
            let locations = decls
                .iter()
                .filter(|d| d.value.is_some())
                .map(|d| {
                    line_map
                        .source_location(line_map.inline_offset(style, d.offset), file.to_owned())
                })
                .collect();
            tree.inline_locations.insert(idx, locations);
        }
    }
    let expansions = crate::transition_vars::check(
        vars,
        dynamic_rules
            .iter()
            .flat_map(|r| &r.declarations)
            .chain(styles.iter().flat_map(|s| &s.deferred_inline)),
        &mut diagnostics,
    );
    let struct_diags = run_structural(&tree, file, &line_map);
    diagnostics.extend(struct_diags);

    annotate(&mut tree);

    // 链接与行内尺寸检查都依赖富文本分类结果。
    let display = crate::static_display::resolve(&tree, &styles, &dynamic_rules);
    let (rich_text_blocks, rich_diags) =
        rich_text_classify::check_layout(&tree, &display, file, &line_map);
    diagnostics.extend(rich_diags);
    crate::rich_text_classify::warn_inline_sizing(
        &tree,
        &rich_text_blocks,
        &dynamic_rules,
        file,
        &line_map,
        &mut diagnostics,
    );

    crate::projected_check::warn_projected_only_rules(
        &tree,
        &dynamic_rules,
        file,
        &line_map,
        &mut diagnostics,
    );

    diagnostics.extend(crate::text_paint_check::check(
        &tree,
        &styles,
        &dynamic_rules,
        file,
        &line_map,
    ));
    let mut variable_images = Vec::new();
    diagnostics.extend(check_consistency(
        &tree,
        &styles,
        &dynamic_rules,
        file,
        &line_map,
        &mut variable_images,
    ));

    diagnostics.extend(crate::paint_order_check::check_with_display(
        &tree,
        &styles,
        &dynamic_rules,
        &display,
        file,
        &line_map,
    ));

    diagnostics.extend(crate::snap_check::check_snap(
        &tree,
        &styles,
        &dynamic_rules,
        file,
        &line_map,
    ));

    diagnostics.extend(crate::control_css_check::check_control_css(
        &tree,
        &dynamic_rules,
        file,
        &line_map,
    ));

    diagnostics.extend(crate::control_css_check::check_control_structure_css(
        &tree,
        &dynamic_rules,
        file,
        &line_map,
    ));

    diagnostics.extend(crate::control_css_check::check_slider_thumb_positioning(
        &tree,
        &dynamic_rules,
        file,
        &line_map,
    ));

    diagnostics.extend(
        crate::layout_transition_check::check_layout_transition_endpoints(
            &tree,
            &styles,
            &dynamic_rules,
            &expansions,
            file,
            &line_map,
        ),
    );

    diagnostics.extend(crate::control_structure_check::check_control_structure(
        &tree, file, &line_map,
    ));

    diagnostics.extend(
        crate::control_structure_check::check_tabpanel_author_hidden(
            &tree, &display, file, &line_map,
        ),
    );

    let referenced_sprites = extract_sprites(&tree, &dynamic_rules, file, &line_map);
    ParsedTemplate {
        tree,
        styles,
        dynamic_rules,
        keyframes,
        rich_text_blocks,
        diagnostics,
        referenced_sprites,
        variable_images,
    }
}

fn parent_dir(path: &str) -> &str {
    match path.rfind('/') {
        Some(i) => &path[..i],
        None => "",
    }
}

fn lexical_join(dir: &str, rel: &str) -> String {
    let mut stack: Vec<&str> = Vec::new();
    for seg in dir.split('/') {
        if !seg.is_empty() && seg != "." {
            stack.push(seg);
        }
    }
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }
    stack.join("/")
}

fn lexical_relativize(target: &str, base_dir: &str) -> String {
    let base: Vec<&str> = base_dir.split('/').filter(|s| !s.is_empty()).collect();
    let tgt: Vec<&str> = target.split('/').filter(|s| !s.is_empty()).collect();
    let mut common = 0;
    while common < base.len() && common < tgt.len() && base[common] == tgt[common] {
        common += 1;
    }
    let mut parts: Vec<&str> = vec![".."; base.len() - common];
    parts.extend(&tgt[common..]);
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// 浏览器相对 CSS 文件解析 url()，打包器相对 HTML 文件收集资源，两者在这里换算。
fn rewrite_bg_urls_to_html_base(rules: &mut [DynamicRule], css_rel: &str, html_rel: &str) {
    let css_dir = parent_dir(css_rel);
    let html_dir = parent_dir(html_rel);
    for r in rules.iter_mut() {
        for d in r.declarations.iter_mut() {
            if matches!(
                d.prop.as_str(),
                "background-image" | "background" | "border-image-source"
            ) && !crate::var_check::value_has_var(&d.value)
            {
                if let Some(path) = parse_url(&d.value) {
                    let ws = lexical_join(css_dir, &path);
                    d.value = format!("url(\"{}\")", lexical_relativize(&ws, html_dir));
                }
            }
        }
    }
}

pub(crate) fn image_url(prop: &str, value: &str) -> Option<String> {
    if crate::var_check::value_has_var(value) {
        return None;
    }
    match prop {
        "background" | "background-image" | "border-image-source" => parse_url(value),
        _ => None,
    }
}

fn extract_sprites(
    tree: &IrTree,
    rules: &[DynamicRule],
    file: &str,
    lines: &LineMap,
) -> Vec<(String, SourceLocation)> {
    let mut sprites = Vec::new();
    for node in &tree.nodes {
        let IrNodeKind::Element(el) = &node.kind else {
            continue;
        };
        for attr in &el.attributes {
            if el.tag == "img" && attr.name == "src" {
                sprites.push((
                    attr.value.clone(),
                    lines.source_location(attr.span.start, file.to_owned()),
                ));
            }
            if attr.name == "style" {
                for d in yio_core::style::syntax::DeclarationList::new(&attr.value).iter() {
                    if let Some(url) = d.value.and_then(|v| image_url(d.name, v)) {
                        sprites.push((
                            url,
                            lines.source_location(
                                lines.inline_offset(attr, d.offset),
                                file.to_owned(),
                            ),
                        ));
                    }
                }
            }
        }
    }
    for (rule, locations) in rules.iter().zip(&tree.rule_locations) {
        for (decl, location) in rule.declarations.iter().zip(locations) {
            if let Some(url) = image_url(&decl.prop, &decl.value) {
                sprites.push((url, location.clone()));
            }
        }
    }
    sprites
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::tag::SemanticKind;

    #[test]
    fn pipeline_simple_template() {
        let result = parse_template(
            r#"<div id="root"><div>Hello <span>x</span></div></div>"#,
            "home.html",
        );
        assert!(
            result.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            result.diagnostics
        );
        assert_eq!(result.tree.roots.len(), 1);

        let root = result.tree.roots[0];
        let el = result.tree.element(root).unwrap();
        assert_eq!(el.tag, "div");
        assert_eq!(el.semantic, Some(SemanticKind::Container));

        let mid_id = result.tree.nodes[root.0].children[0];
        let span_id = result.tree.nodes[mid_id.0]
            .children
            .iter()
            .copied()
            .find(|&c| result.tree.element(c).map(|e| e.tag.as_str()) == Some("span"))
            .expect("span under div");
        let span_el = result.tree.element(span_id).unwrap();
        assert_eq!(span_el.semantic, Some(SemanticKind::TextElement));
    }

    #[test]
    fn pipeline_collects_all_errors() {
        let result = parse_template(
            r#"<video></video><div bogus="x" style="visibility:hidden"></div>"#,
            "bad.html",
        );
        assert!(
            result.diagnostics.len() >= 2,
            "should collect all errors, got: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn inline_and_linked_styles_keep_semicolons_in_image_paths() {
        let html = r#"<head><link rel="stylesheet" href="styles/theme.css"></head>
            <div class="card" style="width:40px;height:20px;/* icon; */ background-image:url('icons/药;草.png');background-size:cover;/* alpha; */opacity:0.5"></div>"#;
        let result = parse_template_with_css(html, "ui/main.html", &|path| {
            (path == "ui/styles/theme.css")
                .then(|| ".card { background-image: url('图;}鉴.png'); opacity: 0.8 }".to_string())
        });
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert!(result
            .referenced_sprites
            .iter()
            .any(|(path, _)| path == "icons/药;草.png"));
        assert!(result
            .styles
            .iter()
            .any(|s| s.background_image.as_deref() == Some("icons/药;草.png") && s.opacity == 0.5));
        let rule = result
            .dynamic_rules
            .iter()
            .find(|rule| rule.selector.raw == ".card")
            .unwrap();
        assert_eq!(
            parse_url(&rule.declarations[0].value).as_deref(),
            Some("styles/图;}鉴.png")
        );
        assert_eq!(rule.declarations[1].value, "0.8");
    }

    #[test]
    fn pipeline_referenced_sprites() {
        let result = parse_template(r#"<img src="icons/home.png">"#, "view.html");
        assert!(result
            .referenced_sprites
            .iter()
            .any(|(path, _)| path == "icons/home.png"));
    }

    #[test]
    fn link_stylesheet_rules_and_keyframes_load() {
        let result = parse_template_with_css(
            r#"<head><link rel="stylesheet" href="theme.css"></head>
               <div class="card"><button>b</button></div>"#,
            "ui/game/main.html",
            &|path| {
                (path == "ui/game/theme.css").then(|| {
                    ".card { display: flex }\
                     @keyframes spin { from { opacity: 1 } to { opacity: 0.5 } }"
                        .to_string()
                })
            },
        );
        assert!(
            result.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            result.diagnostics
        );
        assert!(result
            .dynamic_rules
            .iter()
            .any(|r| r.selector.raw.contains("card")));
        assert!(result.keyframes.iter().any(|k| k.name == "spin"));
    }

    #[test]
    fn link_stylesheet_missing_file_errors() {
        let result = parse_template_with_css(
            r#"<head><link rel="stylesheet" href="nope.css"></head><div>x</div>"#,
            "ui/game/main.html",
            &|_| None,
        );
        let d = result
            .diagnostics
            .iter()
            .find(|d| d.code == crate::diagnostic::DiagnosticCode::FenceStylesheetNotFound)
            .expect("stylesheet-not-found error");
        assert!(
            d.location.file.contains("main.html"),
            "定位在 <link> 所在 HTML"
        );
        assert!(
            d.message.contains("ui/game/nope.css"),
            "报错带归一后路径: {}",
            d.message
        );
    }

    #[test]
    fn link_non_stylesheet_rel_is_never_loaded() {
        let result = parse_template_with_css(
            r#"<head><link rel="icon" href="favicon.ico"></head><div>x</div>"#,
            "m.html",
            &|p| panic!("rel=icon 不得触发加载，got {p}"),
        );
        assert!(
            result.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            result.diagnostics
        );
    }

    #[test]
    fn link_css_urls_rewrite_relative_to_html() {
        let result = parse_template_with_css(
            r#"<head><link rel="stylesheet" href="style/theme.css"></head><div class="bg"></div>"#,
            "ui/game/main.html",
            &|path| {
                (path == "ui/game/style/theme.css")
                    .then(|| ".bg { background-image: url(../../assets/icon.png) }".to_string())
            },
        );
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let rule = result
            .dynamic_rules
            .iter()
            .find(|r| r.selector.raw == ".bg")
            .unwrap();
        let bg = rule
            .declarations
            .iter()
            .find(|d| d.prop == "background-image")
            .unwrap();
        assert_eq!(bg.value, "url(\"../assets/icon.png\")");
    }

    #[test]
    fn lexical_helpers_roundtrip() {
        assert_eq!(parent_dir("ui/game/main.css"), "ui/game");
        assert_eq!(parent_dir("main.css"), "");
        assert_eq!(
            lexical_join("ui/game", "../../assets/x.png"),
            "assets/x.png"
        );
        assert_eq!(lexical_join("", "./a.css"), "a.css");
        assert_eq!(
            lexical_relativize("assets/x.png", "ui/game"),
            "../../assets/x.png"
        );
        assert_eq!(lexical_relativize("ui/game/x.png", "ui/game"), "x.png");
    }
}
