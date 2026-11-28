use yio_fence::control_css_check::check_control_css;
use yio_fence::diagnostic::{DiagnosticCode, LineMap};
use yio_fence::pipeline::parse_template;

fn check(html: &str) -> Vec<yio_fence::diagnostic::Diagnostic> {
    let result = parse_template(html, "t.html");
    check_control_css(
        &result.tree,
        &result.dynamic_rules,
        "t.html",
        &LineMap::new(html),
    )
}

#[test]
fn thumb_without_css_errors_even_when_control_matched() {
    let diags = check(
        r#"<div role="slider"><div data-slot="thumb"></div></div><style>[role=slider]{background-color:#222;width:100px;height:4px}</style>"#,
    );
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].code, DiagnosticCode::FenceControlChildWithoutCss);
    assert!(
        diags[0].message.contains("data-slot=\"thumb\""),
        "{}",
        diags[0].message
    );
}

#[test]
fn required_children_all_matched_clean() {
    let diags = check(
        r#"<div role="slider"><div data-slot="thumb"></div></div><style>[role=slider]{background-color:#222;width:100px;height:4px}[role=slider] [data-slot=thumb]{background-color:#fff;width:16px;height:16px}</style>"#,
    );
    assert!(diags.is_empty(), "{diags:?}");
}

#[test]
fn every_option_instance_needs_css() {
    let diags = check(
        r#"<div role="listbox"><div role="option" class="a">A</div><div role="option">B</div></div><style>.a{background-color:#333}</style>"#,
    );
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].code, DiagnosticCode::FenceControlChildWithoutCss);
}

#[test]
fn template_blueprint_listitem_needs_css() {
    let diags = check(
        r#"<div role="list"><template><div role="listitem">A</div></template></div><style>[role=list]{background-color:#111}</style>"#,
    );
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].code, DiagnosticCode::FenceControlChildWithoutCss);
    assert!(
        diags[0].message.contains("role=\"listitem\""),
        "{}",
        diags[0].message
    );
}

#[test]
fn combobox_value_slot_missing_is_structure_error() {
    let result = parse_template(
        r#"<div role="combobox"><div role="listbox"><div role="option">A</div></div></div>"#,
        "t.html",
    );
    let missing: Vec<_> = result
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::FenceMissingControlChild)
        .collect();
    assert_eq!(missing.len(), 1, "{}", result.diagnostics.len());
    assert!(
        missing[0].message.contains("value"),
        "{}",
        missing[0].message
    );
}
