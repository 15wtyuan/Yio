use yio_core::style::resolved::{AnimationSpec, TransitionSpec};

#[derive(Debug)]
pub struct CssPropSpec {
    pub name: &'static str,
    pub default: &'static str,
    pub inherited: bool,
    pub parser: CssValueParser,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CssValueParser {
    Keyword(&'static [&'static str]),
    /// line-height 的无单位倍数和绝对长度有不同的继承方式。
    NumberOrLength,
    Length,
    LengthPercent,
    LengthPercentAuto,
    Color,
    Number,
    Integer,
    BorderImageSlice,
    FourSidedMargin,
    BorderRadius,
    Transform,
    Overflow,
    Filter,
    BoxShadow,
    TextShadow,
    Transition,
    Animation,
    BackgroundImage,
    TextEffect,
    TextStroke,
    BackgroundClipText,
    Raw,
}

#[derive(Debug)]
pub struct ShorthandSpec {
    pub name: &'static str,
    pub expands_to: &'static [&'static str],
    pub kind: ShorthandKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShorthandKind {
    Box,
    Axes,
    FallThrough,
    BorderShorthand,
    BackgroundShorthand,
}

pub static CSS_PROPS: &[CssPropSpec] = &[
    CssPropSpec {
        name: "box-sizing",
        default: "content-box",
        inherited: false,
        parser: CssValueParser::Keyword(&["content-box", "border-box"]),
    },
    CssPropSpec {
        name: "width",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "height",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "min-width",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "min-height",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "max-width",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "max-height",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "padding-top",
        default: "0",
        inherited: false,
        parser: CssValueParser::Length,
    },
    CssPropSpec {
        name: "padding-right",
        default: "0",
        inherited: false,
        parser: CssValueParser::Length,
    },
    CssPropSpec {
        name: "padding-bottom",
        default: "0",
        inherited: false,
        parser: CssValueParser::Length,
    },
    CssPropSpec {
        name: "padding-left",
        default: "0",
        inherited: false,
        parser: CssValueParser::Length,
    },
    CssPropSpec {
        name: "margin-top",
        default: "0",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "margin-right",
        default: "0",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "margin-bottom",
        default: "0",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "margin-left",
        default: "0",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "display",
        default: "block",
        inherited: false,
        parser: CssValueParser::Keyword(&["block", "flex", "none", "inline"]),
    },
    CssPropSpec {
        name: "flex-direction",
        default: "row",
        inherited: false,
        parser: CssValueParser::Keyword(&["row", "row-reverse", "column", "column-reverse"]),
    },
    CssPropSpec {
        name: "flex-wrap",
        default: "nowrap",
        inherited: false,
        parser: CssValueParser::Keyword(&["nowrap", "wrap"]),
    },
    CssPropSpec {
        name: "justify-content",
        default: "flex-start",
        inherited: false,
        parser: CssValueParser::Keyword(&[
            "flex-start",
            "center",
            "flex-end",
            "space-between",
            "space-around",
            "space-evenly",
        ]),
    },
    CssPropSpec {
        name: "align-items",
        default: "stretch",
        inherited: false,
        parser: CssValueParser::Keyword(&[
            "flex-start",
            "center",
            "flex-end",
            "stretch",
            "baseline",
        ]),
    },
    CssPropSpec {
        name: "align-content",
        default: "stretch",
        inherited: false,
        parser: CssValueParser::Keyword(&[
            "flex-start",
            "center",
            "flex-end",
            "stretch",
            "space-between",
            "space-around",
            "space-evenly",
        ]),
    },
    CssPropSpec {
        name: "align-self",
        default: "auto",
        inherited: false,
        parser: CssValueParser::Keyword(&[
            "auto",
            "flex-start",
            "center",
            "flex-end",
            "stretch",
            "baseline",
        ]),
    },
    CssPropSpec {
        name: "flex-grow",
        default: "0",
        inherited: false,
        parser: CssValueParser::Number,
    },
    CssPropSpec {
        name: "flex-shrink",
        default: "1",
        inherited: false,
        parser: CssValueParser::Number,
    },
    CssPropSpec {
        name: "flex-basis",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "gap",
        default: "0",
        inherited: false,
        parser: CssValueParser::Length,
    },
    CssPropSpec {
        name: "row-gap",
        default: "0",
        inherited: false,
        parser: CssValueParser::Length,
    },
    CssPropSpec {
        name: "column-gap",
        default: "0",
        inherited: false,
        parser: CssValueParser::Length,
    },
    CssPropSpec {
        name: "position",
        default: "static",
        inherited: false,
        parser: CssValueParser::Keyword(&["absolute", "relative", "static"]),
    },
    CssPropSpec {
        name: "top",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "right",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "bottom",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "left",
        default: "auto",
        inherited: false,
        parser: CssValueParser::LengthPercentAuto,
    },
    CssPropSpec {
        name: "aspect-ratio",
        default: "auto",
        inherited: false,
        parser: CssValueParser::Number,
    },
    CssPropSpec {
        name: "order",
        default: "0",
        inherited: false,
        parser: CssValueParser::Integer,
    },
    CssPropSpec {
        name: "z-index",
        default: "0",
        inherited: false,
        parser: CssValueParser::Integer,
    },
    CssPropSpec {
        name: "border-color",
        default: "transparent",
        inherited: false,
        parser: CssValueParser::Color,
    },
    CssPropSpec {
        name: "border-style",
        default: "none",
        inherited: false,
        parser: CssValueParser::Keyword(&["none", "solid", "dashed"]),
    },
    CssPropSpec {
        name: "border-radius",
        default: "0",
        inherited: false,
        parser: CssValueParser::BorderRadius,
    },
    CssPropSpec {
        name: "border-image-source",
        default: "none",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "border-image-slice",
        default: "100%",
        inherited: false,
        parser: CssValueParser::BorderImageSlice,
    },
    CssPropSpec {
        name: "background-color",
        default: "transparent",
        inherited: false,
        parser: CssValueParser::Color,
    },
    CssPropSpec {
        name: "background-image",
        default: "none",
        inherited: false,
        parser: CssValueParser::BackgroundImage,
    },
    CssPropSpec {
        name: "object-fit",
        default: "fill",
        inherited: false,
        parser: CssValueParser::Keyword(&["fill", "contain", "cover"]),
    },
    CssPropSpec {
        name: "background-size",
        default: "auto",
        inherited: false,
        parser: CssValueParser::Keyword(&["auto", "cover", "contain", "100%", "100% 100%"]),
    },
    CssPropSpec {
        name: "background-repeat",
        default: "repeat",
        inherited: false,
        parser: CssValueParser::Keyword(&["repeat", "no-repeat", "repeat-x", "repeat-y"]),
    },
    CssPropSpec {
        name: "background-clip",
        default: "border-box",
        inherited: false,
        parser: CssValueParser::Keyword(&["border-box", "padding-box", "content-box", "text"]),
    },
    CssPropSpec {
        name: "-webkit-background-clip",
        default: "border-box",
        inherited: false,
        parser: CssValueParser::Keyword(&["border-box", "padding-box", "content-box", "text"]),
    },
    CssPropSpec {
        name: "opacity",
        default: "1",
        inherited: false,
        parser: CssValueParser::Number,
    },
    CssPropSpec {
        name: "overflow-x",
        default: "visible",
        inherited: false,
        parser: CssValueParser::Overflow,
    },
    CssPropSpec {
        name: "overflow-y",
        default: "visible",
        inherited: false,
        parser: CssValueParser::Overflow,
    },
    CssPropSpec {
        name: "scroll-snap-type",
        default: "none",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "scroll-snap-align",
        default: "none",
        inherited: false,
        parser: CssValueParser::Keyword(&["none", "start", "center", "end"]),
    },
    CssPropSpec {
        name: "clip-path",
        default: "none",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "color",
        default: "#000000",
        inherited: true,
        parser: CssValueParser::Color,
    },
    CssPropSpec {
        name: "caret-color",
        default: "auto",
        inherited: true,
        parser: CssValueParser::Color,
    },
    // 围栏用属性表示选区样式，因为它不支持 ::selection。
    CssPropSpec {
        name: "selection-background",
        default: "transparent",
        inherited: false,
        parser: CssValueParser::Color,
    },
    CssPropSpec {
        name: "selection-color",
        default: "transparent",
        inherited: false,
        parser: CssValueParser::Color,
    },
    CssPropSpec {
        name: "placeholder-color",
        default: "transparent",
        inherited: true,
        parser: CssValueParser::Color,
    },
    CssPropSpec {
        name: "-webkit-text-security",
        default: "none",
        inherited: true,
        parser: CssValueParser::Keyword(&["none", "disc", "circle", "square"]),
    },
    CssPropSpec {
        name: "box-shadow",
        default: "none",
        inherited: false,
        parser: CssValueParser::BoxShadow,
    },
    CssPropSpec {
        name: "pointer-events",
        default: "auto",
        inherited: false,
        parser: CssValueParser::Keyword(&["auto", "none"]),
    },
    CssPropSpec {
        name: "cursor",
        default: "auto",
        inherited: false,
        parser: CssValueParser::Keyword(&["auto", "default", "none", "pointer"]),
    },
    CssPropSpec {
        name: "resize",
        default: "none",
        inherited: false,
        parser: CssValueParser::Keyword(&["none"]),
    },
    CssPropSpec {
        name: "transform",
        default: "none",
        inherited: false,
        parser: CssValueParser::Transform,
    },
    CssPropSpec {
        name: "transform-origin",
        default: "50% 50%",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "filter",
        default: "none",
        inherited: false,
        parser: CssValueParser::Filter,
    },
    CssPropSpec {
        name: "font-size",
        default: "16px",
        inherited: true,
        parser: CssValueParser::Length,
    },
    CssPropSpec {
        name: "font-family",
        default: "inherit",
        inherited: true,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "font-weight",
        default: "400",
        inherited: true,
        parser: CssValueParser::Integer,
    },
    CssPropSpec {
        name: "text-align",
        default: "left",
        inherited: true,
        parser: CssValueParser::Keyword(&["left", "center", "right"]),
    },
    CssPropSpec {
        name: "line-height",
        default: "0",
        inherited: true,
        parser: CssValueParser::NumberOrLength,
    },
    CssPropSpec {
        name: "letter-spacing",
        default: "0",
        inherited: true,
        parser: CssValueParser::Length,
    },
    CssPropSpec {
        name: "white-space",
        default: "normal",
        inherited: true,
        parser: CssValueParser::Keyword(&["normal", "nowrap", "pre", "pre-wrap", "pre-line"]),
    },
    CssPropSpec {
        name: "overflow-wrap",
        default: "normal",
        inherited: true,
        parser: CssValueParser::Keyword(&["normal", "break-word"]),
    },
    CssPropSpec {
        name: "word-break",
        default: "normal",
        inherited: true,
        parser: CssValueParser::Keyword(&["normal", "break-all", "keep-all"]),
    },
    CssPropSpec {
        name: "text-overflow",
        default: "clip",
        inherited: false,
        parser: CssValueParser::Keyword(&["clip", "ellipsis"]),
    },
    CssPropSpec {
        name: "text-wrap",
        default: "wrap",
        inherited: true,
        parser: CssValueParser::Keyword(&["wrap", "nowrap"]),
    },
    CssPropSpec {
        name: "text-decoration",
        default: "none",
        inherited: false,
        parser: CssValueParser::Keyword(&["none", "underline"]),
    },
    CssPropSpec {
        name: "text-shadow",
        default: "none",
        inherited: true,
        parser: CssValueParser::TextShadow,
    },
    CssPropSpec {
        name: "-webkit-text-stroke",
        default: "0 transparent",
        inherited: true,
        parser: CssValueParser::TextStroke,
    },
    CssPropSpec {
        name: "font-effect",
        default: "none",
        inherited: true,
        parser: CssValueParser::TextEffect,
    },
    CssPropSpec {
        name: "transition",
        default: "none",
        inherited: false,
        parser: CssValueParser::Transition,
    },
    CssPropSpec {
        name: "animation",
        default: "none",
        inherited: false,
        parser: CssValueParser::Animation,
    },
    // 动画长属性只接受单值，会更新已有简写的对应字段。
    CssPropSpec {
        name: "animation-name",
        default: "none",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "animation-duration",
        default: "0s",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "animation-timing-function",
        default: "ease",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "animation-delay",
        default: "0s",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "animation-iteration-count",
        default: "1",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "animation-direction",
        default: "normal",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "animation-fill-mode",
        default: "none",
        inherited: false,
        parser: CssValueParser::Raw,
    },
    CssPropSpec {
        name: "animation-play-state",
        default: "running",
        inherited: false,
        parser: CssValueParser::Raw,
    },
];

pub static CSS_SHORTHANDS: &[ShorthandSpec] = &[
    ShorthandSpec {
        name: "padding",
        expands_to: &[
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
        ],
        kind: ShorthandKind::Box,
    },
    ShorthandSpec {
        name: "margin",
        expands_to: &["margin-top", "margin-right", "margin-bottom", "margin-left"],
        kind: ShorthandKind::Box,
    },
    ShorthandSpec {
        name: "inset",
        expands_to: &["top", "right", "bottom", "left"],
        kind: ShorthandKind::Box,
    },
    ShorthandSpec {
        name: "overflow",
        expands_to: &["overflow-x", "overflow-y"],
        kind: ShorthandKind::Axes,
    },
    ShorthandSpec {
        name: "border",
        expands_to: &["border-color"],
        kind: ShorthandKind::BorderShorthand,
    },
    ShorthandSpec {
        name: "border-width",
        expands_to: &[],
        kind: ShorthandKind::Box,
    },
    ShorthandSpec {
        name: "border-top",
        expands_to: &[],
        kind: ShorthandKind::FallThrough,
    },
    ShorthandSpec {
        name: "border-right",
        expands_to: &[],
        kind: ShorthandKind::FallThrough,
    },
    ShorthandSpec {
        name: "border-bottom",
        expands_to: &[],
        kind: ShorthandKind::FallThrough,
    },
    ShorthandSpec {
        name: "border-left",
        expands_to: &[],
        kind: ShorthandKind::FallThrough,
    },
    ShorthandSpec {
        name: "background",
        expands_to: &[],
        kind: ShorthandKind::BackgroundShorthand,
    },
    ShorthandSpec {
        name: "flex",
        expands_to: &["flex-grow", "flex-shrink", "flex-basis"],
        kind: ShorthandKind::FallThrough,
    },
];

pub fn find_css_prop(name: &str) -> Option<&'static CssPropSpec> {
    CSS_PROPS.iter().find(|p| p.name == name)
}

pub fn find_shorthand(name: &str) -> Option<&'static ShorthandSpec> {
    CSS_SHORTHANDS.iter().find(|s| s.name == name)
}

/// 校验动画简写，逗号分隔的每一段各自描述一个动画。
pub fn validate_animation_value(value: &str) -> bool {
    let v = value.trim();
    if v.is_empty() {
        return false;
    }
    yio_core::style::mapping::split_top_level_commas(v)
        .into_iter()
        .all(|decl| validate_one_animation_decl(decl.trim()))
}

fn validate_one_animation_decl(decl: &str) -> bool {
    if decl.is_empty() {
        return false;
    }
    if decl.eq_ignore_ascii_case("none") {
        return true;
    }
    let mut tokens = decl.split_whitespace();
    let Some(name) = tokens.next() else {
        return false;
    };
    if !is_valid_animation_name(name) {
        return false;
    }
    let mut saw_time = false;
    for tok in tokens {
        if is_time_token(tok) {
            saw_time = true;
        } else if !is_animation_keyword(tok) {
            return false;
        }
    }
    saw_time
}

pub fn parse_animation_value(value: &str) -> Vec<AnimationSpec> {
    yio_core::style::mapping::parse_animation(value)
}

pub fn parse_transition_value(value: &str) -> Vec<TransitionSpec> {
    yio_core::style::mapping::parse_transition(value)
}

fn is_valid_animation_name(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_' || first == '-') {
        return false;
    }
    if first == '-' {
        match chars.next() {
            Some('-') => return false,
            Some(c) if !(c.is_ascii_alphanumeric() || c == '_' || c == '-') => return false,
            None => return false,
            _ => {}
        }
    }
    s.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn is_time_token(s: &str) -> bool {
    let stripped = s.strip_suffix("ms").or_else(|| s.strip_suffix("s"));
    let Some(num_part) = stripped else {
        return false;
    };
    !num_part.is_empty() && num_part.chars().all(|c| c.is_ascii_digit() || c == '.')
}

fn is_animation_keyword(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        |"infinite"| "linear"
            | "ease"
            | "ease-in"
            | "ease-out"
            | "ease-in-out"
            | "step-start"
            | "step-end"
            | "none"
            | "forwards"
            | "backwards"
            | "both"
            | "normal"
            | "reverse"
            | "alternate"
            | "alternate-reverse"
            | "running"
            | "paused"
    ) || s.chars().all(|c| c.is_ascii_digit())
        || yio_core::style::mapping::parse_ease(s.trim()).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css_rules::parse_style_block;

    #[test]
    fn known_css_props() {
        assert!(find_css_prop("width").is_some());
        assert!(find_css_prop("color").is_some());
        assert!(find_css_prop("display").is_some());
        assert!(find_css_prop("cursor").is_some());
    }

    #[test]
    fn unknown_css_props() {
        assert!(find_css_prop("grid-template-columns").is_none());
    }

    #[test]
    fn display_excludes_grid() {
        match &find_css_prop("display").unwrap().parser {
            CssValueParser::Keyword(kws) => assert!(!kws.contains(&"grid")),
            _ => panic!("expected Keyword"),
        }
    }

    #[test]
    fn shorthands_resolve() {
        assert!(find_shorthand("padding").is_some());
        assert!(find_shorthand("overflow").is_some());
        assert!(find_shorthand("background").is_some());
    }

    #[test]
    fn non_shorthand_returns_none() {
        assert!(find_shorthand("width").is_none());
    }

    #[test]
    fn overflow_expands_in_axis_order() {
        let sh = find_shorthand("overflow").unwrap();
        assert_eq!(sh.kind, ShorthandKind::Axes);
        assert_eq!(sh.expands_to, &["overflow-x", "overflow-y"]);
    }

    #[test]
    fn animation_prop_registered() {
        let spec = find_css_prop("animation").expect("animation must be in CSS_PROPS");
        assert!(matches!(spec.parser, CssValueParser::Animation));
        assert!(!spec.inherited);
        assert_eq!(spec.default, "none");
    }

    #[test]
    fn animation_value_accepts_showcase_forms() {
        assert!(validate_animation_value("fadeIn .4s both"));
        assert!(validate_animation_value("shimmer 3s linear infinite"));
        assert!(validate_animation_value("charge 2s infinite alternate"));
        assert!(validate_animation_value("breathe 1.6s infinite"));
        assert!(validate_animation_value("none"));
        assert!(validate_animation_value("fadeIn 400ms ease-in 3"));
    }

    #[test]
    fn animation_value_rejects_garbage() {
        assert!(!validate_animation_value(""));
        assert!(!validate_animation_value("fadeIn"));
        assert!(!validate_animation_value("123 2s"));
        assert!(!validate_animation_value("fadeIn 2s bogusKeyword"));
        assert!(!validate_animation_value("--custom 2s"));
    }

    #[test]
    fn border_style_registered() {
        let spec = find_css_prop("border-style").expect("border-style must be in fence");
        let allowed = match &spec.parser {
            CssValueParser::Keyword(k) => k,
            _ => panic!("border-style must be Keyword parser"),
        };
        assert!(allowed.contains(&"none"));
        assert!(allowed.contains(&"solid"));
        assert_eq!(spec.default, "none");
        assert!(!spec.inherited);
    }

    #[test]
    fn text_area_has_fixed_geometry() {
        for value in ["none", "both", "horizontal", "vertical"] {
            for html in [
                format!("<style>textarea {{resize:{value};width:100px}}</style><textarea></textarea>"),
                format!("<style>textarea {{width:100px}}</style><textarea style='resize:{value}'></textarea>"),
            ] {
                let parsed = crate::parse_template(&html, "field.html");
                let rejected = parsed.diagnostics.iter().any(|d|
                    d.severity == crate::diagnostic::Severity::Error && d.message.contains("resize"));
                assert_eq!(rejected, value != "none", "{value}: {:?}", parsed.diagnostics);
            }
        }
    }

    #[test]
    fn caret_selection_props_registered() {
        let caret = find_css_prop("caret-color").expect("caret-color must be in fence");
        assert!(caret.inherited, "caret-color is CSS inherited");
        assert!(matches!(caret.parser, CssValueParser::Color));
        let sb =
            find_css_prop("selection-background").expect("selection-background must be in fence");
        assert!(!sb.inherited);
        assert!(matches!(sb.parser, CssValueParser::Color));
        let sc = find_css_prop("selection-color").expect("selection-color must be in fence");
        assert!(!sc.inherited);
        assert!(matches!(sc.parser, CssValueParser::Color));
    }

    #[test]
    fn caret_color_accepted_in_style_block() {
        let (_, _, diags) = parse_style_block(
            "input { caret-color: #ff0000; selection-background: #00ff00; selection-color: #0000ff }",
        );
        assert!(
            diags.is_empty(),
            "valid caret/selection colors report no diagnostics: {diags:?}"
        );
    }
}

#[cfg(test)]
mod inset_shorthand_tests {
    use crate::value_check::value_error;

    #[test]
    fn inset_shorthand_box_forms() {
        assert!(value_error("inset", "0").is_none());
        assert!(value_error("inset", "10px 20px").is_none());
        assert!(value_error("inset", "5% 10px 15% 20px").is_none());
        assert!(value_error("inset", "0 auto").is_none());
        assert!(value_error("inset", "2vh env(safe-area-inset-top)").is_none());
        assert!(value_error("inset", "6").is_some());
        assert!(value_error("inset", "1px 2px 3px 4px 5px").is_some());
        assert!(value_error("inset", "1em").is_some());
    }
}

#[cfg(test)]
mod snap_props_tests {
    use super::*;
    use crate::value_check::value_error;

    #[test]
    fn snap_props_registered() {
        let st = find_css_prop("scroll-snap-type").expect("scroll-snap-type in fence");
        assert_eq!(st.default, "none");
        assert!(!st.inherited);
        let sa = find_css_prop("scroll-snap-align").expect("scroll-snap-align in fence");
        assert_eq!(sa.default, "none");
        assert!(!sa.inherited);
        assert!(matches!(
            sa.parser,
            CssValueParser::Keyword(&["none", "start", "center", "end"])
        ));
    }

    #[test]
    fn snap_type_value_forms() {
        assert!(value_error("scroll-snap-type", "none").is_none());
        assert!(value_error("scroll-snap-type", "x mandatory").is_none());
        assert!(value_error("scroll-snap-type", "y mandatory").is_none());
        assert!(value_error("scroll-snap-type", "x").is_some());
        assert!(value_error("scroll-snap-type", "y").is_some());
        assert!(value_error("scroll-snap-type", "x proximity").is_some());
        assert!(value_error("scroll-snap-type", "both mandatory").is_some());
        assert!(value_error("scroll-snap-type", "proximity").is_some());
    }

    #[test]
    fn snap_align_value_forms() {
        for ok in ["none", "start", "center", "end"] {
            assert!(crate::value_check::keyword_error("scroll-snap-align", ok).is_none());
        }
        assert!(crate::value_check::keyword_error("scroll-snap-align", "middle").is_some());
        assert!(crate::value_check::keyword_error("scroll-snap-align", "start center").is_some());
    }
}
