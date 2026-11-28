use super::*;
use crate::style::color_filter;
use taffy::style::LengthPercentage;
#[test]
fn parse_length_px_pct_auto() {
    assert_eq!(parse_lp("100px"), LengthPercentage::length(100.0));
    assert_eq!(parse_lp("50%"), LengthPercentage::percent(0.5));
}

#[test]
fn inset_declares_px_percent_auto() {
    use taffy::style::LengthPercentageAuto;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "top", "-9px"));
    assert_eq!(s.taffy_style.inset.top, LengthPercentageAuto::length(-9.0));
    assert!(apply_decl(&mut s, "top", "50%"));
    assert_eq!(s.taffy_style.inset.top, LengthPercentageAuto::percent(0.5));
    assert!(apply_decl(&mut s, "left", "62%"));
    assert_eq!(
        s.taffy_style.inset.left,
        LengthPercentageAuto::percent(0.62)
    );
    assert!(apply_decl(&mut s, "top", "auto"));
    assert_eq!(s.taffy_style.inset.top, LengthPercentageAuto::auto());
    assert!(!apply_decl(&mut s, "top", "1em"));
    assert_eq!(s.taffy_style.inset.top, LengthPercentageAuto::auto());
}
#[test]
fn transform_chains_keep_translation_relative_to_the_border_box() {
    let transform = parse_transform("rotate(90deg) translateX(50%) translateY(10px)").unwrap();
    let m = transform.resolve(200.0, 40.0);
    assert!((m[4] + 10.0).abs() < 0.0001 && (m[5] - 100.0).abs() < 0.0001);
    assert!(!transform.is_identity());
}

#[test]
fn invalid_transform_functions_reject_the_entire_declaration() {
    for value in [
        "translate(50%%)",
        "rotate(0deg) skewX(10deg)",
        "translateX(1%, 2%)",
        "translate(50%",
        "scale(2) garbage",
    ] {
        assert!(parse_transform(value).is_none(), "{value}");
    }
}

#[test]
fn parse_dimension_auto_is_auto_not_zero() {
    use taffy::style::Dimension;
    assert!(parse_dimension("auto").is_auto(), "auto → Auto");
    assert_eq!(parse_dimension("80px"), Dimension::length(80.0));
    assert_eq!(parse_dimension("50%"), Dimension::percent(0.5));
}
#[test]
fn four_value_expand() {
    assert_eq!(parse_four("4px").unwrap(), [4.0, 4.0, 4.0, 4.0]);
    assert_eq!(parse_four("4px 8px").unwrap(), [4.0, 8.0, 4.0, 8.0]);
}

#[test]
fn parse_four_rejects_non_px_units() {
    assert_eq!(parse_four("10%"), None, "padding % 不支持");
    assert_eq!(parse_four("1em"), None, "padding em 不支持");
    assert_eq!(parse_four("1rem"), None, "padding rem 不支持");
    assert_eq!(parse_four("auto"), None, "padding auto 不支持");
    assert_eq!(parse_four("4px").unwrap(), [4.0; 4]);
    assert_eq!(parse_four("4").unwrap(), [4.0; 4]);
}

#[test]
fn apply_decl_padding_rejects_percent_and_em() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "padding", "10%"), "padding % → false");
    let mut s2 = ResolvedStyle::default();
    assert!(!apply_decl(&mut s2, "padding", "1em"), "padding em → false");
    let mut s3 = ResolvedStyle::default();
    assert!(
        !apply_decl(&mut s3, "border-width", "10%"),
        "border-width % → false"
    );
    let mut s4 = ResolvedStyle::default();
    assert!(!apply_decl(&mut s4, "gap", "10%"), "gap % → false");
    let mut s5 = ResolvedStyle::default();
    assert!(apply_decl(&mut s5, "padding", "4px"));
    assert_eq!(s5.taffy_style.padding.top, LengthPercentage::length(4.0));
}

#[test]
fn apply_decl_margin_supports_percent_and_auto() {
    use taffy::style::LengthPercentageAuto;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "margin", "10%"));
    let top = s.taffy_style.margin.top;
    let cl = top.into_raw();
    assert_eq!(cl.tag(), taffy::style::CompactLength::PERCENT_TAG);
    assert!((cl.value() - 0.1).abs() < 1e-6, "margin 10% → Percent(0.1)");
    let mut s2 = ResolvedStyle::default();
    assert!(apply_decl(&mut s2, "margin", "auto"));
    assert!(s2.taffy_style.margin.top.is_auto(), "margin auto → Auto");
    let mut s3 = ResolvedStyle::default();
    assert!(apply_decl(&mut s3, "margin", "0 auto"));
    assert_eq!(s3.taffy_style.margin.top, LengthPercentageAuto::length(0.0));
    assert!(s3.taffy_style.margin.right.is_auto(), "margin right auto");
    let mut s4 = ResolvedStyle::default();
    assert!(!apply_decl(&mut s4, "margin", "1em"), "margin em → false");
}
#[test]
fn apply_decl_margin_side_per_side() {
    use taffy::style::LengthPercentageAuto;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "margin-bottom", "20px"));
    assert_eq!(
        s.taffy_style.margin.bottom,
        LengthPercentageAuto::length(20.0),
        "margin-bottom 设上"
    );
    assert_eq!(
        s.taffy_style.margin.top,
        ResolvedStyle::default().taffy_style.margin.top,
        "margin-top 不受 margin-bottom 影响"
    );
    let mut s2 = ResolvedStyle::default();
    apply_decl(&mut s2, "margin-top", "5px");
    apply_decl(&mut s2, "margin-right", "6px");
    apply_decl(&mut s2, "margin-bottom", "7px");
    apply_decl(&mut s2, "margin-left", "8px");
    assert_eq!(s2.taffy_style.margin.top, LengthPercentageAuto::length(5.0));
    assert_eq!(
        s2.taffy_style.margin.right,
        LengthPercentageAuto::length(6.0)
    );
    assert_eq!(
        s2.taffy_style.margin.bottom,
        LengthPercentageAuto::length(7.0)
    );
    assert_eq!(
        s2.taffy_style.margin.left,
        LengthPercentageAuto::length(8.0)
    );
    let mut s3 = ResolvedStyle::default();
    assert!(apply_decl(&mut s3, "margin-left", "auto"));
    assert!(s3.taffy_style.margin.left.is_auto(), "单边 auto");
}
#[test]
fn color_functions_check_alpha_arity() {
    let red = Some([1.0, 0.0, 0.0, 0.25]);
    assert_eq!(parse_color("RgBa(100%,0%,0%,25%)"), red);
    assert_eq!(parse_color("RGB(255 0 0 / .25)"), red);
    assert_eq!(parse_color("rgb(255 0 0 .5 / .25)"), None);
    assert_eq!(parse_color("rgb(1 2 3 4 5)"), None);
}

#[test]
fn color_hex_rejects_invalid_unicode_boundaries() {
    assert_eq!(parse_color("AbC8"), parse_color("#aabbcc88"));
    for name in ["灰色", "紫", "海蓝色", "#红", "t色"] {
        assert_eq!(parse_color(name), None, "{name}");
    }
}

#[test]
fn color_hex() {
    let c = parse_color("#ff0000").unwrap();
    assert_eq!(c, [1.0, 0.0, 0.0, 1.0]);
}
#[test]
fn color_hex_short_expands() {
    assert_eq!(
        parse_color("#888").unwrap(),
        parse_color("#888888").unwrap()
    );
    assert_eq!(parse_color("#fff").unwrap(), [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(parse_color("#000").unwrap(), [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        parse_color("#3f6").unwrap(),
        [
            0x33 as f32 / 255.0,
            0xff as f32 / 255.0,
            0x66 as f32 / 255.0,
            1.0
        ]
    );
}

#[test]
fn color_rgb_function() {
    assert_eq!(parse_color("rgb(255,0,0)").unwrap(), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        parse_color("rgb(21, 36, 51)").unwrap(),
        [21.0 / 255.0, 36.0 / 255.0, 51.0 / 255.0, 1.0]
    );
}

#[test]
fn color_rgba_function() {
    let c = parse_color("rgba(21, 36, 51, 0.72)").unwrap();
    assert!((c[0] - 21.0 / 255.0).abs() < 1e-5);
    assert!((c[1] - 36.0 / 255.0).abs() < 1e-5);
    assert!((c[2] - 51.0 / 255.0).abs() < 1e-5);
    assert!((c[3] - 0.72).abs() < 1e-5, "alpha 0.72");
}

#[test]
fn color_rgb_percent() {
    assert_eq!(
        parse_color("rgb(100%,0%,0%)").unwrap(),
        [1.0, 0.0, 0.0, 1.0]
    );
}

#[test]
fn color_rgb_alpha_via_slash() {
    let c = parse_color("rgb(21 36 51 / 0.5)").unwrap();
    assert!((c[3] - 0.5).abs() < 1e-5);
}

#[test]
fn color_hex_4_alpha_short() {
    let c = parse_color("#000a").unwrap();
    assert_eq!(c[0], 0.0);
    assert_eq!(c[1], 0.0);
    assert_eq!(c[2], 0.0);
    assert!((c[3] - 170.0 / 255.0).abs() < 1e-5, "alpha = 0xaa/255");
}

#[test]
fn color_hex_4_equivalent_to_8() {
    assert_eq!(
        parse_color("#000a").unwrap(),
        parse_color("#000000aa").unwrap()
    );
    assert_eq!(
        parse_color("#f00f").unwrap(),
        parse_color("#ff0000ff").unwrap()
    );
    assert_eq!(
        parse_color("#f00f").unwrap(),
        parse_color("#ff0000").unwrap()
    );
}

#[test]
fn color_hex_8_opaque_red() {
    let c = parse_color("#ff0000ff").unwrap();
    assert_eq!(c, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn color_hex_8_alpha_128_of_255() {
    let c = parse_color("#00000080").unwrap();
    assert_eq!(c[0], 0.0);
    assert_eq!(c[1], 0.0);
    assert_eq!(c[2], 0.0);
    assert!((c[3] - 128.0 / 255.0).abs() < 1e-5, "alpha = 128/255");
}

#[test]
fn color_hex_8_round_trip() {
    let opaque = parse_color("#aabbccff").unwrap();
    assert_eq!(
        opaque,
        [
            0xaa as f32 / 255.0,
            0xbb as f32 / 255.0,
            0xcc as f32 / 255.0,
            1.0
        ]
    );
    let transparent = parse_color("#aabbcc00").unwrap();
    assert_eq!(
        transparent,
        [
            0xaa as f32 / 255.0,
            0xbb as f32 / 255.0,
            0xcc as f32 / 255.0,
            0.0
        ],
        "aa=00 → alpha=0 完全透明"
    );
}

#[test]
fn color_hex_8_no_regress_6_and_3() {
    assert_eq!(parse_color("#ff0000").unwrap(), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(parse_color("#f00").unwrap(), [1.0, 0.0, 0.0, 1.0]);
}
#[test]
fn apply_width_and_bg() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "width", "100px"));
    assert!(apply_decl(&mut s, "background-color", "#00ff00"));
    assert!(s.background_color == Some([0.0, 1.0, 0.0, 1.0]));
    assert!(apply_decl(&mut s, "border-radius", "4px"));
}
#[test]
fn order_is_stored() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "order", "2"));
    assert_eq!(s.order, 2);
    let mut s2 = ResolvedStyle::default();
    assert!(apply_decl(&mut s2, "order", "abc"));
    assert_eq!(s2.order, 0);
    let mut s3 = ResolvedStyle::default();
    assert!(apply_decl(&mut s3, "order", "-1"));
    assert_eq!(s3.order, -1);
}

#[test]
fn pointer_events_none_sets_touchable_false() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "pointer-events", "none"));
    assert!(!s.touchable, "pointer-events:none → touchable=false");
}

#[test]
fn pointer_events_auto_keeps_touchable_true() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "pointer-events", "auto"));
    assert!(s.touchable, "pointer-events:auto → touchable=true");
}

#[test]
fn overflow_shorthand_sets_both_axes() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "overflow", "scroll"));
    assert_eq!(s.overflow_x, OverflowMode::Scroll);
    assert_eq!(s.overflow_y, OverflowMode::Scroll);
}

#[test]
fn overflow_shorthand_all_values() {
    for (val, mode) in [
        ("visible", OverflowMode::Visible),
        ("hidden", OverflowMode::Hidden),
        ("scroll", OverflowMode::Scroll),
        ("auto", OverflowMode::Auto),
    ] {
        let mut s = ResolvedStyle::default();
        assert!(
            apply_decl(&mut s, "overflow", val),
            "overflow:{} 被识别",
            val
        );
        assert_eq!(s.overflow_x, mode, "overflow:{} → x", val);
        assert_eq!(s.overflow_y, mode, "overflow:{} → y", val);
    }
}

#[test]
fn overflow_xy_longhand_overrides_shorthand() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "overflow", "hidden"));
    assert!(apply_decl(&mut s, "overflow-x", "auto"));
    assert_eq!(s.overflow_x, OverflowMode::Auto, "overflow-x longhand 覆盖");
    assert_eq!(
        s.overflow_y,
        OverflowMode::Hidden,
        "overflow-y 保持 shorthand"
    );
}

#[test]
fn overflow_xy_longhand_y_axis() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "overflow", "visible"));
    assert!(apply_decl(&mut s, "overflow-y", "scroll"));
    assert_eq!(s.overflow_x, OverflowMode::Visible, "overflow-x 保持");
    assert_eq!(s.overflow_y, OverflowMode::Scroll, "overflow-y longhand");
}

#[test]
fn invalid_overflow_preserves_both_axes() {
    let mut s = ResolvedStyle::default();
    s.overflow_x = OverflowMode::Scroll;
    s.overflow_y = OverflowMode::Auto;
    for (prop, value) in [
        ("overflow", "bogus"),
        ("overflow", "hidden bogus"),
        ("overflow", "visible hidden auto"),
        ("overflow", ""),
        ("overflow-x", "hidden auto"),
        ("overflow-y", "hidden auto"),
    ] {
        assert!(!apply_decl(&mut s, prop, value));
        assert_eq!(
            (s.overflow_x, s.overflow_y),
            (OverflowMode::Scroll, OverflowMode::Auto)
        );
    }
}

use super::parse_transform;
use crate::transform::Affine2Ext;

#[test]
fn parse_single_translate() {
    let t = parse_transform("translate(10px, 20px)").unwrap();
    let (x, y) = t.matrix.apply_point(0.0, 0.0);
    assert_eq!((x, y), (10.0, 20.0));
    assert!(t.matrix.is_pure_translation(), "纯 translate 是纯平移");
}

#[test]
fn parse_single_rotate_radians() {
    let t = parse_transform("rotate(90deg)").unwrap();
    let (x, y) = t.matrix.apply_point(1.0, 0.0);
    assert!(
        x.abs() < 1e-5 && (y - 1.0).abs() < 1e-5,
        "90deg rotate (1,0)→(0,1)"
    );
}

#[test]
fn parse_single_scale_uniform() {
    let t = parse_transform("scale(2)").unwrap();
    let (x, y) = t.matrix.apply_point(1.0, 1.0);
    assert_eq!((x, y), (2.0, 2.0), "scale(2) 双轴");
}

#[test]
fn parse_scale_non_uniform_compose_with_rotate_is_skew() {
    let t = parse_transform("scale(2, 1) rotate(45deg)").unwrap();
    assert!(
        !t.matrix.is_pure_translation(),
        "非均匀缩放∘旋转 = 剪切，非纯平移"
    );
}

#[test]
fn apply_decl_transform_sets_style() {
    use crate::style::resolved::ResolvedStyle;
    use crate::transform::Affine2Ext;
    let mut s = ResolvedStyle::default();
    let applied = super::apply_decl(&mut s, "transform", "rotate(45deg)");
    assert!(applied, "transform 被识别");
    assert!(
        !s.transform.compose().matrix.is_pure_translation(),
        "rotate 写进 style.transform"
    );
}

#[test]
fn parse_url_extracts_path() {
    use super::parse_url;
    assert_eq!(
        parse_url("url(icons/home.png)"),
        Some("icons/home.png".into())
    );
    assert_eq!(
        parse_url("url(\"icons/home.png\")"),
        Some("icons/home.png".into())
    );
    assert_eq!(
        parse_url("url('icons/home.png')"),
        Some("icons/home.png".into())
    );
    assert_eq!(
        parse_url("url( icons/home.png )"),
        Some("icons/home.png".into()),
        "容忍空格"
    );
    assert_eq!(parse_url("icons/home.png"), None, "非 url() 格式 → None");
    assert_eq!(parse_url("url()"), None, "空 url → None");
    assert_eq!(parse_url(""), None);
    assert_eq!(
        parse_url("url(')"),
        Some("'".to_string()),
        "自闭合单引号不 panic"
    );
    assert_eq!(
        parse_url("url(\")"),
        Some("\"".to_string()),
        "自闭合双引号不 panic"
    );
}

#[test]
fn apply_background_image_sets_field() {
    use crate::style::resolved::BackgroundSize;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "background-image",
        "url(icons/home.png)"
    ));
    assert_eq!(s.background_image.as_deref(), Some("icons/home.png"));
    assert_eq!(s.background_size, BackgroundSize::Auto);
}

#[test]
fn apply_background_size_modes() {
    use crate::style::resolved::BackgroundSize;
    for (val, mode) in [
        ("cover", BackgroundSize::Cover),
        ("contain", BackgroundSize::Contain),
        ("100%", BackgroundSize::Width),
        ("auto", BackgroundSize::Auto),
        ("100%  100%", BackgroundSize::Stretch),
    ] {
        let mut s = ResolvedStyle::default();
        assert!(
            apply_decl(&mut s, "background-size", val),
            "background-size:{} 被识别",
            val
        );
        assert_eq!(
            s.background_size, mode,
            "background-size:{} → {:?}",
            val, mode
        );
    }
}

#[test]
fn apply_background_size_invalid_ignored() {
    use crate::style::resolved::BackgroundSize;
    for val in ["stretch", "50px", "100% 50%", "cover contain"] {
        let mut s = ResolvedStyle::default();
        assert!(
            !apply_decl(&mut s, "background-size", val),
            "{} 围栏外 → false",
            val
        );
        assert_eq!(s.background_size, BackgroundSize::Auto, "{} 不改默认", val);
    }
}

#[test]
fn parse_radius_group_one_value() {
    let (g, d) = parse_radius_group("8px").unwrap();
    assert_eq!(g, [parse_lp("8px"); 4]);
    assert_eq!(d, [None; 4]);
}

#[test]
fn parse_radius_group_two_values() {
    let (g, d) = parse_radius_group("4px 12px").unwrap();
    assert_eq!(
        g,
        [
            parse_lp("4px"),
            parse_lp("12px"),
            parse_lp("4px"),
            parse_lp("12px")
        ]
    );
    assert_eq!(d, [None; 4]);
}

#[test]
fn parse_radius_group_percent() {
    let (g, d) = parse_radius_group("50%").unwrap();
    assert_eq!(g, [parse_lp("50%"); 4]);
    assert_eq!(d, [None; 4]);
}

#[test]
fn parse_radius_group_viewport_deferred() {
    let (g, d) = parse_radius_group("2vmin 8px").unwrap();
    assert_eq!(g[0], parse_lp("0px"));
    assert_eq!(g[1], parse_lp("8px"));
    assert!(matches!(
        d[0],
        Some(DeferredLength::Viewport(ViewportLen {
            value: 2.0,
            unit: ViewportUnit::Vmin
        }))
    ));
    assert_eq!(d[1], None);
    let (_, d) = parse_radius_group("env(safe-area-inset-top)").unwrap();
    assert!(matches!(
        d[0],
        Some(DeferredLength::SafeInset(SafeSide::Top))
    ));
}

#[test]
fn parse_radius_group_auto_rejected() {
    assert!(parse_radius_group("auto").is_none());
    assert!(parse_radius_group("inherit").is_none());
    assert!(parse_radius_group("initial").is_none());
    assert!(parse_radius_group("8px auto").is_none());
}

#[test]
fn parse_radius_group_garbage_rejected() {
    assert!(parse_radius_group("4px abc").is_none());
    assert!(parse_radius_group("").is_none());
}

#[test]
fn apply_border_radius_single() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border-radius", "8px"));
    for c in &s.border_radius.corners {
        assert_eq!(c.h, parse_lp("8px"));
        assert_eq!(c.v, parse_lp("8px"));
    }
}

#[test]
fn apply_border_radius_ellipse_syntax() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border-radius", "10px / 5px"));
    for c in &s.border_radius.corners {
        assert_eq!(c.h, parse_lp("10px"), "水平半径 10");
        assert_eq!(c.v, parse_lp("5px"), "垂直半径 5");
    }
}

#[test]
fn apply_border_radius_percent() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border-radius", "50%"));
    for c in &s.border_radius.corners {
        assert_eq!(c.h, LengthPercentage::percent(0.5));
        assert_eq!(c.v, LengthPercentage::percent(0.5));
    }
}

#[test]
fn apply_border_radius_invalid_returns_false() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "border-radius", "auto"));
    assert!(!apply_decl(&mut s, "border-radius", "8px / abc"));
    assert!(!apply_decl(&mut s, "border-radius", "8px /"));
    assert_eq!(s.border_radius, BorderRadius::default());
}

#[test]
fn apply_decl_filter_grayscale_sets_matrix() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "filter", "grayscale(1)"));
    let m = s.color_filter.expect("filter 设了 color_filter").matrix();
    assert!((m[0] - 0.2126).abs() < 1e-4);
    assert!((m[1] - 0.7152).abs() < 1e-4);
    assert!((m[2] - 0.0722).abs() < 1e-4);
}

#[test]
fn apply_decl_filter_none_clears() {
    let mut s = ResolvedStyle::default();
    s.color_filter = crate::style::color_filter::FilterList::parse("grayscale(1)");
    assert!(apply_decl(&mut s, "filter", "none"));
    assert!(s.color_filter.is_none(), "filter:none 清除 color_filter");
}

#[test]
fn apply_decl_filter_multi_function_concat() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "filter", "grayscale(1) brightness(1.2)"));
    let m = s.color_filter.expect("multi filter").matrix();
    assert!(m[4].abs() < 1e-4, "brightness 乘法无 offset → m[4]=0");
    assert!(
        (m[0] - 0.25512).abs() < 1e-4,
        "m[0] = grayscale luma × brightness = 0.2126×1.2"
    );
}

// CSS 按书写顺序执行滤镜。这里的矩阵积应为 hue × saturate。
#[test]
fn apply_decl_filter_multi_function_concat_order_matches_css() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "filter",
        "saturate(0.5) hue-rotate(90deg)"
    ));
    let got = s.color_filter.expect("multi filter").matrix();

    let sat = color_filter::saturate(0.5);
    let hue = color_filter::hue_rotate(90.0);
    let correct = color_filter::concat(&hue, &sat);
    let reversed = color_filter::concat(&sat, &hue);

    for i in 0..20 {
        assert!(
            (got[i] - correct[i]).abs() < 1e-5,
            "[{}] 应 = concat(hue, saturate)（CSS/fgui 顺序，新值左乘），got={}, expected={}",
            i,
            got[i],
            correct[i]
        );
    }
    assert!(
        (got[0] - reversed[0]).abs() > 1e-4 || (got[1] - reversed[1]).abs() > 1e-4,
        "顺序敏感：与反转矩阵（concat(saturate, hue)）应不同"
    );
}

#[test]
fn apply_decl_border_image_slice_four_values() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border-image-slice", "10 20 30 40"));
    assert_eq!(
        s.border_image_slice.source_pixels(100., 100.),
        [10., 20., 30., 40.]
    );
    assert!(!s.border_image_slice.fill);
    assert!(apply_decl(&mut s, "border-image-slice", "25% 0.5 fill"));
    assert_eq!(
        s.border_image_slice.source_pixels(96., 80.),
        [20., 0.5, 20., 0.5]
    );
    assert!(s.border_image_slice.fill);
    for bad in [
        "fill",
        "4px",
        "-2",
        "2 fill 4",
        "NaN",
        "10% 20% 30% 40% 50%",
    ] {
        assert!(!apply_decl(&mut s, "border-image-slice", bad), "{bad}");
    }
}

#[test]
fn apply_border_shorthand_sets_width_and_color() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border", "1px solid #3a3f55"));
    let c = s.border_color[0].expect("border 简写须解析 color");
    assert_eq!(c[0], 0x3a as f32 / 255.0);
    assert_eq!(c[1], 0x3f as f32 / 255.0);
    assert_eq!(c[2], 0x55 as f32 / 255.0);
    assert_eq!(c[3], 1.0);
    let ts = &s.taffy_style.border;
    assert_eq!(ts.top, LengthPercentage::length(1.0), "四边同宽");
    assert_eq!(ts.right, LengthPercentage::length(1.0));
    assert_eq!(ts.bottom, LengthPercentage::length(1.0));
    assert_eq!(ts.left, LengthPercentage::length(1.0));
}

#[test]
fn apply_border_shorthand_token_order_and_optional_color() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border", "2px"));
    assert_eq!(
        s.taffy_style.border.top,
        LengthPercentage::length(2.0),
        "border 简写四边同宽"
    );
    assert!(
        s.border_color[0].is_none(),
        "无 color token → 不设 border_color"
    );

    let mut s2 = ResolvedStyle::default();
    assert!(apply_decl(&mut s2, "border", "#ff0000 3px solid"));
    assert_eq!(
        s2.taffy_style.border.top,
        LengthPercentage::length(3.0),
        "color 在前时 width 仍解析"
    );
    let c = s2.border_color[0].expect("color 在前也解析");
    assert_eq!(c, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn apply_border_longhand_width_leaves_color_untouched() {
    let mut s = ResolvedStyle::default();
    s.border_color = [Some([0.5; 4]); 4];
    assert!(apply_decl(&mut s, "border-width", "4px"));
    assert_eq!(
        s.taffy_style.border.top,
        LengthPercentage::length(4.0),
        "border-width 设四边"
    );
    assert_eq!(
        s.border_color[0],
        Some([0.5; 4]),
        "border-width 不覆盖 border_color"
    );
}

#[test]
fn apply_border_width_four_values_sets_all_four_sides() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border-width", "1px 2px 3px 4px"));
    let ts = &s.taffy_style.border;
    assert_eq!(ts.top, LengthPercentage::length(1.0), "top=1");
    assert_eq!(ts.right, LengthPercentage::length(2.0), "right=2");
    assert_eq!(ts.bottom, LengthPercentage::length(3.0), "bottom=3");
    assert_eq!(ts.left, LengthPercentage::length(4.0), "left=4");
    assert!(
        s.border_color[0].is_none(),
        "border-width 只设 width，不碰 border_color"
    );
}

#[test]
fn transition_none_clears_and_empty_is_invalid() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "transition", ""));
    assert!(apply_decl(&mut s, "transition", "none"));
    assert!(
        s.transition.is_empty(),
        "空 transition 值 → 空 Vec，不设为默认 spec"
    );
}

#[test]
fn parse_transition_multiple_comma_specs() {
    let ts = parse_transition("background-color 0.3s ease-out, color 0.3s ease-out");
    assert_eq!(ts.len(), 2, "逗号分隔两个 spec");
    assert_eq!(ts[0].prop, Some(crate::tween::TweenProp::BgColor));
    assert!((ts[0].duration - 0.3).abs() < 1e-3);
    assert_eq!(ts[1].prop, Some(crate::tween::TweenProp::TextColor));
    assert!((ts[1].duration - 0.3).abs() < 1e-3);
}

#[test]
fn text_shadow_single_with_blur() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "text-shadow", "2px 2px 4px #000000"));
    assert_eq!(s.text_effects.len(), 1, "单阴影 → 1 effect");
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Shadow {
            ox,
            oy,
            blur,
            color,
        } => {
            assert!((ox - 2.0).abs() < 1e-4, "ox=2");
            assert!((oy - 2.0).abs() < 1e-4, "oy=2");
            assert!((blur - 4.0).abs() < 1e-4, "blur=4");
            assert_eq!(color, [0.0, 0.0, 0.0, 1.0], "color=#000000 → black");
        }
        _ => panic!("expected Shadow effect"),
    }
}

#[test]
fn text_shadow_without_blur() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "text-shadow", "3px 1px #ff0000"));
    assert_eq!(s.text_effects.len(), 1);
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Shadow {
            ox,
            oy,
            blur,
            color,
            ..
        } => {
            assert!((ox - 3.0).abs() < 1e-4);
            assert!((oy - 1.0).abs() < 1e-4);
            assert!((blur - 0.0).abs() < 1e-4, "blur 省略 → 0");
            assert_eq!(color, [1.0, 0.0, 0.0, 1.0]);
        }
        _ => panic!("expected Shadow"),
    }
}

#[test]
fn text_shadow_multiple_comma_separated() {
    let mut s = ResolvedStyle::default();
    assert!(
        apply_decl(
            &mut s,
            "text-shadow",
            "1px 1px 2px #ff0000, 3px 3px #0000ff"
        ),
        "合法多阴影应返 true"
    );
    assert_eq!(s.text_effects.len(), 2, "两段逗号 → 2 effect");
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Shadow { color, blur, .. } => {
            assert_eq!(color, [1.0, 0.0, 0.0, 1.0], "第一段红");
            assert!((blur - 2.0).abs() < 1e-4);
        }
        _ => panic!("第一段应为 Shadow"),
    }
    match s.text_effects[1] {
        crate::text::font_effect::FontEffect::Shadow { color, blur, .. } => {
            assert_eq!(color, [0.0, 0.0, 1.0, 1.0], "第二段蓝");
            assert!((blur - 0.0).abs() < 1e-4, "第二段无 blur → 0");
        }
        _ => panic!("第二段应为 Shadow"),
    }
}

#[test]
fn text_shadow_bare_numbers_no_px() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "text-shadow", "2 2 4 #000000"));
    assert_eq!(s.text_effects.len(), 1);
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Shadow { ox, oy, blur, .. } => {
            assert!((ox - 2.0).abs() < 1e-4);
            assert!((oy - 2.0).abs() < 1e-4);
            assert!((blur - 4.0).abs() < 1e-4);
        }
        _ => panic!("expected Shadow"),
    }
}

#[test]
fn text_shadow_named_color_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(
        !apply_decl(&mut s, "text-shadow", "2px 2px red"),
        "命名色 → 整条声明返 false（parse_color 不认命名色）"
    );
    assert!(s.text_effects.is_empty(), "非法声明不污染 text_effects");
}

#[test]
fn text_shadow_missing_color_uses_default_black() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "text-shadow", "2px 2px"));
    assert_eq!(s.text_effects.len(), 1);
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Shadow { color, .. } => {
            assert_eq!(color, [0.0, 0.0, 0.0, 1.0], "缺 color → 默认黑");
        }
        _ => panic!("expected Shadow"),
    }
}

#[test]
fn text_shadow_empty_value_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "text-shadow", ""));
    assert!(s.text_effects.is_empty());
}

#[test]
fn background_linear_gradient_2_stops_four_dirs() {
    for (val, expected_angle) in [
        ("to right", 90.0),
        ("to left", 270.0),
        ("to top", 0.0),
        ("to bottom", 180.0),
    ] {
        let mut s = ResolvedStyle::default();
        let decl = format!("linear-gradient({val}, #ff0000, #0000ff)");
        assert!(
            apply_decl(&mut s, "background", &decl),
            "background: {decl} 应返回 true"
        );
        let Gradient::Linear { angle_deg, stops } = s.background_gradient.expect("gradient 已设")
        else {
            panic!("关键字方向必须是 Linear");
        };
        assert!(
            (angle_deg - expected_angle).abs() < 1e-4,
            "{val} → {angle_deg}"
        );
        assert_eq!(stops.len(), 2);
        assert_eq!(stops[0].color, [1.0, 0.0, 0.0, 1.0], "首 stop=红 (#ff0000)");
        assert_eq!(stops[1].color, [0.0, 0.0, 1.0, 1.0], "末 stop=蓝 (#0000ff)");
    }
}

#[test]
fn background_image_linear_gradient_also_accepted() {
    let mut s = ResolvedStyle::default();
    assert!(
        apply_decl(
            &mut s,
            "background-image",
            "linear-gradient(to top, #00ff00, #000000)"
        ),
        "background-image: linear-gradient 应被接受"
    );
    let Gradient::Linear { angle_deg, .. } = s.background_gradient.as_ref().expect("gradient 已设")
    else {
        panic!()
    };
    assert!((angle_deg - 0.0).abs() < 1e-4);
    assert_eq!(
        s.background_gradient.as_ref().unwrap().stops()[0].color,
        [0.0, 1.0, 0.0, 1.0]
    );
}

#[test]
fn background_linear_gradient_multi_stop_accepted() {
    let mut s = ResolvedStyle::default();
    assert!(
        apply_decl(
            &mut s,
            "background",
            "linear-gradient(to right, #ff0000, rgba(0,255,0,0.5) 25%, #0000ff)"
        ),
        "多 stop 应被接受"
    );
    let Gradient::Linear { stops, .. } = s.background_gradient.expect("gradient 已设") else {
        panic!()
    };
    assert_eq!(stops.len(), 3);
    assert_eq!(stops[0].pos, 0.0, "首 stop 默认 0%");
    assert!((stops[1].pos - 0.25).abs() < 1e-5, "显式 25%");
    assert_eq!(stops[1].color, [0.0, 1.0, 0.0, 0.5]);
    assert_eq!(stops[2].pos, 1.0, "末 stop 默认 100%");
}

#[test]
fn background_linear_gradient_middle_defaults_to_midpoint() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "background",
        "linear-gradient(to bottom, #ff0000 20%, #00ff00, #0000ff 60%)"
    ));
    let Gradient::Linear { stops, .. } = s.background_gradient.expect("gradient 已设") else {
        panic!()
    };
    assert_eq!(stops.len(), 3);
    assert!((stops[0].pos - 0.2).abs() < 1e-5);
    assert!((stops[1].pos - 0.4).abs() < 1e-5, "20% 与 60% 的中点 = 40%");
    assert!((stops[2].pos - 0.6).abs() < 1e-5);
}

#[test]
fn background_linear_gradient_diagonal_angle_accepted() {
    for (decl_val, expect) in [("45deg", 45.0), ("137deg", 137.0), ("-90deg", -90.0)] {
        let mut s = ResolvedStyle::default();
        assert!(
            apply_decl(
                &mut s,
                "background",
                &format!("linear-gradient({decl_val}, #ff0000, #0000ff)")
            ),
            "{decl_val} 应被接受"
        );
        let Gradient::Linear { angle_deg, .. } = s.background_gradient.expect("gradient 已设")
        else {
            panic!()
        };
        assert!(
            (angle_deg - expect).abs() < 1e-4,
            "{decl_val} → {angle_deg}"
        );
    }
}

#[test]
fn background_linear_gradient_default_direction_is_to_bottom() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "background",
        "linear-gradient(#ff0000, #0000ff)"
    ));
    let Gradient::Linear { angle_deg, .. } = s.background_gradient.expect("gradient 已设") else {
        panic!()
    };
    assert!((angle_deg - 180.0).abs() < 1e-4);
}

#[test]
fn background_gradient_transparent_keyword() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "background",
        "linear-gradient(to right, #ff0000, transparent)"
    ));
    let stops = &s.background_gradient.as_ref().unwrap().stops();
    assert_eq!(stops[1].color, [0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn background_linear_gradient_named_color_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(
        !apply_decl(&mut s, "background", "linear-gradient(to right, red, blue)"),
        "命名色围栏外 → false"
    );
    assert!(s.background_gradient.is_none());
}

#[test]
fn background_linear_gradient_one_stop_accepted_as_solid() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "background",
        "linear-gradient(to right, #ff0000)"
    ));
    let Gradient::Linear { stops, .. } = s.background_gradient.expect("gradient 已设") else {
        panic!()
    };
    assert_eq!(stops.len(), 1);
    assert_eq!(stops[0].pos, 0.0);
}

#[test]
fn background_linear_gradient_nine_stops_rejected() {
    let mut s = ResolvedStyle::default();
    let stops = (0..9)
        .map(|i| format!("#0000{}0f", i))
        .collect::<Vec<_>>()
        .join(", ");
    assert!(
        !apply_decl(
            &mut s,
            "background",
            &format!("linear-gradient(to right, {stops})")
        ),
        "9 stops 围栏外 → false"
    );
    assert!(s.background_gradient.is_none());
}

#[test]
fn background_linear_gradient_corner_keyword_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(
        &mut s,
        "background",
        "linear-gradient(to top right, #ff0000, #0000ff)"
    ));
    assert!(s.background_gradient.is_none());
}

#[test]
fn background_radial_default_shape() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "background",
        "radial-gradient(#ff0000, #0000ff)"
    ));
    let Gradient::Radial {
        extent,
        shape,
        center,
        stops,
    } = s.background_gradient.expect("gradient 已设")
    else {
        panic!("radial-gradient 必须解析成 Radial")
    };
    assert!(matches!(extent, RadialExtent::FarthestCorner));
    assert_eq!(shape, RadialShape::Ellipse, "无 shape 关键字 → ellipse");
    assert_eq!(center, [GradCoord::Pct(0.5), GradCoord::Pct(0.5)]);
    assert_eq!(stops.len(), 2);
    assert_eq!(stops[0].pos, 0.0);
    assert_eq!(stops[1].pos, 1.0);
}

#[test]
fn background_radial_shape_and_size_keywords() {
    for (cfg, expect) in [
        ("circle", RadialExtent::FarthestCorner),
        ("circle closest-side", RadialExtent::ClosestSide),
        ("ellipse farthest-side", RadialExtent::FarthestSide),
        ("closest-corner", RadialExtent::ClosestCorner),
    ] {
        let mut s = ResolvedStyle::default();
        assert!(
            apply_decl(
                &mut s,
                "background",
                &format!("radial-gradient({cfg}, #ff0000, #0000ff)")
            ),
            "{cfg} 应被接受"
        );
        let Gradient::Radial { extent, .. } = s.background_gradient.expect("gradient 已设")
        else {
            panic!()
        };
        assert_eq!(extent, expect, "{cfg}");
    }
}

#[test]
fn background_radial_home_halo_syntax() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "background-image",
        "radial-gradient(1100px 560px at 82% -12%, rgba(95,180,212,0.10), transparent 60%)"
    ));
    let Gradient::Radial {
        extent,
        shape,
        center,
        stops,
    } = s.background_gradient.expect("gradient 已设")
    else {
        panic!()
    };
    assert_eq!(extent, RadialExtent::Explicit(Some(1100.0), Some(560.0)));
    assert_eq!(shape, RadialShape::Ellipse, "双长度显式椭圆");
    assert_eq!(center, [GradCoord::Pct(0.82), GradCoord::Pct(-0.12)]);
    assert_eq!(stops.len(), 2);
    assert_eq!(
        stops[0].color,
        [95.0 / 255.0, 180.0 / 255.0, 212.0 / 255.0, 0.10]
    );
    assert_eq!(stops[1].color, [0.0; 4]);
    assert!((stops[1].pos - 0.6).abs() < 1e-5);
}

#[test]
fn background_radial_single_length_is_circle() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "background",
        "radial-gradient(100px at 30% 40px, #ff0000, #0000ff)"
    ));
    let Gradient::Radial { extent, center, .. } = s.background_gradient.expect("gradient 已设")
    else {
        panic!()
    };
    assert_eq!(extent, RadialExtent::Explicit(Some(100.0), None));
    assert_eq!(center, [GradCoord::Pct(0.3), GradCoord::Px(40.0)]);
}

#[test]
fn background_radial_malformed_rejected() {
    for bad in [
        "radial-gradient(to right, #ff0000, #0000ff)",
        "radial-gradient(circle at, #ff0000, #0000ff)",
        "radial-gradient(circle 50%, #ff0000, #0000ff)",
        "radial-gradient(#ff0000, red)",
    ] {
        let mut s = ResolvedStyle::default();
        assert!(!apply_decl(&mut s, "background", bad), "{bad} → false");
        assert!(s.background_gradient.is_none(), "{bad} 不设 gradient");
    }
}

#[test]
fn background_conic_and_repeating_rejected() {
    for bad in [
        "conic-gradient(#ff0000, #0000ff)",
        "repeating-linear-gradient(to right, #ff0000, #0000ff)",
        "repeating-radial-gradient(#ff0000, #0000ff)",
    ] {
        let mut s = ResolvedStyle::default();
        assert!(!apply_decl(&mut s, "background", bad), "{bad} → false");
        assert!(s.background_gradient.is_none());
    }
}

#[test]
fn background_shorthand_url_and_color_supported() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "background", "url(a.png)"));
    assert_eq!(s.background_image.as_deref(), Some("a.png"));

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "background", "#ff0000"));
    assert_eq!(s.background_color, Some([1.0, 0.0, 0.0, 1.0]));
}

#[test]
fn background_shorthand_named_color_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "background", "red"));
    assert!(s.background_gradient.is_none());
    assert!(s.background_image.is_none());
    assert!(
        s.background_color.is_none(),
        "无法解析的值不影响 background_color"
    );
}

#[test]
fn text_stroke_single_with_color() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "-webkit-text-stroke", "2px #000000"));
    assert_eq!(s.text_effects.len(), 1, "单 stroke → 1 effect");
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Stroke { w, color } => {
            assert!((w - 2.0).abs() < 1e-4, "w=2");
            assert_eq!(color, [0.0, 0.0, 0.0, 1.0], "color=#000000 → black");
        }
        _ => panic!("expected Stroke effect"),
    }
}

#[test]
fn text_stroke_bare_number_no_px() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "-webkit-text-stroke", "3 #ff0000"));
    assert_eq!(s.text_effects.len(), 1);
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Stroke { w, color } => {
            assert!((w - 3.0).abs() < 1e-4);
            assert_eq!(color, [1.0, 0.0, 0.0, 1.0]);
        }
        _ => panic!("expected Stroke"),
    }
}

#[test]
fn text_stroke_named_color_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(
        !apply_decl(&mut s, "-webkit-text-stroke", "2px red"),
        "命名色 → 整条声明返 false"
    );
    assert!(s.text_effects.is_empty(), "非法声明不污染 text_effects");
}

#[test]
fn text_stroke_empty_value_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "-webkit-text-stroke", ""));
    assert!(s.text_effects.is_empty());
}

#[test]
fn text_stroke_and_shadow_can_coexist() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "text-shadow", "2px 2px 4px #ff0000"));
    assert!(apply_decl(&mut s, "-webkit-text-stroke", "2px #0000ff"));
    assert_eq!(s.text_effects.len(), 2, "shadow + stroke = 2 effects");
    assert!(matches!(
        s.text_effects[0],
        crate::text::font_effect::FontEffect::Shadow { .. }
    ));
    assert!(matches!(
        s.text_effects[1],
        crate::text::font_effect::FontEffect::Stroke { .. }
    ));
}

#[test]
fn clearing_a_glyph_effect_preserves_the_other_paint_layers() {
    let mut style = ResolvedStyle::default();
    assert!(apply_decl(&mut style, "-webkit-text-stroke", "2px #abc"));
    assert!(apply_decl(
        &mut style,
        "font-effect",
        "glow(3px rgba(255, 0, 0, 0.5)), blur(2px)"
    ));
    assert!(apply_decl(&mut style, "text-shadow", "2px 3px #333"));
    assert_eq!(style.text_effects.len(), 4);
    let before = style.text_effects.clone();
    for invalid in ["blur(-1px)", "glow(3px bad-color)", "blur(2px), typo(4px)"] {
        assert!(!apply_decl(&mut style, "font-effect", invalid));
        assert_eq!(style.text_effects, before);
    }
    assert!(apply_decl(&mut style, "font-effect", "none"));
    assert!(apply_decl(&mut style, "text-shadow", "none"));
    assert_eq!(style.text_effects.len(), 1);
    assert_eq!(style.text_effects[0].property(), "-webkit-text-stroke");
}

#[test]
fn font_effect_glow_with_color() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "font-effect", "glow(3px #ee9900)"));
    assert_eq!(s.text_effects.len(), 1, "单 glow → 1 effect");
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Glow { w, color } => {
            assert!((w - 3.0).abs() < 1e-4, "w=3");
            assert_eq!(color, [0xee as f32 / 255.0, 0x99 as f32 / 255.0, 0.0, 1.0]);
        }
        _ => panic!("expected Glow effect"),
    }
}

#[test]
fn font_effect_glow_without_color_defaults_white() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "font-effect", "glow(2px)"));
    assert_eq!(s.text_effects.len(), 1);
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Glow { w, color } => {
            assert!((w - 2.0).abs() < 1e-4);
            assert_eq!(color, [1.0, 1.0, 1.0, 1.0], "缺 color → 默认白");
        }
        _ => panic!("expected Glow"),
    }
}

#[test]
fn font_effect_blur() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "font-effect", "blur(2px)"));
    assert_eq!(s.text_effects.len(), 1);
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Blur { w } => {
            assert!((w - 2.0).abs() < 1e-4, "w=2");
        }
        _ => panic!("expected Blur effect"),
    }
}

#[test]
fn font_effect_comma_multiple() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "font-effect",
        "glow(3px #ee9900), blur(2px)"
    ));
    assert_eq!(s.text_effects.len(), 2, "两段逗号 → 2 effect");
    assert!(matches!(
        s.text_effects[0],
        crate::text::font_effect::FontEffect::Glow { .. }
    ));
    assert!(matches!(
        s.text_effects[1],
        crate::text::font_effect::FontEffect::Blur { .. }
    ));
}

#[test]
fn font_effect_unknown_type_ignored() {
    let mut s = ResolvedStyle::default();
    assert!(
        !apply_decl(&mut s, "font-effect", "unknown(3px #ee9900)"),
        "未知 type → 返 false（无有效 effect 入列）"
    );
    assert!(s.text_effects.is_empty(), "未知 type 不污染 text_effects");
}

#[test]
fn font_effect_glow_with_later_shadow_and_stroke() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "text-shadow", "2px 2px #000000"));
    assert!(apply_decl(&mut s, "-webkit-text-stroke", "1px #ff0000"));
    assert!(apply_decl(&mut s, "font-effect", "glow(3px #ee9900)"));
    assert_eq!(
        s.text_effects.len(),
        3,
        "shadow + stroke + glow = 3 effects"
    );
    assert!(matches!(
        s.text_effects[0],
        crate::text::font_effect::FontEffect::Shadow { .. }
    ));
    assert!(matches!(
        s.text_effects[1],
        crate::text::font_effect::FontEffect::Stroke { .. }
    ));
    assert!(matches!(
        s.text_effects[2],
        crate::text::font_effect::FontEffect::Glow { .. }
    ));
}

#[test]
fn font_effect_glow_before_shadow_retains_both() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "font-effect", "glow(3px #ee9900)"));
    assert!(apply_decl(&mut s, "text-shadow", "2px 2px #000000"));
    assert_eq!(
        s.text_effects.len(),
        2,
        "glow (first) + shadow (later) = 2 effects"
    );
    assert!(matches!(
        s.text_effects[0],
        crate::text::font_effect::FontEffect::Glow { .. }
    ));
    assert!(matches!(
        s.text_effects[1],
        crate::text::font_effect::FontEffect::Shadow { .. }
    ));
}

#[test]
fn font_effect_percent_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(
        !apply_decl(&mut s, "font-effect", "glow(50% #fff)"),
        "glow(50% #fff) → 拒（% 非法）"
    );
    assert!(
        s.text_effects.is_empty(),
        "glow % reject 不污染 text_effects"
    );
    assert!(
        !apply_decl(&mut s, "font-effect", "blur(50%)"),
        "blur(50%) → 拒（% 非法）"
    );
    assert!(s.text_effects.is_empty());
}

#[test]
fn font_effect_bare_number_no_px() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "font-effect", "glow(3 #ff0000)"));
    assert_eq!(s.text_effects.len(), 1);
    match s.text_effects[0] {
        crate::text::font_effect::FontEffect::Glow { w, color } => {
            assert!((w - 3.0).abs() < 1e-4);
            assert_eq!(color, [1.0, 0.0, 0.0, 1.0]);
        }
        _ => panic!("expected Glow"),
    }
}

#[test]
fn filter_invert_partial_produces_non_identity_matrix() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "filter", "invert(0.3)"));
    let m = s
        .color_filter
        .expect("invert(0.3) 设了 color_filter")
        .matrix();

    let x = 0.3;
    let expected_diag = 1.0 - 2.0 * x;
    assert!(
        (m[0] - expected_diag).abs() < 1e-5,
        "invert(0.3) diag 应 = 1-2x = 0.4, got {}",
        m[0]
    );
    assert!((m[4] - x).abs() < 1e-5, "invert(0.3) offset 应 = x = 0.3");
    assert!(m[0] > 0.0, "invert(0.3) 不是全反相（全反相 diag=-1.0）");
    assert!(m[0] != 1.0 || m[4] != 0.0, "invert(0.3) 不是单位矩阵");
}

#[test]
fn filter_invert_full_produces_full_invert() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "filter", "invert(1)"));
    let m = s
        .color_filter
        .expect("invert(1) 设了 color_filter")
        .matrix();

    assert_eq!(m[0], -1.0, "全反相 diag r = -1");
    assert_eq!(m[6], -1.0, "全反相 diag g = -1");
    assert_eq!(m[12], -1.0, "全反相 diag b = -1");
    assert_eq!(m[4], 1.0, "全反相 offset = 1");
}

#[test]
fn filter_invert_zero_is_identity() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "filter", "invert(0)"));
    let m = s
        .color_filter
        .expect("invert(0) 设了 color_filter")
        .matrix();

    assert_eq!(m[0], 1.0, "diag = 1");
    assert_eq!(m[4], 0.0, "offset = 0");
    assert_eq!(&m, &color_filter::IDENTITY, "invert(0) = IDENTITY");
}

#[test]
fn letter_spacing_em_is_rejected() {
    let mut s = ResolvedStyle::default();
    s.letter_spacing = 5.0;
    assert!(
        !apply_decl(&mut s, "letter-spacing", "0.1em"),
        "letter-spacing:0.1em → false（em 围栏外）"
    );
    assert_eq!(s.letter_spacing, 5.0, "拒收时不污染既有 letter_spacing");
}

#[test]
fn letter_spacing_rem_is_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(
        !apply_decl(&mut s, "letter-spacing", "1rem"),
        "letter-spacing:1rem → false"
    );
    assert_eq!(s.letter_spacing, 0.0, "拒收时保持默认 0");
}

#[test]
fn letter_spacing_px_is_accepted() {
    let mut s = ResolvedStyle::default();
    assert!(
        apply_decl(&mut s, "letter-spacing", "2px"),
        "letter-spacing:2px → true"
    );
    assert!(
        (s.letter_spacing - 2.0).abs() < 1e-5,
        "letter-spacing = 2.0"
    );
}

#[test]
fn apply_border_side_longhands_set_one_side_only() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border-bottom", "1px solid #3a3f55"));
    let ts = &s.taffy_style.border;
    assert_eq!(ts.bottom, LengthPercentage::length(1.0), "bottom 设了");
    assert_eq!(ts.top, LengthPercentage::length(0.0), "top 不动（默认 0）");
    assert_eq!(ts.left, LengthPercentage::length(0.0));
    assert_eq!(ts.right, LengthPercentage::length(0.0));
    let c = s.border_color[2].expect("单边 color 解析");
    assert_eq!(c[0], 0x3a as f32 / 255.0);

    assert!(apply_decl(&mut s, "border-top", "4px solid #e0e0e0"));
    assert_eq!(s.taffy_style.border.top, LengthPercentage::length(4.0));
    assert_eq!(
        s.taffy_style.border.bottom,
        LengthPercentage::length(1.0),
        "bottom 不被覆盖"
    );
}

#[test]
fn apply_border_side_longhand_rejects_non_px() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "border-bottom", "1em solid red"));
    assert_eq!(
        s.taffy_style.border.bottom,
        LengthPercentage::length(0.0),
        "失败不设值"
    );
    assert!(s.border_color[0].is_none(), "失败不设 color");
}

#[test]
fn apply_border_side_longhand_optional_color() {
    let mut s = ResolvedStyle::default();
    s.border_color = [Some([0.5; 4]); 4];
    assert!(apply_decl(&mut s, "border-bottom", "1px"));
    assert_eq!(s.taffy_style.border.bottom, LengthPercentage::length(1.0));
    assert_eq!(s.border_color[0], Some([0.5; 4]), "无 color token 不覆盖");
}

#[test]
fn apply_border_style_longhand() {
    use crate::style::resolved::BorderStyle;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border-style", "solid"));
    assert_eq!(s.border_style[0], BorderStyle::Solid);
}

#[test]
fn apply_border_shorthand_captures_style() {
    use crate::style::resolved::BorderStyle;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border", "2px solid #ff0000"));
    assert_eq!(s.border_style[0], BorderStyle::Solid);
    assert_eq!(s.border_color[0], Some([1.0, 0.0, 0.0, 1.0]));
    let bw = &s.taffy_style.border;
    assert!((resolve_lp_for_test(bw.left) - 2.0).abs() < 0.01);
}

#[test]
fn apply_border_no_style_keeps_none() {
    use crate::style::resolved::BorderStyle;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border", "2px #ff0000"));
    assert_eq!(s.border_style[0], BorderStyle::None);
}

#[test]
fn flex_shorthand_single_value() {
    use taffy::style::Dimension;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "flex", "1"));
    assert!((s.taffy_style.flex_grow - 1.0).abs() < 0.01);
    assert!((s.taffy_style.flex_shrink - 1.0).abs() < 0.01);
    assert_eq!(
        s.taffy_style.flex_basis,
        Dimension::percent(0.0),
        "单 number → basis=0%（CSS 规范）"
    );
}

#[test]
fn flex_shorthand_three_values() {
    use taffy::style::Dimension;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "flex", "2 0 100px"));
    assert!((s.taffy_style.flex_grow - 2.0).abs() < 0.01);
    assert!((s.taffy_style.flex_shrink - 0.0).abs() < 0.01);
    assert_eq!(
        s.taffy_style.flex_basis,
        Dimension::length(100.0),
        "basis=100px"
    );
}

#[test]
fn flex_shorthand_two_values_basis_percent() {
    use taffy::style::Dimension;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "flex", "1 50%"));
    assert!((s.taffy_style.flex_grow - 1.0).abs() < 0.01);
    assert!(
        (s.taffy_style.flex_shrink - 1.0).abs() < 0.01,
        "basis 形态时 shrink 默认 1"
    );
    assert_eq!(
        s.taffy_style.flex_basis,
        Dimension::percent(0.5),
        "basis=50%"
    );
}

#[test]
fn flex_shorthand_two_values_basis_auto() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "flex", "1 auto"));
    assert!((s.taffy_style.flex_grow - 1.0).abs() < 0.01);
    assert!((s.taffy_style.flex_shrink - 1.0).abs() < 0.01);
    assert!(s.taffy_style.flex_basis.is_auto(), "basis=auto");
}

#[test]
fn flex_shorthand_two_values_grow_shrink() {
    use taffy::style::Dimension;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "flex", "2 0"));
    assert!((s.taffy_style.flex_grow - 2.0).abs() < 0.01);
    assert!((s.taffy_style.flex_shrink - 0.0).abs() < 0.01);
    assert_eq!(s.taffy_style.flex_basis, Dimension::percent(0.0));
}

#[test]
fn flex_shorthand_auto_keyword() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "flex", "auto"));
    assert!((s.taffy_style.flex_grow - 1.0).abs() < 0.01);
    assert!((s.taffy_style.flex_shrink - 1.0).abs() < 0.01);
    assert!(s.taffy_style.flex_basis.is_auto());
}

#[test]
fn flex_shorthand_invalid_values_rejected() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "flex", "abc"));
    assert!(!apply_decl(&mut s, "flex", "abc 2"));
    assert!(!apply_decl(&mut s, "flex", "1 xyz"));
    assert!(!apply_decl(&mut s, "flex", "1 xyz 100px"));
    assert!(!apply_decl(&mut s, "flex", "1 1 5"));
}

#[test]
fn background_shorthand_color() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "background", "#ff0000"));
    assert_eq!(s.background_color, Some([1.0, 0.0, 0.0, 1.0]));
}

#[test]
fn align_content_longhand_applies() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "align-content", "center"));
    assert_eq!(
        s.taffy_style.align_content,
        Some(taffy::AlignContent::CENTER)
    );
}

#[test]
fn align_content_stretch_not_downgraded() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "align-content", "stretch"));
    assert_eq!(
        s.taffy_style.align_content,
        Some(taffy::AlignContent::STRETCH)
    );
}

#[test]
fn align_content_all_schema_keywords_map() {
    for (input, expected) in [
        ("flex-start", taffy::AlignContent::FLEX_START),
        ("center", taffy::AlignContent::CENTER),
        ("flex-end", taffy::AlignContent::FLEX_END),
        ("stretch", taffy::AlignContent::STRETCH),
        ("space-between", taffy::AlignContent::SPACE_BETWEEN),
        ("space-around", taffy::AlignContent::SPACE_AROUND),
        ("space-evenly", taffy::AlignContent::SPACE_EVENLY),
    ] {
        let mut s = ResolvedStyle::default();
        assert!(
            apply_decl(&mut s, "align-content", input),
            "{input} 应被识别"
        );
        assert_eq!(
            s.taffy_style.align_content,
            Some(expected),
            "align-content: {input} 映射错误"
        );
    }
}

#[test]
fn row_gap_longhand_applies() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "row-gap", "10px"));
    assert!((resolve_lp_for_test(s.taffy_style.gap.height) - 10.0).abs() < 0.01);
}

#[test]
fn row_column_gap_accept_bare_number() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "row-gap", "0"), "row-gap:0 应被接受");
    assert!((resolve_lp_for_test(s.taffy_style.gap.height) - 0.0).abs() < 0.01);

    let mut s = ResolvedStyle::default();
    assert!(
        apply_decl(&mut s, "column-gap", "10"),
        "column-gap:10 应被接受"
    );
    assert!((resolve_lp_for_test(s.taffy_style.gap.width) - 10.0).abs() < 0.01);

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "column-gap", "10px"));
    assert!((resolve_lp_for_test(s.taffy_style.gap.width) - 10.0).abs() < 0.01);
}

fn resolve_lp_for_test(lp: taffy::style::LengthPercentage) -> f32 {
    let cl = lp.into_raw();
    cl.value()
}

#[test]
fn caret_color_applies() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "caret-color", "#ff0000"));
    assert_eq!(s.caret_color, Some([1.0, 0.0, 0.0, 1.0]));
}

#[test]
fn selection_background_applies() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "selection-background", "#00ff00"));
    assert_eq!(s.selection_background, Some([0.0, 1.0, 0.0, 1.0]));
}

#[test]
fn selection_color_applies() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "selection-color", "#0000ff"));
    assert_eq!(s.selection_color, Some([0.0, 0.0, 1.0, 1.0]));
}

#[test]
fn caret_selection_bad_color_falls_to_none() {
    let mut s = ResolvedStyle::default();
    assert!(
        apply_decl(&mut s, "caret-color", "notacolor"),
        "bad color returns true (same as background-color convention)"
    );
    assert!(
        apply_decl(&mut s, "selection-background", "bogus"),
        "bad color returns true"
    );
    assert!(s.caret_color.is_none(), "bad color → None");
    assert!(s.selection_background.is_none(), "bad color → None");
}

#[test]
fn box_shadow_multilayer_inset_blur() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "box-shadow",
        "0 0 0 1px rgba(95,180,212,0.5), inset 0 1px 0 rgba(255,255,255,0.06)"
    ));
    assert_eq!(s.box_shadow.len(), 2);
    assert!(!s.box_shadow[0].inset);
    assert_eq!(s.box_shadow[0].spread, 1.0);
    assert_eq!(s.box_shadow[0].blur, 0.0);
    assert_eq!(
        s.box_shadow[0].color,
        [95.0 / 255.0, 180.0 / 255.0, 212.0 / 255.0, 0.5]
    );
    assert!(s.box_shadow[1].inset);
    assert_eq!(s.box_shadow[1].oy, 1.0);
    assert_eq!(s.box_shadow[1].blur, 0.0);
}

#[test]
fn box_shadow_blur_spread_spaced_rgba() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "box-shadow",
        "0 8px 26px rgba(95, 180, 212, 0.5)"
    ));
    assert_eq!(s.box_shadow.len(), 1);
    assert_eq!(s.box_shadow[0].blur, 26.0);
    assert_eq!(s.box_shadow[0].spread, 0.0);
    assert_eq!(
        s.box_shadow[0].color,
        [95.0 / 255.0, 180.0 / 255.0, 212.0 / 255.0, 0.5]
    );
}

#[test]
fn box_shadow_inset_trailing_keyword() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "box-shadow", "0 0 0 1px #fff inset"));
    assert!(s.box_shadow[0].inset);
}

#[test]
fn box_shadow_illegal_returns_false() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "box-shadow", "10px"), "<2 数值 → false");
    assert!(
        !apply_decl(&mut s, "box-shadow", "0 0 0 notacolor"),
        "bad color → false"
    );
    assert!(s.box_shadow.is_empty());
}

fn layers(n: usize, prefix: &str) -> String {
    std::iter::repeat_n(format!("{prefix} 1px 1px #000"), n)
        .collect::<Vec<_>>()
        .join(", ")
}

#[test]
fn box_shadow_layer_cap_rejects_over_limit() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "box-shadow", &layers(8, "inset 0")));
    assert_eq!(s.box_shadow.len(), 8);
    assert!(apply_decl(&mut s, "box-shadow", &layers(4, "0")));
    assert_eq!(s.box_shadow.len(), 4);
    assert!(
        !apply_decl(&mut s, "box-shadow", &layers(9, "inset 0")),
        "9th inset layer overflows the synth-id encoding"
    );
    assert!(
        !apply_decl(&mut s, "box-shadow", &layers(5, "0")),
        "5th outer layer overflows the synth-id encoding"
    );
    let mixed_ok = format!("{}, {}", layers(6, "inset 0"), layers(3, "0"));
    assert!(apply_decl(&mut s, "box-shadow", &mixed_ok));
    assert_eq!(s.box_shadow.len(), 9);
    let mixed_bad = format!("{}, {}", layers(8, "inset 0"), layers(5, "0"));
    assert!(!apply_decl(&mut s, "box-shadow", &mixed_bad));
    assert_eq!(s.box_shadow.len(), 9, "rejected decl keeps prior value");
}

#[test]
fn box_shadow_none_clears_prior() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "box-shadow", "0 8px 4px #000"));
    assert_eq!(s.box_shadow.len(), 1);
    assert!(apply_decl(&mut s, "box-shadow", "none"));
    assert!(s.box_shadow.is_empty(), "none clears prior shadows");
    assert!(apply_decl(&mut s, "box-shadow", "0 4px 2px #000"));
    assert_eq!(s.box_shadow.len(), 1);
    assert!(apply_decl(&mut s, "box-shadow", "NONE"));
    assert!(s.box_shadow.is_empty(), "NONE clears prior shadows");
}

#[test]
fn aspect_ratio_parses_ratio_and_number_and_auto() {
    let mut s = ResolvedStyle::default();

    assert!(apply_decl(&mut s, "aspect-ratio", "16/9"));
    assert!((s.taffy_style.aspect_ratio.unwrap() - 16.0 / 9.0).abs() < 1e-4);

    assert!(apply_decl(&mut s, "aspect-ratio", "1.5"));
    assert!((s.taffy_style.aspect_ratio.unwrap() - 1.5).abs() < 1e-4);

    assert!(apply_decl(&mut s, "aspect-ratio", "1"));
    assert!(apply_decl(&mut s, "aspect-ratio", "auto"));
    assert!(s.taffy_style.aspect_ratio.is_none());
}

#[test]
fn aspect_ratio_rejects_garbage_not_silent() {
    let mut s = ResolvedStyle::default();
    assert!(!apply_decl(&mut s, "aspect-ratio", "abc"));
    assert!(!apply_decl(&mut s, "aspect-ratio", "16/0"));
    assert!(s.taffy_style.aspect_ratio.is_none());
}

#[test]
fn font_family_takes_first_name_stripping_quotes() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(
        &mut s,
        "font-family",
        "\"JetBrainsMono\",monospace"
    ));
    assert_eq!(s.font_family.as_deref(), Some("JetBrainsMono"));
    assert!(apply_decl(&mut s, "font-family", "serif"));
    assert_eq!(s.font_family.as_deref(), Some("serif"));
    assert!(apply_decl(
        &mut s,
        "font-family",
        "'PressStart2P' , monospace"
    ));
    assert_eq!(s.font_family.as_deref(), Some("PressStart2P"));
}

#[test]
fn z_index_parses_integer_and_falls_back_to_zero() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "z-index", "5"));
    assert_eq!(s.z_index, 5);
    assert!(apply_decl(&mut s, "z-index", "-3"));
    assert_eq!(s.z_index, -3);
    assert!(apply_decl(&mut s, "z-index", "auto"));
    assert_eq!(s.z_index, 0);
    assert!(apply_decl(&mut s, "z-index", "bogus"));
    assert_eq!(s.z_index, 0);
}

#[test]
fn animation_longhands_broadcast_and_compose_with_shorthand() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "animation", "fade .3s, slide .5s"));
    assert_eq!(s.animation.len(), 2);
    assert!(apply_decl(&mut s, "animation-duration", "2s"));
    assert!(s.animation.iter().all(|a| a.duration == 2.0));
    assert!(apply_decl(&mut s, "animation-timing-function", "linear"));
    assert!(s
        .animation
        .iter()
        .all(|a| a.timing_function == crate::tween::Ease::Linear));
    assert!(apply_decl(&mut s, "animation-iteration-count", "infinite"));
    assert!(s.animation.iter().all(|a| a.iteration_count.is_none()));
    assert!(apply_decl(&mut s, "animation-direction", "alternate"));
    assert!(apply_decl(&mut s, "animation-fill-mode", "forwards"));
    assert!(apply_decl(&mut s, "animation-play-state", "paused"));
    assert!(apply_decl(&mut s, "animation-delay", ".1s"));
    assert_eq!(s.animation[0].delay, 0.1);

    let mut s2 = ResolvedStyle::default();
    assert!(apply_decl(&mut s2, "animation-duration", ".4s"));
    assert_eq!(s2.animation.len(), 1);
    assert_eq!(s2.animation[0].name, "");
    assert_eq!(s2.animation[0].duration, 0.4);
    assert!(apply_decl(&mut s2, "animation-name", "pop"));
    assert_eq!(s2.animation[0].name, "pop");

    assert!(apply_decl(&mut s2, "animation-name", "none"));
    assert!(s2.animation.is_empty());
    assert!(!apply_decl(&mut s2, "animation-duration", ".4s, .8s"));
    assert!(!apply_decl(&mut s2, "animation-direction", "bogus"));
    assert!(!apply_decl(&mut s2, "animation-name", "123bad"));
}

#[test]
fn animation_longhand_nameless_spec_skipped_by_player_sync() {
    use crate::scene::node::{Node, Scene};
    use crate::style::dynamic::sync_animation_players;
    use crate::style::resolved::{
        AnimationDirection, AnimationFillMode, AnimationPlayState, AnimationSpec,
    };
    let initial = |name: &str| AnimationSpec {
        name: name.to_string(),
        duration: 0.4,
        delay: 0.0,
        iteration_count: Some(1),
        direction: AnimationDirection::Normal,
        fill_mode: AnimationFillMode::None,
        timing_function: crate::tween::Ease::CubicOut,
        play_state: AnimationPlayState::Running,
    };
    let mut root = Node::default();
    root.style.animation = vec![initial(""), initial("pop")];
    let mut scene = Scene::from_nodes(vec![root], vec![]);
    let root_id = scene.roots[0];
    scene.keyframes.insert(
        "pop".into(),
        crate::scene::animation::KeyframesRule {
            name: "pop".into(),
            stops: vec![
                crate::scene::animation::KeyframeStop {
                    selector: crate::scene::animation::KeyframeStopSelector::From,
                    props: crate::scene::animation::AnimatableProps {
                        opacity: Some(0.0),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
                crate::scene::animation::KeyframeStop {
                    selector: crate::scene::animation::KeyframeStopSelector::To,
                    props: crate::scene::animation::AnimatableProps {
                        opacity: Some(1.0),
                        ..Default::default()
                    },
                    timing: None,
                    hook: None,
                },
            ],
        },
    );
    sync_animation_players(&mut scene);
    let named: Vec<_> = scene
        .players
        .values()
        .filter(|p| p.node == root_id)
        .collect();
    assert_eq!(named.len(), 1, "只建 name=pop 的 player：{:?}", named.len());
    assert_eq!(named[0].spec.name, "pop");
}

#[test]
fn viewport_units_parse_into_parallel_slots() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "width", "50vw"));
    assert_eq!(
        s.viewport.width,
        Some(DeferredLength::Viewport(ViewportLen {
            value: 50.0,
            unit: ViewportUnit::Vw
        }))
    );
    assert_eq!(s.taffy_style.size.width, Dimension::length(0.0));
    assert!(apply_decl(&mut s, "min-height", "10vmin"));
    assert_eq!(
        s.viewport.min_height.map(|v| match v {
            DeferredLength::Viewport(v) => Some(v.unit),
            _ => None,
        }),
        Some(Some(ViewportUnit::Vmin))
    );
    assert!(apply_decl(&mut s, "max-width", "2.5vmax"));
    assert_eq!(
        s.viewport.max_width.map(|v| match v {
            DeferredLength::Viewport(v) => Some(v.value),
            _ => None,
        }),
        Some(Some(2.5))
    );
    assert!(apply_decl(&mut s, "top", "5vh"));
    assert_eq!(
        s.viewport.inset[0].map(|v| match v {
            DeferredLength::Viewport(v) => Some((v.value, v.unit)),
            _ => None,
        }),
        Some(Some((5.0, ViewportUnit::Vh)))
    );
    assert!(apply_decl(&mut s, "width", "100px"));
    assert_eq!(s.viewport.width, None);
    assert_eq!(s.taffy_style.size.width, Dimension::length(100.0));
    assert!(apply_decl(&mut s, "height", "auto"));
    assert_eq!(s.viewport.height, None);
}

#[test]
fn viewport_margin_mixed_tokens() {
    use taffy::style::LengthPercentageAuto;
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "margin", "2vh auto"));
    let vh2 = || {
        DeferredLength::Viewport(ViewportLen {
            value: 2.0,
            unit: ViewportUnit::Vh,
        })
    };
    assert_eq!(s.viewport.margin, [Some(vh2()), None, Some(vh2()), None]);
    assert_eq!(s.taffy_style.margin.top, LengthPercentageAuto::length(0.0));
    assert_eq!(s.taffy_style.margin.left, LengthPercentageAuto::auto());
    assert!(apply_decl(&mut s, "margin-left", "1vw"));
    assert!(matches!(
        s.viewport.margin[3],
        Some(DeferredLength::Viewport(ViewportLen {
            value: 1.0,
            unit: ViewportUnit::Vw
        }))
    ));
    assert!(apply_decl(&mut s, "margin-left", "8px"));
    assert_eq!(s.viewport.margin[3], None);
    assert_eq!(s.taffy_style.margin.left, LengthPercentageAuto::length(8.0));
}

#[test]
fn deferred_lengths_on_all_length_channels() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "padding", "10vw"));
    assert!(matches!(
        s.viewport.padding[0],
        Some(DeferredLength::Viewport(ViewportLen {
            value: 10.0,
            unit: ViewportUnit::Vw
        }))
    ));
    assert!(apply_decl(&mut s, "gap", "1vh"));
    assert!(matches!(
        s.viewport.row_gap,
        Some(DeferredLength::Viewport(_))
    ));
    assert!(apply_decl(&mut s, "padding-top", "3vmin"));
    assert!(matches!(
        s.viewport.padding[0],
        Some(DeferredLength::Viewport(_))
    ));
    assert!(apply_decl(&mut s, "font-size", "2vw"));
    assert!(matches!(
        s.viewport.font_size,
        Some(DeferredLength::Viewport(_))
    ));
    assert_eq!(s.font_size, 16.0);
    assert!(apply_decl(&mut s, "font-size", "20px"));
    assert_eq!(s.font_size, 20.0);
    assert_eq!(s.viewport.font_size, None);
    assert!(apply_decl(&mut s, "letter-spacing", "0.2vmin"));
    assert!(matches!(
        s.viewport.letter_spacing,
        Some(DeferredLength::Viewport(_))
    ));
    assert!(apply_decl(&mut s, "border-radius", "2vmin"));
    assert!(matches!(
        s.viewport.border_radius[0][0],
        Some(DeferredLength::Viewport(_))
    ));
    assert!(apply_decl(
        &mut s,
        "column-gap",
        "env(safe-area-inset-right)"
    ));
    assert!(matches!(
        s.viewport.column_gap,
        Some(DeferredLength::SafeInset(SafeSide::Right))
    ));
    assert!(!apply_decl(&mut s, "row-gap", "env(titlebar-area-x)"));
    assert!(!apply_decl(&mut s, "padding", "10%"));
}

#[test]
fn viewport_len_resolve_math() {
    let root = (1080.0, 1920.0);
    let vw = ViewportLen {
        value: 50.0,
        unit: ViewportUnit::Vw,
    };
    assert_eq!(vw.resolve(root), 540.0);
    let vh = ViewportLen {
        value: 10.0,
        unit: ViewportUnit::Vh,
    };
    assert_eq!(vh.resolve(root), 192.0);
    let vmin = ViewportLen {
        value: 10.0,
        unit: ViewportUnit::Vmin,
    };
    assert_eq!(vmin.resolve(root), 108.0);
    let vmax = ViewportLen {
        value: 10.0,
        unit: ViewportUnit::Vmax,
    };
    assert_eq!(vmax.resolve(root), 192.0);
}

#[test]
fn apply_decl_line_height_three_forms() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "line-height", "1.6"));
    assert_eq!(s.line_height, 1.6);
    assert_eq!(s.line_height_px, None);

    assert!(apply_decl(&mut s, "line-height", "27px"));
    assert_eq!(s.line_height_px, Some(27.0));
    assert_eq!(s.line_height, 0.0, "px 形完胜前声明的倍数（不留 stale）");

    assert!(apply_decl(&mut s, "line-height", "normal"));
    assert_eq!(s.line_height, 0.0);
    assert_eq!(s.line_height_px, None);

    assert!(!apply_decl(&mut s, "line-height", "1.5em"));
    assert!(!apply_decl(&mut s, "line-height", "150%"));
    assert!(!apply_decl(&mut s, "line-height", "-2"));
    assert_eq!(s.line_height_px, None);
}

#[test]
fn effective_line_height_resolves_px_against_font_size() {
    let mut s = ResolvedStyle::default();
    s.font_size = 17.0;
    s.line_height_px = Some(27.0);
    assert!((s.effective_line_height() - 27.0 / 17.0).abs() < 1e-4);

    // 子元素使用不同字号时，已继承的像素行高仍是 27px。
    s.font_size = 32.0;
    assert!((s.effective_line_height() - 27.0 / 32.0).abs() < 1e-4);

    s.line_height_px = None;
    s.line_height = 1.8;
    assert_eq!(s.effective_line_height(), 1.8);

    s.line_height_px = Some(0.0);
    assert_eq!(s.effective_line_height(), 1.8);
}

#[test]
fn parse_clip_path_valid_forms() {
    use crate::style::resolved::ClipPathDecl;
    match parse_clip_path("circle(50%)") {
        Some(ClipPathDecl::Circle { radius, cx, cy }) => {
            assert_eq!(radius, LengthPercentage::percent(0.5));
            assert_eq!(cx, LengthPercentage::percent(0.5));
            assert_eq!(cy, LengthPercentage::percent(0.5));
        }
        other => panic!("circle(50%) 解析形错：{other:?}"),
    }
    match parse_clip_path("circle(30px AT 25% 10px)") {
        Some(ClipPathDecl::Circle { radius, cx, cy }) => {
            assert_eq!(radius, LengthPercentage::length(30.0));
            assert_eq!(cx, LengthPercentage::percent(0.25));
            assert_eq!(cy, LengthPercentage::length(10.0));
        }
        other => panic!("circle at 解析形错：{other:?}"),
    }
    match parse_clip_path("polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)") {
        Some(ClipPathDecl::Polygon { points }) => assert_eq!(points.len(), 4),
        other => panic!("polygon 解析形错：{other:?}"),
    }
    assert!(parse_clip_path("polygon(0 0, 10 10, 0 10)").is_some());
    let pts17 = (0..17)
        .map(|i| format!("{i} {i}"))
        .collect::<Vec<_>>()
        .join(", ");
    assert!(
        parse_clip_path(&format!("polygon({pts17})")).is_none(),
        "17 点拒"
    );
}

#[test]
fn parse_clip_path_rejects_out_of_fence() {
    assert!(parse_clip_path("circle()").is_none(), "裸 circle() 拒");
    assert!(parse_clip_path("circle(-10px)").is_none(), "负半径拒");
    assert!(
        parse_clip_path("circle(closest-side)").is_none(),
        "closest-side 拒"
    );
    assert!(parse_clip_path("ellipse(50% 50%)").is_none(), "ellipse 拒");
    assert!(
        parse_clip_path("inset(10px round 4px)").is_none(),
        "inset 拒"
    );
    assert!(
        parse_clip_path("polygon(nonzero, 0 0, 10 0, 5 10)").is_none(),
        "fill-rule 前缀拒"
    );
    assert!(
        parse_clip_path("polygon(0 0, abc 10, 5 10)").is_none(),
        "垃圾 token 拒"
    );
    assert!(parse_clip_path("circle(50% at)").is_none(), "at 缺坐标拒");
    assert!(
        parse_clip_path("circle(50% at 10% 20% 30%)").is_none(),
        "at 多余 token 拒"
    );
    assert!(
        parse_clip_path("circle(50px extra)").is_none(),
        "多余 token 拒"
    );
    assert!(parse_clip_path("polygon(0 0, 10 10)").is_none(), "2 点拒");
}

#[test]
fn apply_decl_clip_path_roundtrip() {
    let mut style = crate::style::resolved::ResolvedStyle::default();
    assert!(apply_decl(&mut style, "clip-path", "circle(50%)"));
    assert!(style.clip_path.is_some());
    assert!(apply_decl(&mut style, "clip-path", "none"));
    assert!(style.clip_path.is_none());
    assert!(
        !apply_decl(&mut style, "clip-path", "ellipse(10px)"),
        "域外值 false"
    );
}

#[test]
fn apply_decl_scroll_snap_type_and_align() {
    let mut s = crate::style::resolved::ResolvedStyle::default();
    assert_eq!(
        s.scroll_snap_type,
        crate::style::resolved::SnapTypeMode::None
    );
    assert_eq!(s.scroll_snap_align, crate::style::resolved::SnapAlign::None);

    assert!(apply_decl(&mut s, "scroll-snap-type", "x mandatory"));
    assert_eq!(
        s.scroll_snap_type,
        crate::style::resolved::SnapTypeMode::XMandatory
    );
    assert!(apply_decl(&mut s, "scroll-snap-type", "y mandatory"));
    assert_eq!(
        s.scroll_snap_type,
        crate::style::resolved::SnapTypeMode::YMandatory
    );
    assert!(apply_decl(&mut s, "scroll-snap-type", "none"));
    assert_eq!(
        s.scroll_snap_type,
        crate::style::resolved::SnapTypeMode::None
    );

    assert!(apply_decl(&mut s, "scroll-snap-align", "start"));
    assert_eq!(
        s.scroll_snap_align,
        crate::style::resolved::SnapAlign::Start
    );
    assert!(apply_decl(&mut s, "scroll-snap-align", "center"));
    assert_eq!(
        s.scroll_snap_align,
        crate::style::resolved::SnapAlign::Center
    );
    assert!(apply_decl(&mut s, "scroll-snap-align", "end"));
    assert_eq!(s.scroll_snap_align, crate::style::resolved::SnapAlign::End);

    assert!(!apply_decl(&mut s, "scroll-snap-type", "x"));
    assert!(!apply_decl(&mut s, "scroll-snap-type", "x proximity"));
    assert!(!apply_decl(&mut s, "scroll-snap-align", "middle"));
    assert_eq!(s.scroll_snap_align, crate::style::resolved::SnapAlign::End);
}
