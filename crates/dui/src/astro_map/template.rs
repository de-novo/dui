//! The static text of an Astro template: what a saved edit can change in the built page
//! without running the build.

use super::text::{Decoded, normalized, space};
use regex::Regex;
use std::sync::LazyLock;

static QUOTED_ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        "[^",
        space!(),
        "=/>]+[",
        space!(),
        "]*=[",
        space!(),
        "]*(?:\"([^\"]*)\"|'([^']*)')"
    ))
    .expect("valid attribute pattern")
});
static CLOSING_OR_DECLARATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(concat!("^<[", space!(), "]*[/!]")).expect("valid tag pattern"));

/// The static texts of a template in order: text between tags and expressions first, then
/// quoted attribute values.
pub(super) fn static_texts(source: &str) -> Result<Vec<Decoded>, String> {
    let mut out = Vec::new();
    let mut keep = |text: &str| -> Result<(), String> {
        let text = normalized(text)?;
        if text.as_ref().map_or(true, |text| !text.is_empty()) {
            out.push(text);
        }
        Ok(())
    };
    for text in text_nodes(source) {
        keep(text)?;
    }
    let mut at = frontmatter_end(source);
    while at < source.len() {
        if source[at..].starts_with("<!--") {
            at = comment_end(source, at);
            continue;
        }
        let Some(open) = source[at..].find('<').map(|found| at + found) else {
            break;
        };
        at = tag_end(source.as_bytes(), open);
        let tag = &source[open..at];
        if CLOSING_OR_DECLARATION.is_match(tag) {
            continue;
        }
        for found in QUOTED_ATTRIBUTE.captures_iter(tag) {
            if let Some(value) = found.get(1).or_else(|| found.get(2)) {
                keep(value.as_str())?;
            }
        }
    }
    Ok(out)
}

fn text_nodes(source: &str) -> Vec<&str> {
    let bytes = source.as_bytes();
    let mut nodes = Vec::new();
    let mut at = frontmatter_end(source);
    let mut start = at;
    while at < bytes.len() {
        let end = match bytes[at] {
            b'<' if source[at..].starts_with("<!--") => comment_end(source, at),
            b'<' => tag_end(bytes, at),
            b'{' => expression_end(bytes, at),
            _ => {
                at += 1;
                continue;
            }
        };
        if at > start {
            nodes.push(&source[start..at]);
        }
        at = end;
        start = end;
    }
    if start < source.len() {
        nodes.push(&source[start..]);
    }
    nodes
}

fn comment_end(source: &str, start: usize) -> usize {
    source[start + 4..]
        .find("-->")
        .map_or(source.len(), |found| start + 4 + found + 3)
}

/// The offset after the `---` block at the start of the file, or 0.
fn frontmatter_end(source: &str) -> usize {
    let mut fences = lines(source).filter_map(|start| {
        let rest = source[start..].strip_prefix("---")?;
        let rest = rest.trim_start_matches([' ', '\t']);
        (rest.is_empty() || rest.starts_with(LINE_ENDS)).then_some((start, rest))
    });
    if fences.next().is_none_or(|(start, _)| start != 0) {
        return 0;
    }
    let Some((_, rest)) = fences.next() else {
        return 0;
    };
    let rest = rest
        .strip_prefix("\r\n")
        .or_else(|| rest.strip_prefix('\n'))
        .unwrap_or(rest);
    source.len() - rest.len()
}

const LINE_ENDS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];

fn lines(source: &str) -> impl Iterator<Item = usize> {
    std::iter::once(0).chain(
        source
            .match_indices(LINE_ENDS)
            .map(|(at, end)| at + end.len()),
    )
}

/// The offset after the closing quote, or the end of an unclosed one.
fn quoted_end(source: &[u8], start: usize) -> usize {
    let quote = source[start];
    let mut at = start + 1;
    while at < source.len() {
        if source[at] == b'\\' {
            at += 1;
        } else if source[at] == quote {
            return at + 1;
        }
        at += 1;
    }
    source.len()
}

/// The offset after the `>` that closes a tag, outside quotes and expressions.
fn tag_end(source: &[u8], start: usize) -> usize {
    let mut braces = 0usize;
    let mut at = start + 1;
    while at < source.len() {
        match source[at] {
            b'"' | b'\'' | b'`' => {
                at = quoted_end(source, at);
                continue;
            }
            b'{' => braces += 1,
            b'}' => braces = braces.saturating_sub(1),
            b'>' if braces == 0 => return at + 1,
            _ => {}
        }
        at += 1;
    }
    source.len()
}

/// The offset after the `}` that closes the expression at `start`.
fn expression_end(source: &[u8], start: usize) -> usize {
    let mut braces = 0usize;
    let mut at = start;
    while at < source.len() {
        match source[at] {
            b'"' | b'\'' | b'`' => {
                at = quoted_end(source, at);
                continue;
            }
            b'{' => braces += 1,
            b'}' => {
                braces -= 1;
                if braces == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
        at += 1;
    }
    source.len()
}
