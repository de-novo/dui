//! Media queries (Media Queries standard, levels 4 and 5), as a page asks them.
use super::missing;
use super::value::Answer;

/// What the queries are about. The host gives a keyword for each preference of the reader, and
/// whether the bare name of the feature matches.
pub struct Screen<'a> {
    pub width: f64,
    pub height: f64,
    pub chosen: &'a [(String, String, bool)],
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Word(String),
    Number(f64, String),
    /// Brackets and signs. A function has its name before the bracket.
    Open(String),
    Sign(char),
}
use Token::{Number, Open, Sign, Word};

/// A text and whether it matches. `None` is unknown.
type Part = (String, Option<bool>);

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut all = Vec::new();
    let mut rest = text.trim_ascii_start();
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_' || !c.is_ascii();
    while let Some(c) = rest.chars().next() {
        let number = rest
            .find(|c: char| !matches!(c, '0'..='9' | '.' | '+' | '-'))
            .unwrap_or(rest.len());
        let value = rest[..number]
            .parse::<f64>()
            .ok()
            .filter(|_| !rest[..number].ends_with('.'));
        if let Some(value) = value {
            rest = &rest[number..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphabetic() || c == '%'))
                .unwrap_or(rest.len());
            all.push(Number(value, rest[..end].to_ascii_lowercase()));
            rest = &rest[end..];
        } else if is_name(c) {
            let end = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
            let word = rest[..end].to_ascii_lowercase();
            rest = &rest[end..];
            if let Some(after) = rest.strip_prefix('(') {
                rest = after;
                all.push(Open(word));
            } else {
                all.push(Word(word));
            }
        } else {
            rest = &rest[c.len_utf8()..];
            match c {
                '(' => all.push(Open(String::new())),
                '"' | '\'' | '\\' | '{' | '}' | '[' | ']' | ';' | '!' => return None,
                _ => all.push(Sign(c)),
            }
        }
        rest = rest.trim_ascii_start();
    }
    Some(all)
}

/// The text of the queries in its normal form, and whether one of them matches.
pub fn matches(text: &str, screen: &Screen) -> Answer<(String, bool)> {
    if text.trim_ascii().is_empty() {
        return Ok((String::new(), true));
    }
    let mut all = Vec::new();
    let mut found = false;
    for query in split(text) {
        let tokens = tokens(query);
        if let Some(Open(name)) = tokens
            .iter()
            .flatten()
            .find(|token| matches!(token, Open(name) if UNBUILT.contains(&name.as_str())))
        {
            return missing(&format!("{name}() in a media query"));
        }
        let (own, matched) = tokens
            .and_then(|tokens| {
                Reader {
                    tokens: &tokens,
                    screen,
                }
                .query()
            })
            .unwrap_or_else(|| ("not all".into(), Some(false)));
        found |= matched == Some(true);
        all.push(own);
    }
    Ok((all.join(", "), found))
}
/// The parts between the commas that are in no bracket.
pub fn split(text: &str) -> Vec<&str> {
    let mut depth = 0;
    text.split(move |c| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        c == ',' && depth == 0
    })
    .collect()
}

struct Reader<'a> {
    tokens: &'a [Token],
    screen: &'a Screen<'a>,
}
impl Reader<'_> {
    fn next(&mut self) -> Option<Token> {
        let (first, rest) = self.tokens.split_first()?;
        self.tokens = rest;
        Some(first.clone())
    }
    fn word(&mut self, word: &str) -> bool {
        let found = matches!(self.tokens.first(), Some(Word(own)) if own == word);
        if found {
            self.tokens = &self.tokens[1..];
        }
        found
    }
    fn query(mut self) -> Option<Part> {
        let start = self.tokens;
        let not = self.word("not");
        let before = if not {
            "not "
        } else if self.word("only") {
            "only "
        } else {
            ""
        };
        let Some(Word(kind)) = self.tokens.first().cloned() else {
            self.tokens = start;
            let own = self.condition(true)?;
            return self.tokens.is_empty().then_some(own);
        };
        self.next();
        if ["and", "or", "not", "only", "layer"].contains(&kind.as_str()) {
            return None;
        }
        let mut text = format!("{before}{kind}");
        let mut matched = Some(kind == "all" || kind == "screen");
        if self.word("and") {
            let (own, inner) = self.condition(false)?;
            let hidden = kind == "all" && before.is_empty();
            text = if hidden {
                own
            } else {
                format!("{text} and {own}")
            };
            matched = both(matched, inner);
        }
        self.tokens.is_empty().then_some((
            text,
            if not {
                matched.map(|own| !own)
            } else {
                matched
            },
        ))
    }
    fn condition(&mut self, or: bool) -> Option<Part> {
        if self.word("not") {
            let (text, matched) = self.inside()?;
            return Some((format!("not {text}"), matched.map(|own| !own)));
        }
        let (mut text, mut matched) = self.inside()?;
        for (word, may) in [("and", true), ("or", or)] {
            if !may || !matches!(self.tokens.first(), Some(Word(own)) if own == word) {
                continue;
            }
            while self.word(word) {
                let (own, next) = self.inside()?;
                text = format!("{text} {word} {own}");
                matched = if word == "and" {
                    both(matched, next)
                } else {
                    both(matched.map(|own| !own), next.map(|own| !own)).map(|own| !own)
                };
            }
            break;
        }
        Some((text, matched))
    }
    /// What is in one pair of brackets.
    fn inside(&mut self) -> Option<Part> {
        let Some(Open(function)) = self.next() else {
            return None;
        };
        let mut depth = 1;
        let end = self.tokens.iter().position(|token| {
            match token {
                Open(_) => depth += 1,
                Sign(')') => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        // The end of the text closes every bracket.
        let (own, rest) = self.tokens.split_at(end.unwrap_or(self.tokens.len()));
        self.tokens = rest.get(1..).unwrap_or_default();
        let known = function.is_empty().then(|| {
            let mut inner = Reader {
                tokens: own,
                screen: self.screen,
            };
            let nested = inner.condition(true).filter(|_| inner.tokens.is_empty());
            nested.or_else(|| self.screen.feature(own))
        });
        let (text, matched) = known.flatten().unwrap_or_else(|| (written(own), None));
        Some((format!("{function}({text})"), matched))
    }
}
fn both(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    }
}
fn written(tokens: &[Token]) -> String {
    let mut out = String::new();
    for token in tokens {
        let text = match token {
            Word(text) => text.clone(),
            Number(value, unit) => format!("{value}{unit}"),
            Open(name) => format!("{name}("),
            Sign(sign) => sign.to_string(),
        };
        let tight = [':', ')', ','].iter().any(|sign| text.starts_with(*sign));
        let joined = out.ends_with(['<', '>']) && text == "=";
        if !(out.is_empty() || out.ends_with('(') || tight || joined) {
            out.push(' ');
        }
        out.push_str(&text);
    }
    out
}

/// The functions of a calculation that `Sum` does not have.
const UNBUILT: [&str; 17] = [
    "round", "mod", "rem", "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "pow", "sqrt",
    "hypot", "log", "exp", "abs", "sign",
];
/// A calculation (CSS Values standard, "mathematical expressions"). Each part is a number and how
/// often it has a unit: `2 * 3px` has it once.
struct Sum<'a> {
    tokens: &'a [Token],
    unit: &'a dyn Fn(&str) -> Option<f64>,
}
impl Sum<'_> {
    fn next(&mut self) -> Option<&Token> {
        let (first, rest) = self.tokens.split_first()?;
        self.tokens = rest;
        Some(first)
    }
    fn sum(&mut self) -> Option<(f64, i32)> {
        let mut all = self.product()?;
        loop {
            // A minus alone is a word for `tokens`.
            let sign = match self.tokens.first() {
                Some(Sign('+')) => 1.0,
                Some(Word(minus)) if minus == "-" => -1.0,
                _ => return Some(all),
            };
            self.next();
            let (value, units) = self.product()?;
            if units != all.1 {
                return None;
            }
            all.0 += sign * value;
        }
    }
    fn product(&mut self) -> Option<(f64, i32)> {
        let mut all = self.part()?;
        while let Some(Sign(sign @ ('*' | '/'))) = self.tokens.first().cloned() {
            self.next();
            let (value, units) = self.part()?;
            all = if sign == '*' {
                (all.0 * value, all.1 + units)
            } else {
                (all.0 / value, all.1 - units)
            };
        }
        Some(all)
    }
    fn part(&mut self) -> Option<(f64, i32)> {
        let unit = self.unit;
        let name = match self.next()? {
            Number(value, own) if own.is_empty() => return Some((*value, 0)),
            Number(value, own) => return Some((value * unit(own)?, 1)),
            Open(name) => name.clone(),
            Word(_) | Sign(_) => return None,
        };
        let mut all = vec![self.sum()?];
        while let Some(Sign(',')) = self.tokens.first() {
            self.next();
            all.push(self.sum()?);
        }
        // The end of the text closes every bracket.
        if !matches!(self.next(), None | Some(Sign(')'))) || all.iter().any(|own| own.1 != all[0].1)
        {
            return None;
        }
        let units = all[0].1;
        let all: Vec<_> = all.into_iter().map(|own| own.0).collect();
        let value = match (name.as_str(), &all[..]) {
            ("" | "calc", [value]) => *value,
            ("min", all) => all.iter().copied().fold(f64::INFINITY, f64::min),
            ("max", all) => all.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            ("clamp", [min, value, max]) => value.min(*max).max(*min),
            _ => return None,
        };
        Some((value, units))
    }
}

const RANGES: &[&str] = &[
    "width",
    "height",
    "device-width",
    "device-height",
    "aspect-ratio",
    "device-aspect-ratio",
    "resolution",
    "color",
    "color-index",
    "monochrome",
    "pixel-ratio",
];
/// The other features, with the word that is true here and the word that a bare name denies.
const FIXED: &[(&str, &str, &str)] = &[
    ("color-gamut", "srgb", ""),
    ("display-mode", "browser", ""),
    ("dynamic-range", "standard", ""),
    ("inverted-colors", "none", "none"),
    ("overflow-block", "scroll", "none"),
    ("overflow-inline", "scroll", "none"),
    ("prefers-reduced-data", "no-preference", "no-preference"),
    (
        "prefers-reduced-transparency",
        "no-preference",
        "no-preference",
    ),
    ("scan", "progressive", ""),
    ("scripting", "enabled", "none"),
    ("update", "fast", "none"),
    ("video-color-gamut", "srgb", ""),
    ("video-dynamic-range", "standard", ""),
];
/// All words of the features that have a fixed answer or one from the host.
fn words(name: &str) -> Option<&'static str> {
    Some(match name {
        "any-hover" | "hover" => "none hover",
        "any-pointer" | "pointer" => "none coarse fine",
        "color-gamut" | "video-color-gamut" => "srgb p3 rec2020",
        "display-mode" => {
            "fullscreen standalone minimal-ui browser window-controls-overlay picture-in-picture"
        }
        "dynamic-range" | "video-dynamic-range" => "standard high",
        "forced-colors" => "none active",
        "inverted-colors" => "none inverted",
        "orientation" => "portrait landscape",
        "overflow-block" => "none scroll paged",
        "overflow-inline" => "none scroll",
        "prefers-color-scheme" => "light dark",
        "prefers-contrast" => "no-preference more less custom",
        "prefers-reduced-data" | "prefers-reduced-motion" | "prefers-reduced-transparency" => {
            "no-preference reduce"
        }
        "scan" => "interlace progressive",
        "scripting" => "none initial-only enabled",
        "update" => "none slow fast",
        _ => return None,
    })
}

impl Screen<'_> {
    fn feature(&self, tokens: &[Token]) -> Option<Part> {
        let text = written(tokens);
        let done = |matched| Some((text.clone(), Some(matched)));
        if let [Word(name)] = tokens {
            let name = alias(name).0;
            if let Some(range) = self.range(name) {
                return done(range != 0.0);
            }
            return match name {
                "grid" => done(false),
                "-webkit-transform-3d" | "orientation" => done(true),
                _ => done(self.word(name)?.1),
            };
        }
        if let [Word(name), Sign(':'), value @ ..] = tokens {
            let (name, prefix) = alias(name);
            if let Some(own) = self.range(name) {
                let value = self.value(name, value)?;
                return done(match prefix {
                    "min" => own >= value - step(name),
                    "max" => own <= value + step(name),
                    _ => (own - value).abs() <= step(name),
                });
            }
            return match (name, value) {
                _ if !prefix.is_empty() => None,
                ("grid", [Number(value, unit)]) if unit.is_empty() => done(*value == 0.0),
                ("-webkit-transform-3d", [Number(value, unit)]) if unit.is_empty() => {
                    done(*value == 1.0)
                }
                ("orientation", [Word(value)])
                    if words(name)?.split(' ').any(|word| word == value) =>
                {
                    done((value == "portrait") == (self.height >= self.width))
                }
                (_, [Word(value)]) if words(name)?.split(' ').any(|word| word == value) => {
                    done(self.word(name)?.0 == value)
                }
                _ => None,
            };
        }
        self.compared(tokens).and_then(done)
    }
    /// `width >= 600px` and `400px < width <= 700px`.
    fn compared(&self, tokens: &[Token]) -> Option<bool> {
        let at = tokens
            .iter()
            .position(|token| matches!(token, Word(name) if self.range(name).is_some()))?;
        let Word(name) = &tokens[at] else { return None };
        let own = self.range(name)?;
        let (before, after) = (&tokens[..at], &tokens[at + 1..]);
        let sign = |tokens: &[Token]| match tokens {
            [Sign('=')] => Some((true, None)),
            [Sign(sign @ ('<' | '>'))] => Some((false, Some(*sign))),
            [Sign(sign @ ('<' | '>')), Sign('=')] => Some((true, Some(*sign))),
            _ => None,
        };
        let signs = |tokens: &[Token]| {
            tokens
                .iter()
                .filter(|token| matches!(token, Sign('<' | '>' | '=')))
                .count()
        };
        let compare = |a: f64, (equal, sign): (bool, Option<char>), b: f64| match sign {
            Some('<') => a < b || equal && a <= b + step(name),
            Some(_) => a > b || equal && a >= b - step(name),
            None => (a - b).abs() <= step(name),
        };
        let mut matched = true;
        let mut seen = Vec::new();
        if !before.is_empty() {
            let (value, own_sign) = before.split_at(before.len().checked_sub(signs(before))?);
            let own_sign = sign(own_sign)?;
            matched &= compare(self.value(name, value)?, own_sign, own);
            seen.push(own_sign.1);
        }
        if !after.is_empty() {
            let (own_sign, value) = after.split_at(signs(after));
            let own_sign = sign(own_sign)?;
            matched &= compare(own, own_sign, self.value(name, value)?);
            seen.push(own_sign.1);
        }
        match seen[..] {
            [_] => Some(matched),
            [Some(a), Some(b)] if a == b => Some(matched),
            _ => None,
        }
    }
    fn range(&self, name: &str) -> Option<f64> {
        RANGES.contains(&name).then_some(match name {
            "width" | "device-width" => self.width,
            "height" | "device-height" => self.height,
            "aspect-ratio" | "device-aspect-ratio" => self.width / self.height,
            "resolution" | "pixel-ratio" => 1.0,
            "color" => 8.0,
            _ => 0.0,
        })
    }
    fn value(&self, name: &str, tokens: &[Token]) -> Option<f64> {
        let is_ratio = name.ends_with("aspect-ratio");
        let is_length = name.ends_with("width") || name.ends_with("height");
        let has_unit = is_length || name == "resolution";
        let one = |tokens| {
            let unit = |unit: &str| match unit {
                _ if is_length => self.length(unit),
                "dppx" | "x" if has_unit => Some(1.0),
                "dpi" if has_unit => Some(1.0 / 96.0),
                "dpcm" if has_unit => Some(2.54 / 96.0),
                _ => None,
            };
            let mut sum = Sum {
                tokens,
                unit: &unit,
            };
            // Without `calc` there is one number.
            let (value, units) = sum.part()?;
            let is_zero = is_length && matches!(tokens, [Number(0.0, _)]);
            let fits = units == i32::from(has_unit) || is_zero;
            (fits && sum.tokens.is_empty()).then_some(value)
        };
        match tokens {
            [Word(word)] if name == "resolution" && word == "infinite" => Some(f64::INFINITY),
            [Open(first), ..] if first.is_empty() => None,
            _ if is_ratio => {
                let mut parts = tokens.splitn(2, |token| *token == Sign('/'));
                let a = one(parts.next()?)?;
                parts.next().map_or(Some(a), |b| Some(a / one(b)?))
            }
            _ => one(tokens),
        }
    }
    fn length(&self, unit: &str) -> Option<f64> {
        Some(match unit {
            "px" => 1.0,
            // A query has the initial font.
            "em" | "rem" | "ch" | "ic" => 16.0,
            "ex" => 8.0,
            "in" => 96.0,
            "cm" => 96.0 / 2.54,
            "mm" => 96.0 / 25.4,
            "q" => 96.0 / 101.6,
            "pt" => 96.0 / 72.0,
            "pc" => 16.0,
            "vw" | "svw" | "lvw" | "dvw" | "vi" => self.width / 100.0,
            "vh" | "svh" | "lvh" | "dvh" | "vb" => self.height / 100.0,
            "vmin" => self.width.min(self.height) / 100.0,
            "vmax" => self.width.max(self.height) / 100.0,
            _ => return None,
        })
    }
    /// The word of a feature here and what its bare name gives.
    fn word(&self, name: &str) -> Option<(&str, bool)> {
        if let Some((_, own, bare)) = self.chosen.iter().find(|(own, ..)| own == name) {
            return Some((own, *bare));
        }
        let (_, own, denied) = FIXED.iter().find(|(own, ..)| *own == name)?;
        Some((own, own != denied))
    }
}
/// A tolerance for lengths, as browsers have one: a 64th of a pixel.
fn step(name: &str) -> f64 {
    if name.ends_with("width") || name.ends_with("height") {
        1.0 / 64.0
    } else {
        0.0
    }
}
/// The feature behind a name, and `min` or `max`.
fn alias(name: &str) -> (&str, &str) {
    match name {
        "-webkit-device-pixel-ratio" => ("pixel-ratio", ""),
        "-webkit-min-device-pixel-ratio" => ("pixel-ratio", "min"),
        "-webkit-max-device-pixel-ratio" => ("pixel-ratio", "max"),
        _ => match name.split_once('-') {
            Some((prefix @ ("min" | "max"), rest)) => (rest, prefix),
            _ => (name, ""),
        },
    }
}
