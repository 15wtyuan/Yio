use yio_compiler::build::{pack_components, Component};
use yio_core::{
    asset::read_package,
    scene::{NodeId, NodeKind},
    stage::Stage,
};

fn paragraph(html: &str) -> Component {
    Component {
        name: "paragraph".into(),
        html_rel: "paragraph.html".into(),
        src: html.into(),
    }
}

fn render_paragraph(html: &str) -> (Stage, NodeId) {
    let package = pack_components(&[paragraph(html)]).unwrap();
    let mut stage = Stage::new((320., 240.)).unwrap();
    let dejavu = include_bytes!("../../../examples/museum/ui/fonts/DejaVuSans.ttf");
    stage
        .register_font("DejaVu", dejavu.to_vec(), true)
        .unwrap();
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("ui", &package.bytes).unwrap();
    let page = stage.instantiate("ui", "paragraph").unwrap();
    stage.append_child(root, page).unwrap();
    stage.tick_and_render();
    (stage, page)
}

#[test]
fn flex_minimum_uses_wrappable_text_and_respects_the_adjacent_items_shrink() {
    for (info_style, action_style, expected_action_width) in [
        ("", "", 42.16),
        ("min-width:0", "", 42.16),
        ("", "flex-shrink:0", 100.),
    ] {
        let html = format!(
            "<div style='width:300px;display:flex;flex-direction:row'>
                <div id='info' style='{info_style}'>
                    <div id='title'>A fairly long title that should wrap onto several lines when the row is narrow</div>
                    <div>Subtitle line</div>
                </div>
                <div id='action' style='width:100px;{action_style}'>OK</div>
            </div>"
        );
        let (stage, page) = render_paragraph(&html);
        let scene = stage.scene.as_ref().unwrap();
        let [info, title, action] = ["info", "title", "action"]
            .map(|name| scene.find_node_by_id_in_subtree(page, name).unwrap());
        let info_width = scene.get(info).unwrap().layout_rect.w;
        let action_width = scene.get(action).unwrap().layout_rect.w;
        assert!(
            (action_width - expected_action_width).abs() < 0.1,
            "{action_width}"
        );
        assert!(
            (info_width + action_width - 300.).abs() < 0.1,
            "{info_width}"
        );
        assert!(
            scene.text_layouts[title.index()]
                .as_ref()
                .unwrap()
                .lines
                .len()
                > 1
        );
    }
}

#[test]
fn flexible_paragraph_can_only_shrink_past_an_unbroken_word_when_css_allows_it() {
    for (style, can_shrink) in [
        ("", false),
        ("overflow-wrap:break-word", false),
        ("word-break:break-all", true),
        ("min-width:0", true),
    ] {
        let html = format!(
            "<div style='width:110px;display:flex;flex-direction:row'>
                <div id='word' style='{style}'>unbreakable</div>
                <div style='width:80px;flex-shrink:0'></div>
            </div>"
        );
        let (stage, page) = render_paragraph(&html);
        let scene = stage.scene.as_ref().unwrap();
        let word = scene.find_node_by_id_in_subtree(page, "word").unwrap();
        let width = scene.get(word).unwrap().layout_rect.w;
        if can_shrink {
            assert!((width - 30.).abs() < 0.1, "{style}: {width}");
        } else {
            assert!(width > 80., "{style}: {width}");
        }
    }
}

#[test]
fn aligned_glyphs_and_link_hits_follow_the_final_content_box() {
    let html = "<style>.column{display:flex;flex-direction:column;align-items:center;width:300px}
        .right{text-align:right}.center{text-align:center}.fixed{width:120px}
        .padded{box-sizing:border-box;width:180px;padding:0 10px;border:2px solid #000}</style>
        <div class='column'>
            <div id='auto-right' class='right'><a href='look'>Right</a></div>
            <div id='auto-center' class='center'>Tooltip</div>
            <div id='fixed-right' class='right fixed'>Right</div>
            <div id='fixed-center' class='center fixed'>Tooltip</div>
            <div id='inset' class='right padded'>Right</div>
        </div>";
    let (mut stage, page) = render_paragraph(html);
    for parent_width in [300., 240.] {
        stage
            .set_inline_override(page, &format!("width:{parent_width}px"))
            .unwrap();
        stage.tick_and_render();
        let scene = stage.scene.as_ref().unwrap();
        for (name, align) in [
            ("auto-right", 1.),
            ("auto-center", 0.5),
            ("fixed-right", 1.),
            ("fixed-center", 0.5),
            ("inset", 1.),
        ] {
            let id = scene.find_node_by_id_in_subtree(page, name).unwrap();
            let width = scene.get(id).unwrap().layout_rect.w;
            let inset = if name == "inset" { 24. } else { 0. };
            let layout = scene.text_layouts[id.index()].as_ref().unwrap();
            let line = &layout.lines[0];
            if name.starts_with("auto") {
                assert!((width - line.width).abs() < 0.1, "{name}: {width}");
            }
            let expected = (width - inset - line.width) * align;
            let glyph_x = line.runs[0].glyphs[0].x;
            assert!(
                (glyph_x - expected).abs() < 0.1,
                "{name}: {glyph_x} != {expected}"
            );
            assert!((layout.run_rects[0].x - expected).abs() < 0.1, "{name}");
        }
    }
}

#[test]
fn tag_selectors_style_elements_and_bare_text_inherits_its_parent() {
    let html = "<style>.copy{color:#0000ff}.changed{color:#00ffff}
        span{color:#ff0000}span span{color:#00ff00}A{color:#ffff00}
        DIV[role=switch]{color:#ff00ff}</style><div>
        <div id='line' class='copy'>Bare <span>Span <span>Nested</span></span> Tail <a href='look'>Link</a></div>
        <div id='choice' role='switch' aria-checked='false'>Choice</div></div>";
    let (mut stage, page) = render_paragraph(html);
    let line = stage
        .scene
        .as_ref()
        .unwrap()
        .find_node_by_id_in_subtree(page, "line")
        .unwrap();
    for parent_color in [[0., 0., 1., 1.], [0., 1., 1., 1.]] {
        let scene = stage.scene.as_ref().unwrap();
        let layout = scene.text_layouts[line.index()].as_ref().unwrap();
        let glyph_runs: Vec<_> = layout.lines[0]
            .runs
            .iter()
            .map(|run| {
                let label: String = run
                    .glyphs
                    .iter()
                    .map(|g| char::from_u32(g.codepoint).unwrap())
                    .collect();
                (label.trim().to_owned(), run.color)
            })
            .collect();
        assert_eq!(
            glyph_runs,
            [
                ("Bare".to_owned(), parent_color),
                ("Span".to_owned(), [1., 0., 0., 1.]),
                ("Nested".to_owned(), [0., 1., 0., 1.]),
                ("Tail".to_owned(), parent_color),
                ("Link".to_owned(), [1., 1., 0., 1.]),
            ]
        );
        let choice = scene.find_node_by_id_in_subtree(page, "choice").unwrap();
        assert_eq!(scene.get(choice).unwrap().style.color, [1., 0., 1., 1.]);
        stage.add_class(line, "changed").unwrap();
        stage.tick_and_render();
    }
}

#[test]
fn fractional_font_sizes_survive_rich_text_compilation_and_relayout() {
    let (mut stage, page) = render_paragraph(
        "<style>.small{font-size:13.5px}.larger{font-size:13.75px}</style>
        <div><div id='sample' class='small'>MMMM<span>MMMM</span></div></div>",
    );
    let sample = stage
        .scene
        .as_ref()
        .unwrap()
        .find_node_by_id_in_subtree(page, "sample")
        .unwrap();
    for size in [13.5, 13.75] {
        let expected = stage
            .measure_text("MMMMMMMM", "DejaVu", size, 0.)
            .unwrap()
            .width;
        let scene = stage.scene.as_ref().unwrap();
        let line = &scene.text_layouts[sample.index()].as_ref().unwrap().lines[0];
        assert_eq!(line.runs[0].font_size, size);
        assert!(
            (line.width - expected).abs() < 0.01,
            "{} != {expected}",
            line.width
        );
        stage.add_class(sample, "larger").unwrap();
        stage.tick_and_render();
    }
}

#[test]
fn explicit_zero_line_height_overlaps_lines_and_leaves_normal_available() {
    for value in ["0", "0px"] {
        let html = format!(
            "<style>.zero{{line-height:{value}}}.normal{{line-height:normal}}</style>
            <div><div id='parent' class='zero'><div id='sample'>A<br>B</div></div></div>"
        );
        let (mut stage, page) = render_paragraph(&html);
        let scene = stage.scene.as_ref().unwrap();
        let parent = scene.find_node_by_id_in_subtree(page, "parent").unwrap();
        let sample = scene.find_node_by_id_in_subtree(page, "sample").unwrap();
        let layout = scene.text_layouts[sample.index()].as_ref().unwrap();
        assert_eq!(layout.lines.len(), 2);
        assert_eq!(layout.lines[0].y, layout.lines[1].y, "{value}");
        assert_eq!(scene.get(sample).unwrap().layout_rect.h, 0.);
        stage.add_class(parent, "normal").unwrap();
        stage.tick_and_render();
        let scene = stage.scene.as_ref().unwrap();
        let layout = scene.text_layouts[sample.index()].as_ref().unwrap();
        assert!(layout.lines[1].y > 15., "{value}");
    }
}

#[test]
fn centered_spaced_input_picks_and_draws_the_caret_at_the_painted_character() {
    use yio_core::input::{PointerEvent, PointerKind};
    use yio_core::scene::node::ControlState;

    let (mut stage, page) = render_paragraph(
        "<style>input{width:200px;height:30px;padding:0 4px;background-color:#333;
          text-align:center;letter-spacing:3px;caret-color:#fff}</style>
          <div style='display:flex'><input id='entry' type='text' value='AVBCDX'></div>",
    );
    let scene = stage.scene.as_ref().unwrap();
    let entry = scene.find_node_by_id_in_subtree(page, "entry").unwrap();
    let bounds = scene.get(entry).unwrap().layout_rect;
    let line = &scene.text_layouts[entry.index()].as_ref().unwrap().lines[0];
    let glyphs = &line.runs[0].glyphs;
    let stops = [
        glyphs[0].x,
        glyphs[2].x,
        glyphs[5].x,
        glyphs[0].x + line.width,
    ];
    for (offset, stop) in [0, 2, 5, 6].into_iter().zip(stops) {
        let expected_x = bounds.x + 4. + stop;
        for kind in [PointerKind::Move, PointerKind::Down, PointerKind::Up] {
            stage.set_input(&[PointerEvent {
                x: expected_x + 0.1,
                y: bounds.y + 15.,
                kind,
                touch_id: -1,
                button: 0,
                pad: [0; 2],
            }]);
            stage.tick_and_render();
        }
        let Some(ControlState::TextField(edit)) = stage.scene.as_ref().unwrap().controls.get(entry)
        else {
            panic!()
        };
        assert_eq!(edit.cursor, offset);
        let caret = stage.cursor_rect(entry).unwrap();
        assert!(
            (caret.x - expected_x).abs() < 0.1,
            "{} != {expected_x}",
            caret.x
        );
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
