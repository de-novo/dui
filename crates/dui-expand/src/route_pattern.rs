//! How a concrete route fits a route pattern, in the spellings that routers use.

use std::borrow::Cow;
use std::cmp::Ordering;

/// What a pattern says about one segment of a route.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Named {
    /// The segment itself.
    Same,
    /// Any one segment.
    Parameter,
    /// One segment or none.
    Optional,
    /// Any number of segments.
    Rest,
}

/// How a route fits a pattern.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Fit {
    segments: Vec<Named>,
    /// The end of the pattern that no segment is left for.
    left: Option<Named>,
    /// An optional part or a rest stands before the end. Routers rank these in different ways.
    is_loose: bool,
    /// The router also tests the value, and the pattern does not say how.
    pub is_conditional: bool,
}

struct Part<'a> {
    named: Named,
    /// The text of a segment that can be left out, else empty.
    text: &'a str,
    /// Whether at least one segment is needed.
    is_needed: bool,
    is_conditional: bool,
}

impl<'a> Part<'a> {
    fn new(raw: &'a str) -> Self {
        let part = |named, name: &str, is_needed| Self {
            named,
            text: "",
            is_needed,
            is_conditional: !(name.chars()).all(|c| c.is_alphanumeric() || matches!(c, '_' | '-')),
        };
        let inside = |open: &str, close: &str| raw.strip_prefix(open)?.strip_suffix(close);
        if let Some(name) = inside("[[...", "]]").or_else(|| inside("[...", "]")) {
            return part(Named::Rest, name, false);
        }
        if let Some(name) = inside("[[", "]]") {
            return part(Named::Optional, name, false);
        }
        if let Some(name) = inside("[", "]").filter(|name| !name.is_empty()) {
            return part(Named::Parameter, name, true);
        }
        if let Some(name) = raw.strip_prefix('*') {
            let needed = !name.is_empty() && !name.ends_with('?');
            return part(Named::Rest, name.trim_end_matches('?'), needed);
        }
        if raw == "$" {
            return part(Named::Rest, "", false);
        }
        if let Some(name) = raw.strip_prefix([':', '$']) {
            return match name.strip_suffix('?') {
                Some(name) => part(Named::Optional, name, false),
                None => part(Named::Parameter, name, true),
            };
        }
        match raw.strip_suffix('?') {
            Some(text) => Self {
                text,
                ..part(Named::Optional, "", false)
            },
            None => Self {
                text: raw,
                ..part(Named::Same, "", true)
            },
        }
    }

    /// Whether this part can stand for the segment. The segment of a pattern is no value.
    fn takes(&self, segment: &str) -> bool {
        if self.text.is_empty() {
            let is_pattern =
                segment.starts_with(':') || (segment.starts_with('[') && segment.ends_with(']'));
            !is_pattern
        } else {
            decoded(segment) == decoded(self.text)
        }
    }
}

impl Fit {
    pub fn exact(route: &str) -> Self {
        Self {
            segments: vec![Named::Same; split(route).count()],
            left: None,
            is_loose: false,
            is_conditional: false,
        }
    }

    pub fn of(route: &str, pattern: &str) -> Option<Self> {
        let parts: Vec<Part> = split(pattern).map(Part::new).collect();
        let segments: Vec<&str> = split(route).collect();
        let named = fit(&segments, &parts)?;
        let end = parts.last();
        let is_open = |part: &Part| matches!(part.named, Named::Optional | Named::Rest);
        let is_loose = parts.iter().rev().skip(1).any(is_open);
        // Without an open part before the end, only the end can be left over.
        let left = (!is_loose && named.len() < parts.len()).then(|| end.map(|part| part.named));
        Some(Self {
            left: left.flatten(),
            is_loose,
            is_conditional: parts.iter().any(|part| part.is_conditional),
            segments: named,
        })
    }

    /// Whether every router that ranks by closeness prefers this pattern for the route: each
    /// segment is named at least as closely, and one of them or the end more closely.
    pub fn is_closer_than(&self, other: &Self) -> bool {
        if self.is_loose || other.is_loose {
            return false;
        }
        let ends = match (self.left, other.left) {
            (left, right) if left == right => Some(Ordering::Equal),
            (None, Some(Named::Rest)) => Some(Ordering::Greater),
            (Some(Named::Rest), None) => Some(Ordering::Less),
            _ => None,
        };
        let pairs = self.segments.iter().zip(&other.segments);
        let mut orders = pairs.map(|(one, two)| one.closer(*two)).chain([ends]);
        let mut is_closer = false;
        orders.all(|order| {
            is_closer |= order == Some(Ordering::Greater);
            matches!(order, Some(Ordering::Greater | Ordering::Equal))
        }) && is_closer
    }
}

impl Named {
    /// How closely two parts name a segment. Routers do not agree on where an optional parameter
    /// stands among the others.
    fn closer(self, other: Self) -> Option<Ordering> {
        match (self, other) {
            (one, two) if one == two => Some(Ordering::Equal),
            (Self::Same, _) | (Self::Parameter, Self::Rest) => Some(Ordering::Greater),
            (_, Self::Same) | (Self::Rest, Self::Parameter) => Some(Ordering::Less),
            _ => None,
        }
    }
}

/// An address that fits the pattern, and whether a value was made up for it. A part that can be left
/// out is, unless the address `is_full`. None when a part is in a spelling that is not known.
pub(crate) fn address_of(pattern: &str, is_full: bool) -> Option<(String, bool)> {
    let mut is_made_up = false;
    let mut address = String::new();
    for raw in split(pattern) {
        let part = Part::new(raw);
        let text = match part.named {
            Named::Same if raw.contains(['[', ']', '{', '}', '*']) => return None,
            Named::Same => part.text,
            Named::Parameter | Named::Optional | Named::Rest if !part.is_needed && !is_full => {
                continue;
            }
            Named::Optional if !part.text.is_empty() => part.text,
            Named::Parameter | Named::Optional | Named::Rest => {
                is_made_up = true;
                "mock"
            }
        };
        address.push('/');
        address.push_str(text);
    }
    if address.is_empty() {
        address.push('/');
    }
    Some((address, is_made_up))
}

fn fit(segments: &[&str], parts: &[Part]) -> Option<Vec<Named>> {
    let Some((part, others)) = parts.split_first() else {
        return segments.is_empty().then(Vec::new);
    };
    let most = match part.named {
        Named::Rest => segments.len(),
        Named::Same | Named::Parameter | Named::Optional => segments.len().min(1),
    };
    let taken = segments.iter().take(most).take_while(|s| part.takes(s));
    (usize::from(part.is_needed)..=taken.count())
        .rev()
        .find_map(|count| {
            // An optional segment that is there is named like any other.
            let own = if part.text.is_empty() {
                part.named
            } else {
                Named::Same
            };
            let mut named = vec![own; count];
            named.extend(fit(&segments[count..], others)?);
            Some(named)
        })
}

fn split(route: &str) -> impl Iterator<Item = &str> {
    route.split('/').filter(|part| !part.is_empty())
}

/// The text of a segment without percent encoding. An encoded slash does not split it.
pub(crate) fn decoded(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let code = (*byte == b'%')
            .then(|| segment.get(at + 1..at + 3))
            .flatten()
            .filter(|code| code.bytes().all(|digit| digit.is_ascii_hexdigit()))
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        out.push(code.unwrap_or(*byte));
        at += if code.is_some() { 3 } else { 1 };
    }
    let text = String::from_utf8_lossy(&out);
    match text {
        Cow::Borrowed(text) => text.to_owned(),
        // These bytes are no text, so the segment is only equal to itself.
        Cow::Owned(_) => segment.to_owned(),
    }
}
