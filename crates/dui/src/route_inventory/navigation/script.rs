//! Keep source offsets when excluding strings and comments from call matching.
use super::{Edges, opaque};
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

fn quote_end(text: &[u8], start: usize, interpolate: bool) -> usize {
    let mut i = start + 1;
    while i < text.len() {
        if text[i] == b'\\' {
            i += 2;
            continue;
        }
        if interpolate && text[start] == b'`' && text[i..].starts_with(b"${") {
            i = braces(text, i + 1);
            continue;
        }
        if text[i] == text[start] {
            return i + 1;
        }
        i += 1;
    }
    text.len()
}
fn skip(bytes: &[u8], i: usize, interpolate: bool) -> Option<usize> {
    if matches!(bytes[i], b'\'' | b'"' | b'`') {
        return Some(quote_end(bytes, i, interpolate));
    }
    if bytes[i..].starts_with(b"//") {
        return Some(
            bytes[i..]
                .iter()
                .position(|b| *b == b'\n')
                .map_or(bytes.len(), |n| n + i),
        );
    }
    if bytes[i..].starts_with(b"/*") {
        return Some(
            bytes[i + 2..]
                .windows(2)
                .position(|s| s == b"*/")
                .map_or(bytes.len(), |n| n + i + 4),
        );
    }
    None
}
fn braces(bytes: &[u8], start: usize) -> usize {
    let mut depth = 0;
    let mut i = start;
    while i < bytes.len() {
        if let Some(end) = skip(bytes, i, true) {
            i = end;
            continue;
        }
        if bytes[i] == b'{' {
            depth += 1;
        }
        if bytes[i] == b'}' {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
        i += 1;
    }
    bytes.len()
}
pub(super) fn brace_end(source: &str, i: usize) -> usize {
    braces(source.as_bytes(), i)
}
fn masked(text: &str) -> String {
    let mut bytes = text.as_bytes().to_owned();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(end) = skip(&bytes, i, false) {
            for b in &mut bytes[i..end] {
                if *b != b'\n' {
                    *b = b' ';
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    String::from_utf8(bytes).expect("masked complete string spans")
}
fn call_end(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let mut depth = 0;
    let mut i = start;
    while i < bytes.len() {
        if matches!(bytes[i], b'\'' | b'"' | b'`') {
            i = quote_end(bytes, i, false);
            continue;
        }
        if bytes[i] == b'(' {
            depth += 1;
        }
        if bytes[i] == b')' {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
        i += 1;
    }
    start + 1
}
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"import\s*\{([^}]+)\}\s*from\s*["']\$app/navigation["']"#).expect("named")
});
static NAMESPACE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"import\s*\*\s*as\s+([A-Za-z_$][A-Za-z_0-9$]*)\s+from\s*["']\$app/navigation["']"#)
        .expect("namespace")
});
static STANDARD: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    [
 r"(?-u:\bwindow\s*\.\s*)?(?-u:\b)location\s*\.\s*(?:assign|replace)\s*\(",
 r"(?-u:\bwindow\s*\.\s*)?(?-u:\b)location\s*\.\s*href\s*=",
 r"(?-u:\bwindow\s*\.\s*)?(?-u:\b)history\s*\.\s*(?:pushState|replaceState)\s*\(",
 r"(?-u:\bthis\s*\.\s*)?(?:[A-Za-z_$][A-Za-z_0-9$]*)?[Rr]outer\s*\.\s*(?:navigate|navigateByUrl)\s*\("
].map(|s|Regex::new(s).expect("navigation call"))
});
impl Edges<'_> {
    pub(super) fn calls(&mut self, file: &str, source: &str, range: Range<usize>, svelte: bool) {
        let base = range.start;
        let code = &source[range];
        let mask = masked(code);
        let mut found = vec![];
        let mut scan = |pattern: &Regex, local: bool| {
            for m in pattern.find_iter(&mask) {
                if local && mask[..m.start()].ends_with('.') {
                    continue;
                }
                let mut end = m.end();
                if m.as_str().ends_with('(') {
                    end = call_end(code, end - 1);
                } else if mask[end..].starts_with('=') {
                    continue;
                } else {
                    end += code[end..].find([';', '\n']).unwrap_or(code.len() - end);
                }
                found.push((m.start(), end));
            }
        };
        for pattern in &STANDARD[..if svelte { 3 } else { 4 }] {
            scan(pattern, false);
        }
        if svelte {
            for m in NAMED.captures_iter(code) {
                for item in m[1].split(',') {
                    let words = item.split_whitespace().collect::<Vec<_>>();
                    let words = words.strip_prefix(&["type"]).unwrap_or(&words);
                    let local = match words {
                        ["goto"] => "goto",
                        ["goto", "as", local] => local,
                        _ => continue,
                    };
                    if let Ok(pattern) =
                        Regex::new(&format!(r"(?-u:\b){}\s*\(", regex::escape(local)))
                    {
                        scan(&pattern, true);
                    }
                }
            }
            for m in NAMESPACE.captures_iter(code) {
                if let Ok(pattern) = Regex::new(&format!(
                    r"(?-u:\b){}\s*\.\s*goto\s*\(",
                    regex::escape(&m[1])
                )) {
                    scan(&pattern, false);
                }
            }
        }
        found.sort_unstable();
        let mut last = 0;
        for (start, end) in found {
            if start < last {
                continue;
            }
            self.add(
                "navigate",
                opaque(&code[start..end]),
                file,
                source,
                base + start,
                base + end,
            );
            last = end;
        }
    }
}
pub(super) struct Decorator {
    pub body: Range<usize>,
    pub inline: Option<Range<usize>>,
    pub url: Option<String>,
}
static EXPORTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bexport\s*\{([^}]*)\}").expect("exports"));
static COMPONENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"@Component\s*\(\s*\{").expect("component"));
static CLASS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*,?\s*\)\s*(export\s+)?(default\s+)?(?:abstract\s+)?class\b(?:\s+([\w$]+))?\s*(?:extends\s+[\w$.]+\s*)?(?:implements\s+[\w$.,\s]+)?\{").expect("class")
});
static KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\s*(?:([\w$]+)|"([\w$]+)"|'([\w$]+)')\s*:\s*"#).expect("key"));
pub(super) fn decorator(source: &str, requested: &str) -> Option<Decorator> {
    let mask = masked(source);
    let mut aliases = Vec::new();
    for m in EXPORTS.captures_iter(&mask) {
        if mask[m.get(0)?.end()..]
            .trim_start()
            .strip_prefix("from")
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
        {
            continue;
        }
        for entry in m.get(1)?.as_str().split(',') {
            let parts = entry.split_whitespace().collect::<Vec<_>>();
            match parts.as_slice() {
                [name] if *name == requested => aliases.push(*name),
                [name, "as", alias] if *alias == requested => aliases.push(*name),
                _ => {}
            }
        }
    }
    let mut chosen = None;
    for m in COMPONENT.find_iter(&mask) {
        let end = brace_end(source, m.end() - 1);
        let Some(class) = CLASS.captures(&mask[end..]) else {
            continue;
        };
        let name = class.get(3).map_or("", |n| n.as_str());
        let direct = class.get(1).is_some()
            && (if class.get(2).is_some() {
                "default"
            } else {
                name
            }) == requested;
        if !direct && !aliases.contains(&name) {
            continue;
        }
        if chosen.is_some() {
            return None;
        }
        chosen = Some((m.end(), end - 1, end + class.get(0)?.end() - 1));
    }
    let (base, end, start) = chosen?;
    let mut out = Decorator {
        body: start..brace_end(source, start),
        url: None,
        inline: None,
    };
    let mut offset = base;
    let mut depth = 0;
    for (i, c) in mask[base..end]
        .bytes()
        .chain(std::iter::once(b','))
        .enumerate()
    {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                let member = &source[offset..base + i];
                let origin = offset;
                offset = base + i + 1;
                let Some(key) = KEY.captures(member) else {
                    let id = member.trim();
                    if !matches!(id, "template" | "templateUrl")
                        && id
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$'))
                    {
                        continue;
                    }
                    out.url = None;
                    out.inline = None;
                    continue;
                };
                let name = key.iter().skip(1).flatten().next()?.as_str();
                match name {
                    "template" => out.inline = None,
                    "templateUrl" => out.url = None,
                    _ => continue,
                }
                let pos = key.get(0)?.end();
                let raw = member[pos..].trim_end();
                let Some(value) = super::literal(raw) else {
                    continue;
                };
                if name == "templateUrl" {
                    out.url = Some(value);
                } else {
                    out.inline = Some(origin + pos + 1..origin + pos + raw.len() - 1);
                }
            }
            _ => {}
        }
    }
    Some(out)
}
