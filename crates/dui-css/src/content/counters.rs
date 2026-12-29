//! CSS Lists 3 §4. Counter names are case-sensitive after CSS escape decoding.
use crate::css_text::{css_wide_keyword, scan_number};
use crate::syntax::{consume_content_function, consume_ident_token, unescape_css};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CounterEntry {
    pub name: String,
    pub reversed: bool,
    /// Absence is significant for reversed resets, whose start needs a layout pass.
    pub value: Option<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CounterValue {
    Inherit,
    List(Vec<CounterEntry>),
}

pub(crate) fn reserved(name: &str) -> bool {
    name.eq_ignore_ascii_case("none")
        || name.eq_ignore_ascii_case("default")
        || css_wide_keyword(name).is_some()
}

fn skip(mut rest: &str) -> Option<&str> {
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let Some(body) = rest.strip_prefix("/*") else {
            return Some(rest);
        };
        rest = body.split_once("*/")?.1;
    }
}

fn ident(raw: &str) -> Option<(String, &str)> {
    let end = consume_ident_token(raw, 0)?;
    Some((unescape_css(&raw[..end]), &raw[end..]))
}

pub(super) fn argument(raw: &str) -> Option<(String, &str)> {
    let (name, rest) = ident(skip(raw)?)?;
    (!reserved(&name)).then_some((name, skip(rest)?))
}

fn entry(raw: &str, reset: bool) -> Option<(CounterEntry, &str)> {
    let (mut name, mut rest) = ident(raw)?;
    let reversed = rest.starts_with('(');
    if reversed {
        if !reset || !name.eq_ignore_ascii_case("reversed") {
            return None;
        }
        let end = consume_content_function(rest, 0)?;
        let (inner, tail) = argument(&rest[1..end - 1])?;
        if !tail.is_empty() {
            return None;
        }
        name = inner;
        rest = &rest[end..];
    } else if reserved(&name) {
        return None;
    }
    rest = skip(rest)?;
    let mut end = 0;
    let value = if scan_number(rest, &mut end).is_some() {
        let integer = rest[..end].parse::<i64>().ok()?;
        // A number immediately followed by an identifier is a dimension.
        if consume_ident_token(rest, end).is_some() {
            return None;
        }
        rest = skip(&rest[end..])?;
        Some(integer)
    } else {
        None
    };
    Some((
        CounterEntry {
            name,
            reversed,
            value,
        },
        rest,
    ))
}

/// Parse one whole declaration after substitution. A rollback without its
/// earlier cascade winner cannot be treated as an empty list.
pub fn counter_value(raw: &str, reset: bool) -> Option<CounterValue> {
    let mut rest = skip(raw)?;
    let (first, tail) = ident(rest)?;
    if skip(tail)?.is_empty() {
        match first.to_ascii_lowercase().as_str() {
            "none" | "initial" | "unset" => return Some(CounterValue::List(Vec::new())),
            "inherit" => return Some(CounterValue::Inherit),
            _ => {}
        }
    }
    let mut entries = Vec::new();
    while !rest.is_empty() {
        let (item, tail) = entry(rest, reset)?;
        entries.push(item);
        rest = tail;
    }
    Some(CounterValue::List(entries))
}

/// Resolve ordinary names and default integers without an inheritance context.
pub fn counter_list(raw: &str, default: i64) -> Option<Vec<(String, i64)>> {
    let CounterValue::List(entries) = counter_value(raw, false)? else {
        return None;
    };
    Some(
        entries
            .into_iter()
            .map(|item| (item.name, item.value.unwrap_or(default)))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{Content, Item, parse};

    #[test]
    fn names_survive_escapes_comments_and_case() {
        assert_eq!(
            counter_list(r"\53 tep/**/+3 step -4 名 --count", 1),
            Some(vec![
                ("Step".into(), 3),
                ("step".into(), -4),
                ("名".into(), 1),
                ("--count".into(), 1)
            ])
        );
        assert_eq!(
            parse(r"COUNTER(a\,b, upper-alpha)"),
            Ok(Content::Items(vec![Item::Counter {
                name: "a,b".into(),
                style: "upper-alpha".into()
            }]))
        );
        assert_eq!(
            counter_value("INHERIT/**/", false),
            Some(CounterValue::Inherit)
        );
        for reset in ["None", "initial", "UNSET"] {
            assert_eq!(counter_list(reset, 1), Some(vec![]));
        }
    }

    #[test]
    fn reversed_is_a_reset_and_an_omitted_start_is_distinct_from_zero() {
        assert_eq!(
            counter_value("Reversed( x ) 0 reversed(y)", true),
            Some(CounterValue::List(vec![
                CounterEntry {
                    name: "x".into(),
                    reversed: true,
                    value: Some(0)
                },
                CounterEntry {
                    name: "y".into(),
                    reversed: true,
                    value: None
                },
            ]))
        );
        assert!(counter_value("reversed(x) 4", false).is_none());
    }

    #[test]
    fn malformed_tails_never_commit_a_partial_list() {
        for raw in [
            "",
            "1",
            "x 2.0",
            "x +",
            "x 4px",
            "x 2 y 2e3",
            "x 4 5",
            "x,y",
            "x none",
            "inherit x",
            "x default",
            "reversed(x y)",
            "reversed(none)",
            "x /*",
            "revert-layer",
            "unknown(x)",
            "x 9223372036854775808",
        ] {
            assert!(counter_value(raw, true).is_none(), "{raw}");
        }
        for name in [
            "none",
            "DEFAULT",
            "initial",
            "inherit",
            "revert-layer",
            r"\6e one",
        ] {
            assert!(parse(&format!("counter({name})")).is_err(), "{name}");
        }
    }
}
