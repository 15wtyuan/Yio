//! 从设计师使用的围栏文档读取实际表格，与解析器的注册表核对。

use yio_fence::schema::tag::{SHELL_TAGS, TAGS};

fn parse_table_tags<F>(md: &str, header_pred: F) -> Vec<String>
where
    F: Fn(&str) -> bool,
{
    let md = md.strip_prefix('\u{feff}').unwrap_or(md);
    let mut tags = Vec::new();
    let mut in_table = false;
    for raw in md.lines() {
        let line = raw.trim_end_matches('\r');
        if !in_table {
            if line.starts_with('|') && header_pred(line) {
                in_table = true;
            }
            continue;
        }
        if !line.starts_with('|') {
            break;
        }
        if line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
            continue;
        }
        let mut cells = line.split('|');
        let _ = cells.next();
        let Some(first_cell) = cells.next() else {
            continue;
        };
        if let Some(tag) = first_cell
            .trim()
            .strip_prefix('`')
            .and_then(|s| s.strip_suffix('`'))
            .map(|s| s.to_string())
        {
            tags.push(tag);
        }
    }
    tags
}

fn sorted(v: Vec<String>) -> Vec<String> {
    let mut v = v;
    v.sort();
    v
}

#[test]
fn fence_md_runtime_tags_match_schema() {
    let md = include_str!("../../../docs/design/fence.md");
    let parsed = parse_table_tags(md, |h| h.contains("标签") && h.contains("SemanticKind"));
    let schema: Vec<String> = TAGS.iter().map(|t| t.name.to_string()).collect();

    assert_eq!(
        sorted(parsed.clone()),
        sorted(schema.clone()),
        "fence.md §2.2 运行时标签表与 TAGS 注册表不一致（文档漂移）"
    );
    assert!(
        !parsed.is_empty(),
        "未从 fence.md §2.2 解析到任何标签——表头锚点或表格结构可能已变"
    );
}

#[test]
fn fence_md_shell_tags_match_schema() {
    let md = include_str!("../../../docs/design/fence.md");
    let parsed = parse_table_tags(md, |h| h.contains("标签") && h.contains("用途"));
    let schema: Vec<String> = SHELL_TAGS.iter().map(|s| s.to_string()).collect();

    assert_eq!(
        sorted(parsed.clone()),
        sorted(schema.clone()),
        "fence.md §2.1 壳标签表与 SHELL_TAGS 注册表不一致（文档漂移）"
    );
    assert!(
        !parsed.is_empty(),
        "未从 fence.md §2.1 解析到任何标签——表头锚点或表格结构可能已变"
    );
}

#[test]
fn fence_md_covers_critical_css_props() {
    let md = include_str!("../../../docs/design/fence.md");
    const CRITICAL: &[&str] = &[
        "resize",
        "animation",
        "transition",
        "box-shadow",
        "filter",
        "transform",
        "overflow",
        "overflow-x",
        "overflow-y",
        "flex-wrap",
        "background-clip",
        "-webkit-background-clip",
        "background-repeat",
        "-webkit-text-stroke",
        "font-effect",
        "caret-color",
        "placeholder-color",
        "selection-background",
        "selection-color",
        "border-image-slice",
        "border-image-source",
        "aspect-ratio",
        "pointer-events",
        "z-index",
        "animation-name",
        "animation-duration",
        "animation-timing-function",
        "animation-delay",
        "animation-iteration-count",
        "animation-direction",
        "animation-fill-mode",
        "animation-play-state",
    ];
    for &name in CRITICAL {
        let independent = format!("`{}`", name);
        assert!(
            md.contains(&independent),
            "关键 CSS 属性 `{}` 未在 fence.md 提及（文档漂移）",
            name
        );
    }
}

#[test]
fn fence_md_covers_global_attrs() {
    let md = include_str!("../../../docs/design/fence.md");
    const CONCRETE_GLOBAL: &[&str] = &[
        "id", "class", "style", "slot", "hidden", "tabindex", "role", "type",
    ];
    for &name in CONCRETE_GLOBAL {
        let independent = format!("`{}`", name);
        assert!(
            md.contains(&independent),
            "全局属性 `{}` 未在 fence.md 提及（文档漂移）",
            name
        );
    }
}
