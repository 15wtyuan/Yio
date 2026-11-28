use yio_fence::diagnostic::{DiagnosticCode, Severity};
use yio_fence::pipeline::parse_template;

fn struct_errors(html: &str) -> Vec<String> {
    let result = parse_template(html, "t.html");
    result
        .diagnostics
        .iter()
        .filter(|d| {
            d.code == DiagnosticCode::FenceMissingControlChild && d.severity == Severity::Error
        })
        .map(|d| d.message.clone())
        .collect()
}

#[test]
fn combobox_missing_listbox_reports_error() {
    let msgs = struct_errors(r#"<div role="combobox"></div>"#);
    assert_eq!(msgs.len(), 2, "{msgs:?}");
    assert!(msgs
        .iter()
        .any(|m| m.contains("combobox") && m.contains("listbox")));
}

#[test]
fn combobox_with_option_but_no_listbox_reports_error() {
    let msgs = struct_errors(r#"<div role="combobox"><div role="option">A</div></div>"#);
    assert_eq!(msgs.len(), 2, "{msgs:?}");
}

#[test]
fn listbox_without_option_reports_error() {
    let msgs = struct_errors(r#"<div role="listbox"></div>"#);
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(msgs[0].contains("option"));
}

#[test]
fn combobox_full_structure_passes() {
    let msgs = struct_errors(
        r#"<div role="combobox"><div data-slot="value">A</div><div role="listbox"><div role="option">A</div></div></div>"#,
    );
    assert!(msgs.is_empty(), "{msgs:?}");
}

#[test]
fn slider_missing_thumb_reports_error() {
    let msgs = struct_errors(r#"<div role="slider"></div>"#);
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(msgs[0].contains("thumb"));
}

#[test]
fn progressbar_missing_fill_reports_error() {
    let msgs = struct_errors(r#"<div role="progressbar"></div>"#);
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(msgs[0].contains("fill"));
}

#[test]
fn slider_with_thumb_passes() {
    let msgs = struct_errors(r#"<div role="slider"><div data-slot="thumb"></div></div>"#);
    assert!(msgs.is_empty(), "{msgs:?}");
}

#[test]
fn progressbar_with_fill_passes() {
    let msgs = struct_errors(r#"<div role="progressbar"><div data-slot="fill"></div></div>"#);
    assert!(msgs.is_empty(), "{msgs:?}");
}

#[test]
fn list_missing_listitem_reports_error() {
    let msgs = struct_errors(r#"<div role="list"></div>"#);
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(msgs[0].contains("listitem"));
}

#[test]
fn list_with_listitem_passes() {
    let msgs = struct_errors(r#"<div role="list"><div role="listitem">A</div></div>"#);
    assert!(msgs.is_empty(), "{msgs:?}");
}

#[test]
fn controls_without_required_children_not_checked() {
    let msgs = struct_errors(
        r#"<div role="textbox"></div><div role="spinbutton"></div><div role="switch"></div><div role="radio"></div>"#,
    );
    assert!(msgs.is_empty(), "{msgs:?}");
}

#[test]
fn required_child_must_be_direct() {
    let msgs = struct_errors(
        r#"<div role="slider"><div class="wrap"><div data-slot="thumb"></div></div></div>"#,
    );
    assert_eq!(msgs.len(), 1, "{msgs:?}");
}

#[test]
fn missing_child_message_is_actionable() {
    let msgs = struct_errors(r#"<div role="combobox"></div>"#);
    let m = &msgs[0];
    assert!(m.contains("role=\"listbox\""), "{}", m);
    assert!(m.contains("fence-schema.md"), "{}", m);
    assert!(!m.contains("docs/design/"), "{}", m);
}
