use crate::css;
use html5gum::{DefaultEmitter, StartTag, Token, Tokenizer};
use yio_core::{Element, PAGE_FORMAT, Page, Tag};

struct OpenTag {
    name: String,
    element: Option<usize>,
    content_start: usize,
}

struct Reader {
    page: Page,
    stack: Vec<OpenTag>,
    head_end: Option<usize>,
    seen_body: bool,
}

pub fn compile(source: &str) -> Result<Page, String> {
    let mut reader = Reader {
        page: Page {
            format: PAGE_FORMAT,
            elements: Vec::new(),
            rules: Vec::new(),
        },
        stack: Vec::new(),
        head_end: None,
        seen_body: false,
    };
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    emitter.naively_switch_states(true);
    for token in Tokenizer::new_with_emitter(source, emitter) {
        let (offset, result) = match token.expect("an in-memory string is infallible") {
            Token::StartTag(t) => (t.span.start, reader.start(t)),
            Token::EndTag(t) => {
                let name = String::from_utf8_lossy(&t.name);
                if name == "style"
                    && let Some(open) = reader.stack.last().filter(|t| t.name == "style")
                {
                    let start = open.content_start;
                    let css = &source[start..t.span.start];
                    let rules = css::stylesheet(css).map_err(|error| {
                        let (line, column) = location(source, start);
                        let row = error.location.line as usize;
                        let col =
                            error.location.column as usize + if row == 0 { column - 1 } else { 0 };
                        format!("{}:{col}: {}", line + row, error.kind)
                    })?;
                    reader.page.rules.extend(rules);
                }
                (t.span.start, reader.end(&name))
            }
            Token::String(t) => (
                t.span.start,
                reader.text(&String::from_utf8_lossy(&t.value)),
            ),
            Token::Error(t) => (t.span.start, Err(t.value.as_str().to_string())),
            Token::Doctype(_) | Token::Comment(_) => continue,
        };
        result.map_err(|error| {
            let (line, column) = location(source, offset);
            format!("{line}:{column}: {error}")
        })?;
    }
    if let Some(open) = reader.stack.last() {
        return Err(format!("missing </{}>", open.name));
    }
    reader
        .head_end
        .ok_or("expected an HTML document with a head and body")?;
    reader.page.prepare()?;
    Ok(reader.page)
}

fn location(source: &str, offset: usize) -> (usize, usize) {
    let prefix = &source[..source.floor_char_boundary(offset.min(source.len()))];
    let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
    let column = prefix
        .rsplit('\n')
        .next()
        .unwrap_or("")
        .encode_utf16()
        .count()
        + 1;
    (line, column)
}

pub fn preview_document(source: &str, head: &str) -> String {
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    emitter.naively_switch_states(true);
    let mut html_start = 0;
    for token in Tokenizer::new_with_emitter(source, emitter).flatten() {
        if let Token::StartTag(tag) = token {
            match tag.name.as_slice() {
                b"html" => html_start = tag.span.end,
                b"head" => {
                    let mut document = source.to_owned();
                    document.insert_str(tag.span.end, head);
                    return document;
                }
                b"body" => break,
                _ => {}
            }
        }
    }
    let mut document = source.to_owned();
    document.insert_str(html_start, &format!("<head>{head}</head>"));
    document
}

impl Reader {
    fn start(&mut self, tag: StartTag<usize>) -> Result<(), String> {
        let name = String::from_utf8_lossy(&tag.name).into_owned();
        let parent = self.stack.last();
        let parent_name = parent.map(|p| p.name.as_str());
        let allowed: &[&str] = match name.as_str() {
            "html" if parent.is_none() && self.head_end.is_none() => &["lang"],
            "head" if parent_name == Some("html") && self.head_end.is_none() => {
                self.head_end = Some(tag.span.end);
                &[]
            }
            "meta" if parent_name == Some("head") => &["charset"],
            "style" | "title" if parent_name == Some("head") => &[],
            "body" if parent_name == Some("html") && self.head_end.is_some() && !self.seen_body => {
                self.seen_body = true;
                &[]
            }
            _ if Tag::parse(&name).is_some() && matches!(parent_name, Some("body" | "div")) => {
                &["id", "class", "style"]
            }
            _ => {
                return Err(format!(
                    "unsupported <{name}> inside {}",
                    parent_name.unwrap_or("document")
                ));
            }
        };
        for key in tag.attributes.keys() {
            let key = String::from_utf8_lossy(key);
            if !allowed.contains(&key.as_ref()) {
                return Err(format!("unsupported attribute '{key}' on <{name}>"));
            }
        }
        let attr = |key: &[u8]| {
            tag.attributes
                .get(key)
                .map(|v| String::from_utf8_lossy(&v.value).into_owned())
                .unwrap_or_default()
        };
        if name == "meta" {
            if !attr(b"charset").eq_ignore_ascii_case("utf-8") {
                return Err("use <meta charset=\"utf-8\">".into());
            }
            return Ok(());
        }
        if tag.self_closing {
            return Err(format!("use an explicit </{name}> end tag"));
        }
        let mut index = None;
        if let Some(tag) = Tag::parse(&name) {
            let parent_index = parent.and_then(|p| p.element);
            if parent_index.is_none() && !self.page.elements.is_empty() {
                return Err("put all elements inside one root div".into());
            }
            let id = attr(b"id");
            if id.split_ascii_whitespace().count() > 1 || id.trim() != id {
                return Err("an id cannot contain whitespace".into());
            }
            index = Some(self.page.elements.len());
            self.page.elements.push(Element {
                parent: parent_index,
                tag,
                id,
                classes: attr(b"class")
                    .split_ascii_whitespace()
                    .map(str::to_owned)
                    .collect(),
                text: String::new(),
                inline: css::inline(&attr(b"style"))?,
            });
        }
        self.stack.push(OpenTag {
            name,
            element: index,
            content_start: tag.span.end,
        });
        Ok(())
    }

    fn end(&mut self, name: &str) -> Result<(), String> {
        let open = self
            .stack
            .pop()
            .ok_or_else(|| format!("unexpected </{name}>"))?;
        if open.name != name {
            return Err(format!("expected </{}>, found </{name}>", open.name));
        }
        if let Some(index) = open.element {
            let text = &mut self.page.elements[index].text;
            *text = text.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
        }
        Ok(())
    }

    fn text(&mut self, text: &str) -> Result<(), String> {
        match self.stack.last() {
            Some(t) if matches!(t.name.as_str(), "title" | "style") => (),
            Some(t) if matches!(t.name.as_str(), "button" | "span") => {
                self.page.elements[t.element.expect("text element")]
                    .text
                    .push_str(text);
            }
            _ if text.trim().is_empty() => (),
            _ => return Err("place visible text inside a span or button".into()),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::compile;
    use yio_core::Document;

    #[test]
    fn box_sizing_keeps_the_stage_fitted_and_sizes_each_card() {
        let html = r#"<html><head><style>.card { width:80px; padding:10px }</style></head><body>
            <div style="box-sizing:content-box;padding:6px">
                <div class="card" style="box-sizing:border-box"></div><div class="card"></div>
            </div></body></html>"#;
        let doc = Document::new(compile(html).unwrap()).unwrap();
        let boxes = doc.layout([200.0, 160.0], &[[0.0; 2]; 3]).unwrap();
        assert_eq!((boxes[0].width, boxes[0].height), (200.0, 160.0));
        assert_eq!(boxes[1].width, 80.0);
        assert_eq!(boxes[2].width, 100.0);
    }

    #[test]
    fn cascade_and_class_changes_use_the_same_rules_after_loading_a_package() {
        let html = r##"<html><head><style>
            #item { color: #abc; }
            .item.selected { background-color: #fed; }
            .item { background-color: #123; color: #fff; }
            .item { background-color: #321; }
        </style></head><body><div style="display:flex; padding:8px">
            <button class="item" id="item">Fish &amp; chips</button>
        </div></body></html>"##;
        let page = compile(html).unwrap();
        let bytes = serde_json::to_vec(&page).unwrap();
        let mut scene = Document::new(serde_json::from_slice(&bytes).unwrap()).unwrap();
        let (item, style) = scene.elements().nth(1).unwrap();
        assert_eq!(item.text, "Fish & chips");
        assert_eq!(style.color, [170, 187, 204, 255]);
        assert_eq!(style.background, [51, 34, 17, 255]);
        assert!(scene.set_class("item", "selected", true).unwrap());
        assert_eq!(
            scene.elements().nth(1).unwrap().1.background,
            [255, 238, 221, 255]
        );
        assert!(scene.set_class("item", "selected", false).unwrap());
        let rects = scene
            .layout([240.0, 80.0], &[[0.0; 2], [90.0, 16.0]])
            .unwrap();
        assert_eq!((rects[1].x, rects[1].y, rects[1].width), (8.0, 8.0, 90.0));
    }

    #[test]
    fn unsupported_styles_report_the_authored_line() {
        let html = "<html><head><style>\r\n/* 注释 */\r\n.x {\r\n  gap: -4px;\r\n}\r\n</style></head></html>";
        let error = compile(html).err().unwrap();
        assert!(
            error.starts_with("4:") && error.contains("nonnegative px"),
            "{error}"
        );
    }

    #[test]
    fn duplicate_ids_and_unsupported_markup_fail_the_fence() {
        for (fragment, message) in [
            (
                r#"<span id="x">a</span><button id="x">b</button>"#,
                "duplicate id",
            ),
            ("<script>void 0</script>", "unsupported <script>"),
            ("<span><button></button></span>", "unsupported <button>"),
        ] {
            let html = format!(
                r#"<html><head></head><body><div style="display:flex">{fragment}</div></body></html>"#
            );
            assert!(compile(&html).err().unwrap().contains(message));
        }
    }
}
