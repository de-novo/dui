//! Decides what a page's raw readings mean: its links, its closed navigation menus, its focus
//! order and its overflowing text. The page only reads the DOM; it cannot load Rust.

use regex::Regex;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};
use url::Url;

const MAX_DISCLOSURES: usize = 24;
const MAX_LABEL: usize = 60;
const MAX_TEXT: usize = 120;
/// A wrapper this many levels up can draw the focus indicator of its control.
const MAX_WRAPPERS: usize = 4;

/// Endings of files that are not screens.
const FILES: [&str; 23] = [
    "json", "xml", "rss", "atom", "pdf", "zip", "svg", "png", "jpg", "jpeg", "webp", "gif", "csv",
    "txt", "ico", "woff", "woff2", "avif", "mp3", "mp4", "css", "js", "mjs",
];

/// Labels of controls that must not be pressed while looking for links.
static DESTRUCTIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\b)(logout|log out|sign out|delete|remove|reset|destroy)(?-u:\b)|로그아웃|삭제|제거|초기화|탈퇴|退出|删除|移除|重置|ログアウト|削除|リセット",
    )
    .expect("fixed pattern")
});

pub(super) fn rows<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

pub(super) fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// The characters that `\s` and `trim()` mean in JavaScript.
pub(super) fn is_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

/// The first `max` UTF-16 units, as audits compare texts that the page cut.
pub(super) fn cut(text: &str, max: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(max).collect();
    String::from_utf16_lossy(&units)
}

pub(super) fn one_line(text: &str, max: usize) -> String {
    let words: Vec<_> = text
        .split(is_space)
        .filter(|word| !word.is_empty())
        .collect();
    cut(&words.join(" "), max)
}

/// Halves round up, as in `Math.round`.
pub(super) fn rounded(value: &Value) -> i64 {
    (value.as_f64().unwrap_or_default() + 0.5).floor() as i64
}

/// Path, query and fragment. An empty query or fragment has no mark, as in `location`.
pub(super) fn address(url: &Url) -> String {
    let part = |mark: &str, part: Option<&str>| {
        part.filter(|part| !part.is_empty())
            .map_or_else(String::new, |part| format!("{mark}{part}"))
    };
    format!(
        "{}{}{}",
        url.path(),
        part("?", url.query()),
        part("#", url.fragment())
    )
}

/// The texts in the order of `Array.sort`, by UTF-16 unit.
pub(super) fn in_js_order(texts: &[Value]) -> Vec<&str> {
    let mut texts: Vec<_> = texts.iter().filter_map(Value::as_str).collect();
    texts.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    texts
}

/// The local screens that a page's links open, sorted.
pub(super) fn screen_paths(reading: &Value) -> Vec<String> {
    let Ok(page) = Url::parse(text(reading, "location")) else {
        return Vec::new();
    };
    let place = |url: &Url| {
        (
            url.scheme().to_owned(),
            url.host_str().map(str::to_owned),
            url.port(),
        )
    };
    let paths: BTreeSet<_> = rows(reading, "links")
        .iter()
        .filter_map(Value::as_str)
        .filter_map(|href| Url::parse(href).ok())
        .filter(|url| place(url) == place(&page) && !url.path().starts_with("//"))
        .filter(|url| {
            let ending = url.path().rsplit_once('.').map(|(_, ending)| ending);
            !ending.is_some_and(|ending| FILES.iter().any(|file| file.eq_ignore_ascii_case(ending)))
        })
        .map(|url| address(&url))
        .collect();
    paths.into_iter().collect()
}

/// The closed navigation menus that are safe to open, by their place in the reading.
pub(super) fn safe_disclosures(reading: &Value) -> Vec<usize> {
    rows(reading, "disclosures")
        .iter()
        .enumerate()
        .filter(|(_, control)| control["blocked"] == false)
        .filter(|(_, control)| {
            let label = ["shown", "ariaLabel", "text"]
                .map(|key| text(control, key))
                .into_iter()
                .find(|label| !label.is_empty())
                .unwrap_or_default();
            !DESTRUCTIVE.is_match(label)
        })
        .map(|(index, _)| index)
        .take(MAX_DISCLOSURES)
        .collect()
}

/// Tag, label and rectangle rounded like render-tree nodes, so audits can match the two.
fn control(reading: &Value) -> Map<String, Value> {
    let mut record = Map::new();
    record.insert("tag".into(), text(reading, "tag").to_lowercase().into());
    let role = text(reading, "role");
    if !role.is_empty() {
        record.insert("role".into(), role.into());
    }
    let label = ["ariaLabel", "shown"]
        .map(|key| text(reading, key))
        .into_iter()
        .find(|label| !label.is_empty())
        .unwrap_or_default();
    record.insert("label".into(), one_line(label, MAX_LABEL).into());
    let rect = &reading["rect"];
    record.insert(
        "rect".into(),
        json!({
            "x": rounded(&rect["x"]),
            "y": rounded(&rect["y"]),
            "width": rounded(&rect["width"]),
            "height": rounded(&rect["height"]),
        }),
    );
    record
}

/// The controls a keyboard user should reach with Tab. `null` when the page has no reading.
pub(super) fn keyboard_targets(reading: &Value) -> Value {
    let Some(controls) = reading.as_array() else {
        return Value::Null;
    };
    controls
        .iter()
        .filter(|control| {
            let has = |side: &str| {
                control["rect"][side]
                    .as_f64()
                    .is_some_and(|size| size > 0.0)
            };
            control["excluded"] == false
                && control["tabIndex"].as_i64().is_some_and(|index| index >= 0)
                && control["visible"] == true
                && has("width")
                && has("height")
        })
        .map(|reading| Value::Object(control(reading)))
        .collect()
}

fn outlined(element: &Value) -> bool {
    let width = text(element, "outlineWidth")
        .trim_end_matches("px")
        .parse::<f64>()
        .is_ok_and(|width| width > 0.0);
    match text(element, "outlineStyle") {
        "none" | "" => false,
        "auto" => true,
        _ => width,
    }
}

/// The control that Tab focused, with what paints its focus indicator. `null` when none has focus.
pub(super) fn focus_stop(reading: &Value) -> Value {
    if !reading.is_object() {
        return Value::Null;
    }
    // A wrapper can draw the indicator with :focus-within, like a select inside its label.
    let around = || {
        rows(reading, "wrappers")
            .iter()
            .take(MAX_WRAPPERS)
            .find(|wrapper| outlined(wrapper))
            .is_some_and(|wrapper| wrapper["focusWithin"] == true)
    };
    let indicator = if outlined(reading) {
        "outline"
    } else if text(reading, "boxShadow") != "none" {
        "box-shadow"
    } else if around() {
        "outline on a :focus-within wrapper"
    } else {
        ""
    };
    let mut stop = control(reading);
    stop.insert("focusVisible".into(), (!indicator.is_empty()).into());
    stop.insert("indicator".into(), indicator.into());
    stop.into()
}

/// A short selector for an element, from its test ID, its ID or its nearest ancestors.
fn selector(element: &Value) -> String {
    let test_id = text(element, "testId");
    if !test_id.is_empty() {
        return format!("[data-testid={}]", Value::from(test_id));
    }
    let id = text(element, "escapedId");
    if !id.is_empty() {
        return format!("#{id}");
    }
    let mut parts: Vec<_> = rows(element, "path")
        .iter()
        .map(|step| {
            let name = text(step, "name");
            match step["twins"].as_u64() {
                Some(twins) if twins > 1 => format!("{name}:nth-of-type({})", step["place"]),
                _ => name.to_owned(),
            }
        })
        .collect();
    parts.reverse();
    parts.join(" > ")
}

/// Text that its own box cuts off, once per selector, and keys without a translation.
pub(super) fn locale_audit(reading: &Value) -> Value {
    if !reading.is_object() {
        return Value::Null;
    }
    let mut seen = BTreeSet::new();
    let mut overflows = Vec::new();
    for element in rows(reading, "texts") {
        let size = |key: &str| element[key].as_i64().unwrap_or_default();
        let exceeds = |inner: &str, outer: &str| size(outer) > 0 && size(inner) > size(outer) + 1;
        let across =
            text(element, "textOverflow") != "ellipsis" && exceeds("scrollWidth", "clientWidth");
        let down = matches!(text(element, "overflowY"), "hidden" | "clip")
            && exceeds("scrollHeight", "clientHeight");
        if !across && !down {
            continue;
        }
        let selector = selector(element);
        if !seen.insert(selector.clone()) {
            continue;
        }
        let mut row = BTreeMap::from([
            ("selector", Value::from(selector)),
            (
                "text",
                cut(text(element, "text").trim_matches(is_space), MAX_TEXT).into(),
            ),
        ]);
        for key in ["scrollWidth", "clientWidth", "scrollHeight", "clientHeight"] {
            row.insert(key, size(key).into());
        }
        overflows.push(json!(row));
    }
    let mut missing = in_js_order(rows(reading, "missingKeys"));
    missing.dedup();
    let direction = text(reading, "direction");
    json!({
        "documentDir": if direction.is_empty() { "ltr" } else { direction },
        "htmlLang": Some(text(reading, "language")).filter(|language| !language.is_empty()),
        "overflows": overflows,
        "runtimeMissingKeys": missing,
    })
}

#[cfg(test)]
mod tests;
