use super::{Edges, literal, opaque, router_link, script::brace_end};
use regex::Regex;
use std::ops::Range;

#[derive(PartialEq)]
enum Kind {
    Plain,
    Shorthand,
    Spread,
    Braced,
    Boolean,
}
struct Attr<'a> {
    name: String,
    kind: Kind,
    value: &'a str,
    span: Range<usize>,
}
fn skip(text: &str, i: usize) -> usize {
    text.len() - text[i..].trim_start().len()
}
fn attrs(text: &str, mut i: usize, svelte: bool) -> (usize, Vec<Attr<'_>>) {
    let mut attrs = vec![];
    while i < text.len() {
        i = skip(text, i);
        if i == text.len() {
            break;
        }
        if text[i..].starts_with("/>") {
            i += 2;
            break;
        }
        if text[i..].starts_with('>') {
            i += 1;
            break;
        }
        let start = i;
        if svelte && text[i..].starts_with('{') {
            i = brace_end(text, i);
            let raw = &text[start + 1..i];
            let value = raw.strip_suffix('}').unwrap_or(raw).trim();
            let kind = if value.starts_with("...") {
                Kind::Spread
            } else {
                Kind::Shorthand
            };
            attrs.push(Attr {
                name: value.to_ascii_lowercase(),
                value,
                span: start..i,
                kind,
            });
            continue;
        }
        let end = text[i..]
            .find(|c: char| c.is_whitespace() || matches!(c, '=' | '/' | '>'))
            .map_or(text.len(), |n| i + n);
        if end == i {
            i += 1;
            continue;
        }
        let name = text[i..end].to_ascii_lowercase();
        i = skip(text, end);
        let (kind, value) = if text[i..].starts_with('=') {
            i = skip(text, i + 1);
            let Some(first) = text[i..].chars().next() else {
                break;
            };
            if matches!(first, '\'' | '"') {
                let from = i + 1;
                let end = text[from..].find(first).map_or(text.len(), |n| from + n);
                i = (end + 1).min(text.len());
                (Kind::Plain, &text[from..end])
            } else if svelte && first == '{' {
                let from = i + 1;
                i = brace_end(text, i);
                let raw = &text[from..i];
                (Kind::Braced, raw.strip_suffix('}').unwrap_or(raw).trim())
            } else {
                let from = i;
                i = text[i..]
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .map_or(text.len(), |n| i + n);
                (Kind::Plain, &text[from..i])
            }
        } else {
            (Kind::Boolean, "")
        };
        attrs.push(Attr {
            name,
            kind,
            value,
            span: start..i,
        });
    }
    (i, attrs)
}

impl Edges<'_> {
    pub(super) fn markup(
        &mut self,
        file: &str,
        full: &str,
        range: Range<usize>,
        svelte: bool,
    ) -> Vec<Range<usize>> {
        let base = range.start;
        let text = &full[range];
        let mut scripts = vec![];
        let mut i = 0;
        while let Some(at) = text[i..].find(|c| c == '<' || (svelte && c == '{')) {
            i += at;
            if text[i..].starts_with('{') {
                i = brace_end(text, i);
                continue;
            }
            if text[i..].starts_with("<!--") {
                i = text[i + 4..].find("-->").map_or(text.len(), |n| i + n + 7);
                continue;
            }
            i += 1;
            if !text.as_bytes().get(i).is_some_and(u8::is_ascii_alphabetic) {
                continue;
            }
            let start = i;
            while text
                .as_bytes()
                .get(i)
                .is_some_and(|c| c.is_ascii_alphanumeric() || b":_-".contains(c))
            {
                i += 1;
            }
            let name = &text[start..i];
            let lower = name.to_ascii_lowercase();
            let (end, attrs) = attrs(text, i, svelte);
            i = end;
            if (!svelte || name == lower)
                && matches!(
                    lower.as_str(),
                    "script"
                        | "style"
                        | "textarea"
                        | "title"
                        | "iframe"
                        | "xmp"
                        | "noembed"
                        | "noframes"
                )
            {
                let close = Regex::new(&format!(r"(?i)</{lower}\s*>")).expect("raw tag");
                let found = close.find_at(text, i);
                if lower == "script" {
                    scripts.push(base + i..base + found.map_or(text.len(), |m| m.start()));
                }
                i = found.map_or(text.len(), |m| m.end());
                continue;
            }
            let router = (!svelte)
                .then(|| {
                    attrs.iter().find(|a| {
                        matches!(
                            a.name.as_str(),
                            "routerlink" | "[routerlink]" | "bind-routerlink"
                        )
                    })
                })
                .flatten();
            let anchor = matches!(if svelte { name } else { &lower }, "a" | "area");
            let Some(attr) = router.or_else(|| {
                attrs.iter().find(|a| {
                    anchor
                        && (a.name == "href"
                            || (!svelte
                                && matches!(
                                    a.name.as_str(),
                                    "[href]" | "[attr.href]" | "bind-href"
                                )))
                })
            }) else {
                continue;
            };
            let start = attr.span.start;
            let spread = attrs
                .iter()
                .find(|a| a.kind == Kind::Spread && a.span.start >= attr.span.end);
            let end = spread.map_or(attr.span.end, |a| a.span.end);
            let raw = &text[start..end];
            let target = if spread.is_some() || attr.kind == Kind::Shorthand {
                Some(opaque(raw))
            } else if attr.kind == Kind::Braced
                || !matches!(attr.name.as_str(), "href" | "routerlink")
            {
                let parsed = if router.is_some() {
                    router_link(attr.value)
                } else {
                    literal(attr.value)
                };
                parsed.map_or_else(|| Some(opaque(raw)), |p| self.routes.target(&p, raw))
            } else if attr.value.contains(if svelte { "{" } else { "{{" })
                && attr.value.contains(if svelte { "}" } else { "}}" })
            {
                Some(opaque(raw))
            } else {
                self.routes.target(attr.value, raw)
            };
            if let Some(target) = target {
                self.add("link", target, file, full, base + start, base + end);
            }
        }
        scripts
    }
}
