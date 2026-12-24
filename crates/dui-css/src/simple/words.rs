//! Numbers, lengths and keyword sets shared by the simple style grammars.

use dui_core::source_model::StyleValue as V;

pub(super) fn number(raw: &str) -> Option<f64> {
    raw.parse().ok().or_else(|| {
        match crate::evaluation::calc_value(raw, &std::collections::BTreeMap::new()) {
            Some(crate::evaluation::CalcValue::Number(value)) => Some(value),
            _ => None,
        }
    })
}

/// MathML Core §4.5 `math-depth`: a whole number, `auto-add`, or `add()` of a whole number.
pub(super) fn math_depth(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if lower == "auto-add" {
        return Some(V::Keyword { value: lower });
    }
    let step = lower
        .strip_prefix("add(")
        .and_then(|step| step.strip_suffix(')'));
    let level = number(step.unwrap_or(&lower).trim())?;
    let whole = level.fract() == 0.0 && level.abs() <= f64::from(i32::MAX);
    whole.then(|| {
        if step.is_some() {
            V::Keyword {
                value: format!("add({level})"),
            }
        } else {
            V::Number { value: level }
        }
    })
}

pub(super) fn px(value: f64) -> V {
    V::Length {
        value,
        unit: dui_core::source_model::LengthUnit::Px,
    }
}

pub(super) fn auto() -> V {
    V::Keyword {
        value: "auto".into(),
    }
}

pub(super) fn word_set(lower: &str, groups: &[&[&str]]) -> Option<String> {
    let mut chosen: Vec<Option<&str>> = vec![None; groups.len()];
    for word in lower.split_ascii_whitespace() {
        let index = groups.iter().position(|group| group.contains(&word))?;
        if chosen.get_mut(index)?.replace(word).is_some() {
            return None;
        }
    }
    let words: Vec<&str> = chosen.into_iter().flatten().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// `<dashed-ident>#` or one `<dashed-ident>`. Names are case-sensitive (CSS Values 4 §4.2).
pub(super) fn names(raw: &str, list: bool) -> Option<V> {
    let names: Vec<&str> = raw.split(',').map(str::trim).collect();
    if (!list && names.len() != 1) || names.iter().any(|name| !name.starts_with("--")) {
        return None;
    }
    words(names.join(", "))
}

pub(super) fn words(value: String) -> Option<V> {
    Some(V::Keyword { value })
}

/// One CSS string in either quote style. Escapes stay unresolved instead of being guessed.
pub(super) fn quoted_text(raw: &str) -> Option<V> {
    let quote = raw.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let text = raw.strip_prefix(quote)?.strip_suffix(quote)?;
    if text.contains(['\\', quote]) {
        return None;
    }
    words(format!("\"{text}\""))
}
