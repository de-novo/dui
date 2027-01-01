//! The functions of `CSS` (CSS Conditional 3 §6 and CSSOM §2.1).
use super::members::{Kind::*, Member};
use super::missing;
use super::value::{Answer, Value};
use dui_css::supports::{SupportFact, declaration_support, evaluate_supports};
use std::fmt::Write;

/// A browser ends open strings and brackets at the end of a text (CSS Syntax 3 §5.4).
fn closed(text: &str) -> String {
    let mut open = Vec::new();
    let mut escaped = false;
    for c in text.chars() {
        let quote = open.last().filter(|mark| matches!(mark, '"' | '\''));
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            _ if quote == Some(&c) => drop(open.pop()),
            _ if quote.is_some() => {}
            '"' | '\'' => open.push(c),
            '(' => open.push(')'),
            '[' => open.push(']'),
            _ if open.last() == Some(&c) => drop(open.pop()),
            _ => {}
        }
    }
    text.chars().chain(open.into_iter().rev()).collect()
}

fn supports(_: u32, arguments: &[Value]) -> Answer {
    let first = arguments[0].text();
    let (fact, asked) = match &arguments[1] {
        Value::Undefined => (evaluate_supports(&closed(first)), first.to_owned()),
        value => {
            let value = value.text();
            let asked = format!("{first}: {value}");
            (declaration_support(first, value), asked)
        }
    };
    match fact {
        SupportFact::Yes => Ok(Value::Bool(true)),
        SupportFact::No => Ok(Value::Bool(false)),
        SupportFact::Unknown => missing(&format!("CSS.supports for '{asked}'")),
    }
}

fn escape(_: u32, arguments: &[Value]) -> Answer {
    let text = arguments[0].text();
    let mut out = String::new();
    for (at, c) in text.chars().enumerate() {
        let leads = at == 0 || at == 1 && text.starts_with('-');
        if c == '\0' {
            out.push(char::REPLACEMENT_CHARACTER);
        } else if c.is_ascii_control() || leads && c.is_ascii_digit() {
            let _ = write!(out, "\\{:x} ", u32::from(c));
        } else if text != "-" && (!c.is_ascii() || c.is_ascii_alphanumeric() || "-_".contains(c)) {
            out.push(c);
        } else {
            out.extend(['\\', c]);
        }
    }
    Ok(Value::Text(out))
}

/// CSS Properties and Values API §2.1. Read the dictionary before borrowing
/// the document. A getter can register another property.
fn register(_: u32, args: &[Value]) -> Answer {
    let Value::Held(dictionary) = args[0] else {
        return Err("TypeError: Expected a property definition.".into());
    };
    let host = super::host()?;
    let inherits = host.property(dictionary, "inherits", 'B')?;
    let initial = host.property(dictionary, "initialValue", 'S')?;
    let name = host.property(dictionary, "name", 'S')?;
    let syntax = host.property(dictionary, "syntax", 'S')?;
    let (Value::Bool(inherits), Value::Text(name)) = (inherits, name) else {
        return Err("TypeError: A property requires inherits and name.".into());
    };
    if !name.starts_with("--") || name == "--" || !dui_css::syntax::is_css_ident(&name) {
        return Err("SyntaxError: Expected a custom property name.".into());
    }
    if super::dom(|dom| dom.styles.registrations.contains_key(&name)) {
        return Err("InvalidModificationError: Property already registered.".into());
    }
    let kind = match syntax.text() {
        "<length>" => Syntax::Length,
        "<number>" => Syntax::Number,
        _ => return missing("CSS.registerProperty with another syntax"),
    };
    let Value::Text(initial) = initial else {
        return Err("SyntaxError: Expected an initial value.".into());
    };
    let initial = kind
        .parse(&initial)?
        .ok_or_else(|| "SyntaxError: Invalid initial value.".to_owned())?;
    super::dom(|dom| {
        dom.styles.registrations.insert(
            name,
            (
                kind,
                super::sheet::Registered {
                    any: false,
                    inherits,
                    initial: Some(initial),
                },
            ),
        );
        dom.version += 1;
    });
    Ok(Value::Undefined)
}

#[derive(Clone, Copy)]
pub enum Syntax {
    Length,
    Number,
}

impl Syntax {
    pub fn parse(self, text: &str) -> Answer<Option<String>> {
        match self {
            Self::Length => pixels(text),
            Self::Number => {
                let text = text.trim_ascii();
                if text.contains('(') {
                    return missing("a calculated registered number");
                }
                let mut end = 0;
                Ok(dui_css::css_text::scan_number(text, &mut end)
                    .filter(|_| end == text.len())
                    .map(super::computed::number))
            }
        }
    }
}

pub(super) fn pixels(text: &str) -> Answer<Option<String>> {
    use dui_core::source_model::LengthUnit;
    let Some(length) = dui_css::value::numeric_length(text) else {
        if text.contains('(') {
            return missing("a calculated registered length");
        }
        return Ok(None);
    };
    match length.unit {
        LengthUnit::Px => Ok(Some(format!("{}px", super::computed::number(length.value)))),
        LengthUnit::Percent => Ok(None),
        _ => missing("a registered length in another unit"),
    }
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("CSS", "registerProperty", "D", Call, register),
    Member("CSS", "escape", "s", Call, escape),
    Member("CSS", "supports", "sS", Call, supports),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_asks_what_css_does() {
        let ask = |first: &str, second: Option<&str>| {
            let second = second.map_or(Value::Undefined, Value::from);
            supports(0, &[first.into(), second])
        };
        assert_eq!(ask("display", Some("grid")), Ok(Value::Bool(true)));
        assert_eq!(ask("display", Some("nonsense")), Ok(Value::Bool(false)));
        assert_eq!(ask("display: grid", None), Ok(Value::Bool(true)));
        assert_eq!(ask("not (display: grid", None), Ok(Value::Bool(false)));
        let error = ask("color", Some("lab(50% 0 0)")).expect_err("a value without an answer");
        assert_eq!(
            error,
            "the Rust DOM has no CSS.supports for 'color: lab(50% 0 0)'"
        );
    }

    #[test]
    fn an_open_text_ends_with_its_brackets() {
        for (text, whole) in [
            ("selector(:is(a)", "selector(:is(a))"),
            ("(a: \")", "(a: \")\")"),
            ("(a: \\()", "(a: \\()"),
            ("(a: b)", "(a: b)"),
        ] {
            assert_eq!(closed(text), whole);
        }
    }

    #[test]
    fn a_name_is_escaped_for_a_selector() {
        for (text, name) in [
            ("a.b:c", "a\\.b\\:c"),
            ("1a", "\\31 a"),
            ("-1", "-\\31 "),
            ("a1", "a1"),
            ("-", "\\-"),
            ("--", "--"),
            ("\0é\n", "\u{fffd}é\\a "),
        ] {
            assert_eq!(escape(0, &[text.into()]), Ok(name.into()));
        }
    }
}

#[test]
fn registered_pixel_lengths_have_a_unit() {
    assert_eq!(pixels("0").expect("zero").as_deref(), Some("0px"));
    assert_eq!(pixels("-5.50px").expect("px").as_deref(), Some("-5.5px"));
    assert_eq!(pixels("20%").expect("percentage"), None);
}

#[test]
fn registered_numbers_consume_one_number_token() {
    for (text, expected) in [
        (" 0 ", Some("0")),
        ("-.5", Some("-0.5")),
        ("1e2", Some("100")),
        ("10px", None),
        ("10%", None),
        ("1 2", None),
        ("1.", None),
    ] {
        assert_eq!(
            Syntax::Number.parse(text).expect("number").as_deref(),
            expected
        );
    }
}
