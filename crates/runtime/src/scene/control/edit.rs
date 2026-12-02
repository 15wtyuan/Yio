use super::text_buffer::*;
use crate::event::{Signal, UiEvent};
use crate::scene::node::{ControlState, EditState, NodeId, NodeKind, Scene};
use crate::scene::text_cursor::{cursor_pixel_x, hit_byte_offset, line_byte_ranges};
use crate::text::layout::TextLayout;

const CURSOR_BLINK_PERIOD: f32 = 0.7;

pub fn advance_cursor_blink(scene: &mut Scene, dt: f32) {
    for (&node, state) in &mut scene.controls.0 {
        let Some((_, edit)) = state.editor_mut() else {
            continue;
        };
        if Some(node) != scene.focused_node {
            edit.cursor_visible = false;
            continue;
        }
        let next = (edit.cursor_timer + dt.max(0.0)) % (CURSOR_BLINK_PERIOD * 2.0);
        if next >= CURSOR_BLINK_PERIOD {
            edit.cursor_visible = !edit.cursor_visible;
        }
        edit.cursor_timer = next % CURSOR_BLINK_PERIOD;
    }
}

fn display_caret(edit: &EditState, display: &str, range: Option<(usize, usize)>) -> usize {
    match (&edit.composition, range) {
        (Some(preedit), Some((start, end))) => {
            start + value_to_display_byte(&preedit.text, &display[start..end], preedit.caret)
        }
        _ => value_to_display_byte(&edit.value, display, edit.cursor),
    }
}

pub(crate) fn single_line_inset(node: &crate::scene::Node, layout: &TextLayout) -> f32 {
    if node.kind != crate::scene::node::NodeKind::TextField {
        return 0.0;
    }
    let css = &node.style.taffy_style;
    let edges: f32 = [
        css.border.top,
        css.border.bottom,
        css.padding.top,
        css.padding.bottom,
    ]
    .into_iter()
    .map(crate::render::resolve_lp)
    .sum();
    ((node.layout_rect.h - edges - layout.text_height) * 0.5).max(0.0)
}

pub(crate) fn caret_rect(
    edit: &EditState,
    layout: &TextLayout,
    display: &str,
    range: Option<(usize, usize)>,
    node: &crate::scene::Node,
) -> Option<crate::scene::Rect> {
    use crate::render::resolve_lp;
    let ranges = line_byte_ranges(layout, display);
    let (x, index) = cursor_pixel_x(layout, &ranges, display_caret(edit, display, range));
    let line = layout.lines.get(index)?;
    let style = &node.style;
    let css = &style.taffy_style;
    let left = resolve_lp(css.border.left) + resolve_lp(css.padding.left);
    Some(crate::scene::Rect {
        x: left + x - edit.view_x,
        y: resolve_lp(css.border.top)
            + resolve_lp(css.padding.top)
            + single_line_inset(node, layout)
            + line.y
            - edit.view_y,
        w: 1.0,
        h: line.height,
    })
}

fn scroll_to_caret(edit: &EditState, layout: &TextLayout, mask: Option<char>, width: f32) -> f32 {
    let (display, preedit) = display_value_masked(edit, mask);
    let ranges = line_byte_ranges(layout, &display);
    let (end_x, _) = cursor_pixel_x(layout, &ranges, display.len());
    let content = layout
        .lines
        .first()
        .map_or(end_x, |line| line.width.max(end_x));
    if content <= width || width <= 0.0 {
        return 0.0;
    }
    let pos = display_caret(edit, &display, preedit);
    let (x, _) = cursor_pixel_x(layout, &ranges, pos);
    let margin = 4.0_f32.min(width * 0.25);
    edit.view_x
        .clamp(x - width + margin, x - margin)
        .clamp(0.0, content - width)
}

pub fn sync_edit_view(scene: &mut Scene) {
    use crate::render::resolve_lp;
    for (&id, state) in &mut scene.controls.0 {
        let Some((kind, edit)) = state.editor_mut() else {
            continue;
        };
        let Some(node) = scene.nodes.get(id.to_key()) else {
            continue;
        };
        let Some(layout) = scene.text_layouts.get(id.index()).and_then(Option::as_ref) else {
            continue;
        };
        let css = &node.style.taffy_style;
        let mask = node.style.text_security.map(mask_char);
        if kind == NodeKind::TextArea {
            let height = (node.layout_rect.h
                - resolve_lp(css.border.top)
                - resolve_lp(css.border.bottom)
                - resolve_lp(css.padding.top)
                - resolve_lp(css.padding.bottom))
            .max(0.0);
            let max_scroll = (layout.text_height - height).max(0.0);
            if scene.focused_node == Some(id) && max_scroll > 0.0 {
                let (display, preedit) = display_value_masked(edit, mask);
                let ranges = line_byte_ranges(layout, &display);
                let (_, line) =
                    cursor_pixel_x(layout, &ranges, display_caret(edit, &display, preedit));
                if let Some(line) = layout.lines.get(line) {
                    edit.view_y = edit
                        .view_y
                        .clamp(line.y - (height - line.height).max(0.0), line.y);
                }
            }
            edit.view_y = edit.view_y.clamp(0.0, max_scroll);
        } else {
            let width = node.layout_rect.w
                - resolve_lp(css.border.left)
                - resolve_lp(css.border.right)
                - resolve_lp(css.padding.left)
                - resolve_lp(css.padding.right);
            edit.view_x = scroll_to_caret(edit, layout, mask, width);
        }
    }
}

pub struct TextNavCtx<'a> {
    pub layout: &'a TextLayout,
    pub display: String,
    ranges: Vec<(usize, usize)>,
}

impl<'a> TextNavCtx<'a> {
    pub(crate) fn new(
        layout: &'a TextLayout,
        edit: &EditState,
        mask: Option<char>,
    ) -> Option<Self> {
        if layout.lines.is_empty() {
            return None;
        }
        let (display, _) = display_value_masked(edit, mask);
        let ranges = line_byte_ranges(layout, &display);
        Some(Self {
            layout,
            display,
            ranges,
        })
    }

    fn caret_position(&self, edit: &EditState) -> (f32, usize) {
        let pos = value_to_display_byte(&edit.value, &self.display, edit.cursor);
        cursor_pixel_x(self.layout, &self.ranges, pos)
    }
}

pub fn text_nav_context(scene: &Scene, id: NodeId) -> Option<TextNavCtx<'_>> {
    let ControlState::TextArea(edit) = scene.controls.get(id)? else {
        return None;
    };
    let layout = scene.text_layouts.get(id.index())?.as_ref()?;
    let mask = scene.get(id)?.style.text_security.map(mask_char);
    TextNavCtx::new(layout, edit, mask)
}

pub fn move_vertical(edit: &mut EditState, ctx: &TextNavCtx<'_>, down: bool, extend: bool) {
    let (x, current) = ctx.caret_position(edit);
    let goal_x = if edit.ideal_cursor_valid {
        edit.ideal_cursor_x
    } else {
        x
    };
    let target = if down {
        (current + 1).min(ctx.layout.lines.len() - 1)
    } else {
        current.saturating_sub(1)
    };
    if target != current {
        let line = &ctx.layout.lines[target];
        let display_pos =
            hit_byte_offset(ctx.layout, &ctx.ranges, goal_x, line.y + line.height * 0.5);
        edit.place_caret(
            display_to_value_byte(&ctx.display, &edit.value, display_pos),
            extend,
        );
    } else {
        edit.reset_caret();
    }
    // Keep the original horizontal position across shorter intervening lines.
    edit.ideal_cursor_x = goal_x;
    edit.ideal_cursor_valid = true;
}

pub fn line_home_end(edit: &mut EditState, ctx: &TextNavCtx<'_>, home: bool, extend: bool) {
    let (_, current) = ctx.caret_position(edit);
    let (start, end) = ctx.ranges[current];
    let line = &ctx.display[start..end];
    let display_pos = if home {
        start
    } else {
        end - usize::from(line.ends_with('\n'))
    };
    edit.place_caret(
        display_to_value_byte(&ctx.display, &edit.value, display_pos),
        extend,
    );
}

pub fn bounded_number(raw: f32, min: f32, max: f32, step: f32) -> Option<f32> {
    if !raw.is_finite() {
        return None;
    }
    let (lo, hi) = (min.min(max), min.max(max));
    let value = raw.clamp(lo, hi);
    if step <= 0.0 || !step.is_finite() {
        return Some(value);
    }
    // The SDK stores f32, but authors enter decimal steps. Work in whole decimal units.
    fn decimal(value: f32) -> (f64, usize) {
        let text = value.to_string();
        let places = text
            .split_once('.')
            .map_or(0, |(_, fraction)| fraction.len());
        (text.parse().expect("finite decimal"), places)
    }
    let origin = if lo.is_finite() && lo != f32::MIN {
        lo
    } else {
        0.0
    };
    let (origin, origin_places) = decimal(origin);
    let (step, step_places) = decimal(step);
    let (value, value_places) = decimal(value);
    let scale = 10_f64.powi(origin_places.max(step_places).max(value_places) as i32);
    let origin = (origin * scale).round();
    let step = (step * scale).round();
    let value = (value * scale).round();
    let remainder = (value % step - origin % step).rem_euclid(step);
    let delta = if remainder > step / 2.0 || (remainder == step / 2.0 && value >= origin) {
        step - remainder
    } else {
        -remainder
    };
    let snapped = (((value + delta) / scale) as f32).clamp(lo, hi);
    Some(if snapped == 0.0 { 0.0 } else { snapped })
}

pub fn set_number_value(state: &mut ControlState, raw: f32) -> Option<bool> {
    let ControlState::NumberField {
        edit,
        min,
        max,
        step,
    } = state
    else {
        return None;
    };
    let value = bounded_number(raw, *min, *max, *step)?;
    let new_text = value.to_string();
    if new_text == edit.value {
        return Some(false);
    }
    edit.value = new_text;
    edit.composition = None;
    edit.place_caret(edit.value.len(), false);
    Some(true)
}

pub fn emit_edit_changed(out: &mut Vec<UiEvent>, node: NodeId, kind: NodeKind, edit: &EditState) {
    out.push(edit_changed(node, kind, edit));
}

fn edit_changed(node: NodeId, kind: NodeKind, edit: &EditState) -> UiEvent {
    let value = if kind == NodeKind::NumberField {
        // An empty buffer or a partial exponent is valid while the user is editing.
        edit.value.parse().unwrap_or(f32::NAN)
    } else {
        0.0
    };
    UiEvent::new(node, Signal::ValueChanged(value))
}

pub(crate) fn replace_editor_selection(
    node: NodeId,
    edit: &mut EditState,
    kind: NodeKind,
    text: &str,
) -> Option<UiEvent> {
    edit.composition = None;
    let changed = if text.is_empty() {
        delete_selection(edit)
    } else {
        insert_text(edit, kind, text)
    };
    changed.then(|| {
        let mut event = edit_changed(node, kind, edit);
        if kind != NodeKind::NumberField {
            event.text_value = Some(edit.value.as_str().into());
        }
        event
    })
}

pub fn line_break(e: &mut EditState, kind: NodeKind, out: &mut Vec<UiEvent>, node: NodeId) {
    match kind {
        NodeKind::TextArea => {
            if insert_text(e, kind, "\n") {
                emit_edit_changed(out, node, kind, e);
            }
        }
        _ => {
            out.push(UiEvent::submitted(node, e.value.as_str()));
        }
    }
}
