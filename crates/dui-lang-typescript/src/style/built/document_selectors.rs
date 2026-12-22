//! Owns whether a selector matches the document root or body.

use super::match_evidence::SelectorMatch;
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

fn document_compound(
    raw: &str,
    target: DocumentTarget,
    root_attribute: Option<(&str, &str)>,
    root_classes: &[String],
) -> SelectorMatch {
    let tag = target.tag();
    let mut rest = raw.trim();
    let mut specificity = 0u32;
    let mut certain = true;
    let mut anchored = false;
    if rest.starts_with('*') {
        anchored = true;
        rest = &rest[1..];
    } else {
        let end = ident_end(rest);
        if end > 0 && rest.as_bytes()[0].is_ascii_alphabetic() {
            let name = &rest[..end];
            if !name.eq_ignore_ascii_case(tag) {
                return SelectorMatch::No;
            }
            anchored = true;
            specificity = specificity.saturating_add(1);
            rest = &rest[end..];
        }
    }
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('.') {
            let Some((raw, tail)) = document_ident(after) else {
                return SelectorMatch::Maybe(u32::MAX);
            };
            let Some(class) = css_ident(raw) else {
                return SelectorMatch::Maybe(u32::MAX);
            };
            // The extracted root class list is the closed proof of classes that can
            // be present on the document element. A different class cannot match,
            // even when it is escaped as a generated utility selector such as
            // `.text-\[17px\]`; it must not make the document cascade uncertain.
            if !root_classes.iter().any(|known| known == &class) {
                return SelectorMatch::No;
            }
            if target == DocumentTarget::Body {
                return SelectorMatch::No;
            }
            anchored = true;
            specificity = specificity.saturating_add(1024);
            rest = tail;
        } else if let Some(after) = rest.strip_prefix('#') {
            let Some((raw, tail)) = document_ident(after) else {
                return SelectorMatch::Maybe(u32::MAX);
            };
            if css_ident(raw).is_none() {
                return SelectorMatch::Maybe(u32::MAX);
            }
            specificity = specificity.saturating_add(1_048_576);
            certain = false;
            rest = tail;
        } else if rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                return SelectorMatch::Maybe(u32::MAX);
            };
            match document_attribute(&rest[1..end], target, root_attribute) {
                SelectorMatch::Yes(weight) => specificity = specificity.saturating_add(weight),
                SelectorMatch::No => return SelectorMatch::No,
                SelectorMatch::Maybe(weight) => {
                    specificity = specificity.saturating_add(weight);
                    certain = false;
                }
            }
            rest = &rest[end + 1..];
        } else if rest.starts_with("::") {
            return SelectorMatch::No;
        } else if let Some(after) = rest.strip_prefix(':') {
            let Some((name, contents, consumed)) = pseudo_contents(after) else {
                return SelectorMatch::Maybe(u32::MAX);
            };
            match (name.as_str(), contents) {
                ("root", None) => {
                    specificity = specificity.saturating_add(1024);
                    if target == DocumentTarget::Body {
                        return SelectorMatch::No;
                    }
                    anchored = true;
                }
                ("is" | "where", Some(list)) => {
                    let mut matched = None;
                    for branch in split_selector_list(list) {
                        let branch = if selector_parts(branch).is_some_and(|parts| parts.len() == 1)
                        {
                            document_compound(branch, target, root_attribute, root_classes)
                        } else {
                            SelectorMatch::Maybe(1024)
                        };
                        let branch = if name == "where" {
                            match branch {
                                SelectorMatch::Yes(_) => SelectorMatch::Yes(0),
                                SelectorMatch::Maybe(_) => SelectorMatch::Maybe(0),
                                SelectorMatch::No => SelectorMatch::No,
                            }
                        } else {
                            branch
                        };
                        matched = Some(match (matched, branch) {
                            (None, branch) => branch,
                            (Some(SelectorMatch::Yes(a)), SelectorMatch::Yes(b)) => {
                                SelectorMatch::Yes(a.max(b))
                            }
                            (Some(SelectorMatch::Yes(a)), _) => SelectorMatch::Yes(a),
                            (_, SelectorMatch::Yes(b)) => SelectorMatch::Yes(b),
                            (Some(SelectorMatch::Maybe(a)), SelectorMatch::Maybe(b)) => {
                                SelectorMatch::Maybe(a.max(b))
                            }
                            (Some(SelectorMatch::Maybe(a)), SelectorMatch::No)
                            | (Some(SelectorMatch::No), SelectorMatch::Maybe(a)) => {
                                SelectorMatch::Maybe(a)
                            }
                            (Some(SelectorMatch::No), SelectorMatch::No) => SelectorMatch::No,
                        });
                    }
                    match matched.unwrap_or(SelectorMatch::No) {
                        SelectorMatch::Yes(weight) => {
                            specificity = specificity.saturating_add(weight)
                        }
                        SelectorMatch::No => return SelectorMatch::No,
                        SelectorMatch::Maybe(weight) => {
                            specificity = specificity.saturating_add(weight);
                            certain = false;
                        }
                    }
                }
                ("not", Some(_)) => {
                    specificity = specificity.saturating_add(1024);
                    certain = false;
                }
                _ => {
                    specificity = specificity.saturating_add(1024);
                    certain = false;
                }
            }
            rest = &after[consumed..];
        } else {
            return SelectorMatch::Maybe(u32::MAX);
        }
    }
    if !anchored {
        return SelectorMatch::No;
    }
    if certain {
        SelectorMatch::Yes(specificity)
    } else {
        SelectorMatch::Maybe(specificity)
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
