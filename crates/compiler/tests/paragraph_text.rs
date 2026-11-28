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
    let component = paragraph("<div style='width:90px;white-space:nowrap;text-wrap:nowrap;overflow:hidden;text-overflow:ellipsis'>名称 <a href='look'>First<br><br>Last</a></div>");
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
            let html = format!("<style>.ink{{{property}:{value}}}</style>\n<div class='ink'>Ink</div>");
            let errors = pack_components(&[paragraph(&html)]).unwrap_err();
            assert!(errors.diagnostics.iter().any(|d| d.file == "paragraph.html"));
        }
    }
}
