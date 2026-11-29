//! 测量文字并生成字形位置、行与富文本命中区域。

pub use super::fonts::{Font, FontStack, FontTable, MissingGlyphLog};

use ttf_parser::Face;

use crate::scene::node::NodeId;
use crate::style::resolved::LineHeight;

/// 换行判断和字形定位的浮点累加顺序不同。保留少量设计像素容差，防止刚好放下的字形掉到下一行。
const WRAP_FIT_EPS: f32 = 0.05;

/// 分别控制空白处理、软换行与词内断点。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WrapControl {
    pub white_space: crate::style::resolved::WhiteSpace,
    pub overflow_wrap: crate::style::resolved::OverflowWrap,
    pub word_break: crate::style::resolved::WordBreak,
    pub text_wrap: crate::style::resolved::TextWrap,
}

impl WrapControl {
    pub fn wrap_enabled(&self) -> bool {
        matches!(
            self.white_space,
            crate::style::resolved::WhiteSpace::Normal
                | crate::style::resolved::WhiteSpace::PreWrap
                | crate::style::resolved::WhiteSpace::PreLine
        ) && self.text_wrap == crate::style::resolved::TextWrap::Normal
    }

    pub fn collapse_spaces(&self) -> bool {
        matches!(
            self.white_space,
            crate::style::resolved::WhiteSpace::Normal
                | crate::style::resolved::WhiteSpace::Nowrap
                | crate::style::resolved::WhiteSpace::PreLine
        )
    }

    /// 源文本中的换行是否保留为强制断行。
    pub fn preserve_newlines(&self) -> bool {
        matches!(
            self.white_space,
            crate::style::resolved::WhiteSpace::Pre
                | crate::style::resolved::WhiteSpace::PreWrap
                | crate::style::resolved::WhiteSpace::PreLine
        )
    }
}

/// 禁止出现在行首的标点。换行时须将前一个字符与其一起移到下一行。
const KINSOKU_NO_LINE_START: &str = "。，、；：？！）】〉」』》”’…‥·％‰℃¢°";

/// 禁止出现在行尾的开括号与开引号。
const KINSOKU_NO_LINE_END: &str = "（【〈「『“‘《";

fn is_kinsoku_no_line_start(ch: char) -> bool {
    KINSOKU_NO_LINE_START.contains(ch)
}

fn is_kinsoku_no_line_end(ch: char) -> bool {
    KINSOKU_NO_LINE_END.contains(ch)
}

fn is_fold_ws(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\r' | '\u{000C}')
}

/// 按 white-space 处理普通文本。保留空白的模式直接借用原字符串。
fn preprocess_text<'a>(content: &'a str, wrap: &WrapControl) -> std::borrow::Cow<'a, str> {
    if !wrap.collapse_spaces() {
        return std::borrow::Cow::Borrowed(content);
    }
    let mut out = String::with_capacity(content.len());
    let mut in_ws = false;
    for ch in content.chars() {
        if is_fold_ws(ch) || (ch == '\n' && !wrap.preserve_newlines()) {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            in_ws = false;
            out.push(ch);
        }
    }
    let trimmed = out.trim_matches(' ');
    std::borrow::Cow::Owned(trimmed.to_string())
}

/// 字形位置以排版原点为参照，已计入前面字形的前进量。
#[derive(Debug, Clone)]
pub struct Glyph {
    pub glyph_id: u16,
    /// 实际提供该字形的字体 ID，可与文字段的主字体不同。
    pub font_id: u32,
    /// 源文本中的 Unicode 标量。不同字体可为同一标量分配不同的 glyph_id。
    pub codepoint: u32,
    pub x: f32,
    pub y: f32,
    /// 从笔位置到字形边界左侧的水平距离。
    pub bearing_x: f32,
    /// 从基线到字形顶部的垂直距离，向上为正。
    pub bearing_y: f32,
    pub advance: f32,
}

#[derive(Debug, Clone)]
pub struct GlyphRun {
    pub font_size: f32,
    /// 该段的主字体 ID。各字形的实际回退字体记录在 Glyph 上。
    pub font_id: u32,
    pub color: [f32; 4],
    pub weight: crate::text::rich::RichWeight,
    pub style: crate::text::rich::RichStyle,
    pub deco: crate::text::rich::RichDeco,
    pub link_id: Option<u32>,
    pub glyphs: Vec<Glyph>,
}

#[derive(Debug, Clone)]
pub struct Line {
    /// 相对布局原点的行顶坐标。
    pub y: f32,
    /// 包含行距的最终行高。
    pub height: f32,
    /// 相对布局原点的基线坐标。
    pub baseline: f32,
    pub width: f32,
    pub runs: Vec<GlyphRun>,
}

/// 行内图片在内容区中的位置，已应用对齐。
#[derive(Debug, Clone)]
pub struct RichImagePlacement {
    pub source: NodeId,
    pub src: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// 一个行内段在一行中占用的命中矩形，以内容区左上角为原点。事件沿 source 路由。
#[derive(Debug, Clone)]
pub struct RichRunRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub source: NodeId,
}

#[derive(Debug, Clone)]
pub struct TextLayout {
    pub text_width: f32,
    pub text_height: f32,
    pub lines: Vec<Line>,
    pub images: Vec<RichImagePlacement>,
    /// 保留每个来源节点的命中范围，即使相邻字形使用相同样式。
    pub run_rects: Vec<RichRunRect>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ellipsis {
    size: f32,
    color: [f32; 4],
    weight: crate::text::rich::RichWeight,
}

impl Ellipsis {
    pub fn from_style(style: &crate::style::resolved::ResolvedStyle) -> Option<Self> {
        (style.text_overflow_ellipsis
            && style.overflow_x != crate::style::resolved::OverflowMode::Visible
            && !style.wrap_control().wrap_enabled())
        .then(|| Self {
            size: style.font_size,
            color: style.color,
            weight: crate::text::rich::weight_from_font_weight(style.font_weight),
        })
    }

    pub fn paint(self, layout: &mut TextLayout, stack: &FontStack<'_>, width: f32) {
        if layout.text_width <= width {
            return;
        }
        let mark = MeasuredGlyph::select(stack, '…', self.size);
        let limit = (width - mark.advance).max(0.0);
        for line in &mut layout.lines {
            if line.width <= width {
                continue;
            }
            let top = line.y;
            let bottom = top + line.height;
            let mut end: f32 = 0.0;
            for run in &mut line.runs {
                run.glyphs.retain(|glyph| {
                    let right = glyph.x + glyph.advance;
                    if right > limit {
                        return false;
                    }
                    end = end.max(right);
                    true
                });
            }
            layout.images.retain(|image| {
                if image.y < top || image.y >= bottom {
                    return true;
                }
                if image.x + image.w > limit {
                    return false;
                }
                end = end.max(image.x + image.w);
                true
            });
            layout.run_rects.retain_mut(|rect| {
                if rect.y < top || rect.y >= bottom {
                    return true;
                }
                rect.w = rect.w.min((end - rect.x).max(0.0));
                rect.w > 0.0
            });
            line.runs.retain(|run| !run.glyphs.is_empty());
            line.runs.push(GlyphRun {
                font_size: self.size,
                font_id: stack.primary_id,
                color: self.color,
                weight: self.weight,
                style: crate::text::rich::RichStyle::Normal,
                deco: Default::default(),
                link_id: None,
                glyphs: vec![mark.positioned('…', end, line.y)],
            });
            line.width = (end + mark.advance).min(width);
        }
        layout.text_width = layout
            .lines
            .iter()
            .map(|line| line.width)
            .fold(0.0, f32::max);
    }
}

/// 字偶距使用字体设计单位，调用方按实际字号换算。
fn kerning_value(
    face: &Face<'_>,
    left: ttf_parser::GlyphId,
    right: ttf_parser::GlyphId,
) -> Option<i16> {
    let kern = face.tables().kern.as_ref()?;
    for sub in kern.subtables {
        if !sub.horizontal || sub.variable || sub.has_state_machine {
            continue;
        }
        if let Some(k) = sub.glyphs_kerning(left, right) {
            return Some(k);
        }
    }
    None
}

/// 缺字时使用 .notdef 的前进量，使缺字符号占用可预测的宽度。
fn glyph_advance(face: &Face<'_>, gid_opt: Option<ttf_parser::GlyphId>, font_size: f32) -> f32 {
    let units = face.units_per_em() as f32;
    let to_px = |design: f32| -> f32 { design / units * font_size };
    match gid_opt {
        Some(gid) => face
            .glyph_hor_advance(gid)
            .map(|v| to_px(v as f32))
            .unwrap_or(0.0),
        None => face
            .glyph_hor_advance(ttf_parser::GlyphId(0))
            .map(|v| to_px(v as f32))
            .unwrap_or(to_px(units * 0.6)),
    }
}

type GlyphKey = (ttf_parser::GlyphId, u32);

struct MeasuredGlyph<'a> {
    font: &'a Font,
    key: GlyphKey,
    size: f32,
    advance: f32,
}

impl<'a> MeasuredGlyph<'a> {
    fn select(stack: &FontStack<'a>, ch: char, size: f32) -> Self {
        let (font, id, glyph) = stack.glyph(ch);
        Self {
            font,
            key: (glyph.unwrap_or_default(), id),
            size,
            advance: glyph_advance(font.face(), glyph, size),
        }
    }
    fn kern(&self, previous: Option<GlyphKey>) -> f32 {
        previous
            .filter(|&(_, id)| id == self.key.1)
            .and_then(|(left, _)| kerning_value(self.font.face(), left, self.key.0))
            .map_or(0., |k| {
                f32::from(k) / f32::from(self.font.face().units_per_em()) * self.size
            })
    }
    fn positioned(&self, ch: char, x: f32, y: f32) -> Glyph {
        let face = self.font.face();
        let px = |v: i16| f32::from(v) / f32::from(face.units_per_em()) * self.size;
        let (bearing_x, bearing_y) = face
            .glyph_bounding_box(self.key.0)
            .map_or((0., 0.), |b| (px(b.x_min), px(b.y_max)));
        Glyph {
            glyph_id: self.key.0 .0,
            font_id: self.key.1,
            codepoint: ch as u32,
            x,
            y,
            bearing_x,
            bearing_y,
            advance: self.advance,
        }
    }
}

fn walk_glyphs(
    stack: &FontStack<'_>,
    text: &str,
    size: f32,
    spacing: f32,
    pen: &mut f32,
    previous: &mut Option<GlyphKey>,
    mut visit: impl FnMut(char, &MeasuredGlyph<'_>, f32),
) {
    for ch in text.chars() {
        let glyph = MeasuredGlyph::select(stack, ch, size);
        *pen += glyph.kern(*previous);
        visit(ch, &glyph, *pen);
        *pen += glyph.advance + spacing;
        *previous = Some(glyph.key);
    }
}

fn width(
    stack: &FontStack<'_>,
    text: &str,
    size: f32,
    spacing: f32,
    previous: &mut Option<GlyphKey>,
) -> f32 {
    let mut pen = 0.;
    walk_glyphs(stack, text, size, spacing, &mut pen, previous, |_, _, _| {});
    pen
}

/// 固有宽度测量与给定宽度测量各保留一个结果，避免布局在两种查询间反复重算。
#[derive(Clone, Debug, Default)]
pub struct TextMeasureCache {
    pub intrinsic: Option<(u64, TextLayout)>,
    pub constrained: Option<(u64, TextLayout)>,
}

/// 测量缓存键将约束宽度量化为 0.25 个设计像素，避免亚像素抖动导致缓存失效。
#[allow(clippy::too_many_arguments)]
pub fn text_fingerprint(
    content: &str,
    font_size: f32,
    line_height: impl Into<LineHeight>,
    letter_spacing: f32,
    align: crate::style::resolved::TextAlign,
    wrap: WrapControl,
    font_weight: u16,
    family: Option<&str>,
    color: [f32; 4],
    font_ids: &[u32],
    mw: Option<f32>,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    content.hash(&mut h);
    font_size.to_bits().hash(&mut h);
    hash_line_height(line_height.into(), &mut h);
    letter_spacing.to_bits().hash(&mut h);
    align.hash(&mut h);
    wrap.hash(&mut h);
    font_weight.hash(&mut h);
    family.hash(&mut h);
    for c in color.iter() {
        c.to_bits().hash(&mut h);
    }
    font_ids.hash(&mut h);
    match mw {
        None => 0u32.hash(&mut h),
        Some(w) => {
            1u32.hash(&mut h);
            ((w * 4.0).round() as i64).hash(&mut h);
        }
    }
    h.finish()
}

/// 来源节点也参与哈希，即使文字和样式相同，命中结果仍可能属于不同节点。
pub fn rich_text_fingerprint(
    runs: &[crate::text::rich::RichRun],
    line_height: impl Into<LineHeight>,
    letter_spacing: f32,
    align: crate::style::resolved::TextAlign,
    wrap: WrapControl,
    family: Option<&str>,
    mw: Option<f32>,
) -> u64 {
    use crate::text::rich::RichKind;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    letter_spacing.to_bits().hash(&mut h);
    wrap.hash(&mut h);
    runs.len().hash(&mut h);
    for r in runs {
        match &r.kind {
            RichKind::Break => 2u8.hash(&mut h),
            RichKind::Text { text } => {
                0u8.hash(&mut h);
                text.hash(&mut h);
            }
            RichKind::Image {
                src,
                w,
                h: ih,
                valign,
            } => {
                1u8.hash(&mut h);
                src.hash(&mut h);
                w.to_bits().hash(&mut h);
                ih.to_bits().hash(&mut h);
                valign.hash(&mut h);
            }
        }
        for c in r.color.iter() {
            c.to_bits().hash(&mut h);
        }
        r.font_id.hash(&mut h);
        r.size_px.to_bits().hash(&mut h);
        r.weight.hash(&mut h);
        r.style.hash(&mut h);
        r.deco.lines.hash(&mut h);
        r.deco.style.hash(&mut h);
        match r.deco.color {
            Some(c) => {
                1u8.hash(&mut h);
                for v in c.iter() {
                    v.to_bits().hash(&mut h);
                }
            }
            None => 0u8.hash(&mut h),
        }
        match r.deco.thickness {
            Some(t) => {
                1u8.hash(&mut h);
                t.to_bits().hash(&mut h);
            }
            None => 0u8.hash(&mut h),
        }
        r.link_id.hash(&mut h);
        r.source.hash(&mut h);
    }
    hash_line_height(line_height.into(), &mut h);
    align.hash(&mut h);
    family.hash(&mut h);
    match mw {
        None => 0u32.hash(&mut h),
        Some(w) => {
            1u32.hash(&mut h);
            ((w * 4.0).round() as i64).hash(&mut h);
        }
    }
    h.finish()
}

/// 测量单一样式的文本。`max_width` 约束软换行和水平对齐，单个字形可以从回退字体取得。
#[allow(clippy::too_many_arguments)]
pub fn measure_text(
    content: &str,
    font_size: f32,
    line_height: impl Into<LineHeight>,
    letter_spacing: f32,
    align: crate::style::resolved::TextAlign,
    wrap: WrapControl,
    max_width: Option<f32>,
    stack: &FontStack<'_>,
    color: [f32; 4],
    weight: crate::text::rich::RichWeight,
) -> TextLayout {
    // 基线和行高取自主字体，回退仅替换缺失的字形。
    let font = stack.primary;
    let ascent = font.ascent(font_size);
    let descent = font.descent(font_size);

    let line_h = strut_height(
        line_height.into(),
        font_size,
        ascent,
        descent,
        font.line_gap(font_size),
    );
    let baseline = (line_h + ascent - descent) / 2.0 - descent.abs();

    let measure_width =
        |s: &str, prev: &mut Option<GlyphKey>| width(stack, s, font_size, letter_spacing, prev);

    use unicode_linebreak::{linebreaks, BreakOpportunity};
    let max_w = max_width.unwrap_or(f32::MAX);
    let soft_wrap = wrap.wrap_enabled();
    let content = preprocess_text(content, &wrap);

    let mut segments: Vec<(&str, BreakOpportunity)> = Vec::new();
    if wrap.word_break == crate::style::resolved::WordBreak::BreakAll {
        for (off, ch) in content.char_indices() {
            let btype = if ch == '\n' {
                BreakOpportunity::Mandatory
            } else {
                BreakOpportunity::Allowed
            };
            segments.push((&content[off..off + ch.len_utf8()], btype));
        }
    } else {
        let keep_all = wrap.word_break == crate::style::resolved::WordBreak::KeepAll;
        let opportunities: Vec<(usize, BreakOpportunity)> = linebreaks(&content)
            .filter(|&(off, btype)| {
                if keep_all && btype == BreakOpportunity::Allowed {
                    let prev_cjk = content[..off].chars().next_back().is_some_and(is_cjk);
                    let next_cjk = content[off..].chars().next().is_some_and(is_cjk);
                    !(prev_cjk && next_cjk)
                } else {
                    true
                }
            })
            .collect();
        let mut prev = 0usize;
        for &(offset, btype) in &opportunities {
            if offset > prev {
                segments.push((&content[prev..offset], btype));
            }
            prev = offset;
        }
        if prev < content.len() {
            segments.push((&content[prev..], BreakOpportunity::Allowed));
        }
    }

    let overflow_break = wrap.overflow_wrap == crate::style::resolved::OverflowWrap::BreakWord;
    let mut lines: Vec<(String, f32)> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0.0f32;
    let mut cur_prev: Option<(ttf_parser::GlyphId, u32)> = None;
    let mut buf = [0u8; 4];
    for (seg, btype) in &segments {
        let seg = if *btype == BreakOpportunity::Mandatory {
            seg.strip_suffix('\n').unwrap_or(seg)
        } else {
            seg
        };
        if wrap.collapse_spaces()
            && cur.is_empty()
            && !seg.is_empty()
            && seg.chars().all(is_fold_ws)
        {
            continue;
        }
        // 尝试换行时先保留当前字偶距状态。真正从新行开始时须按无前驱字形重新测量。
        let mut probe = cur_prev;
        let seg_w = measure_width(seg, &mut probe);
        let seg_chars = seg.chars().count();

        if soft_wrap && overflow_break && seg_w > max_w && seg_chars > 1 {
            if !cur.is_empty() {
                lines.push((std::mem::take(&mut cur), cur_w));
                cur_w = 0.0;
                cur_prev = None;
            }
            for ch in seg.chars() {
                let ch_s = ch.encode_utf8(&mut buf);
                let mut probe = cur_prev;
                let mut cw = measure_width(ch_s, &mut probe);
                if !cur.is_empty() && cur_w + cw > max_w + WRAP_FIT_EPS {
                    // 调整断点以避开行首句读和行尾开括号，即使这样会略微超过行宽。
                    let mut moved: Vec<char> = Vec::new();
                    while cur.chars().count() > 1
                        && (is_kinsoku_no_line_start(ch)
                            || cur.chars().next_back().is_some_and(is_kinsoku_no_line_end))
                    {
                        if let Some(mc) = cur.pop() {
                            moved.insert(0, mc);
                        }
                        let mut fresh = None;
                        cur_w = measure_width(&cur, &mut fresh);
                    }
                    lines.push((std::mem::take(&mut cur), cur_w));
                    cur_w = 0.0;
                    let mut mbuf = [0u8; 4];
                    for mc in moved {
                        let m_s = mc.encode_utf8(&mut mbuf);
                        let mut fresh = None;
                        cur_w += measure_width(m_s, &mut fresh);
                        cur.push(mc);
                    }
                    let mut fresh = None;
                    cw = measure_width(ch_s, &mut fresh);
                    probe = fresh;
                }
                cur.push(ch);
                cur_w += cw;
                cur_prev = probe;
            }
        } else if !soft_wrap || cur.is_empty() || cur_w + seg_w <= max_w + WRAP_FIT_EPS {
            cur.push_str(seg);
            cur_w += seg_w;
            cur_prev = probe;
        } else {
            lines.push((std::mem::take(&mut cur), cur_w));
            cur.push_str(seg);
            let mut fresh = None;
            cur_w = measure_width(seg, &mut fresh);
            cur_prev = fresh;
        }

        if *btype == BreakOpportunity::Mandatory {
            lines.push((std::mem::take(&mut cur), cur_w));
            cur_w = 0.0;
            cur_prev = None;
        }
    }
    // 末尾换行还需保留一个空行，以便光标定位到下一行行首。
    let ends_mandatory = content.ends_with('\n');
    if !cur.is_empty() || ends_mandatory {
        lines.push((cur, cur_w));
    }
    if lines.is_empty() {
        lines.push((String::new(), 0.0));
    }

    let text_width = lines.iter().map(|(_, w)| *w).fold(0.0f32, f32::max);
    let text_height = lines.len() as f32 * line_h;

    let mut out_lines = Vec::with_capacity(lines.len());
    for (li, (text, lw)) in lines.iter().enumerate() {
        let line_y = li as f32 * line_h;
        let container_w = max_width.unwrap_or(text_width);
        let x_offset = match align {
            crate::style::resolved::TextAlign::Center => ((container_w - lw) / 2.0).max(0.0),
            crate::style::resolved::TextAlign::Right => (container_w - lw).max(0.0),
            crate::style::resolved::TextAlign::Left => 0.0,
        };
        let mut pen_x = x_offset;
        let mut glyphs = Vec::with_capacity(text.chars().count());
        walk_glyphs(
            stack,
            text,
            font_size,
            letter_spacing,
            &mut pen_x,
            &mut None,
            |ch, glyph, x| {
                glyphs.push(glyph.positioned(ch, x, line_y));
            },
        );
        out_lines.push(Line {
            y: line_y,
            height: line_h,
            baseline: line_y + baseline,
            width: *lw,
            runs: vec![GlyphRun {
                font_size,
                font_id: stack.primary_id,
                color,
                weight,
                style: crate::text::rich::RichStyle::Normal,
                deco: crate::text::rich::RichDeco::default(),
                link_id: None,
                glyphs,
            }],
        });
    }

    TextLayout {
        text_width,
        text_height,
        lines: out_lines,
        images: Vec::new(),
        run_rects: Vec::new(),
    }
}

/// 对文字和图片段共同行内排版，输出各行的基线、绘制位置以及来源节点的命中区域。
#[allow(clippy::too_many_arguments)]
pub fn measure_rich_text(
    runs: &[crate::text::rich::RichRun],
    max_width: Option<f32>,
    base_line_height: impl Into<LineHeight>,
    letter_spacing: f32,
    align: crate::style::resolved::TextAlign,
    wrap: WrapControl,
    stack: &FontStack<'_>,
) -> TextLayout {
    use crate::style::resolved::{OverflowWrap, WordBreak};
    let base_line_height = base_line_height.into();
    let font = stack.primary;

    let stack_str_advance = |s: &str, size: f32| width(stack, s, size, letter_spacing, &mut None);

    let mut out_images: Vec<RichImagePlacement> = Vec::new();
    let mut run_rects: Vec<RichRunRect> = Vec::new();

    #[derive(Clone, Copy)]
    struct Tok<'a> {
        text: &'a str,
        run_idx: usize,
        w: f32,
        is_break: bool,
        /// 折叠产生的分隔空格可以在行首丢弃。
        droppable_ws: bool,
    }
    let collapse = wrap.collapse_spaces();
    let keep_all = wrap.word_break == WordBreak::KeepAll;
    let break_all = wrap.word_break == WordBreak::BreakAll;
    fn push_word_tokens<'a>(
        tokens: &mut Vec<Tok<'a>>,
        word: &'a str,
        ri: usize,
        size: f32,
        keep_all: bool,
        break_all: bool,
        adv: &dyn Fn(&str, f32) -> f32,
    ) {
        let per_char = break_all || (word.chars().any(is_cjk) && !keep_all);
        macro_rules! push {
            ($s:expr) => {
                tokens.push(Tok {
                    text: $s,
                    run_idx: ri,
                    w: adv($s, size),
                    is_break: false,
                    droppable_ws: false,
                });
            };
        }
        if per_char {
            for (off, ch) in word.char_indices() {
                push!(&word[off..off + ch.len_utf8()]);
            }
        } else {
            push!(word);
        }
    }
    let mut tokens: Vec<Tok> = Vec::new();
    for (ri, r) in runs.iter().enumerate() {
        match &r.kind {
            crate::text::rich::RichKind::Break => tokens.push(Tok {
                text: "",
                run_idx: ri,
                w: 0.0,
                is_break: true,
                droppable_ws: false,
            }),
            crate::text::rich::RichKind::Text { text } => {
                let size = r.size_px;
                if collapse {
                    let mut word_start: Option<usize> = None;
                    let mut in_ws = false;
                    for (bo, ch) in text.char_indices() {
                        let newline_break = ch == '\n' && wrap.preserve_newlines();
                        let is_sep = is_fold_ws(ch) || (ch == '\n' && !wrap.preserve_newlines());
                        if newline_break {
                            if let Some(ws) = word_start.take() {
                                if ws < bo {
                                    push_word_tokens(
                                        &mut tokens,
                                        &text[ws..bo],
                                        ri,
                                        size,
                                        keep_all,
                                        break_all,
                                        &stack_str_advance,
                                    );
                                }
                            }
                            tokens.push(Tok {
                                text: "\n",
                                run_idx: ri,
                                w: 0.0,
                                is_break: true,
                                droppable_ws: false,
                            });
                            in_ws = false;
                        } else if is_sep {
                            if let Some(ws) = word_start.take() {
                                if ws < bo {
                                    push_word_tokens(
                                        &mut tokens,
                                        &text[ws..bo],
                                        ri,
                                        size,
                                        keep_all,
                                        break_all,
                                        &stack_str_advance,
                                    );
                                }
                            }
                            in_ws = true;
                        } else if in_ws {
                            tokens.push(Tok {
                                text: " ",
                                run_idx: ri,
                                w: stack_str_advance(" ", size),
                                is_break: false,
                                droppable_ws: true,
                            });
                            in_ws = false;
                            word_start = Some(bo);
                        } else if word_start.is_none() {
                            word_start = Some(bo);
                        }
                    }
                    let end = text.len();
                    if let Some(ws) = word_start {
                        if ws < end {
                            push_word_tokens(
                                &mut tokens,
                                &text[ws..end],
                                ri,
                                size,
                                keep_all,
                                break_all,
                                &stack_str_advance,
                            );
                        }
                    } else if in_ws && !text.is_empty() {
                        tokens.push(Tok {
                            text: " ",
                            run_idx: ri,
                            w: stack_str_advance(" ", size),
                            is_break: false,
                            droppable_ws: true,
                        });
                    }
                } else {
                    let mut word_start: Option<usize> = None;
                    for (bo, ch) in text.char_indices() {
                        if ch == '\n' {
                            if let Some(ws) = word_start.take() {
                                if ws < bo {
                                    push_word_tokens(
                                        &mut tokens,
                                        &text[ws..bo],
                                        ri,
                                        size,
                                        keep_all,
                                        break_all,
                                        &stack_str_advance,
                                    );
                                }
                            }
                            tokens.push(Tok {
                                text: "\n",
                                run_idx: ri,
                                w: 0.0,
                                is_break: true,
                                droppable_ws: false,
                            });
                        } else if is_fold_ws(ch) {
                            if let Some(ws) = word_start.take() {
                                if ws < bo {
                                    push_word_tokens(
                                        &mut tokens,
                                        &text[ws..bo],
                                        ri,
                                        size,
                                        keep_all,
                                        break_all,
                                        &stack_str_advance,
                                    );
                                }
                            }
                            tokens.push(Tok {
                                text: &text[bo..bo + ch.len_utf8()],
                                run_idx: ri,
                                w: stack_str_advance(&text[bo..bo + ch.len_utf8()], size),
                                is_break: false,
                                droppable_ws: false,
                            });
                        } else if word_start.is_none() {
                            word_start = Some(bo);
                        }
                    }
                    if let Some(ws) = word_start {
                        if ws < text.len() {
                            push_word_tokens(
                                &mut tokens,
                                &text[ws..text.len()],
                                ri,
                                size,
                                keep_all,
                                break_all,
                                &stack_str_advance,
                            );
                        }
                    }
                }
            }
            crate::text::rich::RichKind::Image { w, .. } => {
                tokens.push(Tok {
                    text: "",
                    run_idx: ri,
                    w: *w,
                    is_break: false,
                    droppable_ws: false,
                });
            }
        }
    }

    let soft_wrap = wrap.wrap_enabled();
    let overflow_break = wrap.overflow_wrap == OverflowWrap::BreakWord;
    let mut lines: Vec<Vec<usize>> = vec![Vec::new()];
    let mut cur_w = 0.0f32;
    let mut line_prev: Option<(ttf_parser::GlyphId, u32)> = None;
    let mut ti = 0usize;
    while ti < tokens.len() {
        let tok = tokens[ti];
        if tok.is_break {
            let current = lines.last_mut().unwrap();
            while current.last().is_some_and(|&i| tokens[i].droppable_ws) {
                current.pop();
            }
            current.push(ti);
            lines.push(Vec::new());
            cur_w = 0.0;
            line_prev = None;
            ti += 1;
            continue;
        }
        if tok.droppable_ws && lines.last().is_some_and(|l| l.is_empty()) {
            ti += 1;
            continue;
        }
        // 当一个词单独也放不下时，break-word 才会把它拆成字符。
        if soft_wrap
            && overflow_break
            && lines.last().is_some_and(|l| l.is_empty())
            && tok.text.chars().count() > 1
            && max_width.is_some_and(|mw| tok.w > mw)
        {
            let ri = tok.run_idx;
            let size = runs[ri].size_px;
            let text = tok.text;
            let split: Vec<Tok> = text
                .char_indices()
                .map(|(off, ch)| {
                    let s = &text[off..off + ch.len_utf8()];
                    Tok {
                        text: s,
                        run_idx: ri,
                        w: stack_str_advance(s, size),
                        is_break: false,
                        droppable_ws: false,
                    }
                })
                .collect();
            tokens.splice(ti..ti + 1, split);
            continue;
        }
        let kern0 = tok.text.chars().next().map_or(0., |ch| {
            MeasuredGlyph::select(stack, ch, runs[tok.run_idx].size_px).kern(line_prev)
        });
        let mut eff = tok.w + kern0;
        let fits = !soft_wrap
            || max_width.is_none_or(|mw| cur_w + eff <= mw + WRAP_FIT_EPS)
            || lines.last().is_some_and(|l| l.is_empty());
        if !fits {
            lines.push(Vec::new());
            cur_w = 0.0;
            line_prev = None;
            eff = tok.w;
            loop {
                let prev = lines.len() - 2;
                if lines[prev].len() <= 1 {
                    break;
                }
                let moved_ti = *lines[prev].last().unwrap();
                let next_first = lines[lines.len() - 1]
                    .first()
                    .map(|&mti| tokens[mti].text.chars().next())
                    .unwrap_or_else(|| tok.text.chars().next());
                let prev_last = tokens[moved_ti].text.chars().next();
                if next_first.is_some_and(is_kinsoku_no_line_start)
                    || prev_last.is_some_and(is_kinsoku_no_line_end)
                {
                    lines[prev].pop();
                    lines.last_mut().unwrap().insert(0, moved_ti);
                    cur_w += tokens[moved_ti].w;
                } else {
                    break;
                }
            }
        }
        lines.last_mut().unwrap().push(ti);
        cur_w += eff;
        if let Some(last_ch) = tok.text.chars().next_back() {
            let (f, fid) = stack.pick(last_ch);
            let gid = f.face().glyph_index(last_ch).unwrap_or_default();
            line_prev = Some((gid, fid));
        }
        ti += 1;
    }

    if lines.last().is_some_and(Vec::is_empty)
        && tokens
            .iter()
            .rev()
            .find(|t| !t.droppable_ws)
            .is_some_and(|t| matches!(runs[t.run_idx].kind, crate::text::rich::RichKind::Break))
    {
        lines.pop();
    }
    let mut out_lines: Vec<Line> = Vec::new();
    let mut y = 0.0f32;
    for line_toks in &lines {
        let line_size = line_toks
            .iter()
            .map(|&ti| runs[tokens[ti].run_idx].size_px)
            .fold(0.0f32, f32::max)
            .max(1.0);
        let line_ascent = font.ascent(line_size);
        let line_descent = font.descent(line_size);
        let line_gap = font.line_gap(line_size);
        let strut = strut_height(
            base_line_height,
            line_size,
            line_ascent,
            line_descent,
            line_gap,
        );
        let text_baseline = (strut + line_ascent - line_descent) / 2.0 - line_descent.abs();
        // A baseline-aligned image extends the ascent; subsequent lines still need the text descent.
        let baseline = line_toks.iter().fold(text_baseline, |above, &i| {
            match runs[tokens[i].run_idx].kind {
                crate::text::rich::RichKind::Image {
                    h,
                    valign: crate::text::rich::RichVAlign::Baseline,
                    ..
                } => above.max(h),
                _ => above,
            }
        });
        let h = baseline + (strut - text_baseline);

        if line_toks.is_empty() {
            out_lines.push(Line {
                y,
                height: h,
                baseline: y + baseline,
                width: 0.0,
                runs: Vec::new(),
            });
            y += h;
            continue;
        }

        let mut runs_out: Vec<GlyphRun> = Vec::new();
        let mut pen_x = 0.0f32;
        let mut prev = None;
        let img_start = out_images.len();
        let mut text_extents: Vec<(usize, f32, f32)> = Vec::new(); // (段索引, 左界, 右界)
        let mut img_extents: Vec<(usize, f32, f32, f32, f32)> = Vec::new(); // (段索引, x, y, 宽, 高)
        for &ti in line_toks {
            if tokens[ti].is_break {
                continue;
            }
            let r = &runs[tokens[ti].run_idx];
            match &r.kind {
                crate::text::rich::RichKind::Break => continue,
                crate::text::rich::RichKind::Text { .. } => {
                    let mut glyphs: Vec<Glyph> = Vec::new();
                    walk_glyphs(
                        stack,
                        tokens[ti].text,
                        r.size_px,
                        letter_spacing,
                        &mut pen_x,
                        &mut prev,
                        |ch, glyph, x| {
                            glyphs.push(glyph.positioned(ch, x, 0.));
                        },
                    );
                    if let (Some(first), Some(last)) = (glyphs.first(), glyphs.last()) {
                        let (x0, x1) = (first.x, last.x + last.advance);
                        match text_extents
                            .iter_mut()
                            .find(|(ri, _, _)| *ri == tokens[ti].run_idx)
                        {
                            Some(slot) => {
                                slot.1 = slot.1.min(x0);
                                slot.2 = slot.2.max(x1);
                            }
                            None => text_extents.push((tokens[ti].run_idx, x0, x1)),
                        }
                    }
                    let merged = runs_out.last_mut().filter(|gr: &&mut GlyphRun| {
                        gr.font_size == r.size_px
                            && gr.font_id == stack.primary_id
                            && gr.color == r.color
                            && gr.weight == r.weight
                            && gr.style == r.style
                            && gr.deco == r.deco
                            && gr.link_id == r.link_id
                    });
                    if let Some(gr) = merged {
                        gr.glyphs.extend(glyphs);
                    } else {
                        runs_out.push(GlyphRun {
                            font_size: r.size_px,
                            font_id: stack.primary_id,
                            color: r.color,
                            weight: r.weight,
                            style: r.style,
                            deco: r.deco,
                            link_id: r.link_id,
                            glyphs,
                        });
                    }
                }
                crate::text::rich::RichKind::Image { src, w, h, valign } => {
                    let img_h = *h;
                    let img_w = *w;
                    // 图片的 middle 对齐以文字基线上方半个 x-height 为中心。
                    let xh = font
                        .face()
                        .x_height()
                        .map(|x| x as f32 / font.face().units_per_em() as f32 * line_size)
                        .unwrap_or(line_size * 0.5);
                    let y_top = match valign {
                        crate::text::rich::RichVAlign::Middle => baseline - xh * 0.5 - img_h * 0.5,
                        crate::text::rich::RichVAlign::Top => 0.0,
                        crate::text::rich::RichVAlign::Bottom => baseline - img_h,
                        _ => baseline - img_h,
                    };
                    out_images.push(RichImagePlacement {
                        source: r.source,
                        src: src.clone(),
                        x: pen_x,
                        y: y + y_top,
                        w: img_w,
                        h: img_h,
                    });
                    img_extents.push((tokens[ti].run_idx, pen_x, y + y_top, img_w, img_h));
                    pen_x += img_w;
                }
            }
        }
        let width = pen_x;
        // 整行只应用一次对齐偏移，字形、图片和命中区域保持同一坐标系。
        let dx = match align {
            crate::style::resolved::TextAlign::Left => 0.0,
            crate::style::resolved::TextAlign::Center => {
                max_width.map_or(0.0, |mw| ((mw - width) / 2.0).max(0.0))
            }
            crate::style::resolved::TextAlign::Right => {
                max_width.map_or(0.0, |mw| (mw - width).max(0.0))
            }
        };
        if dx != 0.0 {
            for run in &mut runs_out {
                for g in &mut run.glyphs {
                    g.x += dx;
                }
            }
            for img in &mut out_images[img_start..] {
                img.x += dx;
            }
        }
        for (run_idx, x0, x1) in text_extents {
            run_rects.push(RichRunRect {
                x: x0 + dx,
                y,
                w: (x1 - x0).max(0.0),
                h,
                source: runs[run_idx].source,
            });
        }
        for (run_idx, ix, iy, iw, ih) in img_extents {
            run_rects.push(RichRunRect {
                x: ix + dx,
                y: iy,
                w: iw,
                h: ih,
                source: runs[run_idx].source,
            });
        }
        out_lines.push(Line {
            y,
            height: h,
            baseline: y + baseline,
            width,
            runs: runs_out,
        });
        y += h;
    }

    let text_width = out_lines.iter().map(|l| l.width).fold(0.0f32, f32::max);
    let text_height = y;
    TextLayout {
        text_width,
        text_height,
        lines: out_lines,
        images: out_images,
        run_rects,
    }
}

fn is_cjk(ch: char) -> bool {
    let c = ch as u32;
    (0x4E00..=0x9FFF).contains(&c) // CJK 统一表意文字
        || (0x3000..=0x303F).contains(&c) // CJK 标点
        || (0xFF00..=0xFFEF).contains(&c) // 全角符号
        || (0x3040..=0x30FF).contains(&c) // 假名
}

fn hash_line_height(line_height: LineHeight, state: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    std::mem::discriminant(&line_height).hash(state);
    if let LineHeight::Multiple(value) | LineHeight::Pixels(value) = line_height {
        value.to_bits().hash(state);
    }
}

fn strut_height(
    line_height: LineHeight,
    size: f32,
    ascent: f32,
    descent: f32,
    line_gap: f32,
) -> f32 {
    match line_height {
        LineHeight::Pixels(px) => px,
        LineHeight::Multiple(scale) => size * scale,
        // Chromium snaps normal line metrics individually before placing the next line.
        LineHeight::Normal => (ascent.round() - descent.round() + line_gap.round()).max(1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::node::NodeId;
    use crate::style::resolved::TextAlign;
    fn wc_normal() -> WrapControl {
        WrapControl::default()
    }
    fn wc_nowrap() -> WrapControl {
        WrapControl {
            white_space: crate::style::resolved::WhiteSpace::Nowrap,
            ..Default::default()
        }
    }
    fn wc_pre_wrap() -> WrapControl {
        WrapControl {
            white_space: crate::style::resolved::WhiteSpace::PreWrap,
            ..Default::default()
        }
    }

    use crate::text::rich::{
        RichDeco, RichKind, RichRun, RichStyle, RichWeight, TextDecoLines, TextDecoStyle,
    };

    #[test]
    fn rich_and_plain_fit_the_same_kerned_word_pair() {
        let font = test_font();
        let stack = FontStack::single(&font, 0);
        let text = "AVAV AVAV";
        let plain = measure_text(
            text,
            24.,
            1.2,
            0.,
            TextAlign::Left,
            WrapControl::default(),
            None,
            &stack,
            [1.; 4],
            RichWeight::Normal,
        );
        let runs = [RichRun::text(text, [1.; 4], 0, 24, NodeId(1))];
        let rich = measure_rich_text(
            &runs,
            Some(plain.text_width),
            1.2,
            0.,
            TextAlign::Left,
            WrapControl::default(),
            &stack,
        );
        assert_eq!(rich.lines.len(), 1);
        assert!((rich.text_width - plain.text_width).abs() < 0.01);
    }

    fn test_font() -> Font {
        Font::from_bytes(crate::test_fonts::DEJAVU.to_vec()).unwrap()
    }

    fn test_font_cjk() -> Font {
        Font::from_bytes(crate::test_fonts::CJK.to_vec()).unwrap()
    }

    #[test]
    fn missing_glyph_pick_records_dedups_and_drains() {
        let dj_bytes = crate::test_fonts::DEJAVU.to_vec();
        let wk_bytes = crate::test_fonts::CJK.to_vec();
        let mut ft = FontTable::new();
        ft.register("DejaVu", dj_bytes, true).unwrap();
        ft.register("WQY", wk_bytes, false).unwrap();

        let stack = ft.stack_for(Some("DejaVu"));
        stack.pick('a');
        ft.set_fallback_families(&["WQY".to_string()]);
        let stack = ft.stack_for(Some("DejaVu"));
        stack.pick('中');
        assert!(ft.take_missing_glyph_reports().is_empty());

        ft.set_fallback_families(&[]);
        let stack = ft.stack_for(Some("DejaVu"));
        stack.pick('中');
        stack.pick('中');
        let reports = ft.take_missing_glyph_reports();
        assert_eq!(reports.len(), 1, "same family+char deduped: {reports:?}");
        assert!(
            reports[0].contains("DejaVu"),
            "names the family: {}",
            reports[0]
        );
        assert!(
            reports[0].contains("U+4E2D"),
            "names the codepoint: {}",
            reports[0]
        );
        assert!(
            ft.take_missing_glyph_reports().is_empty(),
            "take drains pending"
        );

        let stack = ft.stack_for(Some("NoSuchFamily"));
        stack.pick('あ');
        let reports = ft.take_missing_glyph_reports();
        assert!(
            reports[0].contains("DejaVu"),
            "unknown family reports default: {}",
            reports[0]
        );
    }

    #[test]
    fn newline_produces_line_break_not_tofu_glyph() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let l = measure_text(
            "a\nb",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_pre_wrap(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(l.lines.len(), 2);
        let cps: Vec<u32> = l
            .lines
            .iter()
            .flat_map(|li| li.runs.iter())
            .flat_map(|r| r.glyphs.iter())
            .map(|g| g.codepoint)
            .collect();
        assert!(
            !cps.contains(&('\n' as u32)),
            "newline must not become a glyph (tofu): {cps:?}"
        );
        assert_eq!(cps, vec!['a' as u32, 'b' as u32]);
    }

    #[test]
    fn trailing_newline_yields_empty_caret_line() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let l = measure_text(
            "a\n",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_pre_wrap(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(l.lines.len(), 2);
        let plain = measure_text(
            "abc",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_pre_wrap(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(plain.lines.len(), 1);
        let ranges = crate::scene::text_cursor::line_byte_ranges(&l, "a\n");
        assert_eq!(ranges, vec![(0, 2), (2, 2)]);
        let (_, li) = crate::scene::text_cursor::cursor_pixel_x(&l, &ranges, 2);
        assert_eq!(li, 1);
    }

    #[test]
    fn consecutive_newlines_produce_empty_lines() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let l = measure_text(
            "a\n\nb",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_pre_wrap(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(l.lines.len(), 3);
        assert!(l.lines[1].runs.iter().all(|r| r.glyphs.is_empty()));
        let ranges = crate::scene::text_cursor::line_byte_ranges(&l, "a\n\nb");
        assert_eq!(ranges, vec![(0, 2), (2, 3), (3, 4)]);
    }

    #[test]
    fn plain_remeasure_at_max_content_width_never_wraps() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let text = "ab cd ef gh";
        let l = measure_text(
            text,
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        let l2 = measure_text(
            text,
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            Some(l.text_width),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(
            l2.lines.len(),
            1,
            "re-measure at own max-content width must not wrap"
        );
    }

    #[test]
    fn rich_inter_element_whitespace_collapses_not_tofu() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let mk = |t: &str| crate::text::rich::RichRun {
            kind: crate::text::rich::RichKind::Text { text: t.into() },
            color: [1.0; 4],
            font_id: 0,
            size_px: 16.0,
            weight: Default::default(),
            style: crate::text::rich::RichStyle::Normal,
            deco: Default::default(),
            link_id: None,
            source: crate::scene::NodeId::INVALID,
        };
        let runs = vec![mk("a"), mk("\n    "), mk("b")];
        let l = measure_rich_text(
            &runs,
            None,
            0.0,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &stack,
        );
        let glyphs: Vec<u16> = l
            .lines
            .iter()
            .flat_map(|ln| ln.runs.iter())
            .flat_map(|r| r.glyphs.iter().map(|g| g.glyph_id))
            .collect();
        assert!(
            glyphs.iter().all(|&g| g != 0),
            "no .notdef glyphs allowed, got {glyphs:?}"
        );
        assert_eq!(l.lines.len(), 1);
        assert_eq!(glyphs.len(), 3, "a + collapsed space + b");
        let adv = |c: char| {
            let gid = f.face().glyph_index(c).unwrap();
            f.face().glyph_hor_advance(gid).unwrap() as f32 / f.face().units_per_em() as f32 * 16.0
        };
        assert!(
            (l.text_width - (adv('a') + adv(' ') + adv('b'))).abs() < 0.05,
            "width = a + space + b, got {}",
            l.text_width
        );
        let runs = vec![mk("a\nb")];
        let l = measure_rich_text(
            &runs,
            None,
            0.0,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &stack,
        );
        let glyphs: Vec<u16> = l
            .lines
            .iter()
            .flat_map(|ln| ln.runs.iter())
            .flat_map(|r| r.glyphs.iter().map(|g| g.glyph_id))
            .collect();
        assert!(
            glyphs.iter().all(|&g| g != 0),
            "in-word \n folded: {glyphs:?}"
        );
        assert_eq!(glyphs.len(), 3, "a + space + b");
    }

    #[test]
    fn rich_baseline_applies_half_leading_for_line_height() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let runs = vec![crate::text::rich::RichRun {
            kind: crate::text::rich::RichKind::Text { text: "x".into() },
            color: [1.0; 4],
            font_id: 0,
            size_px: 16.0,
            weight: Default::default(),
            style: crate::text::rich::RichStyle::Normal,
            deco: Default::default(),
            link_id: None,
            source: NodeId(0),
        }];
        let lh = 2.0f32;
        let plain = measure_text(
            "x",
            16.0,
            lh,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        let rich = measure_rich_text(
            &runs,
            None,
            lh,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &stack,
        );
        assert_eq!(plain.lines[0].baseline, rich.lines[0].baseline);
        let ascent = f.ascent(16.0);
        assert!(
            rich.lines[0].baseline > ascent,
            "baseline {:.2} should exceed raw ascent {:.2} (half-leading)",
            rich.lines[0].baseline,
            ascent
        );
    }

    #[test]
    fn rich_letter_spacing_widens_layout() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let runs = vec![crate::text::rich::RichRun {
            kind: crate::text::rich::RichKind::Text { text: "abc".into() },
            color: [1.0; 4],
            font_id: 0,
            size_px: 16.0,
            weight: Default::default(),
            style: crate::text::rich::RichStyle::Normal,
            deco: Default::default(),
            link_id: None,
            source: NodeId(0),
        }];
        let w0 = measure_rich_text(
            &runs,
            None,
            0.0,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &stack,
        )
        .text_width;
        let w5 = measure_rich_text(
            &runs,
            None,
            0.0,
            5.0,
            TextAlign::Left,
            WrapControl::default(),
            &stack,
        )
        .text_width;
        assert!(
            w5 > w0 + 14.0,
            "letter-spacing 5px x3 chars should widen by ~15: {w0} -> {w5}"
        );
    }

    #[test]
    fn fingerprint_deterministic_for_same_inputs() {
        let a = text_fingerprint(
            "hello",
            16.0,
            1.5,
            0.0,
            TextAlign::Left,
            wc_normal(),
            400,
            None,
            [1.0, 1.0, 1.0, 1.0],
            &[],
            None,
        );
        let b = text_fingerprint(
            "hello",
            16.0,
            1.5,
            0.0,
            TextAlign::Left,
            wc_normal(),
            400,
            None,
            [1.0, 1.0, 1.0, 1.0],
            &[],
            None,
        );
        assert_eq!(a, b, "同输入必同 fingerprint（DefaultHasher 固定 key）");
    }

    #[test]
    fn fingerprint_differs_on_content() {
        let a = text_fingerprint(
            "alice",
            16.0,
            1.5,
            0.0,
            TextAlign::Left,
            wc_normal(),
            400,
            None,
            [1.0, 1.0, 1.0, 1.0],
            &[],
            None,
        );
        let b = text_fingerprint(
            "bob",
            16.0,
            1.5,
            0.0,
            TextAlign::Left,
            wc_normal(),
            400,
            None,
            [1.0, 1.0, 1.0, 1.0],
            &[],
            None,
        );
        assert_ne!(
            a, b,
            "content 变 → fingerprint 变（set_text/slot 换内容失效靠这个）"
        );
    }

    #[test]
    fn fingerprint_differs_on_style() {
        let base = |fs| {
            text_fingerprint(
                "hi",
                fs,
                1.5,
                0.0,
                TextAlign::Left,
                WrapControl::default(),
                400,
                None,
                [1.0, 1.0, 1.0, 1.0],
                &[],
                None,
            )
        };
        assert_ne!(base(16.0), base(18.0), "font_size 变 → fp 变");
        let w = |fw| {
            text_fingerprint(
                "hi",
                16.0,
                1.5,
                0.0,
                TextAlign::Left,
                WrapControl::default(),
                fw,
                None,
                [1.0, 1.0, 1.0, 1.0],
                &[],
                None,
            )
        };
        assert_ne!(w(400), w(700), "font_weight 变 → fp 变");
    }

    #[test]
    fn fingerprint_differs_on_color() {
        let c = |color: [f32; 4]| {
            text_fingerprint(
                "hi",
                16.0,
                1.5,
                0.0,
                TextAlign::Left,
                wc_normal(),
                400,
                None,
                color,
                &[1],
                None,
            )
        };
        assert_ne!(
            c([1.0, 1.0, 1.0, 1.0]),
            c([1.0, 0.0, 0.0, 1.0]),
            "color 变 → fp 变（run.color 烙进 TextLayout 且是纯文本上屏唯一通道，缺席 = 改色吃旧缓存）"
        );
    }

    #[test]
    fn fingerprint_differs_on_font_id_chain() {
        let f = |ids: &[u32]| {
            text_fingerprint(
                "hi",
                16.0,
                1.5,
                0.0,
                TextAlign::Left,
                wc_normal(),
                400,
                None,
                [1.0, 1.0, 1.0, 1.0],
                ids,
                None,
            )
        };
        assert_ne!(
            f(&[1]),
            f(&[2]),
            "主字体 id 变 → fp 变（同 family 重注册换 id 必 miss）"
        );
        assert_ne!(f(&[1]), f(&[1, 2]), "fallback 链变 → fp 变（解析结果不同）");
        assert_eq!(f(&[1]), f(&[1]), "同链同 fp");
    }

    #[test]
    fn fingerprint_intrinsic_vs_constrained_differ() {
        let intrinsic = text_fingerprint(
            "hi",
            16.0,
            1.5,
            0.0,
            TextAlign::Left,
            wc_normal(),
            400,
            None,
            [1.0, 1.0, 1.0, 1.0],
            &[],
            None,
        );
        let constrained = text_fingerprint(
            "hi",
            16.0,
            1.5,
            0.0,
            TextAlign::Left,
            wc_normal(),
            400,
            None,
            [1.0, 1.0, 1.0, 1.0],
            &[],
            Some(200.0),
        );
        assert_ne!(intrinsic, constrained, "None vs Some 必区分（两槽各自键）");
    }

    #[test]
    fn fingerprint_quantizes_max_width_to_quarter_px_bucket() {
        let base = |w| {
            text_fingerprint(
                "hi",
                16.0,
                1.5,
                0.0,
                TextAlign::Left,
                wc_normal(),
                400,
                None,
                [1.0, 1.0, 1.0, 1.0],
                &[],
                Some(w),
            )
        };
        assert_eq!(
            base(200.0),
            base(200.1),
            "200.0(800) 与 200.1(800.4→800) 同桶"
        );
        assert_eq!(base(200.0), base(200.12), "200.12(800.48→800) 仍同桶");
        assert_ne!(base(200.0), base(200.2), "200.2(800.8→801) 跨桶");
        assert_ne!(base(200.0), base(201.0), "201.0 跨桶");
    }

    #[test]
    fn measure_cache_default_both_slots_none() {
        let c = TextMeasureCache::default();
        assert!(c.intrinsic.is_none());
        assert!(c.constrained.is_none());
    }

    #[test]
    fn cjk_font_loads_and_has_cjk_glyph_advance() {
        let font = test_font_cjk();
        let gid = font.face().glyph_index('中');
        assert!(gid.is_some(), "CJK 字体应含「中」glyph");
        let adv = font.face().glyph_hor_advance(gid.unwrap());
        assert!(adv.is_some() && adv.unwrap() > 0, "「中」advance 应 > 0");
        assert!(font.ascent(16.0) > 0.0);
    }

    #[test]
    fn single_line_ascii_has_glyphs() {
        let font = test_font();
        let layout = measure_text(
            "Hello",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert_eq!(layout.lines.len(), 1);
        assert!(!layout.lines[0].runs.is_empty());
        assert_eq!(layout.lines[0].runs[0].glyphs.len(), 5);
        assert!(layout.text_width > 0.0);
    }

    #[test]
    fn measure_text_aligns_single_line_within_container() {
        let font = test_font();
        let layout = measure_text(
            "Hello",
            16.0,
            0.0,
            0.0,
            TextAlign::Center,
            wc_normal(),
            Some(200.0),
            &FontStack::single(&font, 0),
            [1.0; 4],
            crate::text::rich::RichWeight::Normal,
        );
        let first_x = layout.lines[0].runs[0].glyphs[0].x;
        assert!(
            first_x > 10.0,
            "center 单行在容器内偏移（首字 x={:.1} > 10）",
            first_x
        );

        let layout_r = measure_text(
            "Hello",
            16.0,
            0.0,
            0.0,
            TextAlign::Right,
            wc_normal(),
            Some(200.0),
            &FontStack::single(&font, 0),
            [1.0; 4],
            crate::text::rich::RichWeight::Normal,
        );
        let glyphs = &layout_r.lines[0].runs[0].glyphs;
        let last_x = glyphs.last().unwrap().x;
        assert!(
            last_x > 100.0,
            "right 单行靠容器右（末字 x={:.1} > 100）",
            last_x
        );
    }

    #[test]
    fn kerning_enabled_av_pen_x_includes_kern() {
        let font = test_font();
        let layout = measure_text(
            "AV",
            24.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        let g = &layout.lines[0].runs[0].glyphs;
        assert_eq!(g.len(), 2, "AV = 2 glyph");
        let gid_a = font.face().glyph_index('A').unwrap();
        let adv_a = font.face().glyph_hor_advance(gid_a).unwrap() as f32
            / font.face().units_per_em() as f32
            * 24.0;
        assert_eq!(g[0].x, 0.0, "A pen_x = 0（行首）");
        assert!(
            g[1].x < adv_a,
            "kern 应让 V.x={:.3} < advance(A)={:.3}",
            g[1].x,
            adv_a
        );
        assert!(g[1].x > 0.0);
    }

    #[test]
    fn missing_glyph_uses_notdef_advance() {
        let font = test_font();
        assert!(
            font.face().glyph_index('中').is_none(),
            "前置：DejaVuSans 应缺「中」字形"
        );
        let layout = measure_text(
            "中中",
            24.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        let g = &layout.lines[0].runs[0].glyphs;
        assert_eq!(g.len(), 2, "中中 = 2 glyph");
        assert_eq!(g[0].x, 0.0, "首字 pen_x = 0");
        let notdef_adv = font
            .face()
            .glyph_hor_advance(ttf_parser::GlyphId(0))
            .map(|v| v as f32 / font.face().units_per_em() as f32 * 24.0)
            .unwrap_or(0.0);
        assert!(
            (g[1].x - notdef_adv).abs() < 0.5,
            "缺字 advance 应=.notdef={:.3}，实={:.3}",
            notdef_adv,
            g[1].x,
        );
    }

    #[test]
    fn wraps_on_width_constraint() {
        let font = test_font();
        let layout = measure_text(
            "aaaa bbbb cccc",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            Some(50.0),
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert!(
            layout.lines.len() >= 2,
            "应在窄约束下换行，得 {} 行",
            layout.lines.len()
        );
    }

    #[test]
    fn nowrap_never_wraps() {
        let font = test_font();
        let layout = measure_text(
            "aaaa bbbb cccc",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_nowrap(),
            Some(10.0),
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert_eq!(layout.lines.len(), 1);
    }

    #[test]
    fn cjk_breaks_per_char_under_narrow_width() {
        let font = test_font_cjk();
        let layout = measure_text(
            "你好世界字体测试",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            Some(40.0),
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert!(
            layout.lines.len() >= 2,
            "CJK 窄约束应逐字换行，得 {} 行",
            layout.lines.len()
        );
    }

    #[test]
    fn cjk_ascii_mix_breaks_correctly() {
        let font = test_font_cjk();
        let layout = measure_text(
            "Hello 世界 ABC 测试",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            Some(60.0),
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert!(layout.lines.len() >= 2, "混排窄约束应换行");
        for line in &layout.lines {
            let glyph_count: usize = line.runs.iter().map(|r| r.glyphs.len()).sum();
            assert!(glyph_count > 0, "不应有空行");
        }
    }

    #[test]
    fn newline_is_mandatory_break() {
        let font = test_font();
        let layout = measure_text(
            "aaaa\nbbbb",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_pre_wrap(),
            None,
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert_eq!(layout.lines.len(), 2, "\\n 应强制换行成 2 行");
    }

    #[test]
    fn nowrap_keeps_cjk_single_line() {
        let font = test_font_cjk();
        let layout = measure_text(
            "你好世界字体测试",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_nowrap(),
            Some(10.0),
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert_eq!(layout.lines.len(), 1, "nowrap 强制单行（含 CJK）");
    }

    #[test]
    fn super_long_word_breaks_per_char() {
        let font = test_font();
        let break_word = WrapControl {
            overflow_wrap: crate::style::resolved::OverflowWrap::BreakWord,
            ..Default::default()
        };
        let layout = measure_text(
            "aaaaaaaaaaaaaaaaaaaa",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            break_word,
            Some(50.0),
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert!(
            layout.lines.len() >= 2,
            "break-word 超长无空格串应逐字断 >=2 行"
        );
        let layout = measure_text(
            "aaaaaaaaaaaaaaaaaaaa",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            Some(50.0),
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert_eq!(
            layout.lines.len(),
            1,
            "overflow-wrap:normal 超长词不拆（溢出）"
        );
        assert!(layout.text_width > 50.0);
    }

    fn cjk_run(text: &str) -> RichRun {
        RichRun {
            kind: RichKind::Text { text: text.into() },
            color: [1.0; 4],
            font_id: 0,
            size_px: 16.0,
            weight: RichWeight::Normal,
            style: RichStyle::Normal,
            deco: RichDeco::default(),
            link_id: None,
            source: NodeId(0),
        }
    }

    fn line_codepoints(l: &TextLayout, i: usize) -> Vec<char> {
        l.lines[i]
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter())
            .map(|g| char::from_u32(g.codepoint).unwrap())
            .collect()
    }

    #[test]
    fn white_space_normal_folds_newline_and_runs() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let nl = measure_text(
            "a\nb",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(nl.lines.len(), 1, "normal 模式 \\n 应折叠为空格（单行）");
        let folded = measure_text(
            "a  b",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        let single = measure_text(
            "a b",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(folded.text_width, single.text_width);
        let edge = measure_text(
            "  a  ",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        let bare = measure_text(
            "a",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(edge.text_width, bare.text_width);
    }

    #[test]
    fn white_space_pre_preserves_newlines_and_disables_wrap() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let pre = WrapControl {
            white_space: crate::style::resolved::WhiteSpace::Pre,
            ..Default::default()
        };
        let l = measure_text(
            "a\nb",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            pre,
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(l.lines.len(), 2, "pre 保留 \\n 强制断行");
        let long = measure_text(
            "aaaaaaaaaaaa",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            pre,
            Some(40.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(long.lines.len(), 1, "pre 不自动换行");
        assert!(long.text_width > 40.0);
    }

    #[test]
    fn white_space_pre_wrap_preserves_spaces_and_wraps() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let pw = WrapControl {
            white_space: crate::style::resolved::WhiteSpace::PreWrap,
            ..Default::default()
        };
        let two = measure_text(
            "a  b",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            pw,
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        let one = measure_text(
            "a b",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            pw,
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert!(two.text_width > one.text_width, "pre-wrap 空格保留");
        let l = measure_text(
            "aaa aaa aaa\nb",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            pw,
            Some(40.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert!(l.lines.len() >= 3, "pre-wrap 自动换行 + \\n 强制断");
    }

    #[test]
    fn white_space_pre_line_collapses_spaces_keeps_newlines() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let pl = WrapControl {
            white_space: crate::style::resolved::WhiteSpace::PreLine,
            ..Default::default()
        };
        let l = measure_text(
            "a  b\n  c",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            pl,
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(l.lines.len(), 2, "pre-line 保留 \\n 断行");
        assert_eq!(
            line_codepoints(&l, 0),
            vec!['a', ' ', 'b'],
            "行内空格折叠为单空格"
        );
        assert_eq!(line_codepoints(&l, 1), vec!['c'], "换行后行首空格移除");
    }

    #[test]
    fn white_space_pre_line_consecutive_newlines_keep_blank_lines() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let pl = WrapControl {
            white_space: crate::style::resolved::WhiteSpace::PreLine,
            ..Default::default()
        };
        let l = measure_text(
            "a\n\nb",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            pl,
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(l.lines.len(), 3, "a/空行/b 三行");
        assert_eq!(line_codepoints(&l, 0), vec!['a']);
        assert!(line_codepoints(&l, 1).is_empty(), "中间空行保住");
        assert_eq!(line_codepoints(&l, 2), vec!['b']);

        let l2 = measure_text(
            "a\n\n",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            pl,
            None,
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(l2.lines.len(), 3, "a/空行/末空行三行");
    }

    #[test]
    fn white_space_nowrap_folds_newline_and_never_wraps() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let l = measure_text(
            "a\nb ccc",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_nowrap(),
            Some(30.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(l.lines.len(), 1, "nowrap 折叠 \\n 且不自动换行");
        assert!(l.text_width > 30.0);
    }

    #[test]
    fn text_wrap_nowrap_keeps_forced_breaks_disables_soft_wrap() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let tw = WrapControl {
            white_space: crate::style::resolved::WhiteSpace::PreWrap,
            text_wrap: crate::style::resolved::TextWrap::Nowrap,
            ..Default::default()
        };
        let l = measure_text(
            "aaa\nbbbbbbbb",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            tw,
            Some(30.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(l.lines.len(), 2, "\\n 仍断、软换行关");
        assert!(l.lines[1].width > 30.0);
    }

    #[test]
    fn word_break_keep_all_cjk_one_line() {
        let f = test_font_cjk();
        let stack = FontStack::single(&f, 0);
        let keep = WrapControl {
            word_break: crate::style::resolved::WordBreak::KeepAll,
            ..Default::default()
        };
        let text = "一二三四五";
        let ka = measure_text(
            text,
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            keep,
            Some(32.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(ka.lines.len(), 1, "keep-all CJK 词内不断（溢出单行）");
        let n = measure_text(
            text,
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            Some(32.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert!(n.lines.len() >= 3, "normal CJK 逐字断");
    }

    #[test]
    fn word_break_break_all_latin_per_char() {
        let f = test_font();
        let stack = FontStack::single(&f, 0);
        let ba = WrapControl {
            word_break: crate::style::resolved::WordBreak::BreakAll,
            ..Default::default()
        };
        let l = measure_text(
            "aaaaaa",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            ba,
            Some(24.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert!(l.lines.len() >= 2, "break-all 拉丁词逐字断");
        let n = measure_text(
            "aaaaaa",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            Some(24.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert_eq!(n.lines.len(), 1, "normal 拉丁整词不断（溢出）");
    }

    #[test]
    fn kinsoku_plain_never_starts_line_with_full_stop() {
        let f = test_font_cjk();
        let stack = FontStack::single(&f, 0);
        let l = measure_text(
            "一二三四。五六七。八九",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            Some(40.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert!(l.lines.len() >= 3);
        for (i, _) in l.lines.iter().enumerate() {
            let cps = line_codepoints(&l, i);
            assert!(
                cps.first().is_none_or(|c| !is_kinsoku_no_line_start(*c)),
                "行 {} 以禁则字符起头：{:?}",
                i,
                cps
            );
        }
    }

    #[test]
    fn kinsoku_break_word_moves_not_drops_chars() {
        let f = test_font_cjk();
        let stack = FontStack::single(&f, 0);
        let bw = WrapControl {
            overflow_wrap: crate::style::resolved::OverflowWrap::BreakWord,
            ..Default::default()
        };
        let text = "aaaaaaaa。bbbb";
        let l = measure_text(
            text,
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            bw,
            Some(40.0),
            &stack,
            [1.0; 4],
            Default::default(),
        );
        assert!(
            l.lines.len() >= 3,
            "应触发逐字拆 + 禁则调整：{}",
            l.lines.len()
        );
        let joined: String = l
            .lines
            .iter()
            .flat_map(|li| li.runs.iter())
            .flat_map(|r| r.glyphs.iter())
            .map(|g| char::from_u32(g.codepoint).unwrap())
            .collect();
        assert_eq!(joined, text, "禁则调整不得丢字");
        for (i, _) in l.lines.iter().enumerate() {
            let cps = line_codepoints(&l, i);
            assert!(
                cps.first().is_none_or(|c| !is_kinsoku_no_line_start(*c)),
                "行 {} 以禁则字符起头：{:?}",
                i,
                cps
            );
        }
    }

    #[test]
    fn kinsoku_rich_moves_break_point_left() {
        let f = test_font_cjk();
        let stack = FontStack::single(&f, 0);
        let runs = vec![cjk_run("一二三四。五")];
        let l = measure_rich_text(
            &runs,
            Some(32.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &stack,
        );
        assert!(
            l.lines.len() >= 4,
            "应有禁则调整后的 4 行：{}",
            l.lines.len()
        );
        assert_eq!(
            line_codepoints(&l, 2),
            vec!['四', '。'],
            "句号随前字下移（断点左移），行 3 = 四。"
        );
    }

    #[test]
    fn kinsoku_rich_never_ends_line_with_open_bracket() {
        let f = test_font_cjk();
        let stack = FontStack::single(&f, 0);
        let runs = vec![cjk_run("一二（三")];
        let l = measure_rich_text(
            &runs,
            Some(48.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &stack,
        );
        assert!(l.lines.len() >= 2);
        let cps0 = line_codepoints(&l, 0);
        assert!(
            cps0.last().is_none_or(|c| !is_kinsoku_no_line_end(*c)),
            "行 1 不得以开括号收尾：{:?}",
            cps0
        );
    }

    #[test]
    fn rich_nowrap_now_respected() {
        let f = test_font_cjk();
        let runs = vec![cjk_run("一二三四五六")];
        let l = measure_rich_text(
            &runs,
            Some(32.0),
            1.2,
            0.0,
            TextAlign::Left,
            wc_nowrap(),
            &FontStack::single(&f, 0),
        );
        assert_eq!(l.lines.len(), 1, "rich nowrap 单行");
        assert!(l.text_width > 32.0);
    }

    #[test]
    fn overflow_wrap_break_word_rich_splits_long_token() {
        let f = test_font();
        let bw = WrapControl {
            overflow_wrap: crate::style::resolved::OverflowWrap::BreakWord,
            ..Default::default()
        };
        let runs = vec![RichRun {
            kind: RichKind::Text {
                text: "aaaaaaaaaaaa".into(),
            },
            color: [1.0; 4],
            font_id: 0,
            size_px: 16.0,
            weight: RichWeight::Normal,
            style: RichStyle::Normal,
            deco: RichDeco::default(),
            link_id: None,
            source: NodeId(0),
        }];
        let split = measure_rich_text(
            &runs,
            Some(40.0),
            1.2,
            0.0,
            TextAlign::Left,
            bw,
            &FontStack::single(&f, 0),
        );
        assert!(split.lines.len() >= 2, "break-word 超长 token 逐字拆");
        let n = measure_rich_text(
            &runs,
            Some(40.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &FontStack::single(&f, 0),
        );
        assert_eq!(n.lines.len(), 1, "normal 超长 token 独行溢出");
    }
    #[test]
    fn normal_line_height_uses_the_primary_typefaces_metrics() {
        let font = test_font();
        let font_size = 36.0;
        let result = measure_text(
            "Hi",
            font_size,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        let line_h = result.lines[0].height;
        let expected = font.ascent(font_size).round() - font.descent(font_size).round()
            + font.line_gap(font_size).round();
        assert_eq!(line_h, expected);
    }

    #[test]
    fn line_height_scales_line_box() {
        let font = test_font();
        let normal = measure_text(
            "Hi",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        let tall = measure_text(
            "Hi",
            16.0,
            2.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &FontStack::single(&font, 0),
            [1.0, 1.0, 1.0, 1.0],
            crate::text::rich::RichWeight::Normal,
        );
        assert!(tall.lines[0].height > normal.lines[0].height);
    }

    fn font_bytes_dejavu() -> Vec<u8> {
        crate::test_fonts::DEJAVU.to_vec()
    }

    fn ascent_dejavu_16() -> f32 {
        let f = Font::from_bytes(font_bytes_dejavu()).unwrap();
        f.ascent(16.0)
    }

    #[test]
    fn font_table_select_returns_default_when_no_family() {
        let mut t = FontTable::new();
        t.register("DejaVu", font_bytes_dejavu(), true).unwrap();
        let f = t.select(None);
        assert!(
            (f.ascent(16.0) - ascent_dejavu_16()).abs() < 0.01,
            "select(None) must return default font"
        );
    }

    #[test]
    fn font_table_select_falls_back_when_family_missing() {
        let mut t = FontTable::new();
        t.register("DejaVu", font_bytes_dejavu(), true).unwrap();
        let f = t.select(Some("Nonexistent"));
        assert!((f.ascent(16.0) - ascent_dejavu_16()).abs() < 0.01);
    }

    #[test]
    fn font_table_select_returns_named_when_present() {
        let mut t = FontTable::new();
        t.register("DejaVu", font_bytes_dejavu(), true).unwrap();
        t.register("Other", font_bytes_dejavu(), false).unwrap();
        let f = t.select(Some("Other"));
        assert!(t.contains_family("Other"));
        let _ = f;
    }

    #[test]
    fn font_table_register_is_default_sets_default() {
        let mut t = FontTable::new();
        t.register("DejaVu", font_bytes_dejavu(), true).unwrap();
        assert_eq!(t.stack_for(None).primary_family, "DejaVu");
    }

    #[test]
    #[should_panic(expected = "no default font")]
    fn font_table_select_panics_without_default() {
        let t = FontTable::new();
        t.select(None);
    }

    #[test]
    fn rich_multi_color_two_runs() {
        let font = test_font();
        let runs = vec![
            RichRun {
                kind: RichKind::Text {
                    text: "red ".into(),
                },
                color: [1.0, 0.0, 0.0, 1.0],
                font_id: 0,
                size_px: 24.0,
                weight: RichWeight::Normal,
                style: RichStyle::Normal,
                deco: RichDeco::default(),
                link_id: None,
                source: NodeId(0),
            },
            RichRun {
                kind: RichKind::Text {
                    text: "blue".into(),
                },
                color: [0.0, 0.0, 1.0, 1.0],
                font_id: 0,
                size_px: 24.0,
                weight: RichWeight::Normal,
                style: RichStyle::Normal,
                deco: RichDeco::default(),
                link_id: None,
                source: NodeId(0),
            },
        ];
        let lay = measure_rich_text(
            &runs,
            Some(1000.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &FontStack::single(&font, 0),
        );
        assert_eq!(lay.lines.len(), 1, "宽约束下单行");
        assert_eq!(lay.lines[0].runs.len(), 2, "两个 run 各自独立");
        assert_eq!(lay.lines[0].runs[0].color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(lay.lines[0].runs[1].color, [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn rich_wraps_on_max_width() {
        let font = test_font();
        let runs = vec![RichRun {
            kind: RichKind::Text {
                text: "aaaa bbbb cccc".into(),
            },
            color: [1.0, 1.0, 1.0, 1.0],
            font_id: 0,
            size_px: 24.0,
            weight: RichWeight::Normal,
            style: RichStyle::Normal,
            deco: RichDeco::default(),
            link_id: None,
            source: NodeId(0),
        }];
        let lay = measure_rich_text(
            &runs,
            Some(30.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &FontStack::single(&font, 0),
        );
        assert!(
            lay.lines.len() > 1,
            "窄宽度应换行，实际 {} 行",
            lay.lines.len()
        );
    }

    #[test]
    fn rich_cjk_breaks_per_char() {
        let font = test_font_cjk();
        let runs = vec![RichRun {
            kind: RichKind::Text {
                text: "你好世界".into(),
            },
            color: [1.0, 1.0, 1.0, 1.0],
            font_id: 0,
            size_px: 24.0,
            weight: RichWeight::Normal,
            style: RichStyle::Normal,
            deco: RichDeco::default(),
            link_id: None,
            source: NodeId(0),
        }];
        let lay = measure_rich_text(
            &runs,
            Some(10.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &FontStack::single(&font, 0),
        );
        assert!(
            lay.lines.len() >= 4,
            "CJK 逐字断行应 ≥4 行（窄宽），实际 {}",
            lay.lines.len()
        );
    }

    #[test]
    fn consecutive_breaks_keep_a_full_blank_line_under_nowrap() {
        let font = test_font();
        let stack = FontStack::single(&font, 0);
        let text = |s: &str| RichRun::text(s, [1.; 4], 0, 24, NodeId(1));
        let hard = RichRun {
            kind: RichKind::Break,
            ..text("")
        };
        let style = WrapControl {
            white_space: crate::style::resolved::WhiteSpace::Nowrap,
            ..Default::default()
        };
        for (runs, count) in [
            (vec![text("A"), hard.clone(), hard.clone(), text("B")], 3),
            (vec![text("A"), hard.clone()], 1),
            (vec![hard.clone(), hard.clone()], 2),
            (vec![text("A"), text("\n"), text("B")], 1),
        ] {
            let layout =
                measure_rich_text(&runs, Some(10.), 1.25, 0., TextAlign::Left, style, &stack);
            assert_eq!(layout.lines.len(), count);
            assert!(layout
                .lines
                .iter()
                .all(|line| (line.height - 30.).abs() < 0.01));
        }
    }

    #[test]
    fn ellipsis_keeps_only_fitting_glyphs_and_narrows_link_hit_rects() {
        let font = test_font();
        let stack = FontStack::single(&font, 0);
        let runs = [RichRun::text("Foxtrot-Uniform", [1.; 4], 0, 24, NodeId(1))];
        let full = measure_rich_text(
            &runs,
            None,
            1.25,
            0.,
            TextAlign::Left,
            Default::default(),
            &stack,
        );
        let marker = Ellipsis {
            size: 24.,
            color: [1.; 4],
            weight: RichWeight::Normal,
        };
        let visible = |layout: &TextLayout| {
            layout.lines[0]
                .runs
                .iter()
                .flat_map(|r| &r.glyphs)
                .map(|g| char::from_u32(g.codepoint).unwrap())
                .collect::<String>()
        };
        let mut drawn = full.clone();
        marker.paint(&mut drawn, &stack, full.text_width);
        assert_eq!(visible(&drawn), "Foxtrot-Uniform");
        marker.paint(&mut drawn, &stack, 71.);
        let painted = visible(&drawn);
        assert!(
            painted.ends_with('…') && painted.chars().count() > 1,
            "{painted}"
        );
        let x = drawn.lines[0].runs.last().unwrap().glyphs[0].x;
        assert!(drawn.run_rects.iter().all(|r| r.x + r.w <= x + 0.01));
        assert!(drawn.text_width <= 71.);
        assert_eq!(visible(&full), "Foxtrot-Uniform");
    }

    #[test]
    fn rich_newline_forces_break() {
        let font = test_font();
        let runs = vec![
            RichRun {
                kind: RichKind::Text {
                    text: "aaaa".into(),
                },
                color: [1.0, 1.0, 1.0, 1.0],
                font_id: 0,
                size_px: 24.0,
                weight: RichWeight::Normal,
                style: RichStyle::Normal,
                deco: RichDeco::default(),
                link_id: None,
                source: NodeId(0),
            },
            RichRun {
                kind: RichKind::Break,
                color: [1.0, 1.0, 1.0, 1.0],
                font_id: 0,
                size_px: 24.0,
                weight: RichWeight::Normal,
                style: RichStyle::Normal,
                deco: RichDeco::default(),
                link_id: None,
                source: NodeId(0),
            },
            RichRun {
                kind: RichKind::Text {
                    text: "bbbb".into(),
                },
                color: [1.0, 1.0, 1.0, 1.0],
                font_id: 0,
                size_px: 24.0,
                weight: RichWeight::Normal,
                style: RichStyle::Normal,
                deco: RichDeco::default(),
                link_id: None,
                source: NodeId(0),
            },
        ];
        let lay = measure_rich_text(
            &runs,
            Some(1000.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &FontStack::single(&font, 0),
        );
        assert_eq!(lay.lines.len(), 2, "\\n 应强制换行成 2 行");
    }

    #[test]
    fn rich_run_style_propagates_to_glyph_run() {
        let font = test_font();
        let runs = vec![RichRun {
            kind: RichKind::Text {
                text: "link".into(),
            },
            color: [0.0, 1.0, 0.0, 1.0],
            font_id: 7,
            size_px: 18.0,
            weight: RichWeight::Bold,
            style: RichStyle::Italic,
            deco: RichDeco {
                lines: TextDecoLines::UNDERLINE,
                style: TextDecoStyle::Solid,
                color: None,
                thickness: None,
            },
            link_id: Some(3),
            source: NodeId(0),
        }];
        let lay = measure_rich_text(
            &runs,
            Some(1000.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &FontStack::single(&font, 7),
        );
        assert_eq!(lay.lines.len(), 1);
        let r = &lay.lines[0].runs[0];
        assert_eq!(r.weight, RichWeight::Bold);
        assert_eq!(r.style, RichStyle::Italic);
        assert!(r.deco.lines.underline());
        assert_eq!(r.link_id, Some(3));
        assert_eq!(r.font_id, 7);
        assert_eq!(r.color, [0.0, 1.0, 0.0, 1.0]);
    }

    #[test]
    fn rich_text_align_offsets_line_within_container() {
        let font = test_font();
        let runs = vec![RichRun {
            kind: RichKind::Text { text: "Hi".into() },
            color: [1.0, 1.0, 1.0, 1.0],
            font_id: 0,
            size_px: 24.0,
            weight: RichWeight::Normal,
            style: RichStyle::Normal,
            deco: RichDeco::default(),
            link_id: None,
            source: NodeId(0),
        }];
        let stack = FontStack::single(&font, 0);
        let left = measure_rich_text(
            &runs,
            Some(1000.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &stack,
        );
        let center = measure_rich_text(
            &runs,
            Some(1000.0),
            1.2,
            0.0,
            TextAlign::Center,
            WrapControl::default(),
            &stack,
        );
        let right = measure_rich_text(
            &runs,
            Some(1000.0),
            1.2,
            0.0,
            TextAlign::Right,
            WrapControl::default(),
            &stack,
        );
        let first_x = |lay: &TextLayout| lay.lines[0].runs[0].glyphs[0].x;
        let w = left.lines[0].width;
        assert!(first_x(&left) == 0.0, "left 首字 x=0");
        assert!(
            (first_x(&center) - (1000.0 - w) / 2.0).abs() < 0.5,
            "center 首字 x≈(容器-行宽)/2"
        );
        assert!(
            (first_x(&right) - (1000.0 - w)).abs() < 0.5,
            "right 首字 x≈容器-行宽"
        );
        assert!(first_x(&right) > first_x(&center), "right 比 center 更靠右");
    }

    #[test]
    fn fallback_picks_cjk_font_for_missing_glyph() {
        let primary = test_font();
        let cjk = test_font_cjk();
        assert!(
            primary.face().glyph_index('中').is_none(),
            "DejaVu 不应含 CJK（前提）"
        );
        let stack = FontStack {
            primary: &primary,
            primary_id: 0,
            primary_family: "",
            log: None,
            fallbacks: vec![(&cjk, 1)],
        };
        let lay = measure_text(
            "A中",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &stack,
            [1.0; 4],
            crate::text::rich::RichWeight::Normal,
        );
        let glyphs: Vec<&Glyph> = lay
            .lines
            .iter()
            .flat_map(|l| l.runs.iter().flat_map(|r| r.glyphs.iter()))
            .collect();
        assert_eq!(glyphs.len(), 2, "A + 中 = 2 字形");
        assert_eq!(glyphs[0].codepoint, 'A' as u32);
        assert_eq!(glyphs[0].font_id, 0, "ASCII 用主字体 id");
        assert_ne!(glyphs[0].glyph_id, 0, "A 非 .notdef");
        assert_eq!(glyphs[1].codepoint, '中' as u32);
        assert_eq!(glyphs[1].font_id, 1, "中文用回退字体 id");
        assert_ne!(glyphs[1].glyph_id, 0, "中 走回退应得真字形，非 .notdef");
    }

    #[test]
    fn rich_run_rects_populated_for_wrapped_text() {
        let font = test_font();
        let runs = vec![RichRun::text(
            "aaaa bbbb cccc",
            [1.0, 1.0, 1.0, 1.0],
            0,
            24,
            NodeId(5),
        )];
        let lay = measure_rich_text(
            &runs,
            Some(30.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &FontStack::single(&font, 0),
        );
        assert!(
            lay.lines.len() >= 2,
            "前置：窄宽应换行 ≥2 行，实际 {}",
            lay.lines.len()
        );
        assert!(!lay.run_rects.is_empty(), "run_rects 应非空");
        assert!(
            lay.run_rects.len() >= 2,
            "跨行 run 应拆 ≥2 rect，实际 {}",
            lay.run_rects.len()
        );
        for r in &lay.run_rects {
            assert_eq!(r.source, NodeId(5), "rect source 应为输入 run 的 source");
            assert!(r.w > 0.0, "rect 宽 > 0（got {}）", r.w);
            assert!(r.h > 0.0, "rect 高 > 0（got {}）", r.h);
            assert!(r.x >= -0.01, "rect x 非负（left align 起于 0）");
            assert!(
                r.y >= -0.01 && r.y + r.h <= lay.text_height + 0.5,
                "rect y={} h={} 应落在 [0, text_height={}]",
                r.y,
                r.h,
                lay.text_height
            );
        }
        let distinct_ys: std::collections::BTreeSet<u32> =
            lay.run_rects.iter().map(|r| r.y.to_bits()).collect();
        assert!(
            distinct_ys.len() >= 2,
            "跨行 run 的 rect 应跨 ≥2 个不同 y（行），实际 {}",
            distinct_ys.len()
        );
    }

    #[test]
    fn rich_run_rects_image_uses_placement() {
        let font = test_font();
        let runs = vec![RichRun {
            kind: RichKind::Image {
                src: "icon".into(),
                w: 20.0,
                h: 48.0,
                valign: crate::text::rich::RichVAlign::default(),
            },
            color: [1.0; 4],
            font_id: 0,
            size_px: 24.0,
            weight: RichWeight::Normal,
            style: RichStyle::Normal,
            deco: RichDeco::default(),
            link_id: None,
            source: NodeId(9),
        }];
        let lay = measure_rich_text(
            &runs,
            Some(1000.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &FontStack::single(&font, 0),
        );
        assert_eq!(lay.run_rects.len(), 1, "单个 image run → 1 rect");
        assert_eq!(lay.images.len(), 1, "前置：应有 1 个 image placement");
        let r = &lay.run_rects[0];
        assert_eq!(r.source, NodeId(9));
        assert_eq!(lay.images[0].source, r.source);
        assert!(lay.lines[0].height >= r.h && r.y >= 0.0);
        assert!(
            (r.w - 20.0).abs() < 0.01,
            "image rect w 应=20（got {}）",
            r.w
        );
        assert!(
            (r.h - 48.0).abs() < 0.01,
            "image rect h 应=48（got {}）",
            r.h
        );
        assert!(
            (r.x - lay.images[0].x).abs() < 0.01,
            "image rect x 应=placement.x"
        );
        assert!(
            (r.y - lay.images[0].y).abs() < 0.01,
            "image rect y 应=placement.y（baseline 对齐烤进）"
        );
    }

    #[test]
    fn rich_run_rects_multi_run_keep_per_source_granularity() {
        let font = test_font();
        let runs = vec![
            RichRun::text("left", [0.0, 0.0, 0.0, 1.0], 0, 24, NodeId(2)),
            RichRun::text("right", [0.0, 0.0, 0.0, 1.0], 0, 24, NodeId(7)),
        ];
        let lay = measure_rich_text(
            &runs,
            Some(1000.0),
            1.2,
            0.0,
            TextAlign::Left,
            WrapControl::default(),
            &FontStack::single(&font, 0),
        );
        assert_eq!(lay.lines.len(), 1, "前置：宽约束单行");
        assert_eq!(
            lay.run_rects.len(),
            2,
            "两个 input run → 2 rect（即便渲染合并）"
        );
        let mut rects = lay.run_rects.clone();
        rects.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
        assert_eq!(rects[0].source, NodeId(2), "左 rect source=left run");
        assert_eq!(rects[1].source, NodeId(7), "右 rect source=right run");
        assert!(
            (rects[0].x + rects[0].w - rects[1].x).abs() < 0.5,
            "相邻 run rect 应 x 衔接：left.x+w={} right.x={}",
            rects[0].x + rects[0].w,
            rects[1].x
        );
    }

    #[test]
    fn no_fallback_missing_glyph_becomes_notdef() {
        let primary = test_font();
        let stack = FontStack::single(&primary, 0);
        let lay = measure_text(
            "中",
            16.0,
            0.0,
            0.0,
            TextAlign::Left,
            wc_normal(),
            None,
            &stack,
            [1.0; 4],
            crate::text::rich::RichWeight::Normal,
        );
        let g = &lay.lines[0].runs[0].glyphs[0];
        assert_eq!(g.font_id, 0, "无回退→font_id 仍主字体");
        assert_eq!(g.glyph_id, 0, "无回退→.notdef（gid0）");
    }
}
