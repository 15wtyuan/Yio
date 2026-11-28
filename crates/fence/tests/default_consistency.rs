//! 检查围栏公布的 CSS 初始值与运行时默认样式是否一致。

use yio_core::style::mapping::apply_decl;
use yio_core::style::resolved::{BorderStyle, OverflowMode, ResolvedStyle, TextAlign};
use yio_fence::schema::css::CSS_PROPS;

/// 显式写入某些初始值会记录声明来源或创建动画条目，结构体可以因此不同。
const REPRESENTATION_DIFF_PROPS: &[&str] = &[
    "display",
    "justify-content",
    "align-items",
    "align-content",
    "align-self",
    "font-family",
    "transition",
    "animation-duration",
    "animation-timing-function",
    "animation-delay",
    "animation-iteration-count",
    "animation-direction",
    "animation-fill-mode",
    // 显式 z-index:0 会参与层叠，省略声明时仍是普通静态元素。
    "z-index",
    "animation-fill-mode",
    "animation-play-state",
];

/// 这些初始值表示没有效果，对应解析器会保留空的效果字段。
const UNCONSUMED_DEFAULT_PROPS: &[&str] = &[
    "border-image-slice",
    "text-shadow",
    "-webkit-text-stroke",
    "font-effect",
];

#[test]
fn schema_default_applied_matches_resolved_default() {
    for spec in CSS_PROPS {
        let mut s = ResolvedStyle::default();
        let applied = apply_decl(&mut s, spec.name, spec.default);

        let is_rep_diff = REPRESENTATION_DIFF_PROPS.contains(&spec.name);
        let is_unconsumed = UNCONSUMED_DEFAULT_PROPS.contains(&spec.name);

        if !applied {
            assert!(
                is_unconsumed,
                "`{}` default `{}` 未被 apply_decl 消费（apply=false），但未登记在 \
                 UNCONSUMED_DEFAULT_PROPS——要么补 apply_decl，要么显式登记并注明原因",
                spec.name, spec.default,
            );
            continue;
        }

        if is_rep_diff {
            continue;
        }

        assert_eq!(
            s,
            ResolvedStyle::default(),
            "`{}`: apply schema default `{}` 后结构体漂离 ResolvedStyle::default()。\
             若是表示差异（如 Some-vs-None），加入 REPRESENTATION_DIFF_PROPS 并注明\
             根因；若是真语义漂移，对齐 schema 或 resolved.rs。",
            spec.name,
            spec.default,
        );
    }

    assert_no_unlisted_prop(REPRESENTATION_DIFF_PROPS, "REPRESENTATION_DIFF_PROPS");
    assert_no_unlisted_prop(UNCONSUMED_DEFAULT_PROPS, "UNCONSUMED_DEFAULT_PROPS");
    let overlap: Vec<&&str> = REPRESENTATION_DIFF_PROPS
        .iter()
        .filter(|n| UNCONSUMED_DEFAULT_PROPS.contains(n))
        .collect();
    assert!(
        overlap.is_empty(),
        "属性同时出现在两个 skip 集合（互斥分类自相矛盾）: {overlap:?}"
    );
}

#[test]
fn key_prop_defaults_resolve_to_expected_fields() {
    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "background-color", "transparent"));
    assert_eq!(
        s.background_color, None,
        "background-color transparent → None"
    );

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border-color", "transparent"));
    assert_eq!(s.border_color, None, "border-color transparent → None");

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "border-style", "none"));
    assert_eq!(
        s.border_style,
        BorderStyle::None,
        "border-style none → None"
    );

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "overflow-x", "visible"));
    assert_eq!(s.overflow_x, OverflowMode::Visible);

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "overflow-y", "visible"));
    assert_eq!(s.overflow_y, OverflowMode::Visible);

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "color", "#000000"));
    assert_eq!(s.color, [0.0, 0.0, 0.0, 1.0], "color #000000 → 不透明黑");

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "opacity", "1"));
    assert_eq!(s.opacity, 1.0);

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "font-size", "16px"));
    assert_eq!(s.font_size, 16.0);

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "font-weight", "400"));
    assert_eq!(s.font_weight, 400);

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "text-align", "left"));
    assert_eq!(s.text_align, TextAlign::Left);

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "pointer-events", "auto"));
    assert!(s.touchable, "pointer-events auto → touchable true");

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "transform", "none"));
    assert!(s.transform.is_identity(), "transform none → identity");

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "filter", "none"));
    assert_eq!(s.color_filter, None, "filter none → None");

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "flex-wrap", "nowrap"));
    assert_eq!(s.taffy_style.flex_wrap, taffy::FlexWrap::NoWrap);

    let mut s = ResolvedStyle::default();
    assert!(apply_decl(&mut s, "flex-grow", "0"));
    assert_eq!(s.taffy_style.flex_grow, 0.0);
}

#[test]
fn skip_lists_are_accurate() {
    for &name in REPRESENTATION_DIFF_PROPS {
        let spec = find_prop_or_panic(name);
        let mut s = ResolvedStyle::default();
        let applied = apply_decl(&mut s, name, spec.default);
        assert!(
            applied,
            "`{}` 在 REPRESENTATION_DIFF_PROPS 但 apply 其 default 返 false——\
             应移到 UNCONSUMED_DEFAULT_PROPS",
            name,
        );
        assert_ne!(
            s,
            ResolvedStyle::default(),
            "`{}` 在 REPRESENTATION_DIFF_PROPS（预期 != default）但实际 == default——\
             可从 skip 移除，让它走主断言",
            name,
        );
    }
    for &name in UNCONSUMED_DEFAULT_PROPS {
        let spec = find_prop_or_panic(name);
        let mut s = ResolvedStyle::default();
        let applied = apply_decl(&mut s, name, spec.default);
        assert!(
            !applied,
            "`{}` 在 UNCONSUMED_DEFAULT_PROPS（预期 apply=false）但实际 apply=true——\
             分类过时，需更新",
            name,
        );
        assert_eq!(
            s,
            ResolvedStyle::default(),
            "`{}` apply=false 但结构体被改动（不应发生）",
            name,
        );
    }
}

fn find_prop_or_panic(name: &str) -> &'static yio_fence::schema::css::CssPropSpec {
    CSS_PROPS
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("`{}` 不在 CSS_PROPS", name))
}

fn assert_no_unlisted_prop(skip: &[&str], set_name: &str) {
    for &name in skip {
        assert!(
            CSS_PROPS.iter().any(|p| p.name == name),
            "`{}` 在 {set_name} 但不在 CSS_PROPS（拼写错或属性已删，清理 skip）",
            name,
        );
    }
}
