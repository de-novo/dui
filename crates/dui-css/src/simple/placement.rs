//! CSS Anchor Positioning 1 areas and fallback lists.

use super::words::words;
use dui_core::source_model::StyleValue as V;

/// CSS Anchor Positioning 1 §3.1 `<position-area>`, as the vertical then the horizontal
/// word, or the block then the inline word. One word spans the whole other axis, or repeats
/// when its own axis is ambiguous; generic `start`/`end` words name the block axis first. The
/// `x-*`, `y-*` and `self-*` words depend on the writing mode of the containing block and stay
/// unresolved.
fn area(lower: &str) -> Option<String> {
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Vertical,
        Horizontal,
        Block,
        Inline,
        Generic,
        Either,
    }
    let kind = |word: &str| {
        Some(match word {
            "top" | "bottom" | "span-top" | "span-bottom" => Kind::Vertical,
            "left" | "right" | "span-left" | "span-right" => Kind::Horizontal,
            "block-start" | "block-end" | "span-block-start" | "span-block-end" => Kind::Block,
            "inline-start" | "inline-end" | "span-inline-start" | "span-inline-end" => Kind::Inline,
            "start" | "end" | "span-start" | "span-end" => Kind::Generic,
            "center" | "span-all" => Kind::Either,
            _ => return None,
        })
    };
    let logical = |word: &str, axis: &str| match word.strip_prefix("span-") {
        Some(edge) => format!("span-{axis}-{edge}"),
        None => format!("{axis}-{word}"),
    };
    let parts: Vec<&str> = lower.split_ascii_whitespace().collect();
    let pair = match parts.as_slice() {
        [word] => match kind(word)? {
            Kind::Vertical | Kind::Block => (word.to_string(), "span-all".to_string()),
            Kind::Horizontal | Kind::Inline => ("span-all".to_string(), word.to_string()),
            Kind::Generic => (logical(word, "block"), logical(word, "inline")),
            Kind::Either => (word.to_string(), word.to_string()),
        },
        [first, second] => {
            let (a, b) = (kind(first)?, kind(second)?);
            let row = |kind: Kind| matches!(kind, Kind::Vertical | Kind::Block);
            let column = |kind: Kind| matches!(kind, Kind::Horizontal | Kind::Inline);
            let physical = |kind: Kind| matches!(kind, Kind::Vertical | Kind::Horizontal);
            let logical_word = |kind: Kind| matches!(kind, Kind::Block | Kind::Inline);
            let generic = |kind: Kind| matches!(kind, Kind::Generic | Kind::Either);
            if a == Kind::Generic || b == Kind::Generic {
                if !generic(a) || !generic(b) {
                    return None;
                }
                let side = |word: &str, kind: Kind, axis: &str| {
                    if kind == Kind::Generic {
                        logical(word, axis)
                    } else {
                        word.to_string()
                    }
                };
                (side(first, a, "block"), side(second, b, "inline"))
            } else if (physical(a) && logical_word(b)) || (logical_word(a) && physical(b)) {
                return None;
            } else if (row(a) || a == Kind::Either) && !row(b) {
                (first.to_string(), second.to_string())
            } else if (row(b) && !row(a)) || (column(a) && b == Kind::Either) {
                (second.to_string(), first.to_string())
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some(format!("{} {}", pair.0, pair.1))
}

pub(super) fn placement_area(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if lower == "none" {
        return words(lower);
    }
    words(area(&lower)?)
}

/// CSS Anchor Positioning 1 §5.1 `none | [ [ <dashed-ident> || <try-tactic> ] |
/// <position-area> ]#`. Names of `@position-try` rules stay unresolved: the model has no such
/// rules.
pub(super) fn placement_fallbacks(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if lower == "none" {
        return words(lower);
    }
    let mut entries = Vec::new();
    for entry in lower.split(',').map(str::trim) {
        let tactics = entry
            .split_ascii_whitespace()
            .all(|word| word.starts_with("flip-"));
        entries.push(if tactics {
            // `||` takes each tactic once, in any order; the order is kept.
            let words: Vec<&str> = entry.split_ascii_whitespace().collect();
            let known = [
                "flip-block",
                "flip-inline",
                "flip-start",
                "flip-x",
                "flip-y",
            ];
            if words.is_empty()
                || words.iter().any(|word| !known.contains(word))
                || words
                    .iter()
                    .enumerate()
                    .any(|(index, word)| words[..index].contains(word))
            {
                return None;
            }
            words.join(" ")
        } else {
            area(entry)?
        });
    }
    words(entries.join(", "))
}
