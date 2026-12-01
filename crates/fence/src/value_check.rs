//! 行内样式和样式表共用围栏值校验。

use crate::schema::css::{find_css_prop, find_shorthand, CssValueParser, ShorthandKind};

const FILTER_FNS: &[&str] = &[
    "grayscale",
    "brightness",
    "contrast",
    "saturate",
    "hue-rotate",
    "invert",
    "sepia",
];

const TRANSFORM_FNS: &[&str] = &[
    "translate",
    "translateX",
    "translateY",
    "rotate",
    "scale",
    "scaleX",
    "scaleY",
];

pub(crate) fn priority_error(value: &str) -> Option<&'static str> {
    yio_core::style::syntax::has_important(value).then_some(
        "The fence does not support !important. Remove the priority and use selector specificity or source order."
    )
}

/// 返回可显示给作者的值域错误，成功时返回 None。
pub fn value_error(prop: &str, value: &str) -> Option<String> {
    if matches!(
        prop,
        "border" | "border-left" | "border-top" | "border-right" | "border-bottom"
    ) {
        return yio_core::style::mapping::parse_border_value(value).is_none().then(|| {
            format!("invalid {prop}: {value}; use one width, one line style (none, solid or dashed) and an optional fence color")
        });
    }
    if prop == "border-width" {
        return yio_core::style::mapping::parse_four(value)
            .is_none()
            .then(|| {
                format!(
                    "invalid border-width: {value}; use one to four nonnegative px lengths or zero"
                )
            });
    }
    if matches!(
        prop,
        "flex" | "flex-grow" | "flex-shrink" | "font-weight" | "aspect-ratio" | "z-index" | "order"
    ) {
        let mut style = yio_core::style::resolved::ResolvedStyle::default();
        return (!yio_core::style::mapping::apply_decl(&mut style, prop, value))
            .then(|| format!("invalid {prop}: {value}"));
    }
    if let Some(msg) = length_family_error(prop, value) {
        return Some(msg);
    }
    let parser = find_css_prop(prop).map(|s| &s.parser).or(match prop {
        "overflow" => Some(&CssValueParser::Overflow),
        _ => None,
    })?;
    let value = value.trim();
    match prop {
        "opacity" => {
            return yio_core::style::mapping::parse_opacity(value)
                .is_none()
                .then(|| format!("invalid opacity: {value}; use a number or percentage"))
        }
        "border-image-source"
            if value != "none" && yio_core::style::mapping::parse_url(value).is_none() =>
        {
            return Some(format!(
                "invalid border-image-source \"{value}\": use url(...) or none"
            ));
        }
        "border-image-slice" if yio_core::style::mapping::parse_slice(value).is_none() => {
            return Some(format!("invalid border-image-slice \"{value}\": use 1–4 nonnegative source pixel numbers or percentages, with optional fill"));
        }
        "transform-origin" => {
            if yio_core::style::mapping::parse_transform_origin(value).is_some() {
                return None;
            }
            return Some(format!(
                "value \"{value}\" is not valid for CSS property \"transform-origin\"                  (expected: <length|%> × 2, or left|center|right / top|center|bottom keywords)"
            ));
        }
        "animation-timing-function" => {
            if yio_core::style::mapping::parse_ease(value).is_some() {
                return None;
            }
            return Some(format!(
                "value \"{value}\" is not valid for CSS property \"animation-timing-function\"                  (see fence.md 缓动函数全集: CSS keyword + cubic-bezier(x1,y1,x2,y2)                  + yio superset ease-in/out/in-out-back/elastic/bounce)"
            ));
        }
        "clip-path" => {
            if value == "none" || yio_core::style::mapping::parse_clip_path(value).is_some() {
                return None;
            }
            return Some(format!(
                "value \"{value}\" is not valid for CSS property \"clip-path\"                  (fence subset: none | circle(<length|%> [at <length|%> <length|%>]) |                  polygon(<x> <y>, ...) with 3..=16 points; ellipse()/inset()/                  closest-side/farthest-side/fill-rule are outside the fence)"
            ));
        }
        "scroll-snap-type" => {
            if yio_core::style::mapping::parse_scroll_snap_type(value).is_some() {
                return None;
            }
            return Some(format!(
                "value \"{value}\" is not valid for CSS property \"scroll-snap-type\"                  (fence subset: none | x mandatory | y mandatory — bare x/y means proximity in CSS,                  which the fence rejects; always write the axis + mandatory explicitly)"
            ));
        }
        _ => {}
    }
    match parser {
        CssValueParser::Color => {
            let lowered = value.to_ascii_lowercase();
            let ok = yio_core::style::mapping::parse_color(value).is_some()
                || (prop == "color" && lowered == "transparent")
                || (prop == "caret-color" && value == "auto");
            if ok {
                return None;
            }
            let mut msg = format!(
                "value \"{value}\" is not a valid color for \"{prop}\" — \
                 use #rgb / #rgba / #rrggbb / #rrggbbaa or rgb() / rgba()"
            );
            msg.push_str(if prop == "color" {
                "; named colors are outside the fence color subset"
            } else {
                "; named colors and `transparent` are outside the fence color subset \
                 (explicit clear: rgba(0,0,0,0) or #00000000)"
            });
            Some(msg)
        }
        CssValueParser::TextStroke => {
            let mut style = yio_core::style::resolved::ResolvedStyle::default();
            (!yio_core::style::mapping::apply_decl(&mut style, prop, value))
                .then(|| format!("invalid {prop}: {value}. Use a nonnegative px width (or zero) and a color."))
        }
        CssValueParser::TextEffect => {
            let mut style = yio_core::style::resolved::ResolvedStyle::default();
            (!yio_core::style::mapping::apply_decl(&mut style, prop, value))
                .then(|| format!("invalid {prop}: {value}. Use none, glow(radius [color]) or blur(radius)"))
        }
        CssValueParser::BoxShadow => {
            if yio_core::style::mapping::parse_box_shadow(value).is_some() {
                return None;
            }
            Some(format!(
                "value \"{value}\" is not a valid box-shadow for \"{prop}\" \
                 (layer limits: at most 8 inset and 4 outer layers; \
                 layers beyond the limits render incorrectly and are rejected)"
            ))
        }
        CssValueParser::NumberOrLength => {
            let v = value.trim();
            let ok = v == "normal"
                || v.parse::<f32>().is_ok_and(|n| n.is_finite() && n >= 0.0)
                || v.strip_suffix("px").is_some_and(|p| {
                    p.trim()
                        .parse::<f32>()
                        .is_ok_and(|n| n.is_finite() && n >= 0.0)
                });
            (!ok).then(|| {
                format!(
                    "value \"{value}\" is not valid for CSS property \"line-height\" \
                     (allowed: a unitless multiplier like 1.6, a px length like 27px, or normal; \
                     em/% and other forms are outside the fence)"
                )
            })
        }
        CssValueParser::Overflow => {
            use yio_core::style::mapping::{parse_overflow_axes, parse_overflow_axis};
            let (valid, expected) = if prop == "overflow" {
                (
                    parse_overflow_axes(value).is_some(),
                    "one keyword for both axes or two in x y order",
                )
            } else {
                (parse_overflow_axis(value).is_some(), "one keyword")
            };
            (!valid).then(|| {
                format!(
                    "value \"{value}\" is not valid for CSS property \"{prop}\" \
                     (expected {expected} from visible | hidden | scroll | auto)"
                )
            })
        }
        CssValueParser::Filter => yio_core::style::color_filter::FilterList::parse(value).is_none().then(|| format!("invalid {prop}: {value} (supported functions: {})",FILTER_FNS.join(", "))),
        CssValueParser::Transform => {
            yio_core::style::transform_list::TransformList::parse(value).is_none().then(|| {
                format!("value \"{value}\" is not valid for transform (supported functions: {}; translate accepts px, % or 0)", TRANSFORM_FNS.join(", "))
            })
        }
        _ => None,
    }
}

/// 无单位的零适用于所有长度域。
fn bad_length_token(token: &str, units: &[&str], allow_auto: bool, signed: bool) -> bool {
    let t = token.trim();
    if t.parse::<f32>() == Ok(0.) {
        return false;
    }
    if allow_auto && t == "auto" {
        return false;
    }
    if matches!(
        t,
        "env(safe-area-inset-top)"
            | "env(safe-area-inset-right)"
            | "env(safe-area-inset-bottom)"
            | "env(safe-area-inset-left)"
    ) {
        return false;
    }
    for u in units {
        if let Some(num) = t.strip_suffix(u) {
            return !num
                .parse::<f32>()
                .is_ok_and(|n| n.is_finite() && (signed || n >= 0.));
        }
    }
    true
}

fn length_domain(parser: &CssValueParser) -> Option<(&'static [&'static str], bool)> {
    const PX_VIEW: &[&str] = &["px", "vw", "vh", "vmin", "vmax"];
    const PX_PCT_VIEW: &[&str] = &["px", "%", "vw", "vh", "vmin", "vmax"];
    const SIZE_UNITS: &[&str] = &["px", "%", "vw", "vh", "vmin", "vmax"];
    match parser {
        CssValueParser::Length => Some((PX_VIEW, false)),
        CssValueParser::LengthPercent => Some((PX_PCT_VIEW, false)),
        CssValueParser::LengthPercentAuto => Some((SIZE_UNITS, true)),
        _ => None,
    }
}

fn length_form_hint(units: &[&str], allow_auto: bool) -> String {
    let mut s = String::from("write <n>");
    s.push_str(&units.join("/"));
    s.push_str(" — only 0 may be unitless");
    if allow_auto {
        s.push_str(", auto allowed");
    }
    s.push_str("; env(safe-area-inset-top/right/bottom/left) allowed");
    s
}

fn length_family_error(prop: &str, value: &str) -> Option<String> {
    let value = value.trim();
    let signed = prop.starts_with("margin")
        || matches!(
            prop,
            "inset" | "top" | "right" | "bottom" | "left" | "letter-spacing"
        );
    if let Some(spec) = find_css_prop(prop) {
        let (units, allow_auto, multi) = match &spec.parser {
            CssValueParser::BorderRadius => (
                &["px", "%", "vw", "vh", "vmin", "vmax"] as &[&str],
                false,
                true,
            ),
            p => {
                let (units, allow_auto) = length_domain(p)?;
                (units, allow_auto, false)
            }
        };
        if multi {
            if value.matches('/').count() > 1 {
                return Some(format!("invalid {prop}: {value}"));
            }
            for group in value.split('/') {
                let toks: Vec<&str> = group.split_whitespace().collect();
                if toks.is_empty() || toks.len() > 4 {
                    return Some(format!(
                        "value \"{value}\" is not valid for CSS property \"{prop}\" \
                         (1-4 lengths per side group, e.g. 8px or 8px 16px / 4px)"
                    ));
                }
                if let Some(t) = toks
                    .iter()
                    .find(|t| bad_length_token(t, units, allow_auto, signed))
                {
                    return Some(format!(
                        "value \"{value}\" is not valid for CSS property \"{prop}\" — \
                         component \"{t}\" ({})",
                        length_form_hint(units, allow_auto)
                    ));
                }
            }
            return None;
        }
        if value.split_whitespace().nth(1).is_some() {
            return Some(format!(
                "value \"{value}\" is not valid for CSS property \"{prop}\" \
                 (single value expected — got multiple tokens)"
            ));
        }
        let tok = value;
        if bad_length_token(tok, units, allow_auto, signed) {
            return Some(format!(
                "value \"{value}\" is not valid for CSS property \"{prop}\" — {}",
                length_form_hint(units, allow_auto)
            ));
        }
        return None;
    }
    let spec = find_shorthand(prop)?;
    if !matches!(spec.kind, ShorthandKind::Box) {
        return None;
    }
    let first = spec.expands_to.first()?;
    let (units, allow_auto) = length_domain(&find_css_prop(first)?.parser)?;
    let toks: Vec<&str> = value.split_whitespace().collect();
    if toks.is_empty() || toks.len() > 4 {
        return Some(format!(
            "value \"{value}\" is not valid for CSS shorthand \"{prop}\" \
             (1-4 space-separated sides)"
        ));
    }
    toks.iter()
        .find(|t| bad_length_token(t, units, allow_auto, signed))
        .map(|t| {
            format!(
                "value \"{value}\" is not valid for CSS shorthand \"{prop}\" — \
                 component \"{t}\" ({})",
                length_form_hint(units, allow_auto)
            )
        })
}

/// display:inline 的预览差异单独报告为警告。
pub fn keyword_error(prop: &str, value: &str) -> Option<String> {
    let spec = find_css_prop(prop)?;
    if let CssValueParser::Keyword(allowed) = &spec.parser {
        let value = value.trim();
        if allowed.contains(&value)
            || (prop == "background-size" && value.split_ascii_whitespace().eq(["100%", "100%"]))
        {
            return None;
        }
        if prop == "background-size" && value == "stretch" {
            return Some(
                "background-size:stretch is outside the fence; use 100% 100% to stretch both axes"
                    .into(),
            );
        }
        if prop == "display" && value == "inline" {
            return None;
        }
        return Some(format!(
            "value \"{}\" is not valid for CSS property \"{}\" (allowed: {})",
            value,
            prop,
            allowed.join(" | ")
        ));
    }
    None
}

pub fn display_inline_warning(value: &str) -> Option<&'static str> {
    if value.trim() == "inline" {
        Some(
            "display:inline has no inline-flow layout in Yio — \
             the element is laid out as a flex container (children become flex items). \
             Use display:flex explicitly, or display:none to hide.",
        )
    } else {
        None
    }
}

pub fn transition_error(value: &str) -> Option<(crate::diagnostic::DiagnosticCode, String)> {
    use crate::diagnostic::DiagnosticCode;
    use yio_core::style::mapping::{try_parse_transition, TransitionError, TRANSITION_CHANNELS};
    try_parse_transition(value).err().map(|error| match error {
        TransitionError::Unsupported(prop) => (
            DiagnosticCode::FenceTransitionUnsupportedProp,
            format!("transition \"{value}\": \"{prop}\" is outside the supported transition channels; name the properties to animate ({})",
                TRANSITION_CHANNELS.iter().map(|(name,_)| *name).collect::<Vec<_>>().join(", ")),
        ),
        TransitionError::Invalid(message) => (DiagnosticCode::FenceBadCssValue, message),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_named_and_transparent_rejected_outside_color() {
        assert!(value_error("background-color", "red").is_some());
        assert!(value_error("border-color", "blue").is_some());
        assert!(value_error("background-color", "transparent").is_some());
        assert!(value_error("background-color", "rgba(0, 0, 0, 0)").is_none());
        assert!(value_error("color", "transparent").is_none());
        assert!(value_error("background-color", "#ff0000").is_none());
        assert!(value_error("background-color", "rgba(160, 58, 42, 0.25)").is_none());
    }

    #[test]
    fn length_family_unitless_rejected() {
        assert!(value_error("padding", "14px 6 16px 6").is_some());
        assert!(value_error("padding", "6").is_some());
        assert!(value_error("padding-top", "6").is_some());
        assert!(value_error("margin", "4 8").is_some());
        assert!(value_error("padding", "4px 8px").is_none());
        assert!(value_error("padding-top", "0").is_none());
        assert!(value_error("margin", "0 auto").is_none());
        assert!(value_error("width", "80vw").is_none());
        assert!(value_error("height", "100vh").is_none());
        assert!(value_error("top", "2vmin").is_none());
        assert!(value_error("width", "50%").is_none());
        assert!(value_error("width", "auto").is_none());
        assert!(value_error("gap", "8vw").is_none());
        assert!(value_error("padding", "2vmin 4vmax").is_none());
        assert!(value_error("font-size", "2vmin").is_none());
        assert!(value_error("letter-spacing", "0.1vmax").is_none());
        assert!(value_error("border-radius", "2vmin").is_none());
        assert!(value_error("padding-top", "env(safe-area-inset-top)").is_none());
        assert!(value_error("top", "env(safe-area-inset-left)").is_none());
        assert!(value_error("font-size", "env(safe-area-inset-bottom)").is_none());
        assert!(value_error("padding-top", "env(titlebar-area-x)").is_some());
        assert!(value_error("padding", "4%").is_some());
        assert!(value_error("font-size", "50%").is_some());
        assert!(value_error("font-size", "1.2em").is_some());
        assert!(value_error("padding-top", "4px 8px").is_some());
        assert!(value_error("padding", "1px 2px 3px 4px 5px").is_some());
    }

    #[test]
    fn border_radius_forms() {
        assert!(value_error("border-radius", "8px").is_none());
        assert!(value_error("border-radius", "8px 16px / 4px").is_none());
        assert!(value_error("border-radius", "50%").is_none());
        assert!(value_error("border-radius", "2vmin").is_none());
        assert!(value_error("border-radius", "1vw 2vh / env(safe-area-inset-top)").is_none());
        assert!(value_error("border-radius", "8").is_some());
        assert!(value_error("border-radius", "8px 16px 4px 2px 1px").is_some());
        assert!(value_error("border-radius", "8px / ").is_some());
    }

    #[test]
    fn line_height_number_px_normal_forms() {
        assert!(value_error("line-height", "1.6").is_none());
        assert!(value_error("line-height", "27px").is_none());
        assert!(value_error("line-height", "normal").is_none());
        assert!(value_error("line-height", "1.5em").is_some());
        assert!(value_error("line-height", "150%").is_some());
        assert!(value_error("line-height", "-2").is_some());
        assert!(value_error("line-height", "auto").is_some());
    }

    #[test]
    fn overflow_clip_and_typos_rejected() {
        assert!(value_error("overflow", "clip").is_some());
        assert!(value_error("overflow", "visibl").is_some());
        assert!(value_error("overflow", "hidden auto").is_none());
        assert!(value_error("overflow-x", "scroll").is_none());
    }

    #[test]
    fn filter_unsupported_fns_rejected() {
        assert!(value_error("filter", "blur(5px)").is_some());
        assert!(value_error("filter", "drop-shadow(2px 2px 4px black)").is_some());
        assert!(value_error("filter", "none").is_none());
        assert!(value_error("filter", "grayscale(1) brightness(0.8)").is_none());
    }

    fn shadow_layers(n: usize, prefix: &str) -> String {
        std::iter::repeat_n(format!("{prefix} 1px 1px #000"), n)
            .collect::<Vec<_>>()
            .join(", ")
    }

    #[test]
    fn box_shadow_layer_cap_rejected() {
        assert!(value_error("box-shadow", "none").is_none());
        assert!(value_error("box-shadow", "0 8px 26px rgba(95, 180, 212, 0.5)").is_none());
        assert!(value_error("box-shadow", &shadow_layers(8, "inset 0")).is_none());
        assert!(value_error("box-shadow", &shadow_layers(4, "0")).is_none());
        let err = value_error("box-shadow", &shadow_layers(9, "inset 0")).unwrap();
        assert!(
            err.contains("8 inset"),
            "error names the layer limits: {err}"
        );
        assert!(value_error("box-shadow", &shadow_layers(5, "0")).is_some());
        assert!(
            value_error("box-shadow", "10px").is_some(),
            "syntax error rejected"
        );
    }

    #[test]
    fn transform_unsupported_fns_rejected() {
        assert!(value_error("transform", "skew(10deg)").is_some());
        assert!(value_error("transform", "matrix(1,0,0,1,0,0)").is_some());
        assert!(value_error("transform", "none").is_none());
        assert!(value_error("transform", "translate(10px, 5px) rotate(45deg) scale(2)").is_none());
        assert!(value_error("transform", "translateX(10px) skewX(5deg)").is_some());
    }

    #[test]
    fn keyword_domain_checked_with_inline_exemption() {
        assert!(keyword_error("flex-direction", "sideways").is_some());
        assert!(keyword_error("flex-direction", "column").is_none());
        assert!(
            keyword_error("display", "inline").is_none(),
            "inline 豁免硬错"
        );
        assert!(keyword_error("display", "inline-block").is_some());
        assert!(display_inline_warning("inline").is_some());
        assert!(display_inline_warning("flex").is_none());
    }
}
