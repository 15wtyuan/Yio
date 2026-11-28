use crate::scene::node::{Composition, EditState, NodeKind};
use crate::style::resolved::TextSecurity;
use std::{borrow::Cow, ops::Range};

pub(super) fn selection(edit: &EditState) -> Range<usize> {
    let (start, end) = edit.selection_range();
    edit.value.floor_char_boundary(start)..edit.value.floor_char_boundary(end)
}

pub fn mask_char(security: TextSecurity) -> char {
    match security {
        TextSecurity::Disc => '•',
        TextSecurity::Circle => '○',
        TextSecurity::Square => '■',
    }
}

pub fn display_value(edit: &EditState) -> (String, Option<(usize, usize)>) {
    display_value_masked(edit, None)
}

pub fn display_value_masked(
    edit: &EditState,
    mask: Option<char>,
) -> (String, Option<(usize, usize)>) {
    fn append(out: &mut String, s: &str, mask: Option<char>) {
        if let Some(mask) = mask {
            out.extend(s.chars().map(|c| if c == '\n' { c } else { mask }));
        } else {
            out.push_str(s);
        }
    }

    let mut display = String::with_capacity(edit.value.len());
    let Some(preedit) = &edit.composition else {
        append(&mut display, &edit.value, mask);
        return (display, None);
    };
    let range = &preedit.replace;
    append(&mut display, &edit.value[..range.start], mask);
    let start = display.len();
    append(&mut display, &preedit.text, mask);
    let end = display.len();
    append(&mut display, &edit.value[range.end..], mask);
    (display, Some((start, end)))
}

pub fn value_to_display_byte(value: &str, display: &str, offset: usize) -> usize {
    let before = &value[..value.floor_char_boundary(offset)];
    display
        .char_indices()
        .nth(before.chars().count())
        .map_or(display.len(), |(byte, _)| byte)
}

pub fn display_to_value_byte(display: &str, value: &str, offset: usize) -> usize {
    value_to_display_byte(display, value, offset)
}

pub fn is_number_input_char(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '-' | '.' | 'e' | 'E')
}

pub fn filter_number_field_text(text: &str) -> String {
    sanitize(NodeKind::NumberField, text).into_owned()
}

pub(super) fn sanitize(kind: NodeKind, text: &str) -> Cow<'_, str> {
    if kind == NodeKind::TextArea && text.contains('\r') {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        return Cow::Owned(sanitize(kind, &normalized).into_owned());
    }
    let allowed = |c: char| match kind {
        NodeKind::NumberField => is_number_input_char(c),
        NodeKind::TextArea if c == '\n' => true,
        _ => c == '\t' || (c >= ' ' && c != '\u{7f}'),
    };
    match text.chars().all(allowed) {
        true => Cow::Borrowed(text),
        false => Cow::Owned(text.chars().filter(|c| allowed(*c)).collect()),
    }
}

impl EditState {
    pub(super) fn reset_caret(&mut self) {
        self.ideal_cursor_valid = false;
        self.cursor_visible = true;
        self.cursor_timer = 0.0;
    }

    pub(super) fn place_caret(&mut self, pos: usize, extend: bool) {
        self.cursor = self.value.floor_char_boundary(pos);
        if !extend {
            self.anchor = self.cursor;
        }
        self.reset_caret();
    }

    fn replace(&mut self, range: Range<usize>, text: &str) -> bool {
        if self.readonly || (range.is_empty() && text.is_empty()) {
            return false;
        }
        let mut text = text;
        if let Some(limit) = self.max_length.filter(|_| !text.is_empty()) {
            let retained = self.value[..range.start].encode_utf16().count()
                + self.value[range.end..].encode_utf16().count();
            let mut remaining = limit.saturating_sub(retained);
            for (offset, ch) in text.char_indices() {
                if ch.len_utf16() > remaining {
                    text = &text[..offset];
                    break;
                }
                remaining -= ch.len_utf16();
            }
            if text.is_empty() {
                return false;
            }
        }
        let after = range.start + text.len();
        let changed = &self.value[range.clone()] != text;
        if changed {
            self.value.replace_range(range, text);
        }
        self.composition = None;
        self.place_caret(after, false);
        changed
    }

    fn insert(&mut self, kind: NodeKind, range: Range<usize>, text: &str) -> bool {
        let accepted = sanitize(kind, text);
        !accepted.is_empty() && self.replace(range, &accepted)
    }
}

pub fn insert_text(edit: &mut EditState, kind: NodeKind, text: &str) -> bool {
    edit.insert(kind, selection(edit), text)
}

pub fn delete_selection(edit: &mut EditState) -> bool {
    edit.replace(selection(edit), "")
}

#[derive(Copy, Clone)]
enum Unit {
    Character,
    Word,
}

fn neighbor(value: &str, cursor: usize, right: bool, unit: Unit) -> usize {
    fn scan(chars: impl Iterator<Item = (usize, char)>, unit: Unit, origin: usize) -> usize {
        let mut iter = chars.peekable();
        if matches!(unit, Unit::Character) {
            return iter.next().map_or(origin, |(pos, _)| pos);
        }
        let mut pos = origin;
        while let Some((next, _)) = iter.next_if(|(_, c)| !c.is_alphanumeric()) {
            pos = next;
        }
        while let Some((next, _)) = iter.next_if(|(_, c)| c.is_alphanumeric()) {
            pos = next;
        }
        pos
    }

    let pos = value.floor_char_boundary(cursor);
    if right {
        scan(
            value[pos..]
                .char_indices()
                .map(|(i, c)| (pos + i + c.len_utf8(), c)),
            unit,
            pos,
        )
    } else {
        scan(value[..pos].char_indices().rev(), unit, pos)
    }
}

fn move_by(edit: &mut EditState, right: bool, extend: bool, unit: Unit) {
    let selected = selection(edit);
    let pos = if !extend && !selected.is_empty() {
        if right {
            selected.end
        } else {
            selected.start
        }
    } else {
        neighbor(&edit.value, edit.cursor, right, unit)
    };
    edit.place_caret(pos, extend);
}

fn delete_by(edit: &mut EditState, backspace: bool, unit: Unit) -> bool {
    let mut range = selection(edit);
    if range.is_empty() {
        let adjacent = neighbor(&edit.value, range.start, !backspace, unit);
        range = range.start.min(adjacent)..range.end.max(adjacent);
    }
    edit.replace(range, "")
}

pub fn move_cursor(edit: &mut EditState, _kind: NodeKind, right: bool, select: bool) {
    move_by(edit, right, select, Unit::Character)
}

pub fn move_word(edit: &mut EditState, right: bool, select: bool) {
    move_by(edit, right, select, Unit::Word)
}

pub fn delete_char(edit: &mut EditState, _kind: NodeKind, backspace: bool) -> bool {
    delete_by(edit, backspace, Unit::Character)
}

pub fn delete_word(edit: &mut EditState, backspace: bool) -> bool {
    delete_by(edit, backspace, Unit::Word)
}

pub fn sanitize_value(edit: &mut EditState, kind: NodeKind) {
    if let Cow::Owned(value) = sanitize(kind, &edit.value) {
        edit.value = value;
        edit.composition = None;
    }
    edit.cursor = edit.value.floor_char_boundary(edit.cursor);
    edit.anchor = edit.value.floor_char_boundary(edit.anchor);
}

pub fn set_composition(edit: &mut EditState, text: &str, pos: usize) {
    if text.is_empty() || edit.readonly {
        edit.composition = None;
        return;
    }
    let pos = edit.value.floor_char_boundary(pos);
    let replace = if pos == edit.cursor {
        selection(edit)
    } else {
        pos..pos
    };
    edit.composition = Some(Composition {
        text: text.into(),
        caret: 0,
        replace,
    });
    edit.reset_caret();
}

pub fn commit_composition(edit: &mut EditState, kind: NodeKind) -> bool {
    edit.composition
        .take()
        .is_some_and(|preedit| edit.insert(kind, preedit.replace, &preedit.text))
}
