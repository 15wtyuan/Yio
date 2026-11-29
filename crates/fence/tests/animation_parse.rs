use yio_core::style::resolved::{AnimationDirection, AnimationFillMode, AnimationPlayState};
use yio_core::tween::{Ease, TweenProp};
use yio_fence::css_resolve::resolve_inline_styles;
use yio_fence::schema::css::{
    parse_animation_value, parse_transition_value, validate_animation_value,
};
use yio_fence::tree_builder::parse_html_to_ir;

#[test]
fn animation_full_shorthand() {
    let specs = parse_animation_value("fadeIn .4s .1s infinite alternate both ease");
    assert_eq!(specs.len(), 1);
    let s = &specs[0];
    assert_eq!(s.name, "fadeIn");
    assert!((s.duration - 0.4).abs() < 1e-6, "duration=.4");
    assert!((s.delay - 0.1).abs() < 1e-6, "delay=.1");
    assert_eq!(s.iteration_count, None, "infinite → None");
    assert_eq!(s.direction, AnimationDirection::Alternate);
    assert_eq!(s.fill_mode, AnimationFillMode::Both);
    assert_eq!(
        s.timing_function,
        Ease::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0
        },
        "ease → 精确 bezier(0.25,0.1,0.25,1)（CSS Easing L1）"
    );
    assert_eq!(s.play_state, AnimationPlayState::Running);
}

#[test]
fn animation_multi_declaration_comma() {
    let specs = parse_animation_value("a .3s, b .5s infinite");
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[0].name, "a");
    assert!((specs[0].duration - 0.3).abs() < 1e-6);
    assert_eq!(
        specs[0].iteration_count,
        Some(1),
        "CSS 默认 iteration-count=1"
    );
    assert_eq!(specs[1].name, "b");
    assert!((specs[1].duration - 0.5).abs() < 1e-6);
    assert_eq!(specs[1].iteration_count, None, "infinite → None");
}

#[test]
fn animation_first_time_duration_second_delay() {
    let s = &parse_animation_value("fadeIn .1s .4s")[0];
    assert!((s.duration - 0.1).abs() < 1e-6, "首个 time 是 duration");
    assert!((s.delay - 0.4).abs() < 1e-6, "次个 time 是 delay");
}

#[test]
fn animation_ease_keywords_exact_css() {
    let b = |p: [f32; 4]| Ease::CubicBezier {
        x1: p[0],
        y1: p[1],
        x2: p[2],
        y2: p[3],
    };
    let cases = [
        ("linear", Ease::Linear),
        ("ease", b([0.25, 0.1, 0.25, 1.0])),
        ("ease-in", b([0.42, 0.0, 1.0, 1.0])),
        ("ease-out", b([0.0, 0.0, 0.58, 1.0])),
        ("ease-in-out", b([0.42, 0.0, 0.58, 1.0])),
        ("step-start", Ease::Step { start: true }),
        ("step-end", Ease::Step { start: false }),
        ("ease-in-back", Ease::BackIn),
        ("ease-out-elastic", Ease::ElasticOut),
        ("ease-in-out-bounce", Ease::BounceInOut),
    ];
    for (kw, want) in cases {
        let s = &parse_animation_value(&format!("fadeIn .4s {kw}"))[0];
        assert_eq!(s.timing_function, want, "timing keyword {kw}");
    }
}

#[test]
fn animation_cubic_bezier_functional_form() {
    let s = &parse_animation_value("fadeIn .4s cubic-bezier(.3,0,.7,1)")[0];
    assert_eq!(
        s.timing_function,
        Ease::CubicBezier {
            x1: 0.3,
            y1: 0.0,
            x2: 0.7,
            y2: 1.0
        }
    );
    let s = &parse_animation_value("fadeIn .4s cubic-bezier(.3,1.5,.7,-0.5)")[0];
    assert!(matches!(s.timing_function, Ease::CubicBezier { .. }));
    assert!(
        !validate_animation_value("fadeIn .4s cubic-bezier(-0.3,0,.7,1)"),
        "x 越界的 bezier 在 validate 门拒"
    );
    assert!(
        !validate_animation_value("fadeIn .4s cubic-bezier(.3,0)"),
        "参数个数错的 bezier 在 validate 门拒"
    );
    assert!(
        validate_animation_value("fadeIn .4s cubic-bezier(.3,0,.7,1)"),
        "合法 bezier 过门"
    );
}

#[test]
fn animation_iteration_count_integer() {
    let s = &parse_animation_value("fadeIn .4s 3")[0];
    assert_eq!(s.iteration_count, Some(3), "正整数 → Some(n)");
}

#[test]
fn animation_defaults_match_css_initial() {
    let s = &parse_animation_value("fadeIn .4s")[0];
    assert_eq!(s.direction, AnimationDirection::Normal);
    assert_eq!(s.fill_mode, AnimationFillMode::None);
    assert_eq!(s.play_state, AnimationPlayState::Running);
    assert_eq!(
        s.timing_function,
        Ease::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0
        },
        "CSS animation 默认 ease（精确 bezier）"
    );
    assert_eq!(s.iteration_count, Some(1));
    assert_eq!(s.delay, 0.0);
}

#[test]
fn animation_ms_and_play_state() {
    let s = &parse_animation_value("fadeIn 400ms paused")[0];
    assert!((s.duration - 0.4).abs() < 1e-6, "400ms → 0.4s");
    assert_eq!(s.play_state, AnimationPlayState::Paused);
}

#[test]
fn animation_none_is_empty() {
    assert!(parse_animation_value("none").is_empty(), "none = 无动画");
}

#[test]
fn animation_garbage_is_empty() {
    assert!(parse_animation_value("").is_empty());
    assert!(parse_animation_value("123 2s").is_empty(), "数字开头 name");
}

#[test]
fn transition_prop_duration_ease_delay() {
    let ts = parse_transition_value("opacity .3s ease .05s");
    assert_eq!(ts.len(), 1);
    assert_eq!(ts[0].prop, Some(TweenProp::Opacity));
    assert!((ts[0].duration - 0.3).abs() < 1e-6);
    assert_eq!(
        ts[0].ease,
        Ease::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0,
        },
        "ease → 精确 bezier(0.25,0.1,0.25,1)"
    );
    assert!((ts[0].delay - 0.05).abs() < 1e-6);
}

#[test]
fn transition_requires_named_properties() {
    for value in ["all .2s linear", ".3s ease", "bogus .3s", ""] {
        assert!(parse_transition_value(value).is_empty(), "{value}");
    }
}

#[test]
fn transition_color_prop_mapping() {
    let ts = parse_transition_value("color .3s");
    assert_eq!(ts[0].prop, Some(TweenProp::TextColor));
    let ts = parse_transition_value("background-color .3s");
    assert_eq!(ts[0].prop, Some(TweenProp::BgColor));
}

#[test]
fn transition_multi_declaration_comma() {
    let ts = parse_transition_value("opacity .3s, background-color .2s ease-in");
    assert_eq!(ts.len(), 2);
    assert_eq!(ts[0].prop, Some(TweenProp::Opacity));
    assert_eq!(ts[1].prop, Some(TweenProp::BgColor));
    assert_eq!(
        ts[1].ease,
        Ease::CubicBezier {
            x1: 0.42,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        },
        "ease-in → 精确 bezier(0.42,0,1,1)"
    );
}

#[test]
fn transition_defaults_match_css_initial() {
    let ts = parse_transition_value("opacity .3s");
    assert_eq!(
        ts[0].ease,
        Ease::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0
        }
    );
    assert_eq!(ts[0].delay, 0.0);
}

#[test]
fn transition_ms_duration() {
    let ts = parse_transition_value("opacity 400ms");
    assert!((ts[0].duration - 0.4).abs() < 1e-6, "400ms → 0.4s");
}

#[test]
fn last_transition_for_a_property_controls_its_duration() {
    let ts = parse_transition_value("opacity 12s, 200ms linear opacity -50ms");
    assert_eq!(ts.len(), 1);
    assert_eq!(ts[0].prop, Some(TweenProp::Opacity));
    assert_eq!(ts[0].ease, Ease::Linear);
    assert!((ts[0].duration - 0.2).abs() < 1e-6);
    assert!((ts[0].delay + 0.05).abs() < 1e-6);
}

#[test]
fn inline_animation_bakes_into_base_style() {
    let (tree, _) = parse_html_to_ir(r#"<div style="animation: fadeIn .4s both"></div>"#);
    let styles = resolve_inline_styles(&tree);
    let id = tree.roots[0];
    let anim = &styles[id.0].animation;
    assert_eq!(anim.len(), 1, "animation 应解析存值");
    assert_eq!(anim[0].name, "fadeIn");
    assert_eq!(anim[0].fill_mode, AnimationFillMode::Both);
}

#[test]
fn inline_transition_bakes_into_base_style() {
    let (tree, _) = parse_html_to_ir(r#"<div style="transition: opacity .3s ease .05s"></div>"#);
    let styles = resolve_inline_styles(&tree);
    let id = tree.roots[0];
    let ts = &styles[id.0].transition;
    assert_eq!(ts.len(), 1, "transition 应解析存值");
    assert_eq!(ts[0].prop, Some(TweenProp::Opacity));
    assert_eq!(
        ts[0].ease,
        Ease::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0,
        }
    );
}

#[test]
fn duration_first_negative_delay_and_spaced_bezier_share_the_package_grammar() {
    let s = &parse_animation_value("2s cubic-bezier(.3, .1, .7, 1) -.4s pulse")[0];
    assert_eq!(s.name, "pulse");
    assert!((s.delay + 0.4).abs() < 1e-6);
    for bad in [
        "pulse -1s",
        "pulse 100ms 100ms 1s",
        "pulse 1s paused running",
        "pulse 1s, typo 2s ghost",
    ] {
        assert!(!validate_animation_value(bad), "{bad}");
    }
}
