//! Inline styles and the objects of style sheets (CSSOM standard). The rules
//! of a sheet are in `rules.rs`.
use super::computed::{PAIRS, Part, SIDES, number, shorten};
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Dom, Object, computed, dom, illegal, media, missing, tree};
use dui_core::source_model::{LengthUnit, StyleValue};
use dui_css::grammar::invalid_at_parse_time;
use dui_css::property_values::{self, CssPropertyValueFacts};
use dui_css::supports::known_declaration_property;
use std::cell::RefCell;
use std::collections::HashMap;

/// A declaration: its name, its value and whether it is important.
pub type Declaration = (String, (String, bool));

/// `animationName` as `animation-name`.
fn css_name(name: &str) -> String {
    if name == "cssFloat" {
        return "float".into();
    }
    if name.contains('-') {
        return property(name);
    }
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    if out.starts_with("webkit-") {
        out.insert(0, '-');
    }
    canonical(out)
}

/// CSSOM serializes lengths with units and limits integer values.
fn written(name: &str, value: &str) -> String {
    const LENGTHS: &str = " top right bottom left width height min-width min-height max-width \
        max-height margin padding inset gap flex-basis outline outline-width letter-spacing ";
    const BORDERS: &str = " border border-top border-right border-bottom border-left ";
    let is_length = [LENGTHS, BORDERS]
        .iter()
        .any(|names| names.contains(&format!(" {name} ")))
        || ["margin-", "padding-", "inset-"]
            .iter()
            .any(|start| name.starts_with(start))
        || name.starts_with("border-") && (name.ends_with("-width") || name.ends_with("-radius"));
    match name {
        "font-family" => dui_css::value::font_family_parts(value)
            .map_or_else(|| value.into(), |families| families.join(", ")),
        "aspect-ratio" => ratio(value).unwrap_or_else(|| value.into()),
        "color" | "background" | "background-color"
            if value.starts_with('#') || value.starts_with("hsl(") =>
        {
            if let Some(StyleValue::Color { value: hex, .. }) = dui_css::value::color(value)
                && let Some(text) = computed::rgb(&hex)
            {
                return text;
            }
            value.into()
        }
        "background" if value.starts_with("linear-gradient(") => {
            gradient(value).unwrap_or_else(|| value.into())
        }
        "background-color" => computed::perceptual(value).unwrap_or_else(|| value.into()),
        "grid-template-columns" | "grid-template-rows" if value.contains("minmax(") => {
            tracks(value).unwrap_or_else(|| value.into())
        }
        // A transparent background resets every component to its initial value.
        "background" if value.eq_ignore_ascii_case("transparent") => "none".into(),
        "clip-path" | "fill" | "background-image" => {
            url_text(value).unwrap_or_else(|| value.into())
        }
        "transform" => transform_text(value).unwrap_or_else(|| value.into()),
        "translate" => lengths(value, 0),
        // The four lengths of a rectangle can come without commas. A calculation in it stays as given.
        "clip" if value.matches('(').count() == 1 => lengths(value, 1)
            .split([' ', ','])
            .filter(|length| !length.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        _ if SIDES.contains(&name) || name == "border-radius" => {
            let value = if is_length || matches!(name, "border-width" | "border-radius") {
                lengths(value, 0)
            } else {
                value.to_owned()
            };
            // A substitution can expand to several sides. Keep it intact until then.
            if value.contains('/') || value.contains("var(") || value.contains("env(") {
                return value;
            }
            let mut sides: Vec<_> = dui_css::css_text::unquoted_words(&value)
                .into_iter()
                .map(str::to_owned)
                .collect();
            if (2..=4).contains(&sides.len()) {
                shorten(&mut sides);
                sides.join(" ")
            } else {
                value
            }
        }
        _ if is_length => lengths(value, 0),
        // A number alone is the growth: the other two parts have the values of the short form.
        "flex" => match plain_number(value) {
            Some(grow) => format!("{grow} 1 0%"),
            None => value.to_owned(),
        },
        // Before the size, a word for an initial value says nothing.
        "font" => {
            let mut rest = value;
            while let Some(next) = rest.strip_prefix("normal ") {
                rest = next.trim_ascii_start();
            }
            rest.to_owned()
        }
        // An integer has 32 bits.
        "z-index" if value.parse::<f64>().is_ok_and(|n| n > f64::from(i32::MAX)) => {
            i32::MAX.to_string()
        }
        _ => value.to_owned(),
    }
}
/// A text that is one number from zero up, as CSSOM writes it.
fn plain_number(value: &str) -> Option<String> {
    let mut end = 0;
    let read = dui_css::css_text::scan_number(value, &mut end)?;
    (end == value.len() && read >= 0.0).then(|| number(read))
}
/// A single URL token with no CSS escapes, as in a reference to an SVG paint server.
fn url_text(value: &str) -> Option<String> {
    let inner = value.strip_prefix("url(")?;
    if super::sheet::find(inner, ")") != inner.len().checked_sub(1)? {
        return None;
    }
    let body = inner.strip_suffix(')')?.trim_ascii();
    let target = match body.strip_prefix('\'') {
        Some(text) => text.strip_suffix('\'')?,
        None if !body.contains(['(', ')', '\'']) => body,
        None => return None,
    };
    if target.contains(['"', '\\', '\n', '\r', '\x0c']) {
        return None;
    }
    Some(format!(r#"url("{target}")"#))
}

fn gradient(value: &str) -> Option<String> {
    let inner = value.strip_prefix("linear-gradient(")?.strip_suffix(')')?;
    let mut stops = Vec::new();
    for part in dui_css::css_text::split_top_level_commas(inner)? {
        if part.starts_with("rgb(") {
            let end = part.find(')')? + 1;
            let StyleValue::Color { value, .. } = dui_css::value::color(&part[..end])? else {
                return None;
            };
            stops.push(format!("{}{}", computed::rgb(&value)?, &part[end..]));
        } else {
            stops.push(part.to_owned())
        }
    }
    Some(format!("linear-gradient({})", stops.join(", ")))
}

/// The units of zero depend on the transform function, not just the property.
fn transform_text(value: &str) -> Option<String> {
    let (function, inner) = value.strip_suffix(')')?.split_once('(')?;
    let zero = match function {
        "translate" | "translateX" | "translateY" | "translateZ" | "translate3d"
        | "perspective" => "0px",
        "rotate" | "rotateX" | "rotateY" | "rotateZ" | "skew" | "skewX" | "skewY" => "0deg",
        "matrix" | "scale" => "0",
        _ => return None,
    };
    let mut args = dui_css::css_text::split_top_level_commas(inner)?;
    for arg in &mut args {
        if *arg == "0" {
            *arg = zero;
        }
    }
    Some(format!("{function}({})", args.join(", ")))
}

/// The text that a page reads of a transform or an opacity: its numbers have six digits. The style
/// itself keeps every digit: a computed matrix multiplies them, and rounded ones give another.
fn shown(name: &str, value: &str) -> String {
    // A value that is not a plain number, such as a calculation, stays as it is.
    let short = |text: &str, units: bool| {
        let mut end = 0;
        let value = dui_css::css_text::scan_number(text, &mut end)?;
        let unit = &text[end..];
        let is_unit = units && (unit == "%" || unit.bytes().all(|c| c.is_ascii_alphabetic()));
        (unit.is_empty() || is_unit).then(|| match value {
            0.0 => text.to_owned(),
            _ => number(value) + unit,
        })
    };
    let function = |text: &str| {
        let (name, inner) = text.strip_suffix(')')?.split_once('(')?;
        let args = dui_css::css_text::split_top_level_commas(inner)?;
        let args = args.into_iter().map(|arg| short(arg.trim_ascii(), true));
        Some(format!(
            "{name}({})",
            args.collect::<Option<Vec<_>>>()?.join(", ")
        ))
    };
    let new = match name {
        "opacity" => short(value, false),
        "transform" => dui_css::value::css_components(value)
            .and_then(|all| all.into_iter().map(function).collect::<Option<Vec<_>>>())
            .map(|all| all.join(" ")),
        _ => None,
    };
    new.unwrap_or_else(|| value.to_owned())
}

/// CSSOM keeps both terms of a ratio, even when the denominator was implicit.
pub(super) fn ratio(value: &str) -> Option<String> {
    let term = |text: &str| {
        let text = text.trim_ascii();
        let mut end = 0;
        let value = dui_css::css_text::scan_number(text, &mut end)?;
        (end == text.len() && value >= 0.0).then(|| number(value))
    };
    let (prefix, value) = match value.split_once(|c: char| c.is_ascii_whitespace()) {
        Some((word, rest)) if word.eq_ignore_ascii_case("auto") => ("auto ", rest),
        _ => ("", value),
    };
    let (width, height) = value.split_once('/').unwrap_or((value, "1"));
    Some(format!("{prefix}{} / {}", term(width)?, term(height)?))
}

/// A specified track list keeps its repeat count. Only the bounds of minmax are lengths.
fn tracks(value: &str) -> Option<String> {
    fn pair<'a>(text: &'a str, start: &str) -> Option<(&'a str, &'a str)> {
        let args = text.strip_prefix(start)?.strip_suffix(')')?;
        let [first, second] = dui_css::css_text::split_top_level_commas(args)?
            .try_into()
            .ok()?;
        Some((first.trim_ascii(), second.trim_ascii()))
    }
    let track = |text: &str| match pair(text, "minmax(") {
        Some((min, max)) => format!("minmax({}, {})", lengths(min, 0), lengths(max, 0)),
        None => text.to_owned(),
    };
    let items = dui_css::value::css_components(value)?;
    let mut out = Vec::new();
    for item in items {
        if let Some((count, list)) = pair(item, "repeat(") {
            let inner = dui_css::value::css_components(list)?;
            let inner = inner.into_iter().map(track).collect::<Vec<_>>().join(" ");
            out.push(format!("repeat({count}, {inner})"));
        } else {
            out.push(track(item));
        }
    }
    Some(out.join(" "))
}

/// `0 auto` as `0px auto`. Only what stands inside of `depth` functions is a length: that of
/// `rgb(0 0 0)` is not.
fn lengths(value: &str, depth: u32) -> String {
    let mut out = String::with_capacity(value.len());
    let mut now = 0u32;
    for part in value.split_inclusive([' ', ',', '(', ')', '/']) {
        let token = part.trim_end_matches([' ', ',', '(', ')', '/']);
        let mut end = 0;
        if now == depth
            && let Some(value) = dui_css::css_text::scan_number(token, &mut end)
            && matches!(&token[end..], "%" | "px" | "em" | "rem")
        {
            out.push_str(&number(value));
            out.push_str(&token[end..]);
        } else if now == depth && token == "0" {
            out.push_str("0px");
        } else {
            out.push_str(token);
        }
        let after = &part[token.len()..];
        now += after.matches('(').count() as u32;
        now = now.saturating_sub(after.matches(')').count() as u32);
        out.push_str(after);
    }
    out
}

/// How many answers of `is_dropped` stay known. A script writes the same few again and again.
const KNOWN: usize = 4096;
/// A longer value, for example one with a picture in it, is judged anew each time.
const LONGEST_KNOWN: usize = 256;

thread_local! {
    static DROPPED: RefCell<HashMap<(String, String), bool>> = RefCell::default();
}

/// Whether a browser drops this declaration, because it has no such property or the value is none
/// of it. A value that the rules cannot judge stays.
fn is_dropped(name: &str, value: &str) -> bool {
    if name.starts_with("--") {
        return false;
    }
    let judge = || !known_declaration_property(name) || invalid_at_parse_time(name, value);
    if value.len() > LONGEST_KNOWN {
        return judge();
    }
    let asked = (name.to_owned(), value.to_owned());
    DROPPED.with_borrow_mut(|all| {
        if let Some(known) = all.get(&asked) {
            return *known;
        }
        let answer = judge();
        if all.len() == KNOWN {
            all.clear();
        }
        all.insert(asked, answer);
        answer
    })
}

/// The declarations of a style attribute. Quotes and brackets hide a semicolon.
pub fn parse(text: &str) -> Vec<Declaration> {
    let mut all: Vec<Declaration> = Vec::new();
    let (mut start, mut depth, mut quote) = (0, 0, None);
    let mut ends = Vec::new();
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        match (quote, c) {
            _ if escaped => escaped = false,
            (_, '\\') => escaped = true,
            (Some(open), _) => quote = quote.filter(|_| c != open),
            (None, '"' | '\'') => quote = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') => depth -= 1,
            (None, ';') if depth <= 0 => ends.push(at),
            _ => {}
        }
    }
    ends.push(text.len());
    for end in ends {
        let part = &text[start..end];
        start = (end + 1).min(text.len());
        let Some((name, value)) = part.split_once(':') else {
            continue;
        };
        let name = property(name.trim_ascii());
        let value = value.trim_ascii();
        let (value, important) = important(value);
        let good = !name.is_empty() && !name.contains(|c: char| c.is_ascii_whitespace());
        // A normal declaration does not change an important one.
        let is_weaker = |(own, (_, kept)): &Declaration| {
            *kept && !important && (*own == name || is_part(&longhands(own), &name))
        };
        if good
            && (!value.is_empty() || name.starts_with("--"))
            && !is_dropped(&name, value)
            && !all.iter().any(is_weaker)
        {
            let parts = longhands(&name);
            all.retain(|(own, (_, kept))| {
                *own != name && (*kept && !important || !is_part(&parts, own))
            });
            let value = written(&name, value);
            all.push((name, (value, important)));
        }
    }
    combine_zero_border(&mut all);
    all
}

/// A zero width with the other parts still reset serializes as just "border: 0px".
/// Preserve other border overrides, including logical sides, and mixed priorities.
fn combine_zero_border(all: &mut Vec<Declaration>) {
    let Some(width) = all
        .iter()
        .position(|(name, (v, _))| name == "border-width" && v == "0px")
    else {
        return;
    };
    let Some(border) = all[..width].iter().rposition(|(name, _)| name == "border") else {
        return;
    };
    let (_, (value, priority)) = &all[border];
    if !(value.eq_ignore_ascii_case("none") || value == "0px")
        || *priority != all[width].1.1
        || all[border + 1..]
            .iter()
            .any(|(name, _)| name == "all" || name.starts_with("border-") && name != "border-width")
    {
        return;
    }
    all.remove(width);
    all[border].1.0 = "0px".into();
}
fn important(value: &str) -> (&str, bool) {
    let found = value.rsplit_once('!');
    match found.filter(|(_, word)| word.trim_ascii().eq_ignore_ascii_case("important")) {
        Some((value, _)) => (value.trim_ascii_end(), true),
        None => (value, false),
    }
}
/// Serialize a complete group at its first declaration. Keep logical sides,
/// pending substitutions and mixed priorities in their original positions.
fn combined(all: &[Declaration], short: &str) -> Option<Vec<Declaration>> {
    if all.len() < 2 {
        return None;
    }
    let parts = longhands(short);
    let belongs = |name: &str| name == short || parts.contains(&name);
    let mut indexes = all
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| belongs(name));
    let (first, (_, (_, priority))) = indexes.next()?;
    indexes.next()?;
    for (name, (text, important)) in all {
        if belongs(name) {
            if important != priority || text.contains("var(") || text.contains("env(") {
                return None;
            }
        } else if name == "all"
            || name
                .strip_prefix(short)
                .is_some_and(|tail| tail.starts_with("-block") || tail.starts_with("-inline"))
        {
            return None;
        }
    }
    let joined = value(all, short).ok()?;
    if joined.is_empty() || is_dropped(short, &joined) {
        return None;
    }
    let mut out = all[..first].to_vec();
    out.push((short.to_owned(), (joined, *priority)));
    out.extend(
        all[first + 1..]
            .iter()
            .filter(|(name, _)| !belongs(name))
            .cloned(),
    );
    Some(out)
}

pub fn text(all: &[Declaration]) -> String {
    let mut grouped = std::borrow::Cow::Borrowed(all);
    for short in ["flex", "flex-flow", "overflow", "margin", "inset"] {
        if let Some(next) = combined(&grouped, short) {
            grouped = std::borrow::Cow::Owned(next);
        }
    }
    let all: Vec<_> = grouped
        .iter()
        .map(|(name, (value, important))| {
            format!(
                "{name}: {value}{};",
                if *important { " !important" } else { "" }
            )
        })
        .collect();
    all.join(" ")
}

impl Dom {
    /// The declarations of an element or of a rule.
    pub fn declarations(&self, element: u32) -> Answer<Vec<Declaration>> {
        if let Ok(rule) = self.rule(element) {
            return Ok(parse(&rule.own));
        }
        Ok(parse(self.attribute(element, "style")?.unwrap_or_default()))
    }
    fn declare(&mut self, element: u32, name: &str, value: &str, priority: bool) -> Answer<()> {
        // An empty setter removes a custom property. Whitespace sets an empty
        // token list, which still participates in var() substitution.
        let remove = value.is_empty() || !name.starts_with("--") && value.trim_ascii().is_empty();
        let value = value.trim_ascii();
        let mut all = self.declarations(element)?;
        let parts = longhands(name);
        if remove {
            let left = without(&all, name)?;
            if left == all {
                return Ok(());
            }
            all = left;
        } else {
            // A value with a mark of its own or an open bracket is no value.
            let depth = value.matches('(').count() == value.matches(')').count();
            if !depth
                || value.contains(['!', ';', '{', '}']) && !value.contains(['"', '\''])
                || is_dropped(name, value)
            {
                return Ok(());
            }
            let new = (written(name, value), priority);
            // Next to an important shorthand, a new part of it would not count.
            let is_stronger = |(own, (_, kept)): &Declaration| {
                *kept
                    && !priority
                    && own != name
                    && longhands(own)
                        .iter()
                        .any(|part| *part == name || parts.contains(part))
            };
            if all.iter().any(is_stronger) {
                all = without(&all, name)?;
            }
            // Keep the shorthand itself for the comparison below. Removing an override
            // still changes the block even when the shorthand text stays the same.
            let before = all.len();
            all.retain(|(own, _)| own == name || !is_part(&parts, own));
            let mut at = all.iter().position(|(own, _)| own == name);
            // It has to come after each declaration that also sets a part of it.
            let shares = |(own, _): &Declaration| {
                let own = longhands(own);
                own.contains(&name) || parts.iter().any(|part| own.contains(part))
            };
            if let Some(place) = at.filter(|at| all[at + 1..].iter().any(shares)) {
                all.remove(place);
                at = None;
            }
            match at {
                Some(at) if all.len() == before && all[at].1 == new => return Ok(()),
                Some(at) => all[at].1 = new,
                None => all.push((name.to_owned(), new)),
            }
        }
        if name == "border-width" {
            combine_zero_border(&mut all);
        }
        let serialized = text(&all);
        // Repeating an axis already supplied by a shorthand also leaves the block alone.
        // The cssText setter goes directly to set_style and still writes unconditionally.
        if self.attribute(element, "style").ok().flatten() == Some(serialized.as_str()) {
            return Ok(());
        }
        self.set_style(element, serialized)
    }
    fn set_style(&mut self, owner: u32, text: String) -> Answer<()> {
        if self.rule(owner).is_ok() {
            return self.set_declarations(owner, text);
        }
        self.set_attribute(owner, "style", text)
    }
    fn styled(&self, style: u32) -> Answer<u32> {
        match self.object(style) {
            Some(Object::Style(element)) => Ok(*element),
            Some(Object::Computed(_)) => {
                Err("NoModificationAllowedError: These styles are computed and read-only.".into())
            }
            _ => illegal(),
        }
    }
    /// The value of a property in a style, which may be a computed one.
    fn style_value(&self, style: u32, name: &str) -> Answer<computed::Resolved> {
        if let Some(Object::Computed(own)) = self.object(style) {
            return self.resolved(own, name);
        }
        let text = value(&self.declarations(self.styled(style)?)?, name)?;
        Ok(computed::Resolved::Text(shown(name, &text)))
    }
    /// The sheet of a style element or a link, which it has in the document.
    pub fn sheet(&mut self, id: u32) -> Answer<Option<u32>> {
        let link = self.is(id, "link");
        let rel = self
            .attribute(id, "rel")
            .ok()
            .flatten()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let is_sheet = rel
            .split_ascii_whitespace()
            .any(|word| word == "stylesheet");
        let kind = self
            .attribute(id, "type")
            .ok()
            .flatten()
            .unwrap_or_default();
        let css = kind.is_empty() || kind.eq_ignore_ascii_case("text/css");
        if !(self.is(id, "style") || link && is_sheet && self.has(id, "href"))
            || !css
            || !self.is_connected(id)
            // A link has no sheet before it comes, and none if it fails.
            || link && !matches!(self.styles.linked.get(&id), Some(Some(_)))
        {
            return Ok(None);
        }
        if let Some(sheet) = self.element(id)?.sheet {
            return Ok(Some(sheet.id));
        }
        let sheet = self.add(Object::Sheet(id));
        let new = tree::Sheet {
            id: sheet,
            disabled: false,
            media: None,
        };
        self.element_mut(id)?.sheet = Some(new);
        Ok(Some(sheet))
    }
}

/// `style.name = value`.
pub fn write(this: u32, name: &str, value: &str) -> Answer {
    dom(|dom| {
        let element = dom.styled(this)?;
        dom.declare(element, &css_name(name), value, false)?;
        Ok(Value::Undefined)
    })
}
/// `style.name`.
pub fn read(this: u32, name: &str) -> Answer {
    property_value(this, &css_name(name))
}
fn property_value(this: u32, name: &str) -> Answer {
    dom(|dom| dom.style_value(this, name))?
        .read()
        .map(Value::from)
}
/// Every single property that a shorthand sets. None for a property that is no shorthand.
fn longhands(name: &str) -> Vec<&'static str> {
    // Browsers still have these as one property.
    let is_one = |facts: &&_| {
        let CssPropertyValueFacts { longhands, .. } = facts;
        longhands.is_empty() || ["text-align", "vertical-align"].contains(&name)
    };
    let Some(facts) = property_values::facts(name).filter(|facts| !is_one(facts)) else {
        return Vec::new();
    };
    let mut all = Vec::new();
    // CSS Backgrounds 3 §3.4: `border` also resets the image.
    let image = property_values::facts("border-image").filter(|_| name == "border");
    let image = image.into_iter().flat_map(|facts| &facts.longhands);
    for part in facts.longhands.iter().chain(image) {
        match longhands(part) {
            parts if parts.is_empty() => all.push(part.as_str()),
            parts => all.extend(parts),
        }
    }
    all
}
/// These declarations without a property. The other parts of a shorthand that sets it stay.
fn without(all: &[Declaration], name: &str) -> Answer<Vec<Declaration>> {
    let parts = longhands(name);
    let mut left = Vec::new();
    for (own, (text, priority)) in all {
        if own == name || is_part(&parts, own) {
            continue;
        }
        let all = longhands(own);
        let goes = |part: &&str| *part == name || parts.contains(part);
        if !all.iter().any(goes) {
            left.push((own.clone(), (text.clone(), *priority)));
            continue;
        }
        for part in all.into_iter().filter(|part| !goes(part)) {
            left.push((part.to_owned(), (one_part(own, text, part)?, *priority)));
        }
    }
    Ok(left)
}
/// Whether a shorthand with these parts sets all of `name`.
fn is_part(parts: &[&str], name: &str) -> bool {
    if parts.is_empty() {
        return false;
    }
    let own = longhands(name);
    parts.contains(&name) || !own.is_empty() && own.iter().all(|part| parts.contains(part))
}
/// What a shorthand gives one of its parts.
fn one_part(short: &str, text: &str, name: &str) -> Answer<String> {
    let found = computed::parts(short, text)
        .into_iter()
        .flatten()
        .find(|(own, _)| own == name);
    let text = match found {
        Some((_, Part::Text(text) | Part::Value(_, Some(text)))) => Some(text),
        // CSS Variables 1 §3.2.
        Some((_, Part::Pending)) => Some(String::new()),
        Some((_, Part::Value(StyleValue::Keyword { value }, _))) => Some(value),
        Some((_, Part::Value(StyleValue::Length { value, unit }, _))) => match unit {
            LengthUnit::Percent => Some(format!("{}%", number(value))),
            unit => Some(format!("{}{unit:?}", number(value)).to_ascii_lowercase()),
        },
        _ => None,
    };
    text.map_or_else(
        || missing(&format!("style.{name} beside its shorthand")),
        Ok,
    )
}
/// The declaration that a single property has its value from: the last one, or the last important one.
fn winner<'a>(all: &'a [Declaration], name: &str) -> Option<&'a Declaration> {
    let sets = |(own, _): &&Declaration| own == name || longhands(own).contains(&name);
    let mut found = all.iter().rev().filter(sets);
    let last = found.clone().next();
    found.find(|(_, (_, important))| *important).or(last)
}
fn value(all: &[Declaration], name: &str) -> Answer<String> {
    let parts = longhands(name);
    if parts.is_empty() {
        return match winner(all, name) {
            Some((own, (value, _))) if own == name => Ok(value.clone()),
            Some((own, (value, _))) => one_part(own, value, name),
            None => Ok(String::new()),
        };
    }
    let from: Vec<_> = parts.iter().map(|part| winner(all, part)).collect();
    if from
        .iter()
        .all(|own| own.is_some_and(|(own, _)| own == name))
    {
        return Ok(from[0].map_or_else(String::new, |(_, (value, _))| value.clone()));
    }
    // Its parts were set one by one. Without one of them, or with different priorities, it has no text.
    let priority = from[0].map(|(_, (_, important))| *important);
    if priority.is_none()
        || from
            .iter()
            .any(|own| own.map(|(_, (_, important))| *important) != priority)
    {
        return Ok(String::new());
    }
    let mut values = Vec::new();
    for part in &parts {
        values.push(value(all, part)?);
    }
    if values.iter().any(String::is_empty) {
        return Ok(String::new());
    }
    if matches!(name, "flex" | "flex-flow") {
        if let Some(word) = values.iter().find_map(|v| computed::wide(v)) {
            return Ok(if values.iter().all(|v| v.eq_ignore_ascii_case(word)) {
                word.into()
            } else {
                String::new()
            });
        }
        if name == "flex-flow" && values[0] == "row" && values[1] != "nowrap" {
            return Ok(values[1].clone());
        }
        if name == "flex-flow" && values[1] == "nowrap" {
            values.pop();
        }
        return Ok(values.join(" "));
    }
    if !PAIRS.contains(&name) && !SIDES.contains(&name) {
        return missing(&format!("style.{name} from its parts"));
    }
    shorten(&mut values);
    Ok(values.join(" "))
}
/// The names of the single properties that a style sets, each at its last place.
pub fn names(all: &[Declaration]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (own, _) in all {
        let parts = longhands(own);
        let new = if parts.is_empty() {
            vec![own.as_str()]
        } else {
            parts
        };
        names.retain(|name| !new.contains(&name.as_str()));
        names.extend(new.into_iter().map(str::to_owned));
    }
    names
}
fn canonical(name: String) -> String {
    match name.as_str() {
        "-webkit-clip-path" | "-webkit-user-select" => {
            dui_css::legacy::canonical_property_name(&name).to_owned()
        }
        "word-wrap" => "overflow-wrap".into(),
        _ => name,
    }
}

fn property(name: &str) -> String {
    if name.starts_with("--") {
        name.to_owned()
    } else {
        canonical(name.to_ascii_lowercase())
    }
}
fn inline(this: u32) -> Answer {
    dom(|dom| {
        if let Some(style) = dom.element(this)?.style {
            return Ok(Value::Object(style));
        }
        let style = dom.add(Object::Style(this));
        dom.element_mut(this)?.style = Some(style);
        Ok(Value::Object(style))
    })
}
/// `getComputedStyle(element, pseudo)` (CSSOM §9).
fn computed(_: u32, a: &[Value]) -> Answer {
    let element = a[0].object().filter(|id| dom(|dom| dom.is_element(*id)));
    let Some(element) = element else {
        return Err("TypeError: The first argument is not of type 'Element'.".into());
    };
    let pseudo = match &a[1] {
        Value::Text(text) if text.starts_with(':') => {
            let name = text.trim_start_matches(':').to_ascii_lowercase();
            if ![
                "before",
                "after",
                "placeholder",
                "marker",
                "selection",
                "backdrop",
            ]
            .contains(&name.as_str())
            {
                return missing(&format!("computed style of {text}"));
            }
            Some(name)
        }
        _ => None,
    };
    let style = Object::Computed(super::computed::Styled { element, pseudo });
    Ok(Value::Object(dom(|dom| dom.add(style))))
}
fn set_text(element: u32, new: &str) -> Answer {
    dom(|dom| dom.set_style(element, text(&parse(new))))?;
    Ok(Value::Undefined)
}
fn owner(this: u32) -> Answer<u32> {
    dom(|dom| match dom.object(this) {
        Some(Object::Sheet(owner)) => Ok(*owner),
        _ => illegal(),
    })
}
fn sheet_attribute(this: u32, name: &str) -> Answer {
    let owner = owner(this)?;
    if owner == super::DOCUMENT {
        return Ok(Value::Null);
    }
    dom(|dom| {
        Ok(dom
            .attribute(owner, name)?
            .map(str::to_owned)
            .filter(|text| !text.is_empty())
            .into())
    })
}
/// The sheet of an element and that element.
fn state<T>(this: u32, read: impl FnOnce(&mut tree::Sheet) -> T) -> Answer<T> {
    let owner = owner(this)?;
    dom(|dom| {
        if let Some(sheet) = dom.styles.constructed.get_mut(&this) {
            return Ok(read(&mut sheet.state));
        }
        dom.element_mut(owner)?
            .sheet
            .as_mut()
            .map(read)
            .map_or_else(illegal, Ok)
    })
}
fn media_list(this: u32) -> Answer {
    if let Some(list) = state(this, |sheet| sheet.media)? {
        return Ok(Value::Object(list));
    }
    let owner = owner(this)?;
    let list = dom(|dom| {
        dom.add(Object::Media(if owner == super::DOCUMENT {
            this
        } else {
            owner
        }))
    });
    state(this, |sheet| sheet.media = Some(list))?;
    Ok(Value::Object(list))
}
/// Media queries as a browser writes them.
fn queries(text: &str) -> Answer<Vec<String>> {
    let screen = media::Screen {
        width: 0.0,
        height: 0.0,
        chosen: &[],
    };
    let all = media::split(text).into_iter();
    all.filter(|one| !one.trim_ascii().is_empty())
        .map(|one| Ok(media::matches(one, &screen)?.0))
        .collect()
}
impl Dom {
    /// The queries of a `MediaList`. None if this is another object.
    pub fn queries(&self, id: u32) -> Option<Answer<Vec<String>>> {
        let Some(Object::Media(owner)) = self.object(id) else {
            return None;
        };
        if let Some(sheet) = self.styles.constructed.get(owner) {
            return Some(queries(&sheet.media));
        }
        let text = match self.rule(*owner) {
            Ok(rule) => Ok(Some(rule.head())),
            Err(_) => self.attribute(*owner, "media"),
        };
        Some(text.and_then(|text| queries(text.unwrap_or_default())))
    }
}
fn media_text(this: u32) -> Answer {
    let all = dom(|dom| dom.queries(this)).unwrap_or_else(illegal)?;
    Ok(all.join(", ").into())
}
fn set_media(this: u32, all: &[String]) -> Answer {
    dom(|dom| {
        let Some(Object::Media(owner)) = dom.object(this) else {
            return illegal();
        };
        let owner = *owner;
        if dom.rule(owner).is_err() {
            return missing("change of the MediaList of a whole sheet");
        }
        dom.set_head(owner, all.join(", "))?;
        Ok(Value::Undefined)
    })
}
/// CSSOM standard, "append a medium" and "delete a medium".
fn change_medium(this: u32, given: &str, is_new: bool) -> Answer {
    let mut all = dom(|dom| dom.queries(this)).unwrap_or_else(illegal)?;
    let given = queries(given)?;
    let [medium] = &given[..] else {
        return Ok(Value::Undefined);
    };
    let there = all.contains(medium);
    if is_new && there {
        return Ok(Value::Undefined);
    }
    if is_new {
        all.push(medium.clone());
    } else if there {
        all.retain(|one| one != medium);
    } else {
        return Err("NotFoundError: Failed to execute 'deleteMedium' on 'MediaList': Failed to delete the medium.".into());
    }
    set_media(this, &all)
}

const STYLE: &str = "CSSStyleDeclaration";
#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("HTMLElement", "offsetParent", "", Get, |this, _| dom(|dom| dom.offset_parent(this).map(Value::from))),
    Member("HTMLElement|SVGElement", "style", "", Get, |this, _| inline(this)),
    Member("HTMLElement|SVGElement", "style", "s", Set, |this, a| set_text(this, a[0].text())),
    Member(STYLE, "cssText", "", Get, |this, _| dom(|dom| { if matches!(dom.object(this), Some(Object::Computed(_))) { return Ok("".into()); } let element = dom.styled(this)?; let mut all = dom.declarations(element)?; for (name, (value, _)) in &mut all { *value = shown(name, value); } Ok(text(&all).into()) })),
    Member(STYLE, "cssText", "z", Set, |this, a| set_text(dom(|dom| dom.styled(this))?, a[0].text())),
    Member(STYLE, "cssFloat", "", Get, |this, _| read(this, "cssFloat")),
    Member(STYLE, "cssFloat", "z", Set, |this, a| write(this, "cssFloat", a[0].text())),
    Member(STYLE, "parentRule", "", Get, |this, _| dom(|dom| Ok(match dom.object(this) { Some(Object::Style(owner)) if dom.rule(*owner).is_ok() => Value::Object(*owner), _ => Value::Null }))),
    Member(STYLE, "item", "u", Call, |this, a| { let own = super::lists::at(this, a[0].number() as usize)?; Ok(if own == Value::Undefined { "".into() } else { own }) }),
    Member(STYLE, "getPropertyValue", "s", Call, |this, a| property_value(this, &property(a[0].text()))),
    Member(STYLE, "getPropertyPriority", "s", Call, |this, a| dom(|dom| {
        if matches!(dom.object(this), Some(Object::Computed(_))) { return Ok("".into()); }
        let all = dom.declarations(dom.styled(this)?)?;
        let name = property(a[0].text());
        let parts = longhands(&name);
        let is_important = |name: &str| winner(&all, name).is_some_and(|(_, (_, important))| *important);
        let is_important = if parts.is_empty() { is_important(&name) } else { parts.into_iter().all(is_important) };
        Ok(if is_important { "important" } else { "" }.into())
    })),
    Member(STYLE, "setProperty", "szZ", Call, |this, a| dom(|dom| {
        let element = dom.styled(this)?;
        let priority = a[2].text().to_ascii_lowercase();
        if priority.is_empty() || priority == "important" { dom.declare(element, &property(a[0].text()), a[1].text(), !priority.is_empty())?; }
        Ok(Value::Undefined)
    })),
    Member(STYLE, "removeProperty", "s", Call, |this, a| dom(|dom| {
        let element = dom.styled(this)?;
        let name = property(a[0].text());
        let old = value(&dom.declarations(element)?, &name)?;
        dom.declare(element, &name, "", false)?;
        Ok(shown(&name, &old).into())
    })),
    Member("Window", "getComputedStyle", "oN", Call, computed),
    Member("HTMLStyleElement|HTMLLinkElement", "sheet", "", Get, |this, _| dom(|dom| Ok(dom.sheet(this)?.into()))),
    // The element passes both on to its sheet, and without one there is nothing to switch.
    Member("HTMLStyleElement", "disabled", "", Get, |this, _| match dom(|dom| dom.sheet(this))? {
        Some(sheet) => state(sheet, |sheet| sheet.disabled.into()),
        None => Ok(false.into()),
    }),
    Member("HTMLStyleElement", "disabled", "b", Set, |this, a| {
        if let Some(sheet) = dom(|dom| dom.sheet(this))? {
            state(sheet, |sheet| sheet.disabled = a[0].is_true())?;
            dom(|dom| dom.version += 1);
        }
        Ok(Value::Undefined)
    }),
    Member("StyleSheet", "disabled", "", Get, |this, _| state(this, |sheet| sheet.disabled.into())),
    Member("StyleSheet", "disabled", "b", Set, |this, a| {
        state(this, |sheet| sheet.disabled = a[0].is_true())?;
        dom(|dom| dom.version += 1);
        Ok(Value::Undefined)
    }),
    Member("StyleSheet", "media", "", Get, |this, _| media_list(this)),
    Member("MediaList", "mediaText", "", Get, |this, _| media_text(this)),
    Member("MediaList", "toString", "", Call, |this, _| media_text(this)),
    Member("MediaList", "mediaText", "s", Set, |this, a| set_media(this, &queries(a[0].text())?)),
    Member("MediaList", "appendMedium", "s", Call, |this, a| change_medium(this, a[0].text(), true)),
    Member("MediaList", "deleteMedium", "s", Call, |this, a| change_medium(this, a[0].text(), false)),
    Member("StyleSheet", "ownerNode", "", Get, |this, _| owner(this).map(|owner| if owner == super::DOCUMENT { Value::Null } else { Value::Object(owner) })),
    Member("StyleSheet", "parentStyleSheet", "", Get, |_, _| Ok(Value::Null)),
    Member("StyleSheet", "type", "", Get, |_, _| Ok("text/css".into())),
    Member("StyleSheet", "title", "", Get, |this, _| sheet_attribute(this, "title")),
    Member("StyleSheet", "href", "", Get, |this, _| {
        let Value::Text(href) = sheet_attribute(this, "href")? else { return Ok(Value::Null) };
        let base = dom(|dom| dom.base(super::DOCUMENT));
        Ok(super::address::resolve(&href, &base)?.into())
    }),
];

#[test]
fn transparent_background_serializes_as_the_initial_shorthand() {
    assert_eq!(text(&parse("background: transparent")), "background: none;");
}

#[test]
fn the_error_page_writes_the_shortest_margin() {
    for (given, expected) in [
        ("0 0 20px 0", "0px 0px 20px"),
        ("1px 1px", "1px"),
        ("1px 2px 1px 2px", "1px 2px"),
        ("var(--gap) var(--gap)", "var(--gap) var(--gap)"),
        ("env(left) env(left)", "env(left) env(left)"),
    ] {
        assert_eq!(written("margin", given), expected);
    }
}

#[test]
fn chart_widths_keep_six_significant_digits() {
    for (given, expected) in [
        ("13.710166968056894%", "13.7102%"),
        ("123.456789px", "123.457px"),
        ("1234567.89px", "1.23457e+06px"),
        ("999999.9px", "1e+06px"),
        ("0.0000001px", "1e-07px"),
    ] {
        assert_eq!(written("width", given), expected);
    }
    assert_eq!(
        dui_css::value::length(&written("width", "1234567.89px")),
        Some(StyleValue::Length {
            value: 1_234_570.0,
            unit: LengthUnit::Px
        })
    );
    assert_eq!(written("width", "1.23456789rem"), "1.23457rem");
    assert_eq!(written("letter-spacing", "-.5em"), "-0.5em");
    assert_eq!(written("z-index", "12345678"), "12345678");
    assert_eq!(written("--chart", "1.23456789px"), "1.23456789px");
}

#[test]
fn hex_swatches_use_rgb_in_cssom() {
    assert_eq!(text(&parse("color:#335577")), "color: rgb(51, 85, 119);");
    assert_eq!(
        text(&parse("background-color:#d9eaea")),
        "background-color: rgb(217, 234, 234);"
    );
    assert_eq!(written("background", "#26ab3c"), "rgb(38, 171, 60)");
}

#[test]
fn chart_tracks_keep_the_repeat_and_supply_the_zero_length_unit() {
    assert_eq!(
        written("grid-template-columns", "2.25rem repeat(24,minmax(0,1fr))"),
        "2.25rem repeat(24, minmax(0px, 1fr))"
    );
    let fill = "repeat(auto-fill, minmax(10rem, 1fr))";
    assert_eq!(written("grid-template-columns", fill), fill);
}

#[test]
fn appearance_swatches_keep_their_color_space() {
    assert_eq!(
        written("background-color", "oklch(0.550 0.077 299.7)"),
        "oklch(0.55 0.077 299.7)"
    );
}

#[test]
fn calendar_ratios_keep_both_terms() {
    for (input, expected) in [
        ("1.35", "1.35 / 1"),
        ("auto 16/9", "auto 16 / 9"),
        ("auto", "auto"),
        ("0", "0 / 1"),
        ("1.23456789", "1.23457 / 1"),
    ] {
        assert_eq!(written("aspect-ratio", input), expected);
    }
}

#[test]
fn mail_groups_flex_parts_with_the_same_priority() {
    for (direction, wrap, result) in [
        ("row", "wrap", "wrap"),
        ("column", "wrap", "column wrap"),
        ("inherit", "inherit", "inherit"),
        ("inherit", "wrap", ""),
    ] {
        let all = parse(&format!("flex-direction:{direction};flex-wrap:{wrap}"));
        assert_eq!(value(&all, "flex-flow"), Ok(result.into()));
    }
    for (grow, shrink, basis, result) in [
        ("1", "1", "0%", "1 1 0%"),
        ("1", "1", "auto", "1 1 auto"),
        ("0", "0", "0px", "0 0 0px"),
        ("initial", "initial", "initial", "initial"),
        ("1", "1", "inherit", ""),
    ] {
        let all = parse(&format!(
            "flex-grow:{grow};flex-shrink:{shrink};flex-basis:{basis}"
        ));
        assert_eq!(value(&all, "flex"), Ok(result.into()));
    }
    assert_eq!(
        text(&parse(
            "flex-basis:auto;flex-grow:0;flex-shrink:0;flex-direction:row;flex-wrap:nowrap"
        )),
        "flex: 0 0 auto; flex-flow: row;"
    );
    assert_eq!(
        text(&parse("flex-direction:row!important;flex-wrap:nowrap")),
        "flex-direction: row !important; flex-wrap: nowrap;"
    );
    assert_eq!(
        written("font-family", r#"system-ui,"A,B",Roboto"#),
        r#"system-ui, "A,B", Roboto"#
    );
}

#[test]
fn an_admin_dashboard_reads_flex_and_font_back_as_chrome_writes_them() {
    for (given, expected) in [
        ("flex: 1", "flex: 1 1 0%;"),
        ("flex: 0.5", "flex: 0.5 1 0%;"),
        ("flex: 1 1 auto", "flex: 1 1 auto;"),
        ("flex: 100px", "flex: 100px;"),
        ("flex: none", "flex: none;"),
        ("flex: var(--grow)", "flex: var(--grow);"),
        (
            "font: normal normal 12px sans-serif",
            "font: 12px sans-serif;",
        ),
        (
            "font: normal bold 12px sans-serif",
            "font: bold 12px sans-serif;",
        ),
        ("font: 12px sans-serif", "font: 12px sans-serif;"),
        ("font: inherit", "font: inherit;"),
    ] {
        assert_eq!(text(&parse(given)), expected);
    }
}

#[test]
fn editor_backgrounds_use_rgb_channels() {
    assert_eq!(
        written("background", "hsl(207, 65%, 59%)"),
        "rgb(82, 157, 218)"
    );
    assert_eq!(
        written(
            "background",
            "linear-gradient(152deg, rgb(87% 61% 43%) 0%, rgb(49% 14% 95%) 100%)"
        ),
        "linear-gradient(152deg, rgb(222, 156, 110) 0%, rgb(125, 36, 242) 100%)"
    );
}

#[test]
fn tooltip_insets_keep_the_order_of_physical_sides() {
    assert_eq!(
        text(&parse("top:auto;right:auto;bottom:0px;left:0px")),
        "inset: auto auto 0px 0px;"
    );
    assert_eq!(
        text(&parse("top:auto;right:auto;bottom:0px;left:0px!important")),
        "top: auto; right: auto; bottom: 0px; left: 0px !important;"
    );
}
