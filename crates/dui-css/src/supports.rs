//! Versioned browser-engine support facts used to evaluate `@supports` without a browser.
//!
//! The data is deliberately sparse: only exact normalized facts listed in the clean-room
//! data file are proven. Everything else stays unknown rather than being approximated.

use crate::grammar::{GrammarVerdict, validate_value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub const SUPPORT_ENGINE: &str = "chromium";
pub const SUPPORT_DATA_VERSION: &str = "chromium-support-v1.2026-12-30";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SupportFact {
    No,
    Unknown,
    Yes,
}

impl SupportFact {
    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Yes, Self::Yes) => Self::Yes,
            _ => Self::Unknown,
        }
    }

    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, Self::No) => Self::No,
            _ => Self::Unknown,
        }
    }

    fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Unknown => Self::Unknown,
        }
    }
}

#[derive(Default)]
struct SupportData {
    declarations: BTreeMap<String, bool>,
    /// The words each property takes as its whole value.
    keywords: BTreeMap<String, BTreeSet<String>>,
    lengths: BTreeMap<String, bool>,
    percentages: BTreeMap<String, bool>,
    units: BTreeMap<String, bool>,
    selectors: BTreeMap<String, bool>,
    properties: BTreeMap<String, bool>,
}

/// The members of one section, as they stand in the file.
fn section<'a>(text: &'a str, name: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let head = format!("\"{name}\": {{");
    text.lines()
        .map(str::trim)
        .skip_while(move |line| *line != head)
        .skip(1)
        .take_while(|line| !line.starts_with('}'))
        .filter_map(|line| line.trim_end_matches(',').split_once(": "))
        .map(|(key, value)| (key.trim_matches('"'), value))
}

fn boolean_section(text: &str, name: &str) -> BTreeMap<String, bool> {
    section(text, name)
        .filter_map(|(key, value)| Some((key.to_owned(), value.parse().ok()?)))
        .collect()
}

fn word_section(text: &str, name: &str) -> BTreeMap<String, BTreeSet<String>> {
    let words = |value: &str| {
        (value.trim_matches('"').split(' '))
            .map(str::to_owned)
            .collect()
    };
    section(text, name)
        .map(|(key, value)| (key.to_owned(), words(value)))
        .collect()
}

fn json_string_field<'a>(text: &'a str, field: &str) -> Option<&'a str> {
    let needle = format!("\"{field}\": \"");
    let start = text.find(&needle)? + needle.len();
    let end = text[start..].find('"')? + start;
    Some(&text[start..end])
}

fn load_support_data() -> SupportData {
    let text = include_str!("../../../rules/browser-chromium-support.v1.json");
    if json_string_field(text, "engine") != Some(SUPPORT_ENGINE)
        || json_string_field(text, "dataVersion") != Some(SUPPORT_DATA_VERSION)
    {
        return SupportData::default();
    }
    SupportData {
        declarations: boolean_section(text, "declarations"),
        keywords: word_section(text, "keywords"),
        lengths: boolean_section(text, "lengths"),
        percentages: boolean_section(text, "percentages"),
        units: boolean_section(text, "units"),
        selectors: boolean_section(text, "selectors"),
        properties: boolean_section(text, "properties"),
    }
}

fn support_data() -> &'static SupportData {
    static DATA: OnceLock<SupportData> = OnceLock::new();
    DATA.get_or_init(load_support_data)
}

fn strip_comments(text: &str) -> String {
    let mut out = String::new();
    let mut quote = None;
    let mut escaped = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if escaped {
            out.push(c);
            escaped = false;
            continue;
        }
        if c == '\\' {
            out.push(c);
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            out.push(c);
            if c == mark {
                quote = None;
            }
            continue;
        }
        if matches!(c, '"' | '\'') {
            quote = Some(c);
            out.push(c);
            continue;
        }
        if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut previous = '\0';
            for inner in chars.by_ref() {
                if previous == '*' && inner == '/' {
                    break;
                }
                previous = inner;
            }
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

fn normalize_ws(text: &str) -> String {
    let mut out = String::new();
    let mut quote = None;
    let mut escaped = false;
    let mut pending_space = false;
    for c in text.trim().chars() {
        if let Some(mark) = quote {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == mark {
                quote = None;
            }
            continue;
        }
        if c.is_ascii_whitespace() {
            pending_space = true;
            continue;
        }
        if pending_space
            && !out.is_empty()
            && !matches!(c, ')' | ',' | '/' | '>' | '+' | '~')
            && !out.ends_with(['(', ',', '/', ':', '>', '+', '~'])
        {
            out.push(' ');
        }
        pending_space = false;
        if matches!(c, '"' | '\'') {
            quote = Some(c);
        }
        out.push(c);
    }
    out
}

fn normalize_property(raw: &str) -> String {
    let property = raw.trim();
    if property.starts_with("--") {
        property.to_owned()
    } else {
        property.to_ascii_lowercase()
    }
}

fn declaration_key(property: &str, value: &str) -> String {
    format!("{}:{}", normalize_property(property), normalize_ws(value))
}

fn valid_property_name(property: &str) -> bool {
    !property.is_empty()
        && property
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

fn declaration_parts(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => {
                let property = text[..index].trim();
                let value = text[index + 1..].trim();
                return (valid_property_name(property) && !value.is_empty())
                    .then_some((property, value));
            }
            _ => {}
        }
    }
    None
}

fn split_logical<'a>(text: &'a str, keyword: &str) -> Option<Vec<&'a str>> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut split_at = Vec::new();
    for (index, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0
            && text
                .get(index..index + keyword.len())
                .is_some_and(|part| part.eq_ignore_ascii_case(keyword))
        {
            let before = index
                .checked_sub(1)
                .and_then(|at| text.as_bytes().get(at))
                .is_some_and(u8::is_ascii_whitespace);
            let after = text
                .as_bytes()
                .get(index + keyword.len())
                .is_some_and(u8::is_ascii_whitespace);
            if before && after {
                split_at.push(index);
            }
        }
    }
    if split_at.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    let mut start = 0usize;
    for index in split_at {
        out.push(text[start..index].trim());
        start = index + keyword.len();
    }
    out.push(text[start..].trim());
    Some(out)
}

fn outer_parenthesized(text: &str) -> Option<&str> {
    if !text.starts_with('(') || !text.ends_with(')') {
        return None;
    }
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, c) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return (index + 1 == text.len()).then_some(&text[1..text.len() - 1]);
                }
            }
            _ => {}
        }
    }
    None
}

fn strip_leading_not(text: &str) -> Option<&str> {
    let prefix = text.get(..3)?;
    if !prefix.eq_ignore_ascii_case("not") {
        return None;
    }
    let rest = &text[3..];
    rest.chars()
        .next()
        .is_some_and(char::is_whitespace)
        .then_some(rest.trim_start())
}

fn selector_argument(text: &str) -> Option<&str> {
    let lower = text.to_ascii_lowercase();
    let rest = lower.strip_prefix("selector")?;
    let offset = rest.len() - rest.trim_start().len() + "selector".len();
    let after_name = text[offset..].trim_start();
    outer_parenthesized(after_name)
}

fn declaration_fact(property: &str, value: &str) -> SupportFact {
    let measured = (support_data().declarations).get(&declaration_key(property, value));
    match measured {
        Some(true) => SupportFact::Yes,
        Some(false) => SupportFact::No,
        None => general_fact(property, value),
    }
}

/// What holds for a declaration that was not measured itself. A value beyond one word or one
/// number stays unknown.
fn general_fact(property: &str, value: &str) -> SupportFact {
    let data = support_data();
    if data.properties.is_empty() || value.trim().is_empty() {
        return SupportFact::Unknown;
    }
    let Some(property) = declaration_property_name(property) else {
        // Chromium drops the declaration, whatever its value is.
        return if valid_property_name(property) {
            SupportFact::No
        } else {
            SupportFact::Unknown
        };
    };
    // CSS Variables 1 §3.1: a value with `var()` is valid at parse time, and so is any value
    // of a custom property.
    let value = normalize_ws(value).to_ascii_lowercase();
    let holds = property.starts_with("--")
        || value.contains("var(--")
        || matches!(
            value.as_str(),
            "inherit" | "initial" | "unset" | "revert" | "revert-layer"
        )
        || (data.keywords.get(&property)).is_some_and(|words| words.contains(&value))
        || takes_number(data, &property, &value)
        || takes_gestures(&property, &value);
    if holds {
        SupportFact::Yes
    } else {
        SupportFact::Unknown
    }
}

/// `touch-action` with more than one gesture. For this property Chrome 159 takes just the
/// combinations of its grammar. For others, such as `vertical-align`, it takes fewer.
fn takes_gestures(property: &str, value: &str) -> bool {
    property == "touch-action"
        && value.contains(' ')
        && validate_value(property, value) == GrammarVerdict::Valid
}

/// Whether the property takes the value, which is one length or percentage of zero or more.
fn takes_number(data: &SupportData, property: &str, value: &str) -> bool {
    let end = value
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(end);
    number.parse::<f64>().is_ok()
        && if unit == "%" {
            data.percentages.contains_key(property)
        } else {
            data.units.contains_key(unit) && data.lengths.contains_key(property)
        }
}

fn selector_fact(selector: &str) -> SupportFact {
    match support_data().selectors.get(&normalize_ws(selector)) {
        Some(true) => SupportFact::Yes,
        Some(false) => SupportFact::No,
        None => SupportFact::Unknown,
    }
}

fn evaluate(text: &str, depth: usize) -> SupportFact {
    let text = text.trim();
    if text.is_empty() || depth > 32 {
        return SupportFact::Unknown;
    }
    if let Some(parts) = split_logical(text, "or") {
        if parts.iter().any(|part| part.is_empty()) {
            return SupportFact::Unknown;
        }
        return parts
            .into_iter()
            .map(|part| evaluate(part, depth + 1))
            .fold(SupportFact::No, SupportFact::or);
    }
    if let Some(parts) = split_logical(text, "and") {
        if parts.iter().any(|part| part.is_empty()) {
            return SupportFact::Unknown;
        }
        return parts
            .into_iter()
            .map(|part| evaluate(part, depth + 1))
            .fold(SupportFact::Yes, SupportFact::and);
    }
    if let Some(rest) = strip_leading_not(text) {
        return evaluate(rest, depth + 1).not();
    }
    if let Some(selector) = selector_argument(text) {
        return selector_fact(selector);
    }
    if let Some(inner) = outer_parenthesized(text) {
        if let Some((property, value)) = declaration_parts(inner) {
            return declaration_fact(property, value);
        }
        return evaluate(inner, depth + 1);
    }
    if let Some((property, value)) = declaration_parts(text) {
        return declaration_fact(property, value);
    }
    SupportFact::Unknown
}

/// Normalize one declaration property name when the fixed Chromium support baseline
/// accepts it. CSS escapes are decoded before the ASCII-case-insensitive standard-property
/// lookup. Custom properties keep their source case-sensitive spelling and need no table
/// entry, preserving the cascade's existing escaped-name evidence. `None` means Chrome
/// would drop the declaration at parse time.
pub fn declaration_property_name(raw_name: &str) -> Option<String> {
    let raw_name = raw_name.trim();
    if !crate::syntax::is_css_ident_with_escapes(raw_name) {
        return None;
    }
    if raw_name.starts_with("--") {
        return Some(raw_name.to_owned());
    }
    let decoded = crate::value::css_ident(raw_name)?;
    if decoded.starts_with("--") {
        return Some(decoded);
    }
    let normalized = decoded.to_ascii_lowercase();
    if support_data().properties.is_empty()
        || support_data()
            .properties
            .get(&normalized)
            .copied()
            .unwrap_or(false)
    {
        Some(normalized)
    } else {
        None
    }
}

/// Whether the fixed Chromium support baseline accepts this declaration property name.
pub fn known_declaration_property(raw_name: &str) -> bool {
    declaration_property_name(raw_name).is_some()
}

/// Evaluate one `@supports` precondition against the fixed Chromium support baseline.
/// Malformed logic, unlisted features and unlisted selector arguments are unknown.
pub fn evaluate_supports(query: &str) -> SupportFact {
    evaluate(&strip_comments(query), 0)
}

/// Whether the fixed Chromium support baseline takes a declaration that a script asks for
/// (CSS Conditional 3 §6, the form of `CSS.supports` with two arguments). The name is taken as it
/// is, without escapes and white space. A value outside the grammar of its property is no value.
pub fn declaration_support(property: &str, value: &str) -> SupportFact {
    let value = strip_comments(value);
    let count = |mark| value.matches(mark).count();
    if property.contains(|c: char| c == '\\' || c.is_whitespace()) && !property.starts_with("--") {
        return SupportFact::No;
    }
    if value.contains(['!', ';', '{', '}']) || count('(') != count(')') {
        return SupportFact::Unknown;
    }
    let fact = declaration_fact(property, &value);
    // The grammar comes from the standards, which do not have what one engine adds.
    if fact == SupportFact::Unknown
        && !value.contains("-webkit-")
        && validate_value(property, &value) == GrammarVerdict::Invalid
    {
        return SupportFact::No;
    }
    fact
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_listed_declaration_logic() {
        assert_eq!(evaluate_supports("(display: grid)"), SupportFact::Yes,);
        assert_eq!(
            evaluate_supports("not selector(::-webkit-scrollbar)"),
            SupportFact::No,
        );
        assert_eq!(
            evaluate_supports(
                "(((-webkit-hyphens:none)) and (not (margin-trim:block))) or ((-moz-orient:inline) and (not (color:rgb(from red r g b))))"
            ),
            SupportFact::No,
        );
        assert_eq!(
            evaluate_supports(
                "(not ((-webkit-appearance:-apple-pay-button))) or (contain-intrinsic-size:1px)"
            ),
            SupportFact::Yes,
        );
    }

    #[test]
    fn a_measured_selector_is_decided_and_another_stays_unknown() {
        for (query, fact) in [
            ("selector(:has(a))", SupportFact::Yes),
            (
                "selector(:active-view-transition-type(a))",
                SupportFact::Yes,
            ),
            ("selector(:focus-visible)", SupportFact::Yes),
            ("not selector(::-moz-placeholder)", SupportFact::Yes),
            ("selector(a || b)", SupportFact::No),
            ("selector(:has(section > a))", SupportFact::Unknown),
        ] {
            assert_eq!(evaluate_supports(query), fact, "{query}");
        }
    }

    #[test]
    fn the_measured_scroll_timeline_is_decided_in_both_forms() {
        assert_eq!(
            evaluate_supports("(animation-timeline: scroll())"),
            SupportFact::Yes
        );
        assert_eq!(
            declaration_support("animation-timeline", "scroll()"),
            SupportFact::Yes
        );
        assert_eq!(
            evaluate_supports("not (animation-timeline:scroll())"),
            SupportFact::No
        );
        assert_eq!(
            evaluate_supports("(animation-timeline: scroll(self inline))"),
            SupportFact::Unknown
        );
    }

    #[test]
    fn lab_support_is_limited_to_the_measured_declaration() {
        assert_eq!(evaluate_supports("(color: lab(0% 0 0))"), SupportFact::Yes);
        assert_eq!(
            evaluate_supports("not (color:lab(0% 0 0))"),
            SupportFact::No
        );
        for query in [
            "(color:lab(0% 0))",
            "(color:lab(50% 0 0))",
            "(fill:lab(0% 0 0))",
        ] {
            assert_eq!(evaluate_supports(query), SupportFact::Unknown, "{query}");
        }
    }

    #[test]
    fn one_word_or_length_is_decided_for_every_property() {
        for (query, fact) in [
            ("(position: sticky)", SupportFact::Yes),
            ("(height: 100dvh)", SupportFact::Yes),
            ("(HEIGHT: 100DVH)", SupportFact::Yes),
            ("(width: 50%)", SupportFact::Yes),
            ("(scrollbar-width: thin)", SupportFact::Yes),
            ("not (position-area: bottom)", SupportFact::No),
            ("(backdrop-filter: var(--x))", SupportFact::Yes),
            ("(--x: anything at all)", SupportFact::Yes),
            ("(-moz-appearance: none)", SupportFact::No),
            ("(position: nonsense)", SupportFact::Unknown),
            ("(color: 1px)", SupportFact::Unknown),
            ("(height: 1zz)", SupportFact::Unknown),
            ("(height: -1px)", SupportFact::Unknown),
        ] {
            assert_eq!(evaluate_supports(query), fact, "{query}");
        }
    }

    #[test]
    fn touch_gestures_combine_as_in_the_grammar() {
        // Chrome 159, all pairs and triples of the ten words.
        let words = [
            "auto",
            "none",
            "pan-x",
            "pan-left",
            "pan-right",
            "pan-y",
            "pan-up",
            "pan-down",
            "pinch-zoom",
            "manipulation",
        ];
        let answer = |value: &str| declaration_support("touch-action", value);
        let mut taken = 0;
        for a in words {
            for b in words {
                let pair = format!("{a} {b}");
                let triples = words.map(|c| format!("{pair} {c}"));
                taken += (std::iter::once(&pair).chain(&triples))
                    .filter(|value| answer(value) == SupportFact::Yes)
                    .count();
            }
        }
        assert_eq!(taken, 84);
        assert_eq!(answer("pan-x pan-y"), SupportFact::Yes);
        assert_eq!(answer("pan-x pan-left"), SupportFact::No);
        // Both are words of the property, and Chrome does not take them together.
        let other = declaration_support("vertical-align", "top super");
        assert_ne!(other, SupportFact::Yes);
    }

    #[test]
    fn a_script_learns_what_a_declaration_does() {
        for (property, value, fact) in [
            ("display", "grid", SupportFact::Yes),
            ("DISPLAY", "Grid", SupportFact::Yes),
            ("--x", "anything", SupportFact::Yes),
            ("color", "var(--x)", SupportFact::Yes),
            ("display", "nonsense", SupportFact::No),
            ("-webkit-backdrop-filter", "none", SupportFact::No),
            (" display", "grid", SupportFact::No),
            ("\\64 isplay", "grid", SupportFact::No),
            ("color", "lab(50% 0 0)", SupportFact::Unknown),
            ("color", "var(--x) !important", SupportFact::Unknown),
            (
                "background-image",
                "-webkit-unlisted(red)",
                SupportFact::Unknown,
            ),
        ] {
            let found = declaration_support(property, value);
            assert_eq!(found, fact, "{property}: {value}");
        }
    }

    #[test]
    fn unlisted_features_stay_unknown() {
        assert_eq!(
            evaluate_supports("(display: definitely-unknown-value)"),
            SupportFact::Unknown,
        );
        assert_eq!(
            evaluate_supports("(display: grid) and (display: definitely-unknown-value)"),
            SupportFact::Unknown,
        );
        assert_eq!(
            evaluate_supports("(display: grid) or (display: definitely-unknown-value)"),
            SupportFact::Yes,
        );
    }

    #[test]
    fn chromium_property_names_come_from_the_support_baseline() {
        for accepted in [
            "width",
            "accent-color",
            "float",
            "-webkit-user-select",
            "-webkit-margin-start",
        ] {
            assert!(known_declaration_property(accepted), "{accepted}");
        }
        assert!(
            known_declaration_property("WIDTH"),
            "names are ASCII case-insensitive"
        );
        assert!(known_declaration_property("--fixture-custom"));
        assert_eq!(
            declaration_property_name("\\77 idth").as_deref(),
            Some("width")
        );
        assert_eq!(
            declaration_property_name("\\2d\\2d fixture-custom").as_deref(),
            Some("--fixture-custom")
        );
        for dropped in [
            "webkit-user-select",
            "-moz-user-select",
            "-webkit-backdrop-filter",
            "definitely-unknown-dui-property",
        ] {
            assert!(!known_declaration_property(dropped), "{dropped}");
        }
    }

    #[test]
    fn normalization_insignificant_whitespace() {
        assert_eq!(
            evaluate_supports("( color : color-mix( in lab, red, red ) )"),
            SupportFact::Yes,
        );
    }

    #[test]
    fn comments_do_not_change_support_logic() {
        assert_eq!(
            evaluate_supports(
                "(not (-webkit-appearance: -apple-pay-button)) /* engine note */ or\n  (contain-intrinsic-size: 1px)"
            ),
            SupportFact::Yes,
        );
    }
}
