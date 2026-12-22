//! Owns whether a selector matches the document root or body.

use super::match_evidence::{RuleMatch, SelectorMatch};
use super::selector_text::{Combinator, selector_parts, split_selector_list};
use dui_css::value::css_ident;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum DocumentTarget {
    Root,
    Body,
}

impl DocumentTarget {
    fn tag(self) -> &'static str {
        match self {
            Self::Root => "html",
            Self::Body => "body",
        }
    }
}

fn ident_end(text: &str) -> usize {
    text.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
        .unwrap_or(text.len())
}

fn combine_match(left: SelectorMatch, right: SelectorMatch) -> SelectorMatch {
    use SelectorMatch as D;
    match (left, right) {
        (D::No, _) | (_, D::No) => D::No,
        (D::Yes(a), D::Yes(b)) => D::Yes(a.saturating_add(b)),
        (D::Yes(a), D::Maybe(b)) | (D::Maybe(a), D::Yes(b)) | (D::Maybe(a), D::Maybe(b)) => {
            D::Maybe(a.saturating_add(b))
        }
    }
}

fn document_attribute(
    inner: &str,
    target: DocumentTarget,
    root_attribute: Option<(&str, &str)>,
) -> SelectorMatch {
    let (name, expected) = inner
        .split_once('=')
        .map_or((inner.trim(), None), |(name, value)| {
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                .unwrap_or(value);
            (name.trim(), Some(value))
        });
    let Some((root_name, root_value)) = root_attribute else {
        return SelectorMatch::Maybe(1024);
    };
    if name != root_name {
        return SelectorMatch::Maybe(1024);
    }
    if target == DocumentTarget::Body {
        return SelectorMatch::No;
    }
    if expected.is_none_or(|value| value == root_value) {
        SelectorMatch::Yes(1024)
    } else {
        SelectorMatch::No
    }
}

fn pseudo_contents(rest: &str) -> Option<(String, Option<&str>, usize)> {
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    let name = rest[..end].to_owned();
    let tail = &rest[end..];
    if !tail.starts_with('(') {
        return Some((name, None, end));
    }
    let mut depth = 0usize;
    for (index, c) in tail.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((name, Some(&tail[1..index]), end + index + 1));
                }
            }
            _ => {}
        }
    }
    None
}

fn document_ident(input: &str) -> Option<(&str, &str)> {
    let mut end = 0;
    while end < input.len() {
        let ch = input[end..].chars().next()?;
        if ch == '\\' {
            end += ch.len_utf8();
            let escaped = input.get(end..)?.chars().next()?;
            end += escaped.len_utf8();
        } else if ch.is_ascii_alphanumeric()
            || ch == '-'
            || ch == '_'
            || (!ch.is_ascii() && !ch.is_whitespace() && !ch.is_control())
        {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    (end > 0).then(|| input.split_at(end))
}

/// What one simple selector says about the element.
struct SimpleMatch {
    matched: SelectorMatch,
    /// Whether it can only select the document root or the body, never another element.
    anchors: bool,
}

/// Matches one compound selector. A selector that this subset cannot read matches maybe, with
/// the highest specificity.
fn document_compound(
    raw: &str,
    target: DocumentTarget,
    root_attribute: Option<(&str, &str)>,
    root_classes: &[String],
) -> SelectorMatch {
    let mut rest = raw.trim();
    let mut compound = SelectorMatch::Yes(0);
    let mut anchored = false;
    if let Some(tail) = rest.strip_prefix('*') {
        anchored = true;
        rest = tail;
    } else if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
        let (name, tail) = rest.split_at(ident_end(rest));
        if !name.eq_ignore_ascii_case(target.tag()) {
            return SelectorMatch::No;
        }
        compound = SelectorMatch::Yes(1);
        anchored = true;
        rest = tail;
    }
    while !rest.is_empty() {
        let Some((simple, tail)) = simple_selector(rest, target, root_attribute, root_classes)
        else {
            return SelectorMatch::Maybe(u32::MAX);
        };
        compound = combine_match(compound, simple.matched);
        if compound == SelectorMatch::No {
            return SelectorMatch::No;
        }
        anchored |= simple.anchors;
        rest = tail;
    }
    if anchored {
        compound
    } else {
        SelectorMatch::No
    }
}

/// Matches the first simple selector of `text` and returns what follows it.
fn simple_selector<'t>(
    text: &'t str,
    target: DocumentTarget,
    root_attribute: Option<(&str, &str)>,
    root_classes: &[String],
) -> Option<(SimpleMatch, &'t str)> {
    let evidence = |matched| SimpleMatch {
        matched,
        anchors: false,
    };
    if let Some(after) = text.strip_prefix('.') {
        let (raw, tail) = document_ident(after)?;
        let class = css_ident(raw)?;
        // The extracted root class list is the closed proof of classes that can
        // be present on the document element. A different class cannot match,
        // even when it is escaped as a generated utility selector such as
        // `.text-\[17px\]`; it must not make the document cascade uncertain.
        let matches = target == DocumentTarget::Root && root_classes.contains(&class);
        return Some((only_root(matches), tail));
    }
    if let Some(after) = text.strip_prefix('#') {
        let (raw, tail) = document_ident(after)?;
        css_ident(raw)?;
        return Some((evidence(SelectorMatch::Maybe(1_048_576)), tail));
    }
    if text.starts_with('[') {
        let end = text.find(']')?;
        let matched = document_attribute(&text[1..end], target, root_attribute);
        return Some((evidence(matched), &text[end + 1..]));
    }
    if text.starts_with("::") {
        return Some((evidence(SelectorMatch::No), ""));
    }
    let after = text.strip_prefix(':')?;
    let (name, contents, consumed) = pseudo_contents(after)?;
    let simple = match (name.as_str(), contents) {
        ("root", None) => only_root(target == DocumentTarget::Root),
        ("is", Some(list)) => evidence(any_compound(list, target, root_attribute, root_classes)),
        ("where", Some(list)) => evidence(without_specificity(any_compound(
            list,
            target,
            root_attribute,
            root_classes,
        ))),
        _ => evidence(SelectorMatch::Maybe(1024)),
    };
    Some((simple, &after[consumed..]))
}

fn only_root(matches: bool) -> SimpleMatch {
    SimpleMatch {
        matched: if matches {
            SelectorMatch::Yes(1024)
        } else {
            SelectorMatch::No
        },
        anchors: true,
    }
}

/// Matches a selector list. A proven branch decides over a possible one.
fn any_compound(
    list: &str,
    target: DocumentTarget,
    root_attribute: Option<(&str, &str)>,
    root_classes: &[String],
) -> SelectorMatch {
    let branches: RuleMatch = split_selector_list(list)
        .into_iter()
        .map(|branch| {
            if selector_parts(branch).is_some_and(|parts| parts.len() == 1) {
                document_compound(branch, target, root_attribute, root_classes)
            } else {
                SelectorMatch::Maybe(1024)
            }
        })
        .collect();
    match (branches.proven, branches.possible) {
        (Some(specificity), _) => SelectorMatch::Yes(specificity),
        (None, Some(specificity)) => SelectorMatch::Maybe(specificity),
        (None, None) => SelectorMatch::No,
    }
}

fn without_specificity(matched: SelectorMatch) -> SelectorMatch {
    match matched {
        SelectorMatch::Yes(_) => SelectorMatch::Yes(0),
        SelectorMatch::Maybe(_) => SelectorMatch::Maybe(0),
        SelectorMatch::No => SelectorMatch::No,
    }
}

pub(super) fn document_selector(
    sel: &str,
    target: DocumentTarget,
    root_attribute: Option<(&str, &str)>,
    root_classes: &[String],
) -> SelectorMatch {
    let Some(parts) = selector_parts(sel) else {
        return SelectorMatch::Maybe(u32::MAX);
    };
    let Some((subject_text, _)) = parts.last() else {
        return SelectorMatch::Maybe(u32::MAX);
    };
    let mut result = document_compound(subject_text, target, root_attribute, root_classes);
    if result == SelectorMatch::No || parts.len() == 1 {
        return result;
    }
    if target == DocumentTarget::Root {
        // The document root has no parent or sibling, so any left-hand requirement is impossible.
        return SelectorMatch::No;
    }
    let ancestors = &parts[..parts.len() - 1];
    let relationship = parts.last().and_then(|(_, combinator)| *combinator);
    if ancestors.len() != 1
        || matches!(
            relationship,
            Some(Combinator::Adjacent | Combinator::Sibling)
        )
    {
        return SelectorMatch::Maybe(u32::MAX);
    }
    let ancestor = document_compound(
        &ancestors[0].0,
        DocumentTarget::Root,
        root_attribute,
        root_classes,
    );
    result = combine_match(result, ancestor);
    if matches!(
        relationship,
        Some(Combinator::Child | Combinator::Descendant)
    ) {
        result
    } else {
        SelectorMatch::Maybe(u32::MAX)
    }
}
