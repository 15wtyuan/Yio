use yio_fence::diagnostic::DiagnosticCode;
use yio_fence::pipeline::parse_template;

fn mixed_diags(html: &str) -> Vec<String> {
    let out = parse_template(html, "t.html");
    out.diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::FenceMixedInlineBlock)
        .map(|d| d.message.clone())
        .collect()
}

#[test]
fn mixed_inline_block_in_block_container_errors() {
    let d = mixed_diags("<div><span>x</span><div>y</div></div>");
    assert_eq!(d.len(), 1, "mixed direct children must error: {d:?}");
}

#[test]
fn all_inline_classified_no_error() {
    let out = parse_template(
        r#"<div>text <span>x</span> <img src="a.png"></div>"#,
        "t.html",
    );
    assert!(out
        .diagnostics
        .iter()
        .all(|d| d.code != DiagnosticCode::FenceMixedInlineBlock));
    assert!(out.rich_text_blocks.contains(&out.tree.roots[0].0));
}

#[test]
fn all_block_children_not_classified() {
    let out = parse_template("<div><div>a</div><div>b</div></div>", "t.html");
    assert!(!out.rich_text_blocks.contains(&out.tree.roots[0].0));
}

#[test]
fn flex_container_not_classified() {
    let out = parse_template(
        r#"<div style="display:flex"><span>a</span><span>b</span></div>"#,
        "t.html",
    );
    assert!(!out.rich_text_blocks.contains(&out.tree.roots[0].0));
}
