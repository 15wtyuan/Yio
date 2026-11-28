use cssparser::{Delimiter, ParseError, Parser, ParserInput, Token};
use yio_core::{Property, Rgba, Rule, Selector, Tag};

type Error<'i> = ParseError<'i, String>;

pub fn stylesheet(css: &str) -> Result<Vec<Rule>, ParseError<'_, String>> {
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    let mut rules = Vec::new();
    while !parser.is_exhausted() {
        rules.push(parse_rule(&mut parser)?);
    }
    Ok(rules)
}

fn parse_rule<'i>(input: &mut Parser<'i, '_>) -> Result<Rule, Error<'i>> {
    let selector = input.parse_until_before(Delimiter::CurlyBracketBlock, selector)?;
    input.expect_curly_bracket_block()?;
    let properties = input.parse_nested_block(declarations)?;
    Ok(Rule {
        selector,
        properties,
    })
}

fn selector<'i>(input: &mut Parser<'i, '_>) -> Result<Selector, Error<'i>> {
    let mut result = Selector::default();
    input.skip_whitespace();
    if let Ok(name) = input.try_parse(Parser::expect_ident_cloned) {
        result.tag = Some(
            Tag::parse(&name.to_ascii_lowercase())
                .ok_or_else(|| input.new_custom_error(format!("unsupported element '{name}'")))?,
        );
    }
    while !input.is_exhausted() {
        let token = input.next_including_whitespace()?.clone();
        match token {
            Token::Delim('.') => match input.next_including_whitespace()?.clone() {
                Token::Ident(class) => result.classes.push(class.to_string()),
                token => {
                    return Err(
                        input.new_custom_error(format!("expected class name, got {token:?}"))
                    );
                }
            },
            Token::IDHash(id) if result.id.is_none() => result.id = Some(id.to_string()),
            _ => return Err(input.new_custom_error("use a tag, #id, .class or compound selector")),
        }
    }
    if result.tag.is_none() && result.id.is_none() && result.classes.is_empty() {
        return Err(input.new_custom_error("empty selector"));
    }
    Ok(result)
}

pub fn inline(css: &str) -> Result<Vec<Property>, String> {
    let mut input = ParserInput::new(css);
    declarations(&mut Parser::new(&mut input)).map_err(|e| e.to_string())
}

fn declarations<'i>(input: &mut Parser<'i, '_>) -> Result<Vec<Property>, Error<'i>> {
    let mut properties = Vec::new();
    while !input.is_exhausted() {
        if input.try_parse(Parser::expect_semicolon).is_ok() {
            continue;
        }
        let name = input.expect_ident_cloned()?.to_ascii_lowercase();
        input.expect_colon()?;
        properties
            .push(input.parse_until_before(Delimiter::Semicolon, |value| property(&name, value))?);
    }
    Ok(properties)
}

fn property<'i>(name: &str, value: &mut Parser<'i, '_>) -> Result<Property, Error<'i>> {
    let property = match name {
        "display" => {
            value.expect_ident_matching("flex")?;
            Property::Flex
        }
        "flex-direction" => match value.expect_ident_cloned()?.to_ascii_lowercase().as_str() {
            "column" => Property::Column,
            "row" => Property::Row,
            _ => return Err(value.new_custom_error("expected row or column")),
        },
        "box-sizing" => match value.expect_ident_cloned()?.to_ascii_lowercase().as_str() {
            "content-box" => Property::ContentBox,
            "border-box" => Property::BorderBox,
            _ => return Err(value.new_custom_error("expected content-box or border-box")),
        },
        "width" => Property::Width(pixels(value)?),
        "height" => Property::Height(pixels(value)?),
        "gap" => Property::Gap(pixels(value)?),
        "padding" => Property::Padding(pixels(value)?),
        "font-size" => {
            let n = pixels(value)?;
            if n < 1.0 || n > u16::MAX as f32 || n.fract() != 0.0 {
                return Err(value.new_custom_error("font-size needs a positive whole pixel size"));
            }
            Property::FontSize(n as u16)
        }
        "flex-grow" => {
            let n = value.expect_number()?;
            if !n.is_finite() || n < 0.0 {
                return Err(value.new_custom_error("expected a nonnegative flex-grow"));
            }
            Property::FlexGrow(n)
        }
        "color" => Property::Color(color(value)?),
        "background-color" => Property::BackgroundColor(color(value)?),
        _ => return Err(value.new_custom_error(format!("unsupported CSS property '{name}'"))),
    };
    value.expect_exhausted()?;
    Ok(property)
}

fn pixels<'i>(input: &mut Parser<'i, '_>) -> Result<f32, Error<'i>> {
    match input.next()? {
        Token::Number { value: 0.0, .. } => Ok(0.0),
        Token::Dimension { value, unit, .. }
            if unit.eq_ignore_ascii_case("px") && value.is_finite() && *value >= 0.0 =>
        {
            Ok(*value)
        }
        _ => Err(input.new_custom_error("expected a nonnegative px length")),
    }
}

fn color<'i>(input: &mut Parser<'i, '_>) -> Result<Rgba, Error<'i>> {
    let token = input.next()?.clone();
    if matches!(&token, Token::Ident(s) if s.eq_ignore_ascii_case("transparent")) {
        return Ok([0; 4]);
    }
    if let Token::Hash(hex) | Token::IDHash(hex) = token
        && matches!(hex.len(), 3 | 6)
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        let mut rgba = [255; 4];
        for (i, channel) in rgba[..3].iter_mut().enumerate() {
            *channel = if hex.len() == 3 {
                u8::from_str_radix(&hex[i..i + 1], 16).unwrap() * 17
            } else {
                u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()
            };
        }
        return Ok(rgba);
    }
    Err(input.new_custom_error("expected #rgb, #rrggbb or transparent"))
}
