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

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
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
