use crate::diagnostic::{Diagnostic, DiagnosticCode, LineMap, SourceLocation};
use crate::ir::{IrAttribute, IrElement, IrNodeId, IrTree, Span};
use crate::schema::tag::{find_tag, is_shell_tag};
use html5gum::emitters::callback::{Callback, CallbackEmitter, CallbackEvent};
use html5gum::{Span as GumSpan, Tokenizer};

pub enum IrToken {
    StartTag {
        name: String,
        attributes: Vec<IrAttribute>,
        self_closing: bool,
        span: Span,
    },
    EndTag {
        name: String,
        span: Span,
    },
    String {
        text: String,
        span: Span,
    },
    Comment {
        text: String,
        span: Span,
    },
    Error {
        message: String,
        span: Span,
    },
}

struct PendingTag {
    name: String,
    attributes: Vec<IrAttribute>,
    start_span: Span,
}

#[derive(Default)]
struct IrCallback {
    source_offset: usize,
    pending_tag: Option<PendingTag>,
    current_attr: Option<(String, String, usize)>,
}

impl Callback<IrToken, usize> for IrCallback {
    fn handle_event(&mut self, event: CallbackEvent<'_>, raw: GumSpan<usize>) -> Option<IrToken> {
        let span = Span {
            start: self.source_offset + raw.start,
            end: self.source_offset + raw.end,
        };
        match event {
            CallbackEvent::OpenStartTag { name } => {
                self.pending_tag = Some(PendingTag {
                    name: String::from_utf8_lossy(name).into_owned(),
                    attributes: Vec::new(),
                    start_span: span,
                });
                None
            }
            CallbackEvent::AttributeName { name } => {
                if let Some((pname, pval, pstart)) = self.current_attr.take() {
                    if let Some(tag) = &mut self.pending_tag {
                        tag.attributes.push(IrAttribute {
                            name: pname,
                            value: pval,
                            span: Span {
                                start: pstart,
                                end: span.start,
                            },
                        });
                    }
                }
                self.current_attr = Some((
                    String::from_utf8_lossy(name).into_owned(),
                    String::new(),
                    span.start,
                ));
                None
            }
            CallbackEvent::AttributeValue { value } => {
                if let Some((_, val, _)) = &mut self.current_attr {
                    *val = String::from_utf8_lossy(value).into_owned();
                }
                None
            }
            CallbackEvent::CloseStartTag { self_closing } => {
                if let Some((name, value, name_start)) = self.current_attr.take() {
                    if let Some(tag) = &mut self.pending_tag {
                        tag.attributes.push(IrAttribute {
                            name,
                            value,
                            span: Span {
                                start: name_start,
                                end: span.end,
                            },
                        });
                    }
                }
                let mut tag = self.pending_tag.take()?;
                tag.name.make_ascii_lowercase();
                Some(IrToken::StartTag {
                    name: tag.name,
                    attributes: tag.attributes,
                    self_closing,
                    span: Span {
                        start: tag.start_span.start,
                        end: span.end,
                    },
                })
            }
            CallbackEvent::EndTag { name } => {
                let mut name = String::from_utf8_lossy(name).into_owned();
                name.make_ascii_lowercase();
                Some(IrToken::EndTag { name, span })
            }
            CallbackEvent::String { value } => Some(IrToken::String {
                text: String::from_utf8_lossy(value).into_owned(),
                span,
            }),
            CallbackEvent::Comment { value } => Some(IrToken::Comment {
                text: String::from_utf8_lossy(value).into_owned(),
                span,
            }),
            CallbackEvent::Doctype { .. } => None,
            CallbackEvent::Error(error) => Some(IrToken::Error {
                message: error.as_str().to_string(),
                span,
            }),
        }
    }
}

pub fn tokenize(html: &str) -> Vec<IrToken> {
    let input = html.strip_prefix('\u{feff}').unwrap_or(html);
    let mut emitter = CallbackEmitter::new(IrCallback {
        source_offset: html.len() - input.len(),
        ..IrCallback::default()
    });
    emitter.naively_switch_states(true);
    Tokenizer::new_with_emitter(input, emitter)
        .flatten()
        .collect()
}

/// 样式来源按文档顺序保留，以便外部 CSS 与内联样式按同一顺序参与层叠。
pub enum StyleSource {
    Embedded(Span),
    Linked(String, Span),
}

pub struct RawParse {
    pub tree: IrTree,
    pub diagnostics: Vec<Diagnostic>,
    pub stylesheets: Vec<StyleSource>,
}

struct TreeBuilder {
    tree: IrTree,
    stack: Vec<IrNodeId>,
    diagnostics: Vec<Diagnostic>,
    line_map: LineMap,
    file: String,
    in_body: bool,
    in_head: bool,
    style_start: Option<usize>,
    stylesheets: Vec<StyleSource>,
}

impl TreeBuilder {
    fn new(html: &str, file: String) -> Self {
        Self {
            tree: IrTree::default(),
            stack: Vec::new(),
            diagnostics: Vec::new(),
            line_map: LineMap::new(html),
            file,
            in_body: false,
            in_head: false,
            style_start: None,
            stylesheets: Vec::new(),
        }
    }

    fn loc(&self, offset: usize) -> SourceLocation {
        self.line_map.source_location(offset, self.file.clone())
    }

    fn current_parent(&self) -> Option<IrNodeId> {
        self.stack.last().copied()
    }

    fn process_token(&mut self, token: IrToken) {
        match token {
            IrToken::StartTag {
                name,
                attributes,
                self_closing,
                span,
            } => {
                self.handle_start_tag(name, attributes, self_closing, span);
            }
            IrToken::EndTag { name, span } => {
                self.handle_end_tag(name, span);
            }
            IrToken::String { text, span } => {
                if self.style_start.is_none() && !self.in_head && !text.is_empty() {
                    // 顶层缩进也会被分词为文本，不能让它变成额外的模板根。
                    let is_top_level_ws = self.current_parent().is_none() && text.trim().is_empty();
                    if !is_top_level_ws {
                        self.tree.push_text(text, span, self.current_parent());
                    }
                }
            }
            IrToken::Comment { text: _, span: _ } => {}
            IrToken::Error { message, span } => {
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticCode::TokenizerError,
                    format!("HTML tokenizer error: {}", message),
                    self.loc(span.start),
                ));
            }
        }
    }

    fn handle_start_tag(
        &mut self,
        name: String,
        attributes: Vec<IrAttribute>,
        self_closing: bool,
        span: Span,
    ) {
        if name == "style" {
            // HTML 会忽略 <style/> 的自闭合标记，后续内容仍是 CSS，直到遇到 </style>。
            self.style_start = Some(span.end);
            return;
        }
        if name == "link" {
            let rel = attributes
                .iter()
                .find(|a| a.name == "rel")
                .map(|a| a.value.to_ascii_lowercase());
            let is_stylesheet = rel
                .map(|r| r.split_whitespace().any(|t| t == "stylesheet"))
                .unwrap_or(false);
            if is_stylesheet {
                if let Some(href) = attributes.iter().find(|a| a.name == "href") {
                    let href = href.value.trim();
                    if !href.is_empty() {
                        self.stylesheets
                            .push(StyleSource::Linked(href.to_string(), span));
                    }
                }
            }
            return;
        }
        if matches!(name.as_str(), "html" | "body") {
            for attr in &attributes {
                if !matches!(attr.name.as_str(), "lang" | "xmlns") {
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticCode::FenceUnknownAttr,
                        format!(
                            "put '{}' on the root UI element; <{name}> is a document wrapper",
                            attr.name
                        ),
                        self.loc(attr.span.start),
                    ));
                }
            }
            if name == "body" {
                self.in_body = true;
                self.in_head = false;
            }
            return;
        }
        if name == "head" {
            self.in_head = true;
            return;
        }
        if is_shell_tag(&name) && !self.in_body {
            return;
        }

        let element = IrElement {
            tag: name.clone(),
            attributes,
            semantic: None,
        };
        let parent = self.current_parent();
        let id = self.tree.push_element(element, span, parent);

        let is_void = find_tag(&name).map(|s| s.void).unwrap_or(false);
        if !is_void {
            if self_closing {
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticCode::UnclosedTag,
                    format!("<{name}/> needs an explicit </{name}> in HTML"),
                    self.loc(span.start),
                ));
            } else {
                self.stack.push(id);
            }
        }
    }

    fn handle_end_tag(&mut self, name: String, span: Span) {
        if name == "style" {
            if let Some(start) = self.style_start.take() {
                self.stylesheets.push(StyleSource::Embedded(Span {
                    start,
                    end: span.start,
                }));
            }
            return;
        }
        if name == "body" {
            self.in_body = false;
            return;
        }
        if name == "html" || name == "head" {
            if name == "head" {
                self.in_head = false;
            }
            return;
        }
        if is_shell_tag(&name) && !self.in_body {
            return;
        }

        let pos = self.stack.iter().rev().position(|&id| {
            self.tree
                .element(id)
                .map(|e| e.tag == name)
                .unwrap_or(false)
        });

        match pos {
            Some(depth_from_top) => {
                let stack_len = self.stack.len();
                let match_idx = stack_len - 1 - depth_from_top;
                for &id in &self.stack[match_idx + 1..] {
                    let el = self.tree.element(id);
                    let tag_name = el.map(|e| e.tag.as_str()).unwrap_or("unknown");
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticCode::UnclosedTag,
                        format!(
                            "<{}> was not explicitly closed before </{}>",
                            tag_name, name
                        ),
                        self.loc(self.tree.nodes[id.0].span.start),
                    ));
                }
                self.stack.truncate(match_idx);
            }
            None => {
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticCode::UnclosedTag,
                    format!("stray </{}> with no matching open tag", name),
                    self.loc(span.start),
                ));
            }
        }
    }

    fn finish(mut self) -> RawParse {
        for &id in self.stack.iter().rev() {
            let el = self.tree.element(id);
            let tag_name = el.map(|e| e.tag.as_str()).unwrap_or("unknown");
            self.diagnostics.push(Diagnostic::error(
                DiagnosticCode::UnclosedTag,
                format!("<{}> was not closed before end of input", tag_name),
                self.loc(self.tree.nodes[id.0].span.start),
            ));
        }
        if let Some(start) = self.style_start {
            self.diagnostics.push(Diagnostic::error(
                DiagnosticCode::UnclosedTag,
                "unclosed <style> element",
                self.loc(start),
            ));
        }
        RawParse {
            tree: self.tree,
            diagnostics: self.diagnostics,
            stylesheets: self.stylesheets,
        }
    }
}

pub fn parse_html_to_ir(html: &str) -> (IrTree, Vec<Diagnostic>) {
    let raw = parse_html_to_ir_named(html, "<inline>".to_string());
    (raw.tree, raw.diagnostics)
}

pub fn parse_html_to_ir_named(html: &str, file: String) -> RawParse {
    let mut builder = TreeBuilder::new(html, file);
    for token in tokenize(html) {
        builder.process_token(token);
    }
    builder.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::IrNodeKind;

    #[test]
    fn simple_div_with_text() {
        let (tree, diags) = parse_html_to_ir(r#"<div>hello</div>"#);
        assert!(diags.is_empty(), "unexpected diagnostics: {:?}", diags);
        assert_eq!(tree.roots.len(), 1);
        let div = tree.roots[0];
        assert_eq!(tree.element(div).unwrap().tag, "div");
        assert_eq!(tree.nodes[div.0].children.len(), 1);
        match &tree.nodes[tree.nodes[div.0].children[0].0].kind {
            IrNodeKind::Text(t) => assert_eq!(t, "hello"),
            other => panic!("expected Text, got {:?}", other),
        }
    }

    #[test]
    fn nested_structure() {
        let (tree, diags) = parse_html_to_ir(r#"<div><span>x</span></div>"#);
        assert!(diags.is_empty());
        let div = tree.roots[0];
        let span_id = tree.nodes[div.0].children[0];
        assert_eq!(tree.element(span_id).unwrap().tag, "span");
    }

    #[test]
    fn void_element_no_close_tag() {
        let (tree, diags) = parse_html_to_ir(r#"<div><img src="a.png"></div>"#);
        assert!(diags.is_empty(), "img is void -- no closing tag needed");
        let div = tree.roots[0];
        assert_eq!(tree.nodes[div.0].children.len(), 1);
    }

    #[test]
    fn attributes_preserve_order() {
        let (tree, _) = parse_html_to_ir(r#"<div id="x" class="y" data-z="w"></div>"#);
        let el = tree.element(tree.roots[0]).unwrap();
        assert_eq!(el.attributes.len(), 3);
        assert_eq!(el.attributes[0].name, "id");
        assert_eq!(el.attributes[1].name, "class");
        assert_eq!(el.attributes[2].name, "data-z");
    }

    #[test]
    fn unclosed_tag_produces_diagnostic() {
        let (tree, diags) = parse_html_to_ir("<div><span>text</div>");
        assert!(
            !diags.is_empty(),
            "unclosed <span> should produce a diagnostic"
        );
        assert!(diags.iter().any(|d| d.code == DiagnosticCode::UnclosedTag));
        let _ = tree;
    }

    #[test]
    fn body_wrapper_extracted() {
        let (tree, diags) =
            parse_html_to_ir(r#"<html><head></head><body><div>hi</div></body></html>"#);
        assert!(diags.is_empty());
        assert_eq!(tree.roots.len(), 1);
        assert_eq!(tree.element(tree.roots[0]).unwrap().tag, "div");
    }

    #[test]
    fn rich_text_inline_mix() {
        let (tree, diags) =
            parse_html_to_ir(r#"<div>Hello <span style="font-weight:700">world</span>!</div>"#);
        assert!(diags.is_empty(), "unexpected diags: {diags:?}");
        let p = tree.roots[0];
        assert_eq!(tree.nodes[p.0].children.len(), 3);
    }

    #[test]
    fn self_closing_syntax_is_only_valid_on_void_ui_elements() {
        for tag in ["div", "button", "game-card"] {
            let html = format!("<div><{tag}/><span>next</span></div>");
            let (_, diagnostics) = parse_html_to_ir(&html);
            assert!(diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == DiagnosticCode::UnclosedTag
                    && diagnostic.message.contains(&format!("</{tag}>"))));
        }
        let (_, diagnostics) =
            parse_html_to_ir("<div><img src='image.png'/><br/><input type='text'/></div>");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_component_bom_preserves_stylesheet_bytes_and_diagnostic_positions() {
        let css = ".sample{width:37px}";
        let html = format!("\u{feff}<style>{css}</style>\n<div class='sample'>中</div>");
        let raw = parse_html_to_ir_named(&html, "components/card.html".into());
        let [StyleSource::Embedded(span)] = raw.stylesheets.as_slice() else {
            panic!("expected the component stylesheet")
        };
        assert_eq!(&html[span.start..span.end], css);
        let parsed = crate::pipeline::parse_template(&html, "components/card.html");
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        assert_eq!(parsed.dynamic_rules.len(), 1);
        let map = LineMap::new(&html);
        assert_eq!(map.locate(span.start), (1, 8));
    }

    #[test]
    fn style_text_is_captured_not_dropped() {
        let html = r#"<html><head><style>.foo { color: red }</style></head><body><div>hi</div></body></html>"#;
        let RawParse {
            tree,
            diagnostics: diags,
            stylesheets,
            ..
        } = parse_html_to_ir_named(html, "x.html".into());
        assert!(diags.is_empty(), "unexpected: {diags:?}");
        assert!(
            !tree
                .nodes
                .iter()
                .any(|n| matches!(&n.kind, crate::ir::IrNodeKind::Element(e) if e.tag == "style")),
            "<style> 不应进 IrTree"
        );
        let [StyleSource::Embedded(span)] = stylesheets.as_slice() else {
            panic!("expected one stylesheet")
        };
        assert_eq!(&html[span.start..span.end], ".foo { color: red }");
    }

    #[test]
    fn style_in_body_also_captured() {
        let html = r#"<div><style>.a { width: 10px }</style></div>"#;
        let RawParse {
            tree,
            diagnostics: _diags,
            stylesheets,
            ..
        } = parse_html_to_ir_named(html, "x.html".into());
        let _ = tree;
        let [StyleSource::Embedded(span)] = stylesheets.as_slice() else {
            panic!("expected one stylesheet")
        };
        assert_eq!(&html[span.start..span.end], ".a { width: 10px }");
    }

    #[test]
    fn top_level_whitespace_not_orphan_root() {
        let html = "<style>.x{width:50px}</style>\n<div class=\"root\">\n  <div>hi</div>\n</div>\n";
        let (tree, diags) = parse_html_to_ir(html);
        assert!(diags.is_empty(), "unexpected diags: {:?}", diags);
        assert_eq!(
            tree.roots.len(),
            1,
            "expected single root (top-level ws must not be roots), got roots: {:?}",
            tree.roots
        );
        assert_eq!(tree.element(tree.roots[0]).unwrap().tag, "div");
        let div = tree.roots[0];
        let has_ws_text_child = tree.nodes[div.0]
            .children
            .iter()
            .any(|&c| matches!(&tree.nodes[c.0].kind, IrNodeKind::Text(_)));
        assert!(
            has_ws_text_child,
            "in-element whitespace Text should be preserved (only top-level ws dropped)"
        );
    }
}
