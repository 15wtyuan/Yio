//! 在文本布局的像素坐标与源字符串的 UTF-8 字节位置之间换算。

use crate::text::layout::TextLayout;

/// 每个视觉行对应一个左闭右开的字节区间，显式换行符属于前一行。
pub fn line_byte_ranges(layout: &TextLayout, value: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut byte_pos = 0usize;
    let mut chars = value.chars().peekable();
    for line in &layout.lines {
        let start = byte_pos;
        for run in &line.runs {
            for _g in &run.glyphs {
                if let Some(ch) = chars.next() {
                    byte_pos += ch.len_utf8();
                }
            }
        }
        // 换行符不产生字形。每行只消费一个换行符，以保留连续的空行。
        if matches!(chars.peek(), Some('\n')) {
            chars.next();
            byte_pos += 1;
        }
        ranges.push((start, byte_pos));
    }
    if ranges.is_empty() {
        ranges.push((0, 0));
    }
    ranges
}

/// 返回光标在布局中的横坐标和视觉行下标。
pub fn cursor_pixel_x(
    layout: &TextLayout,
    ranges: &[(usize, usize)],
    offset: usize,
) -> (f32, usize) {
    if layout.lines.is_empty() {
        return (0.0, 0);
    }
    for (li, &(start, end)) in ranges.iter().enumerate() {
        if offset < end || li == ranges.len() - 1 {
            let line = &layout.lines[li];
            let mut x = 0.0;
            let mut cur = start;
            'outer: for run in &line.runs {
                for g in &run.glyphs {
                    if cur >= offset {
                        break 'outer;
                    }
                    x += g.advance;
                    cur += char::from_u32(g.codepoint)
                        .map(|c| c.len_utf8())
                        .unwrap_or(1);
                }
            }
            return (x, li);
        }
    }
    (0.0, 0)
}

/// 命中字形左半部分时取字符前的边界，右半部分取字符后的边界。
pub fn hit_byte_offset(layout: &TextLayout, ranges: &[(usize, usize)], x: f32, y: f32) -> usize {
    if layout.lines.is_empty() {
        return 0;
    }
    let mut li = 0;
    for (i, line) in layout.lines.iter().enumerate() {
        if y >= line.y {
            li = i;
        }
    }
    let line = &layout.lines[li];
    let (start, _end) = ranges[li];
    let mut pen = 0.0;
    let mut cur = start;
    for run in &line.runs {
        for g in &run.glyphs {
            let mid = pen + g.advance / 2.0;
            if x < mid {
                return cur;
            }
            pen += g.advance;
            cur += char::from_u32(g.codepoint)
                .map(|c| c.len_utf8())
                .unwrap_or(1);
        }
    }
    cur
}

#[cfg(test)]
mod tests;
