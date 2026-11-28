use crate::scene::animation::TransformAnim;
use crate::style::color_filter::{self, IDENTITY};
use crate::style::resolved::{
    BackgroundSize, BorderRadius, BorderStyle, BoxShadow, ClipPathDecl, CornerRadius, CursorStyle,
    DeferredLength, DisplayMode, GradCoord, Gradient, GradientStop, OverflowMode, OverflowWrap,
    RadialExtent, RadialShape, ResolvedStyle, SafeSide, SliceInsets, SnapAlign, SnapTypeMode,
    TextAlign, TextDecoration, TextSecurity, TextWrap, TransformOrigin, ViewportLen, ViewportUnit,
    WhiteSpace, WordBreak, GRADIENT_MAX_STOPS, MAX_INSET_SHADOW_LAYERS, MAX_OUTER_SHADOW_LAYERS,
};
use crate::transform::LenPct;
use taffy::geometry::{Rect, Size};
use taffy::style::{Dimension, LengthPercentage, LengthPercentageAuto};

/// 支持像素、百分比和 auto。无单位数值按像素解释。
pub fn parse_length(s: &str) -> LengthPercentageAuto {
    let s = s.trim();
    if s == "auto" {
        return LengthPercentageAuto::auto();
    }
    parse_lp(s).into()
}

pub fn parse_lp(s: &str) -> LengthPercentage {
    let s = s.trim();
    if let Some(pct) = s.strip_suffix('%') {
        if let Ok(v) = pct.trim().parse::<f32>() {
            return LengthPercentage::percent(v / 100.0);
        }
    }
    if let Some(px) = s.strip_suffix("px") {
        if let Ok(v) = px.trim().parse::<f32>() {
            return LengthPercentage::length(v);
        }
    }
    if let Ok(v) = s.parse::<f32>() {
        return LengthPercentage::length(v);
    }
    LengthPercentage::length(0.0)
}

fn parse_lp_strict(tok: &str) -> Option<LengthPercentage> {
    let tok = tok.trim();
    let num_part = tok
        .strip_suffix("px")
        .or_else(|| tok.strip_suffix('%'))
        .unwrap_or(tok);
    num_part.trim().parse::<f32>().ok()?;
    Some(parse_lp(tok))
}

/// 解析支持的圆形和多边形。调用方单独处理清除裁剪的 `none`。
pub fn parse_clip_path(value: &str) -> Option<ClipPathDecl> {
    let v = value.trim();
    if let Some(inner) = v.strip_prefix("circle(").and_then(|s| s.strip_suffix(')')) {
        return parse_circle_clip(inner.trim());
    }
    if let Some(inner) = v.strip_prefix("polygon(").and_then(|s| s.strip_suffix(')')) {
        return parse_polygon_clip(inner.trim());
    }
    None
}

fn parse_circle_clip(inner: &str) -> Option<ClipPathDecl> {
    let tokens: Vec<&str> = inner.split_whitespace().collect();
    let (radius_tok, pos) = match tokens.as_slice() {
        [r] => (*r, None),
        [r, kw, x, y] if kw.eq_ignore_ascii_case("at") => (*r, Some((*x, *y))),
        _ => return None,
    };
    if radius_tok.starts_with('-') {
        return None;
    }
    let radius = parse_lp_strict(radius_tok)?;
    let (cx, cy) = match pos {
        None => (
            LengthPercentage::percent(0.5),
            LengthPercentage::percent(0.5),
        ),
        Some((x, y)) => (parse_lp_strict(x)?, parse_lp_strict(y)?),
    };
    Some(ClipPathDecl::Circle { radius, cx, cy })
}

/// 多边形至多 16 个顶点，与宿主着色器的顶点槽数一致。
fn parse_polygon_clip(inner: &str) -> Option<ClipPathDecl> {
    let mut points = Vec::new();
    for pair in inner.split(',') {
        let mut it = pair.split_whitespace();
        let x = parse_lp_strict(it.next()?)?;
        let y = parse_lp_strict(it.next()?)?;
        if it.next().is_some() {
            return None;
        }
        points.push((x, y));
    }
    if !(3..=16).contains(&points.len()) {
        return None;
    }
    Some(ClipPathDecl::Polygon { points })
}

pub fn parse_dimension(s: &str) -> Dimension {
    let s = s.trim();
    if s == "auto" {
        return Dimension::auto();
    }
    match parse_lp(s).expand() {
        taffy::style::ExpandedLengthPercentage::Length(v) => Dimension::length(v),
        taffy::style::ExpandedLengthPercentage::Percent(v) => Dimension::percent(v),
        _ => Dimension::length(0.0),
    }
}

fn try_viewport(s: &str) -> Option<ViewportLen> {
    let s = s.trim();
    const SUFFIXES: [(&str, ViewportUnit); 4] = [
        ("vw", ViewportUnit::Vw),
        ("vh", ViewportUnit::Vh),
        ("vmin", ViewportUnit::Vmin),
        ("vmax", ViewportUnit::Vmax),
    ];
    for (suffix, unit) in SUFFIXES {
        if let Some(num) = s.strip_suffix(suffix) {
            if let Ok(v) = num.trim().parse::<f32>() {
                return Some(ViewportLen { value: v, unit });
            }
        }
    }
    None
}

fn try_env(s: &str) -> Option<SafeSide> {
    match s.trim() {
        "env(safe-area-inset-top)" => Some(SafeSide::Top),
        "env(safe-area-inset-right)" => Some(SafeSide::Right),
        "env(safe-area-inset-bottom)" => Some(SafeSide::Bottom),
        "env(safe-area-inset-left)" => Some(SafeSide::Left),
        _ => None,
    }
}

fn try_deferred(s: &str) -> Option<DeferredLength> {
    try_viewport(s)
        .map(DeferredLength::Viewport)
        .or_else(|| try_env(s).map(DeferredLength::SafeInset))
}

/// 延迟长度在布局时依赖画布尺寸。改写为普通长度时也要清除旧的延迟声明。
fn apply_size_decl(vp: &mut Option<DeferredLength>, ts_slot: &mut Dimension, value: &str) {
    if let Some(v) = try_deferred(value) {
        *vp = Some(v);
        *ts_slot = Dimension::length(0.0);
    } else {
        *vp = None;
        *ts_slot = parse_dimension(value);
    }
}

fn apply_minmax_decl(
    vp: &mut Option<DeferredLength>,
    ts_slot: &mut LengthPercentageAuto,
    value: &str,
) {
    let mut d = Dimension::auto();
    apply_size_decl(vp, &mut d, value);
    *ts_slot = match d.expand() {
        taffy::style::ExpandedDimension::Length(v) => LengthPercentageAuto::length(v),
        taffy::style::ExpandedDimension::Percent(v) => LengthPercentageAuto::percent(v),
        _ => LengthPercentageAuto::auto(),
    };
}

/// 将一至四个像素长度按 CSS 顺序展开为上、右、下、左。
pub fn parse_four(s: &str) -> Option<[f32; 4]> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let p = |i: usize| -> Option<f32> {
        parts
            .get(i)
            .and_then(|x| x.strip_suffix("px").unwrap_or(x).trim().parse::<f32>().ok())
    };
    Some(match parts.len() {
        1 => {
            let v = p(0)?;
            [v, v, v, v]
        }
        2 => [p(0)?, p(1)?, p(0)?, p(1)?],
        3 => [p(0)?, p(1)?, p(2)?, p(1)?],
        _ => [p(0)?, p(1)?, p(2)?, p(3)?],
    })
}

fn parse_px_or_deferred(tok: &str) -> Option<(LengthPercentage, Option<DeferredLength>)> {
    let tok = tok.trim();
    if let Some(v) = try_deferred(tok) {
        return Some((LengthPercentage::length(0.0), Some(v)));
    }
    let px = tok
        .strip_suffix("px")
        .unwrap_or(tok)
        .trim()
        .parse::<f32>()
        .ok()?;
    Some((LengthPercentage::length(px), None))
}

fn parse_padding_four(s: &str) -> Option<([LengthPercentage; 4], [Option<DeferredLength>; 4])> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let p = |i: usize| parse_px_or_deferred(parts.get(i)?);
    let (v0, d0) = p(0)?;
    Some(match parts.len() {
        1 => ([v0, v0, v0, v0], [d0, d0, d0, d0]),
        2 => {
            let (v1, d1) = p(1)?;
            ([v0, v1, v0, v1], [d0, d1, d0, d1])
        }
        3 => {
            let (v1, d1) = p(1)?;
            let (v2, d2) = p(2)?;
            ([v0, v1, v2, v1], [d0, d1, d2, d1])
        }
        _ => {
            let (v1, d1) = p(1)?;
            let (v2, d2) = p(2)?;
            let (v3, d3) = p(3)?;
            ([v0, v1, v2, v3], [d0, d1, d2, d3])
        }
    })
}

fn parse_gap_pair(s: &str) -> Option<[(LengthPercentage, Option<DeferredLength>); 2]> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let p = |i: usize| parse_px_or_deferred(parts.get(i)?);
    match parts.len() {
        1 => {
            let v = p(0)?;
            Some([v, v])
        }
        2 => Some([p(0)?, p(1)?]),
        _ => None,
    }
}

/// 每条边的 Taffy 值与延迟声明配对保存。
fn parse_margin_four(s: &str) -> Option<([LengthPercentageAuto; 4], [Option<DeferredLength>; 4])> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let p = |i: usize| -> Option<(LengthPercentageAuto, Option<DeferredLength>)> {
        let x = parts.get(i)?.trim();
        if let Some(v) = try_deferred(x) {
            return Some((LengthPercentageAuto::length(0.0), Some(v)));
        }
        if x == "auto" {
            return Some((LengthPercentageAuto::auto(), None));
        }
        if let Some(pct) = x.strip_suffix('%') {
            return Some((
                LengthPercentageAuto::percent(pct.parse::<f32>().ok()? / 100.0),
                None,
            ));
        }
        let px = x
            .strip_suffix("px")
            .unwrap_or(x)
            .trim()
            .parse::<f32>()
            .ok()?;
        Some((LengthPercentageAuto::length(px), None))
    };
    Some(match parts.len() {
        1 => {
            let (v, vp) = p(0)?;
            ([v, v, v, v], [vp, vp, vp, vp])
        }
        2 => {
            let (a, va) = p(0)?;
            let (b, vb) = p(1)?;
            ([a, b, a, b], [va, vb, va, vb])
        }
        3 => {
            let (a, va) = p(0)?;
            let (b, vb) = p(1)?;
            let (c, vc) = p(2)?;
            ([a, b, c, b], [va, vb, vc, vb])
        }
        _ => {
            let (a, va) = p(0)?;
            let (b, vb) = p(1)?;
            let (c, vc) = p(2)?;
            let (d, vd) = p(3)?;
            ([a, b, c, d], [va, vb, vc, vd])
        }
    })
}

/// 按 CSS 书写顺序合成矩阵，先应用排在前面的滤镜。
fn parse_filter(value: &str) -> Option<[f32; 20]> {
    let v = value.trim();
    if v == "none" || v.is_empty() {
        return None;
    }
    let mut acc = IDENTITY;
    let mut any = false;
    for func in v.split_whitespace() {
        let (name, arg) = match func.split_once('(') {
            Some((n, rest)) => {
                let arg = rest.trim_end_matches(')');
                (n.trim(), arg.trim())
            }
            None => continue,
        };
        let m = match name {
            "grayscale" => {
                let x = parse_number(arg).unwrap_or(1.0);
                color_filter::saturate(1.0 - x)
            }
            "brightness" => color_filter::brightness(parse_number(arg).unwrap_or(1.0)),
            "contrast" => color_filter::contrast(parse_number(arg).unwrap_or(1.0)),
            "saturate" => color_filter::saturate(parse_number(arg).unwrap_or(1.0)),
            "hue-rotate" => {
                let deg = arg
                    .trim_end_matches("deg")
                    .trim()
                    .parse::<f32>()
                    .unwrap_or(0.0);
                color_filter::hue_rotate(deg)
            }
            "invert" => {
                let x = parse_number(arg).unwrap_or(1.0).clamp(0.0, 1.0);
                let mut m = IDENTITY;
                m[0] = 1.0 - 2.0 * x;
                m[6] = 1.0 - 2.0 * x;
                m[12] = 1.0 - 2.0 * x;
                m[4] = x;
                m[9] = x;
                m[14] = x;
                m
            }
            "sepia" => color_filter::sepia(),
            _ => continue,
        };
        acc = color_filter::concat(&m, &acc);
        any = true;
    }
    if any {
        Some(acc)
    } else {
        None
    }
}

fn parse_number(s: &str) -> Option<f32> {
    let s = s.trim();
    if let Some(p) = s.strip_suffix('%') {
        p.trim().parse::<f32>().ok().map(|v| v / 100.0)
    } else {
        s.parse::<f32>().ok()
    }
}

fn parse_flex_basis(tok: &str) -> Option<Dimension> {
    let tok = tok.trim();
    if tok == "auto" {
        return Some(Dimension::auto());
    }
    let (num, is_px) = tok
        .strip_suffix("px")
        .map(|s| (s.trim(), true))
        .or_else(|| tok.strip_suffix('%').map(|s| (s.trim(), false)))?;
    let v = num.parse::<f32>().ok()?;
    Some(if is_px {
        Dimension::length(v)
    } else {
        Dimension::percent(v / 100.0)
    })
}

/// 百分比保存为源图对应边长的比例，绘制时换算。
fn parse_slice(value: &str) -> Option<SliceInsets> {
    let nums: Vec<f32> = value
        .split_whitespace()
        .map(|tok| {
            if let Some(p) = tok.strip_suffix('%') {
                p.parse::<f32>().ok().map(|v| v / 100.0)
            } else {
                tok.parse::<f32>().ok()
            }
        })
        .collect::<Option<Vec<_>>>()?;
    let (t, r, b, l) = match nums.len() {
        1 => (nums[0], nums[0], nums[0], nums[0]),
        2 => (nums[0], nums[1], nums[0], nums[1]),
        3 => (nums[0], nums[1], nums[2], nums[1]),
        4 => (nums[0], nums[1], nums[2], nums[3]),
        _ => return None,
    };
    Some(SliceInsets {
        top: t,
        right: r,
        bottom: b,
        left: l,
    })
}

fn parse_radius_group(s: &str) -> Option<([LengthPercentage; 4], [Option<DeferredLength>; 4])> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let p = |i: usize| -> Option<(LengthPercentage, Option<DeferredLength>)> {
        let tok = parts.get(i)?.trim();
        if tok == "auto" || tok == "inherit" || tok == "initial" {
            return None;
        }
        if let Some(v) = try_deferred(tok) {
            return Some((LengthPercentage::length(0.0), Some(v)));
        }
        let num_part = tok.trim_end_matches("px").trim_end_matches('%');
        if num_part.trim().parse::<f32>().is_err() {
            return None;
        }
        Some((parse_lp(tok), None))
    };
    let (v0, d0) = p(0)?;
    Some(match parts.len() {
        1 => ([v0, v0, v0, v0], [d0, d0, d0, d0]),
        2 => {
            let (v1, d1) = p(1)?;
            ([v0, v1, v0, v1], [d0, d1, d0, d1])
        }
        3 => {
            let (v1, d1) = p(1)?;
            let (v2, d2) = p(2)?;
            ([v0, v1, v2, v1], [d0, d1, d2, d1])
        }
        _ => {
            let (v1, d1) = p(1)?;
            let (v2, d2) = p(2)?;
            let (v3, d3) = p(3)?;
            ([v0, v1, v2, v3], [d0, d1, d2, d3])
        }
    })
}

pub fn parse_color(s: &str) -> Option<[f32; 4]> {
    let s = s.trim();
    let lower = s.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|r| r.strip_suffix(')'))
    {
        return parse_rgb_inner(rest);
    }
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0])
    } else if s.len() == 8 {
        let r = u8::from_str_radix(&s[0..2], 16).ok()?;
        let g = u8::from_str_radix(&s[2..4], 16).ok()?;
        let b = u8::from_str_radix(&s[4..6], 16).ok()?;
        let a = u8::from_str_radix(&s[6..8], 16).ok()?;
        Some([
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ])
    } else if s.len() == 4 {
        let r = u8::from_str_radix(&s[0..1], 16).ok()?;
        let g = u8::from_str_radix(&s[1..2], 16).ok()?;
        let b = u8::from_str_radix(&s[2..3], 16).ok()?;
        let a = u8::from_str_radix(&s[3..4], 16).ok()?;
        Some([
            (r * 17) as f32 / 255.0,
            (g * 17) as f32 / 255.0,
            (b * 17) as f32 / 255.0,
            (a * 17) as f32 / 255.0,
        ])
    } else if s.len() == 3 {
        let r = u8::from_str_radix(&s[0..1], 16).ok()?;
        let g = u8::from_str_radix(&s[1..2], 16).ok()?;
        let b = u8::from_str_radix(&s[2..3], 16).ok()?;
        Some([
            (r * 17) as f32 / 255.0,
            (g * 17) as f32 / 255.0,
            (b * 17) as f32 / 255.0,
            1.0,
        ])
    } else {
        None
    }
}

fn parse_rgb_inner(inner: &str) -> Option<[f32; 4]> {
    let (color_part, alpha_part) = if let Some((c, a)) = inner.split_once('/') {
        (c, Some(a.trim()))
    } else {
        (inner, None)
    };
    let comps: Vec<&str> = color_part
        .split(|ch: char| ch == ',' || ch.is_whitespace())
        .filter(|p| !p.trim().is_empty())
        .collect();
    let (rgb, legacy_alpha) = match comps.len() {
        3 => (comps.as_slice(), None),
        4 if alpha_part.is_none() => (&comps[0..3], Some(comps[3])),
        _ => return None,
    };
    let r = parse_component(rgb[0])?;
    let g = parse_component(rgb[1])?;
    let b = parse_component(rgb[2])?;
    let a = match alpha_part {
        Some(a) => parse_alpha(a)?,
        None => match legacy_alpha {
            Some(a) => parse_alpha(a)?,
            None => 1.0,
        },
    };
    Some([r, g, b, a])
}

fn parse_component(p: &str) -> Option<f32> {
    let p = p.trim();
    if let Some(pct) = p.strip_suffix('%') {
        let v: f32 = pct.trim().parse().ok()?;
        Some((v / 100.0).clamp(0.0, 1.0))
    } else {
        let v: f32 = p.parse().ok()?;
        Some((v / 255.0).clamp(0.0, 1.0))
    }
}

fn parse_alpha(p: &str) -> Option<f32> {
    let p = p.trim();
    if let Some(pct) = p.strip_suffix('%') {
        let v: f32 = pct.trim().parse().ok()?;
        Some((v / 100.0).clamp(0.0, 1.0))
    } else {
        let v: f32 = p.parse().ok()?;
        Some(v.clamp(0.0, 1.0))
    }
}

/// 返回去除 `url()` 包装和可选引号后的图片路径。
pub fn parse_url(value: &str) -> Option<String> {
    let v = value.trim();
    let inner = v.strip_prefix("url(")?.strip_suffix(")")?;
    let inner = inner.trim();
    let len = inner.len();
    if len == 0 {
        return None;
    }
    let path = if len >= 2
        && ((inner.starts_with('"') && inner.ends_with('"'))
            || (inner.starts_with('\'') && inner.ends_with('\'')))
    {
        &inner[1..len - 1]
    } else {
        inner
    };
    let path = path.trim();
    if path.is_empty() {
        None
    } else {
        Some(path.to_string())
    }
}

/// 解析线性或径向渐变，色标位置在此补齐，盒尺寸留到绘制时确定。
pub fn parse_gradient(value: &str) -> Option<Gradient> {
    let v = value.trim();
    if let Some(inner) = v
        .strip_prefix("linear-gradient(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_linear_gradient(inner);
    }
    if let Some(inner) = v
        .strip_prefix("radial-gradient(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_radial_gradient(inner);
    }
    None
}

/// 只在括号外分割逗号，允许颜色和缓动函数自身带逗号。
pub fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(s[start..].trim());
    parts
}

fn split_top_level_ws(s: &str) -> Vec<String> {
    let mut toks = Vec::new();
    let mut cur = String::new();
    let mut depth = 0usize;
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                cur.push(ch);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !cur.is_empty() {
                    toks.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        toks.push(cur);
    }
    toks
}

fn linear_dir_angle(tok: &str) -> Option<f32> {
    match tok {
        "to top" => Some(0.0),
        "to right" => Some(90.0),
        "to bottom" => Some(180.0),
        "to left" => Some(270.0),
        _ => tok
            .strip_suffix("deg")
            .and_then(|n| n.trim().parse::<f32>().ok()),
    }
}

fn stop_pos(tok: &str) -> Option<f32> {
    if let Some(pct) = tok.strip_suffix('%') {
        return pct.trim().parse::<f32>().ok().map(|v| v / 100.0);
    }
    if tok == "0" {
        return Some(0.0);
    }
    None
}

fn stop_color(tok: &str) -> Option<[f32; 4]> {
    if tok.eq_ignore_ascii_case("transparent") {
        return Some([0.0, 0.0, 0.0, 0.0]);
    }
    parse_color(tok)
}

/// 倒序的色标会被移到前一个色标的位置，重合的色标可以形成硬边。
fn parse_gradient_stops(parts: &[&str]) -> Option<Vec<GradientStop>> {
    if parts.is_empty() || parts.len() > GRADIENT_MAX_STOPS {
        return None;
    }
    let mut raw: Vec<([f32; 4], Option<f32>)> = Vec::with_capacity(parts.len());
    for p in parts {
        let toks = split_top_level_ws(p);
        if toks.is_empty() || toks.len() > 2 {
            return None;
        }
        let color = stop_color(&toks[0])?;
        let pos = match toks.get(1) {
            Some(t) => Some(stop_pos(t)?),
            None => None,
        };
        raw.push((color, pos));
    }
    let n = raw.len();
    let mut pos: Vec<f32> = raw.iter().map(|(_, p)| p.unwrap_or(f32::NAN)).collect();
    if n == 1 {
        pos[0] = if pos[0].is_nan() { 0.0 } else { pos[0] };
    } else if pos.iter().all(|v| v.is_nan()) {
        for (k, v) in pos.iter_mut().enumerate() {
            *v = k as f32 / (n - 1) as f32;
        }
    } else {
        for v in pos.iter_mut() {
            if v.is_nan() {
                *v = 0.0;
            } else {
                break;
            }
        }
        for v in pos.iter_mut().rev() {
            if v.is_nan() {
                *v = 1.0;
            } else {
                break;
            }
        }
        let mut i = 0;
        while i < n {
            if pos[i].is_nan() {
                let mut j = i;
                while j < n && pos[j].is_nan() {
                    j += 1;
                }
                let a = if i > 0 { pos[i - 1] } else { 0.0 };
                let b = if j < n { pos[j] } else { 1.0 };
                let run = j - i;
                for (k, v) in pos.iter_mut().enumerate().take(j).skip(i) {
                    *v = a + (b - a) * (k - i + 1) as f32 / (run + 1) as f32;
                }
                i = j;
            } else {
                i += 1;
            }
        }
    }
    let mut prev = f32::NEG_INFINITY;
    let stops = raw
        .into_iter()
        .zip(pos)
        .map(|((color, _), mut p)| {
            p = p.max(prev);
            prev = p;
            GradientStop { color, pos: p }
        })
        .collect();
    Some(stops)
}

fn parse_linear_gradient(inner: &str) -> Option<Gradient> {
    let parts = split_top_level_commas(inner);
    if parts.len() < 2 {
        return None;
    }
    let (angle_deg, stop_parts) = match linear_dir_angle(parts[0]) {
        Some(a) => (a, &parts[1..]),
        None => (180.0, &parts[..]),
    };
    let stops = parse_gradient_stops(stop_parts)?;
    Some(Gradient::Linear { angle_deg, stops })
}

fn radial_size_keyword(tok: &str) -> Option<RadialExtent> {
    match tok {
        "closest-side" => Some(RadialExtent::ClosestSide),
        "farthest-side" => Some(RadialExtent::FarthestSide),
        "closest-corner" => Some(RadialExtent::ClosestCorner),
        "farthest-corner" => Some(RadialExtent::FarthestCorner),
        _ => None,
    }
}

fn grad_px(tok: &str) -> Option<f32> {
    tok.strip_suffix("px")
        .unwrap_or(tok)
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

fn grad_coord(tok: &str) -> Option<GradCoord> {
    if let Some(pct) = tok.strip_suffix('%') {
        return pct
            .trim()
            .parse::<f32>()
            .ok()
            .map(|v| GradCoord::Pct(v / 100.0));
    }
    grad_px(tok).map(GradCoord::Px)
}

fn parse_radial_config(s: &str) -> Option<(RadialShape, RadialExtent, [GradCoord; 2])> {
    let toks = split_top_level_ws(s);
    if toks.is_empty() {
        return None;
    }
    let mut shape: Option<&str> = None;
    let mut extent: Option<RadialExtent> = None;
    let mut len1: Option<f32> = None;
    let mut len2: Option<f32> = None;
    let mut center = [GradCoord::Pct(0.5), GradCoord::Pct(0.5)];
    let mut i = 0usize;
    while i < toks.len() {
        let t = toks[i].as_str();
        if t == "circle" || t == "ellipse" {
            if shape.is_some() {
                return None;
            }
            shape = Some(t);
            i += 1;
        } else if let Some(kw) = radial_size_keyword(t) {
            if extent.is_some() || len1.is_some() {
                return None;
            }
            extent = Some(kw);
            i += 1;
        } else if t == "at" {
            let cx = toks.get(i + 1).and_then(|t| grad_coord(t))?;
            let cy = toks.get(i + 2).and_then(|t| grad_coord(t))?;
            center = [cx, cy];
            i += 3;
            if i != toks.len() {
                return None;
            }
        } else {
            let v = grad_px(t)?;
            if extent.is_some() || len1.is_some() && len2.is_some() {
                return None;
            }
            if len1.is_none() {
                len1 = Some(v);
            } else {
                len2 = Some(v);
            }
            i += 1;
        }
    }
    match shape {
        Some("circle") if len2.is_some() => return None,
        Some("ellipse") if len1.is_some() != len2.is_some() => return None,
        _ => {}
    }
    let extent = match (extent, len1, len2) {
        (Some(kw), None, None) => kw,
        (None, None, None) => RadialExtent::FarthestCorner,
        (None, Some(a), b) => RadialExtent::Explicit(Some(a), b),
        _ => return None,
    };
    let shape = match shape {
        Some("circle") => RadialShape::Circle,
        _ => RadialShape::Ellipse,
    };
    Some((shape, extent, center))
}

fn parse_radial_gradient(inner: &str) -> Option<Gradient> {
    let parts = split_top_level_commas(inner);
    if parts.len() < 2 {
        return None;
    }
    let (shape, extent, center, stop_parts) = match parse_radial_config(parts[0]) {
        Some((sh, e, c)) => (sh, e, c, &parts[1..]),
        None => (
            RadialShape::Ellipse,
            RadialExtent::FarthestCorner,
            [GradCoord::Pct(0.5), GradCoord::Pct(0.5)],
            &parts[..],
        ),
    };
    let stops = parse_gradient_stops(stop_parts)?;
    Some(Gradient::Radial {
        extent,
        shape,
        center,
        stops,
    })
}

use crate::style::resolved::LocalTransform;
use crate::transform::{self, Affine2};

/// 按 CSS 顺序组合静态变换。最左侧的函数对应最外层矩阵。
pub fn parse_transform(value: &str) -> LocalTransform {
    let mut m = transform::IDENTITY;
    for (name, args) in iter_transform_funcs(value.trim()) {
        if let Some(fm) = func_to_matrix(name, args) {
            m = transform::mul(&m, &fm);
        }
    }
    LocalTransform { matrix: m }
}

/// 关键帧分别插值平移、旋转和缩放。重复分量以后者为准，按平移、旋转、缩放的固定顺序组合。
pub fn parse_transform_trs(value: &str) -> Option<TransformAnim> {
    let value = value.trim();
    if value == "none" {
        return Some(TransformAnim::default());
    }
    let funcs = iter_transform_funcs(value);
    if funcs.is_empty() {
        return None;
    }
    let mut out = TransformAnim::default();
    for (name, args) in funcs {
        let parts: Vec<&str> = args.split(',').map(str::trim).collect();
        match name {
            "translate" => {
                if parts.len() > 2 || parts.is_empty() {
                    return None;
                }
                let x = parse_len_pct(parts[0])?;
                let y = if let Some(y) = parts.get(1) {
                    parse_len_pct(y)?
                } else {
                    LenPct::ZERO
                };
                out.translate = Some([x, y]);
            }
            "translateX" => {
                if parts.len() != 1 {
                    return None;
                }
                out.translate = Some([parse_len_pct(parts[0])?, LenPct::ZERO]);
            }
            "translateY" => {
                if parts.len() != 1 {
                    return None;
                }
                out.translate = Some([LenPct::ZERO, parse_len_pct(parts[0])?]);
            }
            "scale" => {
                if parts.len() != 1 && parts.len() != 2 {
                    return None;
                }
                let sx = parts[0].parse::<f32>().ok()?;
                let sy = if let Some(y) = parts.get(1) {
                    y.parse::<f32>().ok()?
                } else {
                    sx
                };
                out.scale = Some([sx, sy]);
            }
            "rotate" => {
                if parts.len() != 1 {
                    return None;
                }
                let deg = parts[0]
                    .trim_end_matches("deg")
                    .trim()
                    .parse::<f32>()
                    .ok()?;
                out.rotate = Some(deg.to_radians());
            }
            _ => return None,
        }
    }
    Some(out)
}

/// 同时保留平移量的像素与百分比分量，待布局后按元素尺寸换算。
pub fn parse_len_pct(v: &str) -> Option<crate::transform::LenPct> {
    let v = v.trim();
    if let Some(pct) = v.strip_suffix('%') {
        let pct = pct.trim().parse::<f32>().ok()?;
        return Some(crate::transform::LenPct { px: 0.0, pct });
    }
    let px = v.trim_end_matches("px").trim().parse::<f32>().ok()?;
    Some(crate::transform::LenPct { px, pct: 0.0 })
}

/// 百分比原点保留到元素尺寸确定后再换算。
pub fn parse_transform_origin(value: &str) -> Option<TransformOrigin> {
    let origin_kw = |t: &str| -> Option<crate::transform::LenPct> {
        match t {
            "left" | "top" => Some(crate::transform::LenPct { px: 0.0, pct: 0.0 }),
            "center" => Some(crate::transform::LenPct { px: 0.0, pct: 50.0 }),
            "right" | "bottom" => Some(crate::transform::LenPct {
                px: 0.0,
                pct: 100.0,
            }),
            _ => parse_len_pct(t),
        }
    };
    let parts: Vec<&str> = value.split_whitespace().collect();
    match parts.len() {
        1 => {
            let x = origin_kw(parts[0])?;
            Some(TransformOrigin {
                x,
                y: crate::transform::LenPct { px: 0.0, pct: 50.0 },
            })
        }
        2 => Some(TransformOrigin {
            x: origin_kw(parts[0])?,
            y: origin_kw(parts[1])?,
        }),
        _ => None,
    }
}

fn iter_transform_funcs(s: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'-') {
            i += 1;
        }
        let name = &s[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'(' {
            break;
        }
        i += 1;
        let args_start = i;
        while i < bytes.len() && bytes[i] != b')' {
            i += 1;
        }
        let args = &s[args_start..i];
        if i < bytes.len() {
            i += 1;
        }
        if !name.is_empty() {
            out.push((name, args));
        }
    }
    out
}

fn func_to_matrix(name: &str, args: &str) -> Option<Affine2> {
    let parts: Vec<&str> = args.split(',').map(|p| p.trim()).collect();
    match name {
        "translate" => {
            let x = parse_px(parts.first().copied().unwrap_or("0"))?;
            let y = parse_px(parts.get(1).copied().unwrap_or("0"))?;
            Some(transform::from_translate(x, y))
        }
        "translateX" => {
            let x = parse_px(parts.first().copied().unwrap_or("0"))?;
            Some(transform::from_translate(x, 0.0))
        }
        "translateY" => {
            let y = parse_px(parts.first().copied().unwrap_or("0"))?;
            Some(transform::from_translate(0.0, y))
        }
        "rotate" => {
            let deg = parts.first().copied().unwrap_or("0");
            let deg = deg.trim_end_matches("deg").trim().parse::<f32>().ok()?;
            Some(transform::from_rotate(deg.to_radians()))
        }
        "scale" => {
            let sx = parts.first().copied().unwrap_or("1").parse::<f32>().ok()?;
            let sy = parts
                .get(1)
                .copied()
                .unwrap_or(&sx.to_string())
                .parse::<f32>()
                .ok()?;
            Some(transform::from_scale(sx, sy))
        }
        "scaleX" => {
            let sx = parts.first().copied().unwrap_or("1").parse::<f32>().ok()?;
            Some(transform::from_scale(sx, 1.0))
        }
        "scaleY" => {
            let sy = parts.first().copied().unwrap_or("1").parse::<f32>().ok()?;
            Some(transform::from_scale(1.0, sy))
        }
        _ => None,
    }
}

fn parse_overflow(value: &str) -> Option<OverflowMode> {
    match value.trim() {
        "visible" => Some(OverflowMode::Visible),
        "hidden" => Some(OverflowMode::Hidden),
        "scroll" => Some(OverflowMode::Scroll),
        "auto" => Some(OverflowMode::Auto),
        _ => None,
    }
}

/// 支持 `none` 以及沿单轴的 `mandatory` 吸附。
pub fn parse_scroll_snap_type(value: &str) -> Option<SnapTypeMode> {
    match value.trim() {
        "none" => Some(SnapTypeMode::None),
        "x mandatory" => Some(SnapTypeMode::XMandatory),
        "y mandatory" => Some(SnapTypeMode::YMandatory),
        _ => None,
    }
}

pub fn parse_scroll_snap_align(value: &str) -> Option<SnapAlign> {
    match value.trim() {
        "none" => Some(SnapAlign::None),
        "start" => Some(SnapAlign::Start),
        "center" => Some(SnapAlign::Center),
        "end" => Some(SnapAlign::End),
        _ => None,
    }
}

fn parse_border_value(value: &str) -> Option<(f32, BorderStyle, Option<[f32; 4]>)> {
    let mut w: Option<f32> = None;
    let mut style: BorderStyle = BorderStyle::None;
    let mut color: Option<[f32; 4]> = None;
    for tok in value.split_whitespace() {
        if color.is_none() {
            if let Some(c) = parse_color(tok) {
                color = Some(c);
                continue;
            }
        }
        match tok {
            "solid" => {
                style = BorderStyle::Solid;
                continue;
            }
            "dashed" => {
                style = BorderStyle::Dashed;
                continue;
            }
            "dotted" => {
                style = BorderStyle::Dotted;
                continue;
            }
            "double" => {
                style = BorderStyle::Double;
                continue;
            }
            "none" => {
                style = BorderStyle::None;
                continue;
            }
            _ => {}
        }
        if w.is_none() {
            if let Some(px) = tok
                .strip_suffix("px")
                .and_then(|s| s.trim().parse::<f32>().ok())
            {
                w = Some(px);
            }
        }
    }
    Some((w?, style, color))
}

enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

fn apply_border_side(style: &mut ResolvedStyle, side: Side, value: &str) -> bool {
    let Some((w, bstyle, color)) = parse_border_value(value) else {
        return false;
    };
    let lp = LengthPercentage::length(w);
    let ts = &mut style.taffy_style;
    match side {
        Side::Top => ts.border.top = lp,
        Side::Right => ts.border.right = lp,
        Side::Bottom => ts.border.bottom = lp,
        Side::Left => ts.border.left = lp,
    }
    if let Some(c) = color {
        style.border_color = Some(c);
    }
    style.border_style = bstyle;
    true
}

fn apply_padding_side(style: &mut ResolvedStyle, side: Side, value: &str) -> bool {
    let ([v, _, _, _], [d, _, _, _]) = match parse_padding_four(value) {
        Some(f) => f,
        None => return false,
    };
    let lp = v;
    let idx = match side {
        Side::Top => 0,
        Side::Right => 1,
        Side::Bottom => 2,
        Side::Left => 3,
    };
    style.viewport.padding[idx] = d;
    let ts = &mut style.taffy_style;
    match side {
        Side::Top => ts.padding.top = lp,
        Side::Right => ts.padding.right = lp,
        Side::Bottom => ts.padding.bottom = lp,
        Side::Left => ts.padding.left = lp,
    }
    true
}

fn apply_margin_side(style: &mut ResolvedStyle, side: Side, value: &str) -> bool {
    let ([v, _, _, _], [vp, _, _, _]) = match parse_margin_four(value) {
        Some(f) => f,
        None => return false,
    };
    let idx = match side {
        Side::Top => 0,
        Side::Right => 1,
        Side::Bottom => 2,
        Side::Left => 3,
    };
    style.viewport.margin[idx] = vp;
    let ts = &mut style.taffy_style;
    match side {
        Side::Top => ts.margin.top = v,
        Side::Right => ts.margin.right = v,
        Side::Bottom => ts.margin.bottom = v,
        Side::Left => ts.margin.left = v,
    }
    true
}

fn apply_inset_side(style: &mut ResolvedStyle, idx: usize, value: &str) -> bool {
    let lp = if let Some(v) = try_deferred(value) {
        style.viewport.inset[idx] = Some(v);
        taffy::style::LengthPercentageAuto::length(0.0)
    } else {
        style.viewport.inset[idx] = None;
        if let Some(px) = parse_px(value) {
            taffy::style::LengthPercentageAuto::length(px)
        } else if let Some(pct) = value.trim().strip_suffix('%') {
            match pct.trim().parse::<f32>() {
                Ok(v) => taffy::style::LengthPercentageAuto::percent(v / 100.0),
                Err(_) => return false,
            }
        } else if value.trim() == "auto" {
            taffy::style::LengthPercentageAuto::auto()
        } else {
            return false;
        }
    };
    let ts = &mut style.taffy_style;
    match idx {
        0 => ts.inset.top = lp,
        1 => ts.inset.right = lp,
        2 => ts.inset.bottom = lp,
        _ => ts.inset.left = lp,
    }
    true
}

/// 应用一条声明。返回值表示此处理分支是否接受该声明。
pub fn apply_decl(style: &mut ResolvedStyle, prop: &str, value: &str) -> bool {
    let ts = &mut style.taffy_style;
    match prop.trim() {
        "width" => {
            apply_size_decl(&mut style.viewport.width, &mut ts.size.width, value);
            true
        }
        "height" => {
            apply_size_decl(&mut style.viewport.height, &mut ts.size.height, value);
            true
        }
        "min-width" => {
            apply_minmax_decl(&mut style.viewport.min_width, &mut ts.min_size.width, value);
            true
        }
        "min-height" => {
            apply_minmax_decl(
                &mut style.viewport.min_height,
                &mut ts.min_size.height,
                value,
            );
            true
        }
        "max-width" => {
            apply_minmax_decl(&mut style.viewport.max_width, &mut ts.max_size.width, value);
            true
        }
        "max-height" => {
            apply_minmax_decl(
                &mut style.viewport.max_height,
                &mut ts.max_size.height,
                value,
            );
            true
        }
        "padding" => {
            let ([t, r, b, l], d) = match parse_padding_four(value) {
                Some(v) => v,
                None => return false,
            };
            style.viewport.padding = d;
            ts.padding = Rect {
                left: l,
                right: r,
                top: t,
                bottom: b,
            };
            true
        }
        "padding-top" => apply_padding_side(style, Side::Top, value),
        "padding-right" => apply_padding_side(style, Side::Right, value),
        "padding-bottom" => apply_padding_side(style, Side::Bottom, value),
        "padding-left" => apply_padding_side(style, Side::Left, value),
        "margin-top" => apply_margin_side(style, Side::Top, value),
        "margin-right" => apply_margin_side(style, Side::Right, value),
        "margin-bottom" => apply_margin_side(style, Side::Bottom, value),
        "margin-left" => apply_margin_side(style, Side::Left, value),
        "margin" => {
            let ([t, r, b, l], vp) = match parse_margin_four(value) {
                Some(v) => v,
                None => return false,
            };
            style.viewport.margin = vp;
            ts.margin = Rect {
                left: l,
                right: r,
                top: t,
                bottom: b,
            };
            true
        }
        "border" => {
            let Some((w, bstyle, color)) = parse_border_value(value) else {
                return false;
            };
            let lp = LengthPercentage::length(w);
            ts.border = Rect {
                left: lp,
                right: lp,
                top: lp,
                bottom: lp,
            };
            if let Some(c) = color {
                style.border_color = Some(c);
            }
            style.border_style = bstyle;
            true
        }
        "border-top" => apply_border_side(style, Side::Top, value),
        "border-right" => apply_border_side(style, Side::Right, value),
        "border-bottom" => apply_border_side(style, Side::Bottom, value),
        "border-left" => apply_border_side(style, Side::Left, value),
        "border-width" => {
            let [t, r, b, l] = match parse_four(value) {
                Some(v) => v,
                None => return false,
            };
            ts.border = Rect {
                left: LengthPercentage::length(l),
                right: LengthPercentage::length(r),
                top: LengthPercentage::length(t),
                bottom: LengthPercentage::length(b),
            };
            true
        }
        "border-radius" => {
            let (h_group, v_group) = match value.split_once('/') {
                Some((h, v)) => (h, v),
                None => (value, value),
            };
            let (h, dh) = match parse_radius_group(h_group) {
                Some(g) => g,
                None => return false,
            };
            let (v, dv) = match parse_radius_group(v_group) {
                Some(g) => g,
                None => return false,
            };
            style.viewport.border_radius = [dh, dv];
            style.border_radius = BorderRadius {
                corners: [
                    CornerRadius { h: h[0], v: v[0] },
                    CornerRadius { h: h[1], v: v[1] },
                    CornerRadius { h: h[2], v: v[2] },
                    CornerRadius { h: h[3], v: v[3] },
                ],
            };
            true
        }
        "gap" => {
            let [(row, drow), (col, dcol)] = match parse_gap_pair(value) {
                Some(v) => v,
                None => return false,
            };
            style.viewport.row_gap = drow;
            style.viewport.column_gap = dcol;
            ts.gap = Size {
                width: col,
                height: row,
            };
            true
        }
        "row-gap" => {
            let (v, d) = match value
                .split_whitespace()
                .next()
                .and_then(parse_px_or_deferred)
            {
                Some(v) => v,
                None => return false,
            };
            style.viewport.row_gap = d;
            ts.gap.height = v;
            true
        }
        "column-gap" => {
            let (v, d) = match value
                .split_whitespace()
                .next()
                .and_then(parse_px_or_deferred)
            {
                Some(v) => v,
                None => return false,
            };
            style.viewport.column_gap = d;
            ts.gap.width = v;
            true
        }
        "flex-direction" => {
            ts.flex_direction = match value.trim() {
                "row" => taffy::FlexDirection::Row,
                "row-reverse" => taffy::FlexDirection::RowReverse,
                "column-reverse" => taffy::FlexDirection::ColumnReverse,
                _ => taffy::FlexDirection::Column,
            };
            true
        }
        "flex-wrap" => {
            ts.flex_wrap = match value.trim() {
                "nowrap" => taffy::FlexWrap::NoWrap,
                "wrap" => taffy::FlexWrap::Wrap,
                _ => return false,
            };
            true
        }
        "justify-content" => {
            ts.justify_content = Some(parse_justify(value));
            true
        }
        "align-items" => {
            ts.align_items = Some(parse_align(value));
            true
        }
        "align-self" => {
            ts.align_self = Some(parse_align(value));
            true
        }
        "align-content" => {
            ts.align_content = Some(match value.trim() {
                "flex-start" => taffy::AlignContent::FLEX_START,
                "center" => taffy::AlignContent::CENTER,
                "flex-end" => taffy::AlignContent::FLEX_END,
                "stretch" => taffy::AlignContent::STRETCH,
                "space-between" => taffy::AlignContent::SPACE_BETWEEN,
                "space-around" => taffy::AlignContent::SPACE_AROUND,
                "space-evenly" => taffy::AlignContent::SPACE_EVENLY,
                _ => return false,
            });
            true
        }
        "flex-grow" => {
            ts.flex_grow = value.trim().parse::<f32>().unwrap_or(0.0);
            true
        }
        "flex-shrink" => {
            ts.flex_shrink = value.trim().parse::<f32>().unwrap_or(1.0);
            true
        }
        "flex-basis" => {
            apply_size_decl(&mut style.viewport.flex_basis, &mut ts.flex_basis, value);
            true
        }
        "flex" => {
            let toks: Vec<&str> = value.split_whitespace().collect();
            match toks.as_slice() {
                ["none"] => {
                    ts.flex_grow = 0.0;
                    ts.flex_shrink = 0.0;
                    ts.flex_basis = Dimension::auto();
                }
                ["initial"] => {
                    ts.flex_grow = 0.0;
                    ts.flex_shrink = 1.0;
                    ts.flex_basis = Dimension::auto();
                }
                ["auto"] => {
                    ts.flex_grow = 1.0;
                    ts.flex_shrink = 1.0;
                    ts.flex_basis = Dimension::auto();
                }
                [g] => {
                    // 单个数值表示 grow，此时 CSS 的 basis 初值为 0%。
                    if let Ok(gv) = g.parse::<f32>() {
                        ts.flex_grow = gv;
                        ts.flex_shrink = 1.0;
                        ts.flex_basis = Dimension::percent(0.0);
                    } else if let Some(px) = g
                        .strip_suffix("px")
                        .and_then(|s| s.trim().parse::<f32>().ok())
                    {
                        ts.flex_grow = 1.0;
                        ts.flex_shrink = 1.0;
                        ts.flex_basis = Dimension::length(px);
                    } else {
                        return false;
                    }
                }
                [g, sh] => {
                    // 第二项为数值时表示 shrink，为长度时表示 basis。
                    let gv = match g.parse::<f32>() {
                        Ok(v) => v,
                        Err(_) => return false,
                    };
                    ts.flex_grow = gv;
                    if let Ok(sv) = sh.parse::<f32>() {
                        ts.flex_shrink = sv;
                        ts.flex_basis = Dimension::percent(0.0);
                    } else if let Some(basis) = parse_flex_basis(sh) {
                        ts.flex_shrink = 1.0;
                        ts.flex_basis = basis;
                    } else {
                        return false;
                    }
                }
                [g, sh, b] => {
                    let gv = match g.parse::<f32>() {
                        Ok(v) => v,
                        Err(_) => return false,
                    };
                    let sv = match sh.parse::<f32>() {
                        Ok(v) => v,
                        Err(_) => return false,
                    };
                    let basis = match parse_flex_basis(b) {
                        Some(b) => b,
                        None => return false,
                    };
                    ts.flex_grow = gv;
                    ts.flex_shrink = sv;
                    ts.flex_basis = basis;
                }
                _ => return false,
            }
            true
        }
        "display" => {
            match value.trim() {
                "none" => {
                    ts.display = taffy::Display::None;
                    style.display_mode = DisplayMode::None;
                }
                "block" => {
                    ts.display = taffy::Display::Block;
                    style.display_mode = DisplayMode::Block;
                }
                _ => {
                    ts.display = taffy::Display::Flex;
                    style.display_mode = DisplayMode::Flex;
                }
            }
            true
        }
        "filter" => {
            style.color_filter = parse_filter(value);
            true
        }
        "border-image-slice" => match parse_slice(value) {
            Some(ins) => {
                style.border_image_slice = Some(ins);
                true
            }
            None => false,
        },
        "background-color" => {
            style.background_color = parse_color(value);
            true
        }
        "background-image" => {
            if value.trim() == "none" {
                style.background_image = None;
                style.background_gradient = None;
                return true;
            }
            if let Some(g) = parse_gradient(value.trim()) {
                style.background_image = None;
                style.background_gradient = Some(g);
                return true;
            }
            if let Some(url) = parse_url(value) {
                style.background_gradient = None;
                style.background_image = Some(url);
                return true;
            }
            false
        }
        "background" => {
            let v = value.trim();
            if let Some(g) = parse_gradient(v) {
                style.background_gradient = Some(g);
                return true;
            }
            if v.starts_with("url(") {
                style.background_image = parse_url(v);
                return style.background_image.is_some();
            }
            if let Some(c) = parse_color(v) {
                style.background_color = Some(c);
                return true;
            }
            false
        }
        "background-size" => {
            style.background_size = match value.trim() {
                "cover" => BackgroundSize::Cover,
                "contain" => BackgroundSize::Contain,
                "100%" | "stretch" => BackgroundSize::Stretch,
                _ => return false,
            };
            true
        }
        "background-repeat" => {
            style.background_repeat = match value.trim() {
                "repeat" => crate::style::resolved::BackgroundRepeat::Repeat,
                "no-repeat" => crate::style::resolved::BackgroundRepeat::NoRepeat,
                "repeat-x" => crate::style::resolved::BackgroundRepeat::RepeatX,
                "repeat-y" => crate::style::resolved::BackgroundRepeat::RepeatY,
                _ => return false,
            };
            true
        }
        "border-color" => {
            style.border_color = parse_color(value);
            true
        }
        "border-style" => {
            style.border_style = match value.trim() {
                "solid" => BorderStyle::Solid,
                "dashed" => BorderStyle::Dashed,
                "dotted" => BorderStyle::Dotted,
                "double" => BorderStyle::Double,
                _ => BorderStyle::None,
            };
            true
        }
        "text-decoration" => {
            style.text_decoration = match value.trim() {
                "underline" => TextDecoration::Underline,
                _ => TextDecoration::None,
            };
            true
        }
        "cursor" => {
            style.cursor = match value.trim() {
                "pointer" => CursorStyle::Pointer,
                "default" => CursorStyle::System,
                "none" => CursorStyle::Hidden,
                _ => CursorStyle::Auto,
            };
            true
        }
        "opacity" => {
            style.opacity = value
                .trim()
                .trim_end_matches('%')
                .parse::<f32>()
                .unwrap_or(1.0)
                .min(1.0);
            true
        }
        "overflow" => {
            if let Some(m) = parse_overflow(value) {
                style.overflow_x = m;
                style.overflow_y = m;
            }
            true
        }
        "clip-path" => {
            if value.trim() == "none" {
                style.clip_path = None;
                true
            } else {
                match parse_clip_path(value) {
                    Some(d) => {
                        style.clip_path = Some(d);
                        true
                    }
                    None => false,
                }
            }
        }
        "overflow-x" => {
            if let Some(m) = parse_overflow(value) {
                style.overflow_x = m;
            }
            true
        }
        "overflow-y" => {
            if let Some(m) = parse_overflow(value) {
                style.overflow_y = m;
            }
            true
        }
        "scroll-snap-type" => match parse_scroll_snap_type(value) {
            Some(m) => {
                style.scroll_snap_type = m;
                true
            }
            None => false,
        },
        "scroll-snap-align" => match parse_scroll_snap_align(value) {
            Some(a) => {
                style.scroll_snap_align = a;
                true
            }
            None => false,
        },
        "color" => {
            let norm = value.trim().replace(' ', "").to_lowercase();
            if norm == "transparent" || norm == "rgba(0,0,0,0)" {
                style.color = [0.0, 0.0, 0.0, 0.0];
            } else if let Some(c) = parse_color(value) {
                style.color = c;
            }
            true
        }
        "caret-color" => {
            if value.trim() == "auto" {
                style.caret_color = None;
            } else {
                style.caret_color = parse_color(value);
            }
            true
        }
        "selection-background" => {
            style.selection_background = parse_color(value);
            true
        }
        "selection-color" => {
            style.selection_color = parse_color(value);
            true
        }
        "placeholder-color" => {
            style.placeholder_color = parse_color(value);
            true
        }
        "-webkit-text-security" => {
            style.text_security = match value.trim() {
                "disc" => Some(TextSecurity::Disc),
                "circle" => Some(TextSecurity::Circle),
                "square" => Some(TextSecurity::Square),
                _ => None,
            };
            true
        }
        "font-size" => {
            if let Some(d) = try_deferred(value) {
                style.viewport.font_size = Some(d);
            } else if let Some(v) = parse_px(value) {
                style.font_size = v;
                style.viewport.font_size = None;
            }
            true
        }
        "font-family" => {
            style.font_family = first_font_family(value);
            true
        }
        "font-weight" => {
            style.font_weight = value.trim().parse::<u16>().unwrap_or(400);
            true
        }
        "text-align" => {
            style.text_align = match value.trim() {
                "center" => TextAlign::Center,
                "right" => TextAlign::Right,
                _ => TextAlign::Left,
            };
            true
        }
        "line-height" => {
            // 像素行高按绝对值继承，倍数行高按继承者自己的字号换算。
            let v = value.trim();
            if let Some(px) = v.strip_suffix("px").map(str::trim) {
                match px.parse::<f32>() {
                    Ok(n) if n.is_finite() && n >= 0.0 => {
                        style.line_height = 0.0;
                        style.line_height_px = Some(n);
                        true
                    }
                    _ => false,
                }
            } else if v == "normal" {
                style.line_height = 0.0;
                style.line_height_px = None;
                true
            } else {
                match v.parse::<f32>() {
                    Ok(n) if n.is_finite() && n >= 0.0 => {
                        style.line_height = n;
                        style.line_height_px = None;
                        true
                    }
                    _ => false,
                }
            }
        }
        "letter-spacing" => {
            if let Some(d) = try_deferred(value) {
                style.viewport.letter_spacing = Some(d);
            } else {
                let Some(v) = parse_px(value) else {
                    return false;
                };
                style.letter_spacing = v;
                style.viewport.letter_spacing = None;
            }
            true
        }
        "white-space" => {
            style.white_space = match value.trim() {
                "normal" => WhiteSpace::Normal,
                "nowrap" => WhiteSpace::Nowrap,
                "pre" => WhiteSpace::Pre,
                "pre-wrap" => WhiteSpace::PreWrap,
                "pre-line" => WhiteSpace::PreLine,
                _ => return false,
            };
            true
        }
        "overflow-wrap" => {
            style.overflow_wrap = match value.trim() {
                "normal" => OverflowWrap::Normal,
                "break-word" => OverflowWrap::BreakWord,
                _ => return false,
            };
            true
        }
        "word-break" => {
            style.word_break = match value.trim() {
                "normal" => WordBreak::Normal,
                "break-all" => WordBreak::BreakAll,
                "keep-all" => WordBreak::KeepAll,
                _ => return false,
            };
            true
        }
        "text-wrap" => {
            style.text_wrap = match value.trim() {
                "normal" => TextWrap::Normal,
                "nowrap" => TextWrap::Nowrap,
                _ => return false,
            };
            true
        }
        "aspect-ratio" => {
            let v = value.trim();
            if v.eq_ignore_ascii_case("auto") {
                ts.aspect_ratio = None;
                return true;
            }
            let ratio = match v.split_once('/') {
                Some((a, b)) => {
                    let (a, b): (f32, f32) = match (a.trim().parse(), b.trim().parse()) {
                        (Ok(a), Ok(b)) => (a, b),
                        _ => return false,
                    };
                    if b == 0.0 {
                        return false;
                    }
                    a / b
                }
                None => match v.parse::<f32>() {
                    Ok(n) => n,
                    Err(_) => return false,
                },
            };
            ts.aspect_ratio = Some(ratio);
            true
        }
        "order" => {
            style.order = value.trim().parse::<i32>().unwrap_or(0);
            true
        }
        "z-index" => {
            style.z_index = value.trim().parse::<i32>().unwrap_or(0);
            style.z_declared = true;
            true
        }
        "pointer-events" => {
            style.touchable = value.trim() != "none";
            true
        }
        "transform" => {
            style.transform = parse_transform(value);
            true
        }
        "transform-origin" => match parse_transform_origin(value) {
            Some(o) => {
                style.transform_origin = o;
                true
            }
            None => false,
        },
        "position" => {
            match value.trim() {
                "absolute" => {
                    ts.position = taffy::style::Position::Absolute;
                    style.position_declared = crate::style::resolved::PositionDeclared::Absolute;
                    true
                }
                "relative" => {
                    ts.position = taffy::style::Position::Relative;
                    style.position_declared = crate::style::resolved::PositionDeclared::Relative;
                    true
                }
                "static" => {
                    // Taffy 的流内定位用 Relative 表示。另行保留 CSS 的 static 语义。
                    ts.position = taffy::style::Position::Relative;
                    style.position_declared = crate::style::resolved::PositionDeclared::Static;
                    true
                }
                _ => false,
            }
        }
        "inset" => {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.is_empty() || parts.len() > 4 {
                return false;
            }
            let sides: [&str; 4] = match parts.len() {
                1 => [parts[0]; 4],
                2 => [parts[0], parts[1], parts[0], parts[1]],
                3 => [parts[0], parts[1], parts[2], parts[1]],
                _ => [parts[0], parts[1], parts[2], parts[3]],
            };
            for (idx, side) in sides.iter().enumerate() {
                if !apply_inset_side(style, idx, side) {
                    return false;
                }
            }
            true
        }
        "top" | "right" | "bottom" | "left" => {
            let idx = match prop.trim() {
                "top" => 0usize,
                "right" => 1,
                "bottom" => 2,
                "left" => 3,
                _ => unreachable!(),
            };
            apply_inset_side(style, idx, value)
        }
        "box-shadow" => {
            // 整条声明成功解析后才可覆盖旧值。
            match parse_box_shadow(value) {
                Some(list) if !list.is_empty() => {
                    style.box_shadow = list;
                    true
                }
                Some(_) => {
                    style.box_shadow = Vec::new();
                    true
                }
                None => false,
            }
        }
        "transition" => {
            style.transition = parse_transition(value);
            true
        }
        "animation" => {
            style.animation = parse_animation(value);
            true
        }
        "animation-name"
        | "animation-duration"
        | "animation-timing-function"
        | "animation-delay"
        | "animation-iteration-count"
        | "animation-direction"
        | "animation-fill-mode"
        | "animation-play-state" => apply_animation_longhand(style, prop, value.trim()),
        "text-shadow" => {
            let shadows = parse_text_shadow(value);
            if shadows.is_empty() {
                return false;
            }
            // 更新文字阴影时保留其他文字效果。
            style
                .text_effects
                .retain(|e| !matches!(e, crate::text::font_effect::FontEffect::Shadow { .. }));
            style.text_effects.extend(shadows);
            true
        }
        "-webkit-background-clip" | "background-clip" => {
            style.background_clip_text = value.trim() == "text";
            true
        }
        "-webkit-text-stroke" => {
            let parts: Vec<&str> = value.split_whitespace().collect();
            if parts.len() < 2 {
                return false;
            }
            let w = match parse_number(parts[0].trim_end_matches("px")) {
                Some(v) => v,
                None => return false,
            };
            let color = match parse_color(parts[1]) {
                Some(c) => c,
                None => return false,
            };
            style
                .text_effects
                .push(crate::text::font_effect::FontEffect::Stroke { w, color });
            true
        }
        "font-effect" => {
            let prev_len = style.text_effects.len();
            for spec in value.split(',') {
                if let Some(eff) = parse_font_effect(spec.trim()) {
                    style.text_effects.push(eff);
                }
            }
            style.text_effects.len() > prev_len
        }
        "resize" => {
            // 围栏接受浏览器的 resize 声明，运行时没有拖拽尺寸手柄。
            true
        }
        _ => false,
    }
}

/// 解析逗号分隔的动画声明。忽略无效项，时长与延迟的单位为秒。
pub fn parse_animation(value: &str) -> Vec<crate::style::resolved::AnimationSpec> {
    use crate::style::resolved::AnimationSpec;
    split_top_level_commas(value)
        .into_iter()
        .filter_map(|decl| parse_one_animation(decl.trim()))
        .collect::<Vec<AnimationSpec>>()
}

/// 没有 animation-name 时，先保存其他长属性，等名称到位后再启动。
fn apply_animation_longhand(
    style: &mut crate::style::resolved::ResolvedStyle,
    prop: &str,
    value: &str,
) -> bool {
    use crate::style::resolved::{
        AnimationDirection, AnimationFillMode, AnimationPlayState, AnimationSpec,
    };
    if value.is_empty() || split_top_level_commas(value).len() != 1 {
        return false;
    }
    if prop == "animation-name" && value.eq_ignore_ascii_case("none") {
        style.animation.clear();
        return true;
    }
    if style.animation.is_empty() {
        style.animation.push(AnimationSpec {
            name: String::new(),
            duration: 0.0,
            delay: 0.0,
            iteration_count: Some(1),
            direction: AnimationDirection::Normal,
            fill_mode: AnimationFillMode::None,
            timing_function: crate::tween::Ease::CubicOut,
            play_state: AnimationPlayState::Running,
        });
    }
    let mut ok = true;
    for spec in &mut style.animation {
        match prop {
            "animation-name" => {
                if is_valid_animation_name(value) {
                    spec.name = value.to_string();
                } else {
                    ok = false;
                }
            }
            "animation-duration" | "animation-delay" => match parse_time_seconds(value) {
                Some(secs) => {
                    if prop == "animation-duration" {
                        spec.duration = secs;
                    } else {
                        spec.delay = secs;
                    }
                }
                None => ok = false,
            },
            "animation-timing-function" => match parse_ease(value) {
                Some(e) => spec.timing_function = e,
                None => ok = false,
            },
            "animation-iteration-count" => {
                if value.eq_ignore_ascii_case("infinite") {
                    spec.iteration_count = None;
                } else if value.chars().all(|c| c.is_ascii_digit()) && !value.is_empty() {
                    match value.parse::<u32>() {
                        Ok(n) => spec.iteration_count = Some(n),
                        Err(_) => ok = false,
                    }
                } else {
                    ok = false;
                }
            }
            "animation-direction" => match value.to_ascii_lowercase().as_str() {
                "normal" => spec.direction = AnimationDirection::Normal,
                "reverse" => spec.direction = AnimationDirection::Reverse,
                "alternate" => spec.direction = AnimationDirection::Alternate,
                "alternate-reverse" => spec.direction = AnimationDirection::AlternateReverse,
                _ => ok = false,
            },
            "animation-fill-mode" => match value.to_ascii_lowercase().as_str() {
                "none" => spec.fill_mode = AnimationFillMode::None,
                "forwards" => spec.fill_mode = AnimationFillMode::Forwards,
                "backwards" => spec.fill_mode = AnimationFillMode::Backwards,
                "both" => spec.fill_mode = AnimationFillMode::Both,
                _ => ok = false,
            },
            "animation-play-state" => match value.to_ascii_lowercase().as_str() {
                "running" => spec.play_state = AnimationPlayState::Running,
                "paused" => spec.play_state = AnimationPlayState::Paused,
                _ => ok = false,
            },
            _ => unreachable!("arm 匹配已限定 8 个长划 prop"),
        }
    }
    ok
}

fn parse_one_animation(decl: &str) -> Option<crate::style::resolved::AnimationSpec> {
    use crate::style::resolved::{
        AnimationDirection, AnimationFillMode, AnimationPlayState, AnimationSpec,
    };
    if decl.is_empty() || decl.eq_ignore_ascii_case("none") {
        return None;
    }
    let mut tokens = decl.split_whitespace();
    let name = tokens.next()?;
    if !is_valid_animation_name(name) {
        return None;
    }
    let mut spec = AnimationSpec {
        name: name.to_string(),
        duration: 0.0,
        delay: 0.0,
        iteration_count: Some(1),
        direction: AnimationDirection::Normal,
        fill_mode: AnimationFillMode::None,
        timing_function: crate::tween::Ease::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0,
        },
        play_state: AnimationPlayState::Running,
    };
    let mut time_count = 0;
    for tok in tokens {
        if let Some(secs) = parse_time_seconds(tok) {
            if time_count == 0 {
                spec.duration = secs;
            } else {
                spec.delay = secs;
            }
            time_count += 1;
        } else if tok.eq_ignore_ascii_case("infinite") {
            spec.iteration_count = None;
        } else if tok.chars().all(|c| c.is_ascii_digit()) {
            spec.iteration_count = tok.parse::<u32>().ok();
        } else if let Some(e) = parse_ease(tok) {
            spec.timing_function = e;
        } else {
            match tok.to_ascii_lowercase().as_str() {
                "normal" => spec.direction = AnimationDirection::Normal,
                "reverse" => spec.direction = AnimationDirection::Reverse,
                "alternate" => spec.direction = AnimationDirection::Alternate,
                "alternate-reverse" => spec.direction = AnimationDirection::AlternateReverse,
                "none" => spec.fill_mode = AnimationFillMode::None,
                "forwards" => spec.fill_mode = AnimationFillMode::Forwards,
                "backwards" => spec.fill_mode = AnimationFillMode::Backwards,
                "both" => spec.fill_mode = AnimationFillMode::Both,
                "running" => spec.play_state = AnimationPlayState::Running,
                "paused" => spec.play_state = AnimationPlayState::Paused,
                _ => {}
            }
        }
    }
    if time_count == 0 {
        return None;
    }
    Some(spec)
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

/// 返回可执行的过渡列表。每条声明的第一个时间是时长，第二个是延迟。
pub fn parse_transition(value: &str) -> Vec<crate::style::resolved::TransitionSpec> {
    split_top_level_commas(value)
        .into_iter()
        .filter_map(parse_one_transition)
        .collect()
}

fn parse_one_transition(part: &str) -> Option<crate::style::resolved::TransitionSpec> {
    use crate::style::resolved::TransitionSpec;
    use crate::tween::{Ease, TweenProp};
    let tokens: Vec<&str> = part.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut prop = None;
    let mut duration = 0.0f32;
    let mut delay = 0.0f32;
    let mut ease = Ease::CubicBezier {
        x1: 0.25,
        y1: 0.1,
        x2: 0.25,
        y2: 1.0,
    };
    let mut time_count = 0;
    for t in tokens {
        match t {
            "all" => prop = None,
            "opacity" => prop = Some(TweenProp::Opacity),
            "color" => prop = Some(TweenProp::TextColor),
            "background-color" => prop = Some(TweenProp::BgColor),
            "transform" => prop = Some(TweenProp::Transform),
            "width" => prop = Some(TweenProp::Width),
            "height" => prop = Some(TweenProp::Height),
            "flex-grow" => prop = Some(TweenProp::FlexGrow),
            "box-shadow" => prop = Some(TweenProp::BoxShadow),
            _ => {
                if let Some(secs) = parse_time_seconds(t) {
                    if time_count == 0 {
                        duration = secs;
                    } else {
                        delay = secs;
                    }
                    time_count += 1;
                } else if let Some(e) = parse_ease(t) {
                    ease = e;
                }
            }
        }
    }
    Some(TransitionSpec {
        prop,
        duration,
        ease,
        delay,
    })
}

fn parse_time_seconds(tok: &str) -> Option<f32> {
    if let Some(num) = tok.strip_suffix("ms") {
        return num.parse::<f32>().ok().map(|n| n / 1000.0);
    }
    tok.strip_suffix('s')?.parse::<f32>().ok()
}

/// CSS 与 Yio 扩展的缓动关键字映射。
pub fn css_ease_keyword(kw: &str) -> Option<crate::tween::Ease> {
    use crate::tween::{Ease, EASE_BEZIER, EASE_IN_BEZIER, EASE_IN_OUT_BEZIER, EASE_OUT_BEZIER};
    let b = |p: [f32; 4]| Ease::CubicBezier {
        x1: p[0],
        y1: p[1],
        x2: p[2],
        y2: p[3],
    };
    Some(match kw {
        "linear" => Ease::Linear,
        "ease" => b(EASE_BEZIER),
        "ease-in" => b(EASE_IN_BEZIER),
        "ease-out" => b(EASE_OUT_BEZIER),
        "ease-in-out" => b(EASE_IN_OUT_BEZIER),
        "step-start" => Ease::Step { start: true },
        "step-end" => Ease::Step { start: false },
        "ease-in-back" => Ease::BackIn,
        "ease-out-back" => Ease::BackOut,
        "ease-in-out-back" => Ease::BackInOut,
        "ease-in-elastic" => Ease::ElasticIn,
        "ease-out-elastic" => Ease::ElasticOut,
        "ease-in-out-elastic" => Ease::ElasticInOut,
        "ease-in-bounce" => Ease::BounceIn,
        "ease-out-bounce" => Ease::BounceOut,
        "ease-in-out-bounce" => Ease::BounceInOut,
        "quad-in" => Ease::QuadIn,
        "quad-out" => Ease::QuadOut,
        "quad-in-out" => Ease::QuadInOut,
        "cubic-in" => Ease::CubicIn,
        "cubic-out" => Ease::CubicOut,
        "cubic-in-out" => Ease::CubicInOut,
        _ => return None,
    })
}

/// 支持关键字和 cubic-bezier()。无效值返回 None。
pub fn parse_ease(value: &str) -> Option<crate::tween::Ease> {
    let v = value.trim();
    if let Some(rest) = v.strip_prefix("cubic-bezier(") {
        let inner = rest.strip_suffix(')')?;
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() != 4 {
            return None;
        }
        let n: Vec<f32> = parts
            .iter()
            .map(|p| p.parse::<f32>().ok())
            .collect::<Option<_>>()?;
        if !(0.0..=1.0).contains(&n[0]) || !(0.0..=1.0).contains(&n[2]) {
            return None;
        }
        return Some(crate::tween::Ease::CubicBezier {
            x1: n[0],
            y1: n[1],
            x2: n[2],
            y2: n[3],
        });
    }
    css_ease_keyword(v)
}

fn parse_text_shadow(value: &str) -> Vec<crate::text::font_effect::FontEffect> {
    value.split(',').filter_map(parse_one_text_shadow).collect()
}

fn parse_one_text_shadow(spec: &str) -> Option<crate::text::font_effect::FontEffect> {
    use crate::text::font_effect::FontEffect;
    let parts: Vec<&str> = spec.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }
    let ox = parse_number(parts[0].trim_end_matches("px"))?;
    let oy = parse_number(parts[1].trim_end_matches("px"))?;
    let (blur, color_idx) = match parts
        .get(2)
        .and_then(|s| parse_number(s.trim_end_matches("px")))
    {
        Some(b) => (b, 3),
        None => (0.0, 2),
    };
    let color = match parts.get(color_idx).copied() {
        None => [0.0, 0.0, 0.0, 1.0],
        Some(c) => parse_color(c)?,
    };
    Some(FontEffect::Shadow {
        ox,
        oy,
        blur,
        color,
    })
}

/// `none` 返回空列表。任何一层无法解析或超出可绘制层数时，整条声明无效。
pub fn parse_box_shadow(value: &str) -> Option<Vec<BoxShadow>> {
    if value.trim().eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut layers: Vec<String> = vec![String::new()];
    let mut depth = 0;
    for ch in value.chars() {
        match ch {
            '(' => {
                depth += 1;
                layers.last_mut().unwrap().push(ch);
            }
            ')' => {
                depth -= 1;
                layers.last_mut().unwrap().push(ch);
            }
            ',' if depth == 0 => layers.push(String::new()),
            _ => layers.last_mut().unwrap().push(ch),
        }
    }
    let mut out = Vec::new();
    for layer in &layers {
        let bs = parse_one_box_shadow(layer.trim())?;
        out.push(bs);
    }
    if out.iter().filter(|s| s.inset).count() > MAX_INSET_SHADOW_LAYERS
        || out.iter().filter(|s| !s.inset).count() > MAX_OUTER_SHADOW_LAYERS
    {
        return None;
    }
    Some(out)
}

fn parse_one_box_shadow(s: &str) -> Option<BoxShadow> {
    let mut tokens: Vec<String> = vec![String::new()];
    let mut depth = 0;
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                tokens.last_mut().unwrap().push(ch);
            }
            ')' => {
                depth -= 1;
                tokens.last_mut().unwrap().push(ch);
            }
            c if c.is_whitespace() && depth == 0 => tokens.push(String::new()),
            _ => tokens.last_mut().unwrap().push(ch),
        }
    }
    let tokens: Vec<&str> = tokens
        .iter()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect();
    let mut inset = false;
    let mut nums: Vec<f32> = Vec::new();
    let mut color: Option<[f32; 4]> = None;
    for t in &tokens {
        if t.eq_ignore_ascii_case("inset") {
            inset = true;
            continue;
        }
        if let Some(c) = parse_color(t) {
            color = Some(c);
            continue;
        }
        match t.trim_end_matches("px").parse::<f32>() {
            Ok(v) => nums.push(v),
            Err(_) => return None,
        }
    }
    if nums.len() < 2 {
        return None;
    }
    let ox = nums[0];
    let oy = nums[1];
    let blur = *nums.get(2).unwrap_or(&0.0);
    let spread = *nums.get(3).unwrap_or(&0.0);
    let color = color.unwrap_or([0.0, 0.0, 0.0, 0.3]);
    Some(BoxShadow {
        ox,
        oy,
        spread,
        blur: blur.max(0.0),
        color,
        inset,
    })
}

fn parse_font_effect(s: &str) -> Option<crate::text::font_effect::FontEffect> {
    use crate::text::font_effect::FontEffect;
    let s = s.trim();
    if let Some(args) = s.strip_prefix("glow(").and_then(|x| x.strip_suffix(")")) {
        let parts: Vec<&str> = args.split_whitespace().collect();
        let w_raw = parts.first()?;
        if w_raw.contains('%') {
            return None;
        }
        let w = parse_number(w_raw.trim_end_matches("px"))?;
        let color = parts
            .get(1)
            .and_then(|c| parse_color(c))
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);
        Some(FontEffect::Glow { w, color })
    } else if let Some(args) = s.strip_prefix("blur(").and_then(|x| x.strip_suffix(")")) {
        let w_raw = args.trim();
        if w_raw.contains('%') {
            return None;
        }
        let w = parse_number(w_raw.trim_end_matches("px"))?;
        Some(FontEffect::Blur { w })
    } else {
        None
    }
}

fn parse_px(s: &str) -> Option<f32> {
    let s = s.trim();
    if s.ends_with('%') {
        return None;
    }
    s.trim_end_matches("px").trim().parse::<f32>().ok()
}

/// 只用列表首项匹配注册的字体族，缺字时查舞台配置的回退字体。
fn first_font_family(value: &str) -> Option<String> {
    let first = value.split(',').next()?.trim();
    let unquoted = first.trim_matches(|c| c == '"' || c == '\'');
    if unquoted.is_empty() {
        None
    } else {
        Some(unquoted.to_string())
    }
}

fn parse_justify(v: &str) -> taffy::JustifyContent {
    match v.trim() {
        "center" => taffy::AlignContent::CENTER,
        "flex-end" => taffy::AlignContent::FLEX_END,
        "space-between" => taffy::AlignContent::SPACE_BETWEEN,
        "space-around" => taffy::AlignContent::SPACE_AROUND,
        "space-evenly" => taffy::AlignContent::SPACE_EVENLY,
        _ => taffy::AlignContent::FLEX_START,
    }
}
fn parse_align(v: &str) -> taffy::AlignItems {
    match v.trim() {
        "center" => taffy::AlignItems::CENTER,
        "flex-end" => taffy::AlignItems::FLEX_END,
        "stretch" => taffy::AlignItems::STRETCH,
        "baseline" => taffy::AlignItems::BASELINE,
        _ => taffy::AlignItems::FLEX_START,
    }
}

#[cfg(test)]
mod tests;
