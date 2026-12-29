use super::{Languages, Result};
use regex::Regex;
use serde::Serialize;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Dates {
    weekdays: Vec<String>,
    months: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    months_alone: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zero: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    day: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<String>,
}

// The generated Dart uses both \uXXXX and \u{...}, plus escaped punctuation.
pub(super) fn decode(raw: &str) -> Result<String> {
    static UNICODE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\\u\{?([0-9a-fA-F]+)\}?").expect("Unicode escape"));
    static ESCAPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\(.)").expect("Dart escape"));
    let mut text = String::new();
    let mut start = 0;
    for capture in UNICODE.captures_iter(raw) {
        let matched = capture.get(0).expect("whole match");
        text.push_str(&raw[start..matched.start()]);
        let code = u32::from_str_radix(&capture[1], 16)?;
        text.push(char::from_u32(code).ok_or_else(|| format!("Invalid code point {code}"))?);
        start = matched.end();
    }
    text.push_str(&raw[start..]);
    Ok(ESCAPE.replace_all(&text, "$1").into_owned())
}

fn texts(list: &str) -> Result<Vec<String>> {
    static STRING: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"'((?:[^'\\]|\\.)*)'").expect("Dart string"));
    STRING.captures_iter(list).map(|c| decode(&c[1])).collect()
}

// Only the first run of d or y supplies the number. Quoted literals survive.
fn around(body: &str, field: char) -> Result<Option<String>> {
    let prefix = format!("    '{field}': ");
    let Some(raw) = body
        .lines()
        .find_map(|line| line.strip_prefix(&prefix)?.strip_suffix(','))
    else {
        return Ok(None);
    };
    let pattern = if let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        decode(&inner.replace('\'', r"\'"))?
    } else {
        let Some(first) = texts(raw)?.into_iter().next() else {
            return Ok(None);
        };
        first
    };
    if pattern.is_empty() || pattern == field.to_string() {
        return Ok(None);
    }
    let mut value = pattern;
    if let Some(start) = value.find(field) {
        let count = value[start..].chars().take_while(|c| *c == field).count();
        value.replace_range(start..start + count, if count > 1 { "{2}" } else { "{}" });
    }
    Ok(Some(value.replace('\'', "")))
}

pub(super) fn attach(text: &str, languages: &mut Languages) -> Result<()> {
    let pattern = Regex::new(r"(?ms)^  '(\w+)': <String, String>\{(.*?)^  \},")?;
    let patterns: BTreeMap<_, _> = pattern
        .captures_iter(text)
        .map(|c| c.extract::<2>().1)
        .map(|[name, body]| (name, body))
        .collect();
    let symbols = Regex::new(r"(?ms)^  '(\w+)': intl\.DateSymbols\((.*?)^  \),")?;
    let lists =
        Regex::new(r"(?s)\b(NARROWWEEKDAYS|MONTHS|STANDALONEMONTHS): const <String>\[(.*?)\]")?;
    let zero = Regex::new(r"\bZERODIGIT: '(.+?)'")?;
    for (_, [name, body]) in symbols.captures_iter(text).map(|c| c.extract()) {
        let fields: BTreeMap<_, _> = lists
            .captures_iter(body)
            .map(|c| c.extract::<2>().1)
            .map(|[key, list]| (key, list))
            .collect();
        let list = |key: &str| {
            texts(
                fields
                    .get(key)
                    .ok_or_else(|| format!("Missing {key} for {name}"))?,
            )
        };
        let weekdays = list("NARROWWEEKDAYS")?;
        let months = list("MONTHS")?;
        let alone = list("STANDALONEMONTHS")?;
        let pattern = patterns.get(name).copied().unwrap_or_default();
        let dates = Dates {
            weekdays,
            months_alone: (alone.join(",") != months.join(",")).then_some(alone),
            months,
            zero: zero.captures(body).map(|c| decode(&c[1])).transpose()?,
            day: around(pattern, 'd')?,
            year: around(pattern, 'y')?,
        };
        if let Some(language) = languages.get_mut(name) {
            language.dates = Some(dates);
        }
    }
    Ok(())
}
