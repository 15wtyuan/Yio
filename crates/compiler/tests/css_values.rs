use yio_compiler::build::{pack_components, Component};
use yio_core::{render::node::NodePayload, stage::Stage};
use yio_fence::diagnostic::DiagnosticCode;

fn page(src: String) -> Component {
    Component {
        name: "card".into(),
        html_rel: "ui/card.html".into(),
        src,
    }
}

#[test]
fn variable_images_keep_the_use_site_directory_through_package_reload() {
    use yio_compiler::{build::pack_components_with_css, expand::ComponentRegistry};
    let component = (
        "icon-card".into(),
        r#"<div id="inside" style="border-image-source:var(--art)"></div>"#.into(),
        "ui/components/icon-card.html".into(),
    );
    let (registry, _) = ComponentRegistry::from_sources(&[component]).unwrap();
    let load_css = |path: &str| match path {
        "ui/a/skin.css" => Some("#one { background-image:var(--art) }".into()),
        "ui/b/skin.css" => Some("#two { background:var(--art) }".into()),
        _ => None,
    };
    let source = r#"<link rel="stylesheet" href="a/skin.css"><link rel="stylesheet" href="b/skin.css">
        <div style="--art:url(icon.png)"><div id="one"></div><div id="two"></div><icon-card></icon-card></div>"#;
    let page = page(source.into());
    let packed = pack_components_with_css(&[page], &registry, &load_css).unwrap();
    let mut stage = Stage::new((100., 100.)).unwrap();
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("test", &packed.bytes).unwrap();
    let card = stage.instantiate("test", "card").unwrap();
    stage.append_child(root, card).unwrap();
    for (identity, expected) in [
        (
            None,
            ["ui/a/icon.png", "ui/b/icon.png", "ui/components/icon.png"],
        ),
        (Some("url(data/new.png)"), ["data/new.png"; 3]),
    ] {
        if let Some(value) = identity {
            stage.node_set_var(card, "--art", value).unwrap();
        }
        stage.tick_and_render();
        for (id, key) in ["one", "two", "inside"].into_iter().zip(expected) {
            let node = stage.find_node_by_id(id).unwrap();
            let style = &stage.scene.as_ref().unwrap().get(node).unwrap().style;
            assert_eq!(
                style
                    .background_image
                    .as_ref()
                    .or(style.border_image_source.as_ref())
                    .map(String::as_str),
                Some(key),
                "{id}"
            );
        }
    }
}

#[test]
fn inline_variable_images_bind_before_and_after_component_expansion() {
    use yio_compiler::{build::pack_components_with_registry, expand::ComponentRegistry};
    let component = (
        "tiny-card".into(),
        "<div></div>".into(),
        "ui/components/tiny-card.html".into(),
    );
    let (registry, _) = ComponentRegistry::from_sources(&[component]).unwrap();
    for extra in ["", "<tiny-card></tiny-card>"] {
        let page = page(format!(
            r#"<div style="--art:url(icon.png);background-image:var(--art)">{extra}</div>"#
        ));
        let packed = pack_components_with_registry(&[page], &registry).unwrap();
        let mut stage = Stage::new((100., 100.)).unwrap();
        let root = stage.create_root("div", "").unwrap();
        stage.load_package("ui", &packed.bytes).unwrap();
        let card = stage.instantiate("ui", "card").unwrap();
        stage.append_child(root, card).unwrap();
        stage.tick_and_render();
        let scene = stage.scene.as_ref().unwrap();
        assert_eq!(
            scene.get(card).unwrap().style.background_image.as_deref(),
            Some("ui/icon.png")
        );
        stage.node_set_var(card, "--art", "var(--missing)").unwrap();
        stage.tick_and_render();
        let warnings = &stage.scene.as_ref().unwrap().warnings;
        assert!(warnings
            .iter()
            .any(|w| w.contains("background-image: var(--art)")));
        assert!(warnings.iter().all(|w| !w.contains('\0')));
    }
}

fn assert_rejected(prop: &str, value: &str) {
    for src in [
        format!("\n<div style=\"{prop}:{value}\"></div>"),
        format!("<style>\n.card {{ {prop}:{value} }}\n</style><div class=\"card\"></div>"),
    ] {
        let comp = page(src);
        let checked = yio_fence::parse_template(&comp.src, &comp.html_rel);
        assert!(
            checked
                .diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::FenceBadCssValue
                    && d.location.line == 2
                    && d.message.contains(prop)),
            "{prop}: {value}: {:?}",
            checked.diagnostics
        );
        let failure = pack_components(&[comp]).expect_err("invalid declaration produced a package");
        assert!(failure
            .diagnostics
            .iter()
            .any(|d| d.file == "ui/card.html" && d.line == 2 && d.message.contains(prop)));
    }
}

#[test]
fn border_function_colors_reach_the_mesh_with_shorthand_or_longhand() {
    let color = "rgb(255, 0, 0)";
    for declaration in [
        format!("border:2px solid {color}"),
        format!("border-width:2px;border-style:solid;border-color:{color}"),
        format!("border-top:{color} 2px solid"),
        format!("border-right:2px {color} solid"),
        format!("border-bottom:solid {color} 2px"),
        format!("border-left:solid 2px {color}"),
    ] {
        for src in [
            format!("<div style=\"color:#001122;width:48px;height:32px;{declaration}\"></div>"),
            format!("<style>.card {{color:#001122;width:48px;height:32px;{declaration}}}</style><div class=\"card\"></div>"),
        ] {
            let packed = pack_components(&[page(src)]).unwrap();
            let mut stage = Stage::new((80., 60.)).unwrap();
            let root = stage.create_root("div", "").unwrap();
            stage.load_package("ui", &packed.bytes).unwrap();
            let card = stage.instantiate("ui", "card").unwrap();
            stage.append_child(root, card).unwrap();
            let frame = stage.tick_and_render();
            assert!(frame.nodes.iter().any(|node| matches!(&node.payload,
                NodePayload::Mesh {colors,..} if colors.contains(&[1.,0.,0.,1.]))), "{declaration}");
        }
    }
}

#[test]
fn malformed_border_shorthands_stop_check_and_build() {
    for prop in [
        "border",
        "border-top",
        "border-right",
        "border-bottom",
        "border-left",
    ] {
        for value in [
            "2px solid banana",
            "2px solid red",
            "2px dotted #000",
            "2px double #000",
            "2px solid solid",
            "2px 3px solid",
            "2px solid #000 #fff",
            "-2px solid #fff",
        ] {
            assert_rejected(prop, value);
        }
    }
    for value in ["2", "-1px", "1px 2px 3px 4px 5px"] {
        assert_rejected("border-width", value);
    }
}

#[test]
fn invalid_hex_and_function_colors_cannot_reach_the_renderer() {
    for value in [
        "cafe",
        "rgb(nan, 0, 0)",
        "rgba(0, 2, 3, inf)",
        "rgb(1,,2,3)",
        "rgb(0, 1 2)",
    ] {
        assert_rejected("color", value);
        assert_rejected("background-color", value);
        assert_rejected("border", &format!("2px solid {value}"));
        assert_rejected(
            "background-image",
            &format!("linear-gradient({value}, #fff)"),
        );
    }
}

#[test]
fn invalid_numbers_and_lengths_stop_check_and_build() {
    for (prop, value) in [
        ("flex-grow", "50%"),
        ("flex-shrink", "-1"),
        ("flex", "1 -2 4px"),
        ("flex", "-1"),
        ("font-weight", "bolder"),
        ("font-weight", "abc"),
        ("font-weight", "0"),
        ("font-weight", "1001"),
        ("aspect-ratio", "NaN"),
        ("aspect-ratio", "1e40 / 1"),
        ("aspect-ratio", "-2 / -3"),
        ("width", "-10px"),
        ("height", "NaNpx"),
        ("max-height", "1e40vh"),
        ("gap", "-4px"),
        ("padding", "0 -1px"),
        ("border-radius", "-2vw"),
        ("clip-path", "circle(nanpx)"),
    ] {
        assert_rejected(prop, value);
    }
    let src = "<div style=\"font-weight:bold;width:0.0;margin:-3px 0;top:-2px;letter-spacing:-0.25px;flex:0 1 40%;aspect-ratio:16 / 9\"></div>";
    let result = yio_fence::parse_template(src, "ui/card.html");
    assert_eq!(result.styles[result.tree.roots[0].0].font_weight, 700);
    pack_components(&[page(src.into())]).unwrap();
}

#[test]
fn shadow_lists_keep_function_colors_and_reject_the_whole_invalid_list() {
    for prop in ["text-shadow", "box-shadow"] {
        for bad in [
            "nan nan #000",
            "0 0 -1px #000",
            "0 0 0 0 0 0 #000",
            "0 0 #000, 1px broken",
            "0 #000 1px",
            "0 0 #fff #000",
        ] {
            assert_rejected(prop, bad);
        }
    }
    assert_rejected("box-shadow", "inset 0 0 #fff inset");
    let src = r#"<div style="text-shadow:rgb(255, 0, 0) -1px 2px, 0 0 3px rgba(0, 255, 0, .5);
        box-shadow:0 0 2px -1px rgb(255, 0, 0) inset"></div>"#;
    let checked = yio_fence::parse_template(src, "ui/card.html");
    let style = &checked.styles[checked.tree.roots[0].0];
    assert_eq!(style.text_effects.len(), 2);
    assert!(matches!(
        style.text_effects[1],
        yio_core::text::font_effect::FontEffect::Shadow {
            color: [0., 1., 0., 0.5],
            ..
        }
    ));
    assert!(style.box_shadow[0].inset);
    assert_eq!(style.box_shadow[0].spread, -1.);
    pack_components(&[page(src.into())]).unwrap();
}

#[test]
fn transform_origin_keywords_select_their_css_axis() {
    for (value, x, y) in [
        ("top", 50., 0.),
        ("bottom", 50., 80.),
        ("top right", 100., 0.),
        ("right top", 100., 0.),
        ("center left", 0., 40.),
        ("center 12px", 50., 12.),
        ("0px bottom", 0., 80.),
        ("-5% 20px", -5., 20.),
    ] {
        let src = format!("<div style=\"transform-origin:{value}\"></div>");
        let checked = yio_fence::parse_template(&src, "ui/card.html");
        let origin = checked.styles[checked.tree.roots[0].0].transform_origin;
        assert_eq!(
            (origin.x.resolve(100.), origin.y.resolve(80.)),
            (x, y),
            "{value}"
        );
        pack_components(&[page(src)]).unwrap();
    }
    for invalid in ["right right", "12px left", "top 50%", "10", "NaNpx"] {
        assert_rejected("transform-origin", invalid);
    }
}

#[test]
fn concrete_variable_values_are_checked_on_matching_nodes_and_states() {
    for (prop, value) in [("color", "red"), ("display", "grid"), ("width", "abc")] {
        for src in [
            format!("<div style=\"--token:{value};{prop}:var(--token)\"></div>"),
            format!("<style>.card {{ --token:{value} }} .card:hover {{ {prop}:var(--token) }}</style><div class=\"card\"></div>"),
            format!("<div style=\"--base:{value}\"><div style=\"--alias:var(--base);{prop}:var(--alias)\"></div></div>"),
            format!("<div style=\"{prop}:var(--outside, {value})\"></div>"),
        ] {
            let checked = yio_fence::parse_template(&src, "ui/card.html");
            assert!(checked.diagnostics.iter().any(|d| d.code == DiagnosticCode::FenceBadCssValue
                && d.message.contains(prop) && d.message.contains(value)
                && src[d.location.offset..].starts_with(&format!("{prop}:var("))), "{src}: {:?}", checked.diagnostics);
            assert!(pack_components(&[page(src)]).is_err());
        }
    }
    let src = r#"<style>
        .color {--token:#234;color:var(--token)}
        .size {--token:8px;width:var(--token)}
        .size:hover {--token:12px}
    </style><div style="--token:outside"><div class="color"></div><div class="size"></div>
      <div style="color:var(--sdk-color)"></div></div>"#;
    pack_components(&[page(src.into())]).unwrap();
}

#[test]
fn inherited_variable_error_keeps_the_component_declaration_location() {
    use yio_compiler::{build::pack_components_with_registry, expand::ComponentRegistry};
    let css = ".unused, .label {\n  width:20px; color:var(--ink)\n}";
    let load_css = |path: &str| (path == "ui/components/label.css").then(|| css.to_owned());
    let source = r#"<link rel="stylesheet" href="label.css"><div class="label"></div>"#;
    let component = (
        "shop-label".into(),
        source.into(),
        "ui/components/shop-label.html".into(),
    );
    let (registry, _) = ComponentRegistry::from_sources_with_css(&[component], &load_css).unwrap();
    let host = page(r#"<div style="--ink:red"><shop-label></shop-label></div>"#.into());
    let failure = pack_components_with_registry(&[host], &registry).unwrap_err();
    assert!(
        failure
            .diagnostics
            .iter()
            .any(|d| d.code == "FenceBadCssValue"
                && d.file == "ui/components/label.css"
                && d.line == 2
                && d.column == 15),
        "{:?}",
        failure.diagnostics
    );
}

#[test]
fn authored_inline_declarations_survive_state_changes_and_keep_their_order() {
    let src = r#"<style>
      .card { flex-grow:1; border-radius:3px; padding:2px 3px; }
      .card.raised { flex:6; border-radius:9px; padding:4px 5px; }
    </style><div class="card" style="flex-grow:4;border-radius:12px;padding-left:11px;
        --pad:7px;padding-top:var(--pad);padding-top:8px"></div>"#;
    let package = pack_components(&[page(src.into())]).unwrap();
    let mut stage = Stage::new((160., 80.)).unwrap();
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("ui", &package.bytes).unwrap();
    let card = stage.instantiate("ui", "card").unwrap();
    stage.append_child(root, card).unwrap();
    for raised in [false, true, false] {
        if raised {
            stage.add_class(card, "raised").unwrap();
        } else {
            stage.remove_class(card, "raised").unwrap();
        }
        stage.tick_and_render();
        let style = &stage.scene.as_ref().unwrap().get(card).unwrap().style;
        assert_eq!(style.taffy_style.flex_grow, 4.);
        let fixed = taffy::style::LengthPercentage::length;
        assert_eq!(style.border_radius.corners[0].h, fixed(12.));
        let padding = &style.taffy_style.padding;
        assert_eq!((padding.left, padding.top), (fixed(11.), fixed(8.)));
        assert_eq!(padding.right, fixed(if raised { 5. } else { 3. }));
    }
}
