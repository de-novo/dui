//! Owns splitting the CSS selectors scripts query with.

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Tri {
    No,
    Maybe,
    Yes,
}

impl Tri {
    pub(super) fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Yes, Self::Yes) => Self::Yes,
            _ => Self::Maybe,
        }
    }
}

pub(super) fn split_selector_list(selector: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for c in selector.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                if !current.trim().is_empty() {
                    out.push(current.trim().into());
                }
                current.clear();
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    if !current.trim().is_empty() {
        out.push(current.trim().into());
    }
    out
}

pub(super) fn selector_compounds(selector: &str) -> Option<Vec<(String, bool)>> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut bracket = 0usize;
    let mut child = false;
    let mut pending_child = false;
    for c in selector.trim().chars() {
        match c {
            '[' => bracket += 1,
            ']' => bracket = bracket.saturating_sub(1),
            '>' if bracket == 0 => {
                if !current.trim().is_empty() {
                    out.push((current.trim().to_owned(), child));
                    current.clear();
                }
                pending_child = true;
                continue;
            }
            c if c.is_whitespace() && bracket == 0 => {
                if !current.trim().is_empty() {
                    out.push((current.trim().to_owned(), child));
                    current.clear();
                    child = pending_child;
                    pending_child = false;
                }
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    if bracket != 0 {
        return None;
    }
    if !current.trim().is_empty() {
        out.push((current.trim().to_owned(), child || pending_child));
    }
    (!out.is_empty()).then_some(out)
}

pub(super) struct SimpleCompound {
    pub(super) tag: Option<String>,
    pub(super) classes: Vec<String>,
    pub(super) id: Option<String>,
    pub(super) attrs: Vec<(String, Option<String>)>,
}

pub(super) fn parse_simple_compound(compound: &str) -> Option<SimpleCompound> {
    let bytes = compound.as_bytes();
    let mut at = 0usize;
    let mut tag = None;
    if at < bytes.len() && (bytes[at] as char).is_ascii_alphabetic() {
        let start = at;
        while at < bytes.len() && (bytes[at] as char).is_ascii_alphanumeric() {
            at += 1;
        }
        tag = Some(compound[start..at].to_ascii_lowercase());
    }
    let mut id = None;
    let mut classes = Vec::new();
    let mut attrs = Vec::new();
    while at < bytes.len() {
        match bytes[at] {
            b'#' | b'.' => {
                let class = bytes[at] == b'.';
                at += 1;
                let start = at;
                while at < bytes.len() && !matches!(bytes[at], b'#' | b'.' | b'[' | b':' | b'*') {
                    at += 1;
                }
                let name = &compound[start..at];
                if name.is_empty() {
                    return None;
                }
                if class {
                    classes.push(name.to_owned());
                } else {
                    id = Some(name.to_owned());
                }
            }
            b'[' => {
                at += 1;
                let start = at;
                while at < bytes.len() && bytes[at] != b']' {
                    at += 1;
                }
                if at >= bytes.len() {
                    return None;
                }
                let inner = compound[start..at].trim();
                at += 1;
                if let Some((name, raw)) = inner.split_once('=') {
                    let raw = raw
                        .trim()
                        .trim_start_matches(['"', '\''])
                        .trim_end_matches(['"', '\'']);
                    attrs.push((name.trim().to_ascii_lowercase(), Some(raw.to_owned())));
                } else if !inner.is_empty() {
                    attrs.push((inner.to_ascii_lowercase(), None));
                } else {
                    return None;
                }
            }
            b'*' => at += 1,
            _ => return None,
        }
    }
    Some(SimpleCompound {
        tag,
        classes,
        id,
        attrs,
    })
}
