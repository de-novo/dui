//! Versioned browser-engine support facts used to evaluate `@supports` without a browser.
//!
//! The data is deliberately sparse: only exact normalized facts listed in the clean-room
//! data file are proven. Everything else stays unknown rather than being approximated.

use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const SUPPORT_ENGINE: &str = "chromium";
pub const SUPPORT_DATA_VERSION: &str = "chromium-support-v1.2026-12-23";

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
    selectors: BTreeMap<String, bool>,
    properties: BTreeMap<String, bool>,
}

fn boolean_section(text: &str, section: &str) -> BTreeMap<String, bool> {
    let mut out = BTreeMap::new();
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if !inside {
            inside = line == format!("\"{section}\": {{");
            continue;
        }
        if line.starts_with('}') {
            break;
        }
        let Some((key, value)) = line.trim_end_matches(',').split_once(": ") else {
            continue;
        };
        let key = key.trim_matches('"');
        if value == "true" {
            out.insert(key.to_owned(), true);
        } else if value == "false" {
            out.insert(key.to_owned(), false);
        }
    }
    out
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
    match support_data()
        .declarations
        .get(&declaration_key(property, value))
    {
        Some(true) => SupportFact::Yes,
        Some(false) => SupportFact::No,
        None => SupportFact::Unknown,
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
    fn unlisted_features_stay_unknown() {
        assert_eq!(
            evaluate_supports("(definitely-unknown-dui-feature: value)"),
            SupportFact::Unknown,
        );
        assert_eq!(
            evaluate_supports("(display: grid) and (definitely-unknown-dui-feature: value)"),
            SupportFact::Unknown,
        );
        assert_eq!(
            evaluate_supports("(display: grid) or (definitely-unknown-dui-feature: value)"),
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
