//! Parse the supported Pango subset without normalizing UTF-16 payloads.
use super::*;
// Built-in tags reuse their declaration pair across calls. The larger and
// smaller span sizes also reference the corresponding tag's length object.
fn shared(name: &str, make: impl FnOnce() -> Option<Js>) -> Option<Js> {
    let cache = builtins::lasting("markup", || Ok(fresh())).ok()?;
    let key = text(name);
    if own(cache, key) {
        return Some(get(cache, key));
    }
    let value = make()?;
    define(cache, key, value);
    Some(value)
}
fn size(s: &str) -> Option<Js> {
    let percent = |n| {
        object([
            ("kind", text("length")),
            ("value", numeric(n)),
            ("unit", text("percent")),
        ])
    };
    match s {
        "larger" => return shared(s, || Some(percent(100. * 1.2))),
        "smaller" => return shared(s, || Some(percent(100. / 1.2))),
        _ => {}
    }
    let number = s
        .strip_suffix("pt")
        .or_else(|| s.strip_suffix('%'))
        .unwrap_or(s);
    if number.is_empty()
        || number.starts_with('.')
        || number.ends_with('.')
        || !number.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return None;
    }
    let value = number.parse::<f64>().ok()?;
    Some(if s.ends_with('%') {
        percent(value)
    } else {
        numeric(value * (96. / 72.) * if s.ends_with("pt") { 1. } else { 1. / 1024. })
    })
}
fn weight(s: &str) -> Option<f64> {
    Some(match s {
        "ultralight" => 200.,
        "light" => 300.,
        "normal" => 400.,
        "bold" => 700.,
        "ultrabold" => 800.,
        "heavy" => 900.,
        _ if s.bytes().all(|b| b.is_ascii_digit()) => s.parse().ok()?,
        _ => return None,
    })
}
fn attribute(name: &str, raw: Js) -> Option<Js> {
    let value = string_value(raw);
    let (key, v) = match name {
        "font_family" | "face" => ("fontFamily", raw),
        "font_weight" | "weight" => ("fontWeight", numeric(weight(&value)?)),
        "font_style" | "style" if matches!(value.as_str(), "normal" | "oblique" | "italic") => {
            ("fontStyle", raw)
        }
        "font_size" | "size" => ("fontSize", size(&value)?),
        "foreground" | "color" | "fgcolor" | "background" | "bgcolor" => {
            let digits = value.strip_prefix('#')?;
            if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let key = if matches!(name, "background" | "bgcolor") {
                "backgroundColor"
            } else {
                "color"
            };
            (
                key,
                object([
                    ("kind", text("color")),
                    ("value", text(&value.to_ascii_lowercase())),
                ]),
            )
        }
        "underline" | "strikethrough" => (
            "textDecorationLine",
            text(match (name, value.as_str()) {
                ("underline", "none") | ("strikethrough", "false") => "none",
                ("underline", "single") => "underline",
                ("strikethrough", "true") => "line-through",
                _ => return None,
            }),
        ),
        _ => return None,
    };
    Some(list(&[text(key), v]))
}
fn tag(name: &str) -> Option<Js> {
    let (key, v) = match name {
        "b" => ("fontWeight", numeric(700.)),
        "i" => ("fontStyle", text("italic")),
        "s" => ("textDecorationLine", text("line-through")),
        "tt" => ("fontFamily", text("monospace")),
        "u" => ("textDecorationLine", text("underline")),
        "big" => ("fontSize", size("larger")?),
        "small" => ("fontSize", size("smaller")?),
        _ => return None,
    };
    Some(list(&[text(key), v]))
}
struct Input {
    value: Js,
    units: Vec<u16>,
    i: usize,
}
impl Input {
    fn here(&self) -> Option<char> {
        char::from_u32(u32::from(*self.units.get(self.i)?)).or(Some(char::REPLACEMENT_CHARACTER))
    }
    fn take(&mut self, c: char) -> bool {
        if self.here() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn spaces(&mut self) -> bool {
        let start = self.i;
        while self
            .here()
            .is_some_and(|c| c == '\u{feff}' || c.is_whitespace() && c != '\u{85}')
        {
            self.i += 1
        }
        start != self.i
    }
    fn name(&mut self, attr: bool) -> Option<String> {
        let mut name = String::new();
        while let Some(c) = self
            .here()
            .filter(|c| c.is_ascii_lowercase() || attr && *c == '_')
        {
            name.push(c);
            self.i += 1
        }
        (!name.is_empty()).then_some(name)
    }
    fn part(&self, start: usize) -> Js {
        slice(self.value, start as f64, self.i as f64)
    }
    fn attributes(&mut self, tag: &str, closing: bool) -> Option<Js> {
        let out = list(&[list(&[text("display"), text("inline")])]);
        let span = tag == "span";
        if !closing && !span && tag != "markup" {
            append(out, shared(tag, || self::tag(tag))?)
        }
        loop {
            let gap = self.spaces();
            if self.take('>') {
                return Some(out);
            }
            if !gap || !closing && !span && tag != "markup" {
                return None;
            }
            let name = self.name(true)?;
            self.spaces();
            if !self.take('=') {
                return None;
            }
            self.spaces();
            let quote = self.here().filter(|c| matches!(c, '\'' | '"'))?;
            self.i += 1;
            let start = self.i;
            while self.here()? != quote {
                self.i += 1
            }
            if span && !closing {
                append(out, attribute(&name, self.part(start))?)
            }
            self.i += 1;
        }
    }
    fn characters(&mut self) -> Option<Js> {
        let parts = array();
        let mut start = self.i;
        while self.here().is_some() && self.here() != Some('<') {
            if self.here() != Some('&') {
                self.i += 1;
                continue;
            }
            let before = self.part(start);
            let amp = self.i;
            self.i += 1;
            let number = self.take('#');
            let hex = number && (self.take('x') || self.take('X'));
            let mut body = String::new();
            while let Some(c) = self.here().filter(|c| {
                if hex {
                    c.is_ascii_hexdigit()
                } else if number {
                    c.is_ascii_digit()
                } else {
                    c.is_ascii_alphanumeric() || *c == '_'
                }
            }) {
                body.push(c);
                self.i += 1
            }
            if body.is_empty() || !self.take(';') {
                self.i = amp + 1;
                continue;
            }
            let unit = if number {
                let code = u32::from_str_radix(&body, if hex { 16 } else { 10 }).ok()?;
                if code > 0x10ffff {
                    return None;
                }
                code_point(code)
            } else {
                text(match body.as_str() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => return None,
                })
            };
            append(parts, before);
            append(parts, unit);
            start = self.i;
        }
        append(parts, self.part(start));
        builtins::method(parts, "join", &[text("")]).ok()
    }
    fn parse(&mut self) -> Option<Js> {
        let root = array();
        let mut open = vec![(String::new(), root)];
        while self.i < self.units.len() {
            let children = open.last()?.1;
            if !self.take('<') {
                append(children, self.characters()?);
                continue;
            }
            let closing = self.take('/');
            let name = self.name(false)?;
            let declares = self.attributes(&name, closing)?;
            if closing {
                if open.pop()?.0 != name {
                    return None;
                }
            } else {
                let inner = array();
                append(
                    children,
                    object([
                        ("type", text(&name)),
                        ("declares", declares),
                        ("children", inner),
                    ]),
                );
                open.push((name, inner))
            }
        }
        (open.len() == 1).then_some(root)
    }
}
pub(super) fn read(value: Js) -> Js {
    let unit = |i| builtins::method(value, "charCodeAt", &[numeric(f64::from(i))]);
    let units = (0..length(value)).map(|i| Ok(as_number(unit(i)?) as u16));
    let Ok(units) = units.collect::<Result<_, Js>>() else {
        return NONE;
    };
    Input { value, units, i: 0 }.parse().unwrap_or(NONE)
}
