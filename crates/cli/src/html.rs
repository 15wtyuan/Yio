use html5gum::{DefaultEmitter, Token, Tokenizer};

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
