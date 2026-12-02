use std::borrow::Cow;
use std::ops::Range;

pub struct DeclarationRef<'a> {
    pub raw: &'a str,
    pub name: &'a str,
    /// 没有冒号时为 None，有冒号但缺值时为 Some("")。
    pub value: Option<&'a str>,
    /// 属性起点在声明列表中的 UTF-8 字节偏移。
    pub offset: usize,
}

enum Mark {
    Delimiter(usize, u8),
    Comment(Range<usize>),
}

fn marks(css: &str) -> impl Iterator<Item = Mark> + '_ {
    let bytes = css.as_bytes();
    let mut pos = 0;
    let mut quote = None;
    std::iter::from_fn(move || {
        while let Some(&byte) = bytes.get(pos) {
            let start = pos;
            pos += 1;
            if byte == b'\\' {
                if bytes.get(pos..pos + 2) == Some(b"\r\n") {
                    pos += 2;
                } else if pos < bytes.len() {
                    pos += 1;
                }
            } else if let Some(open) = quote {
                if byte == open || matches!(byte, b'\r' | b'\n' | 0x0c) {
                    quote = None;
                }
            } else {
                match byte {
                    b'\'' | b'"' => quote = Some(byte),
                    b'/' if bytes.get(pos) == Some(&b'*') => {
                        pos += 1;
                        pos = css[pos..]
                            .find("*/")
                            .map_or(bytes.len(), |end| pos + end + 2);
                        return Some(Mark::Comment(start..pos));
                    }
                    b'(' | b'[' | b'{' | b')' | b']' | b'}' | b':' | b';' | b'!' => {
                        return Some(Mark::Delimiter(start, byte));
                    }
                    _ => {}
                }
            }
        }
        None
    })
}

pub fn comment_ranges(css: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    marks(css).filter_map(|mark| match mark {
        Mark::Comment(range) => Some(range),
        _ => None,
    })
}

/// 只替换真正的注释。等长空白保留原始字节偏移和换行，便于定位诊断。
pub fn without_comments(css: &str) -> Cow<'_, str> {
    if !css.contains("/*") {
        return Cow::Borrowed(css);
    }
    let mut masked = None;
    for range in comment_ranges(css) {
        let bytes = masked.get_or_insert_with(|| css.as_bytes().to_vec());
        for byte in &mut bytes[range] {
            if !matches!(*byte, b'\r' | b'\n') {
                *byte = b' ';
            }
        }
    }
    match masked {
        Some(bytes) => Cow::Owned(
            String::from_utf8(bytes).expect("CSS comments replaced with ASCII whitespace"),
        ),
        None => Cow::Borrowed(css),
    }
}

fn top_level(css: &str) -> impl Iterator<Item = (usize, u8)> + '_ {
    let mut closing = Vec::new();
    marks(css).filter_map(move |mark| {
        let Mark::Delimiter(at, byte) = mark else {
            return None;
        };
        let outside = closing.is_empty();
        match byte {
            b'(' => closing.push(b')'),
            b'[' => closing.push(b']'),
            b'{' => closing.push(b'}'),
            _ if closing.last() == Some(&byte) => {
                closing.pop();
            }
            _ => {}
        }
        outside.then_some((at, byte))
    })
}

/// 在选择器前导或块内容中找第一处未被字符串、转义或内层块包住的分隔符。
pub fn delimiter_offset(css: &str, delimiter: u8) -> Option<usize> {
    top_level(css).find_map(|(at, byte)| (byte == delimiter).then_some(at))
}

pub fn has_important(value: &str) -> bool {
    top_level(value).any(|(offset, byte)| {
        byte == b'!' && value[offset + 1..].trim().eq_ignore_ascii_case("important")
    })
}

pub fn block_end(css: &str) -> Option<usize> {
    delimiter_offset(css, b'}').or_else(|| {
        // 函数缺少右括号时仍把声明交给值校验器，以便报出出错的属性。
        let mut braces = 0;
        for mark in marks(css) {
            match mark {
                Mark::Delimiter(_, b'{') => braces += 1,
                Mark::Delimiter(at, b'}') if braces == 0 => return Some(at),
                Mark::Delimiter(_, b'}') => braces -= 1,
                _ => {}
            }
        }
        None
    })
}

pub struct DeclarationList<'a>(Cow<'a, str>);

impl<'a> DeclarationList<'a> {
    pub fn new(css: &'a str) -> Self {
        Self(without_comments(css))
    }

    pub fn iter(&self) -> impl Iterator<Item = DeclarationRef<'_>> {
        let css: &str = &self.0;
        let mut delimiters = top_level(css).chain(std::iter::once((css.len(), b';')));
        let mut start = 0;
        std::iter::from_fn(move || {
            let mut colon = None;
            for (end, byte) in delimiters.by_ref() {
                match byte {
                    b':' if colon.is_none() => colon = Some(end),
                    b';' => {
                        let part = &css[start..end];
                        let raw = part.trim();
                        let offset = start + (part.len() - part.trim_start().len());
                        let field = start;
                        start = end + 1;
                        if !raw.is_empty() {
                            let (name, value) = match colon {
                                Some(at) => (css[field..at].trim(), Some(css[at + 1..end].trim())),
                                None => (raw, None),
                            };
                            return Some(DeclarationRef {
                                raw,
                                name,
                                value,
                                offset,
                            });
                        }
                        colon = None;
                    }
                    _ => {}
                }
            }
            None
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_preserve_offsets_and_quoted_text() {
        let plain = "opacity:0.5; width:40px";
        let quoted = r#"background-image:url("icons/a/*;*/b.png")"#;
        assert!(matches!(without_comments(plain), Cow::Borrowed(_)));
        assert!(matches!(without_comments(quoted), Cow::Borrowed(_)));
        let css = "opacity:0.5; /* 注;\n */ width /* : */ : 40px";
        let list = DeclarationList::new(css);
        let decl = list.iter().nth(1).unwrap();
        assert_eq!(decl.name, "width");
        assert_eq!(decl.value, Some("40px"));
        assert_eq!(decl.offset, css.find("width").unwrap());
        assert_eq!(list.0.lines().count(), css.lines().count());
    }

    #[test]
    fn declaration_boundaries_preserve_nested_and_escaped_text() {
        let input = r#" ;; --字符: fn([x;y], {z:'a\';b'}, "q\";r"); broken; path: a\;b; empty: ;"#;
        let list = DeclarationList::new(input);
        let fields: Vec<_> = list.iter().collect();
        assert_eq!(fields.len(), 4);
        assert_eq!(fields[0].name, "--字符");
        assert_eq!(fields[0].value, Some(r#"fn([x;y], {z:'a\';b'}, "q\";r")"#));
        assert_eq!(fields[1].value, None);
        assert_eq!(fields[2].value, Some(r"a\;b"));
        assert_eq!(fields[3].value, Some(""));
        for field in fields {
            assert!(input[field.offset..].starts_with(field.raw));
        }
    }
}
