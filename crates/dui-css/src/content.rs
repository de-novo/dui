//! The `content` value of generated boxes (CSS Generated Content 3 §1).
use crate::syntax::{consume_content_function, consume_content_string, consume_ident_token};
use crate::syntax::{decode_string_token, unescape_css};

/// A computed `content` value after custom-property substitution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Content {
    /// `normal` or `none`: `::before` and `::after` generate no box.
    None,
    Items(Vec<Item>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Item {
    Text(String),
    /// `attr(name)` or `attr(name, "fallback")` on the originating element. The name is
    /// lowercase, as HTML attribute names are.
    Attribute {
        name: String,
        fallback: Option<String>,
    },
    /// `counter(name, style)`: the innermost counter with that name.
    Counter {
        name: String,
        style: String,
    },
    /// `counters(name, "separator", style)`: every counter with that name, outermost first.
    Counters {
        name: String,
        separator: String,
        style: String,
    },
    Quote {
        open: bool,
        /// `no-open-quote` and `no-close-quote` move the nesting depth and draw nothing.
        drawn: bool,
    },
    /// `url(...)`: an image (CSS Generated Content 3 §1.1), kept as the whole component
    /// for `fill::parse_image_paint`.
    Url(String),
    /// A valid component whose generated content the model cannot carry yet.
    Unsupported(String),
}

/// Parse a whole `content` value. Alternative text after `/` is not painted and is
/// skipped. An error is a reason, never a guess.
pub fn parse(raw: &str) -> Result<Content, String> {
    let invalid = || format!("content value {raw:?} is not understood");
    let mut items = Vec::new();
    let mut pos = 0;
    while pos < raw.len() {
        let rest = &raw[pos..];
        let next = rest.chars().next().ok_or_else(invalid)?;
        if next.is_ascii_whitespace() {
            pos += 1;
        } else if rest.starts_with("/*") {
            pos += rest.find("*/").ok_or_else(invalid)? + 2;
        } else if next == '/' {
            break;
        } else if matches!(next, '"' | '\'') {
            let end = consume_content_string(raw, pos).ok_or_else(invalid)?;
            items.push(Item::Text(
                decode_string_token(&raw[pos..end]).ok_or_else(invalid)?,
            ));
            pos = end;
        } else {
            let end = consume_ident_token(raw, pos).ok_or_else(invalid)?;
            let name = unescape_css(&raw[pos..end]).to_ascii_lowercase();
            if raw[end..].starts_with('(') {
                let close = consume_content_function(raw, end).ok_or_else(invalid)?;
                let arguments = &raw[end + 1..close - 1];
                items.push(match name.as_str() {
                    "attr" => attribute(arguments).ok_or_else(invalid)?,
                    "counter" | "counters" => {
                        counter(arguments, name == "counters").ok_or_else(invalid)?
                    }
                    "url" => Item::Url(raw[pos..close].to_owned()),
                    _ => Item::Unsupported(format!("{name}()")),
                });
                pos = close;
                continue;
            }
            pos = end;
            match name.as_str() {
                "normal" | "none" | "initial" | "inherit" | "unset" | "revert" | "revert-layer"
                    if items.is_empty() && raw[pos..].trim().is_empty() =>
                {
                    // `content` is not inherited and an element's own `content` computes
                    // to `normal`, so `inherit` finds `normal` as well.
                    return Ok(Content::None);
                }
                "open-quote" | "close-quote" | "no-open-quote" | "no-close-quote" => {
                    items.push(Item::Quote {
                        open: name.ends_with("open-quote"),
                        drawn: !name.starts_with("no-"),
                    });
                }
                // Browsers do not support `contents` here, so the box keeps `normal`.
                "contents" if items.is_empty() && raw[pos..].trim().is_empty() => {
                    return Ok(Content::None);
                }
                _ => return Err(invalid()),
            }
        }
    }
    if items.is_empty() {
        return Err(invalid());
    }
    Ok(Content::Items(items))
}

fn attribute(arguments: &str) -> Option<Item> {
    let (name, fallback) = match arguments.split_once(',') {
        Some((name, fallback)) => (name.trim(), Some(fallback.trim())),
        None => (arguments.trim(), None),
    };
    // The plain and `string`/`raw-string` forms all yield the attribute's text.
    let mut words = name.split_ascii_whitespace();
    let name = words.next()?;
    if !words.all(|word| matches!(word, "string" | "raw-string"))
        || consume_ident_token(name, 0)? != name.len()
    {
        return None;
    }
    let fallback = match fallback {
        Some("") | None => None,
        Some(text) => Some(decode_string_token(text)?),
    };
    Some(Item::Attribute {
        name: unescape_css(name).to_ascii_lowercase(),
        fallback,
    })
}

fn identifier(raw: &str) -> Option<String> {
    let raw = raw.trim();
    (consume_ident_token(raw, 0)? == raw.len()).then(|| unescape_css(raw))
}

/// The arguments of `counter()` or `counters()` (CSS Lists 3 §4.7).
fn counter(arguments: &str, nested: bool) -> Option<Item> {
    let (name, mut rest) = match arguments.split_once(',') {
        Some((name, rest)) => (name, Some(rest)),
        None => (arguments, None),
    };
    let name = identifier(name)?;
    let mut separator = String::new();
    if nested {
        let text = rest?.trim_start();
        let end = consume_content_string(text, 0)?;
        separator = decode_string_token(&text[..end])?;
        let after = text[end..].trim();
        rest = if after.is_empty() {
            None
        } else {
            Some(after.strip_prefix(',')?)
        };
    }
    let style = match rest {
        Some(style) => identifier(style)?.to_ascii_lowercase(),
        None => "decimal".to_owned(),
    };
    Some(if nested {
        Item::Counters {
            name,
            separator,
            style,
        }
    } else {
        Item::Counter { name, style }
    })
}

/// Parse `counter-reset`, `counter-increment` or `counter-set`: counter names with their
/// integers, `default` where one is omitted. `reversed()` is not understood.
pub fn counter_list(raw: &str, default: i64) -> Option<Vec<(String, i64)>> {
    let words: Vec<&str> = raw.split_ascii_whitespace().collect();
    match words.as_slice() {
        [] => return None,
        [only]
            if [
                "none",
                "initial",
                "unset",
                "inherit",
                "revert",
                "revert-layer",
            ]
            .iter()
            .any(|keyword| only.eq_ignore_ascii_case(keyword)) =>
        {
            // None of the three is inherited, but an explicit `inherit` still copies.
            return (!only.eq_ignore_ascii_case("inherit")).then(Vec::new);
        }
        _ => {}
    }
    let mut out: Vec<(String, i64)> = Vec::new();
    let mut words = words.into_iter().peekable();
    while let Some(word) = words.next() {
        let name = identifier(word)?;
        let value = match words.peek().and_then(|word| word.parse::<i64>().ok()) {
            Some(value) => {
                words.next();
                value
            }
            None => default,
        };
        out.push((name, value));
    }
    Some(out)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Quotes {
    None,
    /// The quotes of the content language.
    Auto,
    /// Opening and closing strings per nesting level; the last pair repeats.
    Pairs(Vec<(String, String)>),
}

/// Parse a `quotes` value other than a CSS-wide keyword (CSS Generated Content 3 §3).
pub fn quotes(raw: &str) -> Option<Quotes> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("none") {
        return Some(Quotes::None);
    }
    if raw.eq_ignore_ascii_case("auto") {
        return Some(Quotes::Auto);
    }
    let mut strings = Vec::new();
    let mut rest = raw;
    while !rest.is_empty() {
        let end = consume_content_string(rest, 0)?;
        strings.push(decode_string_token(&rest[..end])?);
        rest = rest[end..].trim_start();
    }
    let (pairs, odd) = strings.as_chunks::<2>();
    (odd.is_empty() && !pairs.is_empty()).then(|| {
        Quotes::Pairs(
            pairs
                .iter()
                .map(|[open, close]| (open.clone(), close.clone()))
                .collect(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{Content, Item, Quotes, counter_list, parse, quotes};

    #[test]
    fn counters_and_quotes_keep_their_arguments() {
        let one = |item: Item| Ok(Content::Items(vec![item]));
        assert_eq!(
            parse("counter(step)"),
            one(Item::Counter {
                name: "step".into(),
                style: "decimal".into()
            })
        );
        assert_eq!(
            parse(r#"counters(Sec, ".", Upper-Roman)"#),
            one(Item::Counters {
                name: "Sec".into(),
                separator: ".".into(),
                style: "upper-roman".into()
            })
        );
        for raw in [
            "counters(a)",
            "counter()",
            "counter(a b)",
            r#"counters(a "." )"#,
        ] {
            assert!(parse(raw).is_err(), "{raw}");
        }
        assert_eq!(
            parse("no-close-quote"),
            one(Item::Quote {
                open: false,
                drawn: false
            })
        );
        assert_eq!(
            counter_list("a 2 b c -1", 1),
            Some(vec![("a".into(), 2), ("b".into(), 1), ("c".into(), -1)])
        );
        assert_eq!(counter_list("none", 1), Some(vec![]));
        assert_eq!(counter_list("reversed(a)", 0), None);
        assert_eq!(counter_list("2 a", 0), None);
        assert_eq!(quotes("auto"), Some(Quotes::Auto));
        assert_eq!(
            quotes(r#""<" ">" '(' ')'"#),
            Some(Quotes::Pairs(vec![
                ("<".into(), ">".into()),
                ("(".into(), ")".into())
            ]))
        );
        assert_eq!(quotes(r#""<""#), None);
    }

    fn text(raw: &str) -> String {
        match parse(raw) {
            Ok(Content::Items(items)) => items
                .into_iter()
                .map(|item| match item {
                    Item::Text(text) => text,
                    other => format!("{other:?}"),
                })
                .collect(),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn strings_concatenate_and_decode_escapes() {
        assert_eq!(text(r#""""#), "");
        assert_eq!(text(r#" "a" 'b'/**/"c" "#), "abc");
        assert_eq!(text(r#""\201C  x\"\a y""#), "\u{201c} x\"\ny");
        assert_eq!(text("\"one\\\ntwo\""), "onetwo");
        assert_eq!(text(r#""icon" / "spoken""#), "icon");
        assert_eq!(text("'unclosed"), format!("{:?}", parse("'unclosed")));
        assert!(parse("'unclosed").is_err());
    }

    #[test]
    fn keywords_generate_no_box() {
        for raw in [
            "none", "NORMAL", "initial", "inherit", "unset", " none ", "contents",
        ] {
            assert_eq!(parse(raw), Ok(Content::None), "{raw}");
        }
        for raw in ["", "none none", "'a' none", "bogus", "12px"] {
            assert!(parse(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn attributes_name_the_originating_element() {
        let item = |name: &str, fallback: Option<&str>| {
            Ok(Content::Items(vec![Item::Attribute {
                name: name.into(),
                fallback: fallback.map(str::to_owned),
            }]))
        };
        assert_eq!(parse("attr(data-Label)"), item("data-label", None));
        assert_eq!(parse("attr(title, \"-\")"), item("title", Some("-")));
        assert_eq!(parse("attr(title raw-string)"), item("title", None));
        assert!(parse("attr(data-n px)").is_err());
        assert!(parse("attr()").is_err());
    }

    #[test]
    fn unmodeled_components_stay_named() {
        assert_eq!(
            parse("url(a.png) \" b\""),
            Ok(Content::Items(vec![
                Item::Url("url(a.png)".into()),
                Item::Text(" b".into())
            ]))
        );
        for (raw, name) in [
            ("image-set('a.png' 1x)", "image-set()"),
            ("linear-gradient(red, blue)", "linear-gradient()"),
        ] {
            assert_eq!(
                parse(raw),
                Ok(Content::Items(vec![Item::Unsupported(name.into())]))
            );
        }
    }
}
