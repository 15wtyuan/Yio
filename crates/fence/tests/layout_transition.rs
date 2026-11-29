use yio_fence::diagnostic::Severity;
use yio_fence::parse_template;

fn errors(html: &str) -> Vec<String> {
    let parsed = parse_template(html, "test.html");
    parsed
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message.clone())
        .collect()
}

#[test]
fn keyframes_width_auto_endpoint_rejected() {
    let errs = errors(
        "<div style=\"width:100px\"></div><style>@keyframes grow { from { width:0px } to { width:auto } }</style>",
    );
    assert!(
        errs.iter()
            .any(|m| m.contains("width") && m.contains("auto")),
        "auto 端点应 error: {errs:?}"
    );
}

#[test]
fn keyframes_width_cross_domain_rejected() {
    let errs = errors(
        "<div style=\"width:100px\"></div><style>@keyframes grow { from { width:0px } to { width:50% } }</style>",
    );
    assert!(
        errs.iter()
            .any(|m| m.contains("domains") || m.contains("ONE domain")),
        "异域混合应 error: {errs:?}"
    );
}

#[test]
fn keyframes_width_same_domain_passes() {
    let errs = errors(
        "<div style=\"width:100px\"></div><style>@keyframes grow { from { width:0px } to { width:200px } }</style>",
    );
    assert!(
        !errs.iter().any(|m| m.contains("width")),
        "px↔px 同域应放行: {errs:?}"
    );
}

#[test]
fn transition_height_px_pair_passes() {
    let errs = errors(
        "<div class=\"p\" style=\"transition:height .3s\"></div><style>.p { height:100px } .p:hover { height:0px }</style>",
    );
    assert!(
        !errs.iter().any(|m| m.contains("height")),
        "同域 height 端点放行: {errs:?}"
    );
}

#[test]
fn transition_height_auto_endpoint_rejected() {
    let errs = errors(
        "<div class=\"p\" style=\"transition:height .3s\"></div><style>.p { height:100px } .p:hover { height:auto }</style>",
    );
    assert!(
        errs.iter()
            .any(|m| m.contains("height") && m.contains("auto")),
        "auto 伪类端点应 error: {errs:?}"
    );
}

#[test]
fn transition_width_cross_domain_rejected() {
    let errs = errors(
        "<div class=\"p\" style=\"transition:width .3s\"></div><style>.p { width:50vw } .p:hover { width:80% }</style>",
    );
    assert!(
        errs.iter()
            .any(|m| m.contains("ONE domain") || m.contains("domains differ")),
        "vw↔% 异域应 error: {errs:?}"
    );
}

#[test]
fn transition_no_layout_prop_not_scanned() {
    let errs = errors(
        "<div class=\"p\" style=\"transition:opacity .3s\"></div><style>.p { width:50vw } .p:hover { width:80% }</style>",
    );
    assert!(
        !errs.iter().any(|m| m.contains("domain")),
        "非 layout 通道不扫描端点: {errs:?}"
    );
}

#[test]
fn transition_all_must_name_its_channels() {
    let errs = errors(
        "<div class=\"p\" style=\"transition:all .3s\"></div><style>.p { height:100px } .p:hover { height:auto }</style>",
    );
    assert!(
        errs.iter()
            .any(|m| m.contains("all") && m.contains("name the properties")),
        "{errs:?}"
    );
}

#[test]
fn named_channels_accept_timing_first_and_commas_in_bezier() {
    let errs = errors(
        "<div style=\"width:24px; transition: .3s cubic-bezier(.2, .4, .6, .8) width -20ms, box-shadow .2s, ease flex-grow .4s\"></div>",
    );
    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn unsupported_or_malformed_transition_stops_builds_in_both_sources() {
    for value in [
        "margin .3s",
        "opacity .3s, border-color 1s",
        "100ms ease",
        "opacity -1s",
        "opacity 1s 2s 3s",
        "opacity 2s ease linear",
        "opacity 1s,",
    ] {
        for html in [
            format!("<div style=\"transition:{value}\"></div>"),
            format!("<style>.a {{ transition:{value}; }}</style><div class=\"a\"></div>"),
        ] {
            assert!(!errors(&html).is_empty(), "{html}");
        }
    }
}

#[test]
fn resolved_variables_keep_the_same_channel_and_endpoint_checks() {
    let allowed = errors(
        r#"<style>.card { --speed:200ms; transition:opacity var(--speed); }
        .fast { --speed:50ms; }</style><div class="card"></div>"#,
    );
    assert!(allowed.is_empty(), "{allowed:?}");
    assert!(errors(
        r#"<style>.card { transition:opacity 1s ease-out-back; }</style><div class="card"></div>"#
    )
    .is_empty());
    let fallback = errors(r#"<div style="transition:opacity var(--time, .3s)"></div>"#);
    assert!(fallback.is_empty(), "{fallback:?}");
    for src in [
        r#"<div style="--channel:margin; transition:var(--channel) 1s"></div>"#,
        r#"<div style="transition:var(--unknown) 1s"></div>"#,
        r#"<style>.card { --channel:opacity; transition:var(--channel) 1s; } .alt { --channel:margin; }</style><div class="card"></div>"#,
        r#"<style>.card { width:20px; --channel:width; transition:var(--channel) 1s; } .card:hover { width:auto; }</style><div class="card"></div>"#,
        r#"<style>.card { transition:opacity 1s unsupported-ease; }</style><div class="card"></div>"#,
    ] {
        assert!(!errors(src).is_empty(), "{src}");
    }
    let linked = yio_fence::parse_template_with_css(
        r#"<link rel="stylesheet" href="time.css"><div style="--p:border-color"></div>"#,
        "ui/card.html",
        &|p| (p == "ui/time.css").then(|| ".card {\n transition:var(--p) 1s;\n}".into()),
    );
    assert!(
        linked
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error
                && d.location.file == "ui/time.css"
                && d.location.line == 2
                && d.message.contains("border-color")),
        "{:?}",
        linked.diagnostics
    );
}
