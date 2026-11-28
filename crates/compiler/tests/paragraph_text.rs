use yio_compiler::build::{pack_components, Component};
use yio_core::{asset::read_package, scene::NodeKind};

fn paragraph(html: &str) -> Component {
    Component {
        name: "paragraph".into(),
        html_rel: "paragraph.html".into(),
        src: html.into(),
    }
}

#[test]
fn packed_paragraph_preserves_breaks_text_and_overflow_style() {
    let component = paragraph(
        "<div style='width:90px;white-space:nowrap;text-wrap:nowrap;overflow:hidden;text-overflow:ellipsis'>名称 <a href='look'>First<br><br>Last</a></div>",
    );
    let pkg = pack_components(&[component]).unwrap();
    let package = read_package(&pkg.bytes).unwrap();
    let nodes = &package.components["paragraph"].nodes;
    assert_eq!(
        nodes
            .iter()
            .filter(|n| n.kind == NodeKind::LineBreak)
            .count(),
        2
    );
    assert!(nodes[0].rich_text_block && nodes[0].style.text_overflow_ellipsis);
    assert!(nodes.iter().any(|n| n.content.as_deref() == Some("Last")));
}

#[test]
fn invalid_break_context_and_nonstandard_wrap_block_packaging() {
    for html in [
        "<br>",
        "<div style='display:flex'><br></div>",
        "<span style='text-wrap:normal'>名称</span>",
        "<span style='text-overflow:fade'>名称</span>",
    ] {
        let errors = pack_components(&[paragraph(html)]).unwrap_err();
        assert!(
            errors
                .diagnostics
                .iter()
                .any(|d| d.file == "paragraph.html" && d.line == 1),
            "{html}: {errors:?}"
        );
    }
    pack_components(&[paragraph("<div style='text-wrap:wrap'>A<br>B</div>")]).unwrap();
}

#[test]
fn background_clip_requires_a_supported_painting_area_before_packaging() {
    for property in ["background-clip", "-webkit-background-clip"] {
        for value in ["border-box", "text"] {
            let html = format!("<div style='{property}:{value}'>Ink</div>");
            pack_components(&[paragraph(&html)]).unwrap();
        }
        for value in ["padding-box", "content-box"] {
            let html =
                format!("<style>.ink{{{property}:{value}}}</style>\n<div class='ink'>Ink</div>");
            let errors = pack_components(&[paragraph(&html)]).unwrap_err();
            assert!(errors
                .diagnostics
                .iter()
                .any(|d| d.file == "paragraph.html"));
        }
    }
}

#[test]
fn invalid_link_contents_and_targets_stop_packaging() {
    for (body, code) in [
        ("<div>看<a>索引</a></div>", "FenceLinkHrefRequired"),
        (
            "<div>看<a href='  '>索引</a></div>",
            "FenceLinkHrefRequired",
        ),
        (
            "<div style='display:flex'><a href='index'>索引</a></div>",
            "FenceLinkOutsideRich",
        ),
        (
            "<div>看<a href='a'><a href='b'>索引</a></a></div>",
            "FenceLinkInvalidChild",
        ),
        (
            "<div>看<a href='a'><img src='a.png'></a></div>",
            "FenceLinkInvalidChild",
        ),
    ] {
        let errors = pack_components(&[paragraph(body)]).unwrap_err();
        assert!(
            errors
                .diagnostics
                .iter()
                .any(|d| { d.file == "paragraph.html" && d.line == 1 && d.code == code }),
            "{body}: {errors:?}"
        );
    }
}

#[test]
fn bitmap_clip_fails_across_inline_rules_states_and_variable_choices() {
    for body in [
        "<div style='background-clip:text;background-image:url(a.png)'>Ink</div>",
        "<style>.poster{background-clip:text}.armed{background-image:url(a.png)}</style><div class='poster'>Ink</div>",
        "<style>.ink{background-image:url(a.png)} .armed .ink:hover{background-clip:text}</style><div><div class='ink'>Ink</div></div>",
        "<style>#ink{--clip:border-box}.armed #ink{--clip:text}</style><div id='ink' style='background-image:url(a.png);background-clip:var(--clip)'>Ink</div>",
        "<style>#ink:hover{background:var(--paint)}</style><div style='--paint:url(a.png)'><div id='ink' style='-webkit-background-clip:text'>Ink</div></div>",
    ] {
        let errors = pack_components(&[paragraph(body)]).unwrap_err();
        assert!(errors.diagnostics.iter().any(|d| d.code == "FenceBadCssValue" && d.message.contains("bitmap background")), "{body}: {errors:?}");
    }
    pack_components(&[paragraph("<style>.image{background-image:url(a.png)}.ink{background-clip:text}</style><div><div class='image'></div><div class='ink'>Ink</div></div>")]).unwrap();
}
