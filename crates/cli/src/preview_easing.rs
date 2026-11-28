use yio_runtime::style::mapping::css_ease_keyword;
use yio_runtime::style::syntax::{DeclarationList, block_end, delimiter_offset};
use yio_runtime::tween::Ease;

fn game_curve(word: &str) -> Option<String> {
    let ease = css_ease_keyword(word)?;
    if matches!(
        ease,
        Ease::Linear | Ease::CubicBezier { .. } | Ease::Step { .. }
    ) {
        return None;
    }
    let mut points: Vec<f32> = (0..=128).map(|n| n as f32 / 128.0).collect();
    // The bounce parabola changes slope at these three fractions.
    for turn in [4.0 / 11.0, 8.0 / 11.0, 10.0 / 11.0] {
        match ease {
            Ease::BounceIn => points.push(1.0 - turn),
            Ease::BounceOut => points.push(turn),
            Ease::BounceInOut => points.extend([(1.0 - turn) / 2.0, (1.0 + turn) / 2.0]),
            _ => {}
        }
    }
    points.sort_by(f32::total_cmp);
    let samples = points
        .into_iter()
        .map(|t| format!("{:.6} {:.5}%", ease.evaluate(t, 1.0), 100.0 * t))
        .collect::<Vec<_>>()
        .join(",");
    Some(format!("linear({samples})"))
}

pub fn for_browser(css: &str) -> String {
    if !["-back", "-bounce", "-elastic", "quad-", "cubic-", "--"]
        .iter()
        .any(|s| css.contains(s))
    {
        return css.to_owned();
    }
    let mut output = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(open) = delimiter_offset(rest, b'{') {
        let body = &rest[open + 1..];
        let Some(end) = block_end(body) else {
            break;
        };
        output.push_str(&rest[..=open]);
        output.push_str(&for_browser(&body[..end]));
        output.push('}');
        rest = &body[end + 1..];
    }
    let mut body = rest.to_owned();
    let list = DeclarationList::new(rest);
    let mut edits = Vec::new();
    for d in list.iter() {
        let Some(value) = d.value else {
            continue;
        };
        let start = d.offset + d.raw.len() - value.len();
        let end = start + value.len();
        if let Some(name) = d.name.strip_prefix("--") {
            // The original token can also be a keyframe name. Its timing-specific alias follows the same cascade.
            if !name.starts_with("yio-preview-ease-") {
                let alias = format!("--yio-preview-ease-{name}");
                if !list.iter().any(|other| other.name == alias) {
                    edits.push((end..end, format!(";{alias}:{}", browser_timing(value))));
                }
            }
        } else if matches!(
            d.name,
            "animation" | "animation-timing-function" | "transition"
        ) {
            let translated = browser_timing(value);
            if translated != value {
                edits.push((start..end, translated));
            }
        }
    }
    for (range, text) in edits.into_iter().rev() {
        body.replace_range(range, &text);
    }
    output.push_str(&body);
    output
}

fn browser_timing(value: &str) -> String {
    let mut result = value.to_owned();
    for (offset, word) in easing_tokens(value).into_iter().rev() {
        let replacement =
            if let Some(inner) = word.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
                let (name, fallback) = inner
                    .split_once(',')
                    .map_or((inner, None), |(k, v)| (k, Some(v)));
                let Some(key) = name.trim().strip_prefix("--") else {
                    continue;
                };
                if key.starts_with("yio-preview-ease-") {
                    continue;
                }
                let fallback = fallback
                    .map(|v| format!(",{}", browser_timing(v)))
                    .unwrap_or_default();
                Some(format!(
                    "var(--yio-preview-ease-{key},var(--{key}{fallback}))"
                ))
            } else {
                game_curve(word)
            };
        if let Some(text) = replacement {
            result.replace_range(offset..offset + word.len(), &text);
        }
    }
    result
}

fn easing_tokens(value: &str) -> Vec<(usize, &str)> {
    let mut depth = 0usize;
    let mut start = 0;
    let mut words = Vec::new();
    for (i, ch) in value
        .char_indices()
        .chain(std::iter::once((value.len(), ',')))
    {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 && (c.is_ascii_whitespace() || c == ',') => {
                if i > start {
                    words.push((start, &value[start..i]));
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rewrites_only_timing_tokens_in_pages_and_keyframes() {
        let css = ".ease-out-bounce { --curve: ease-in-back; animation: 1s ease-out-bounce hop, 2s linear skip; background-image:url('ease-in-back.png'); } @keyframes hop { 50% { animation-timing-function: ease-out-elastic; } }";
        let out = for_browser(css);
        assert_eq!(out.matches("linear(").count(), 3);
        assert!(out.starts_with(".ease-out-bounce"));
        assert!(out.contains("--curve: ease-in-back;--yio-preview-ease-curve:linear("));
        assert_eq!(for_browser(&out), out);
        assert_eq!(
            browser_timing("var(--pace, linear)"),
            "var(--yio-preview-ease-pace,var(--pace, linear))"
        );
        assert!(out.contains("hop, 2s linear skip;"));
        assert!(out.contains("url('ease-in-back.png')"));
        assert_eq!(
            for_browser("animation-name:ease-in-back"),
            "animation-name:ease-in-back"
        );
    }
}
