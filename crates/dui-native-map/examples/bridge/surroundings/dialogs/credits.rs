//! The credit address is hidden when a display name precedes it.
use super::*;
fn space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}
fn person(line: &str) -> (&str, bool) {
    let trimmed = line.trim_end_matches(space);
    let valid = |prefix: &str| {
        !prefix
            .trim_end_matches(space)
            .contains(['\n', '\r', '\u{2028}', '\u{2029}'])
    };
    if let Some((prefix, address)) = trimmed.strip_suffix('>').and_then(|v| v.rsplit_once('<'))
        && !address.is_empty()
        && !address.contains('>')
        && valid(prefix)
    {
        let name = prefix.trim_end_matches(space);
        return (if name.is_empty() { address } else { name }, true);
    }
    for (i, _) in trimmed.match_indices("http") {
        let page = &trimmed[i..];
        if let Some(rest) = page
            .strip_prefix("https://")
            .or_else(|| page.strip_prefix("http://"))
            && !rest.is_empty()
            && !rest.contains(space)
            && valid(&trimmed[..i])
        {
            let name = trimmed[..i].trim_end_matches(space);
            return (if name.is_empty() { page } else { name }, true);
        }
    }
    (line, false)
}
fn row(role: &str, people: Js) -> Option<Js> {
    let values = if is_string(people) {
        let items = array();
        for name in string_value(people).split('\n') {
            append(items, text(name))
        }
        items
    } else {
        people
    };
    if !is_array(values) || length(values) == 0 {
        return None;
    }
    let names = array();
    let numbers = fresh();
    let mut links = 0;
    for (i, line) in entries(values).enumerate() {
        if !is_string(line) {
            return None;
        }
        let raw = string_value(line);
        let (name, linked) = person(&raw);
        append(names, text(name));
        if linked {
            links += 1;
            let field = if links == 1 {
                text("link")
            } else {
                text(&format!("link-{links}"))
            };
            set(numbers, field, numeric(i as f64))
        }
    }
    let control = object([("kind", text("about-credit")), ("numbers", numbers)]);
    let slots = object([("role", list(&[text(role)])), ("names", names)]);
    Some(object([
        ("control", control),
        ("slots", slots),
        ("content", array()),
    ]))
}
pub(super) fn groups(given: Js) -> Option<Js> {
    let groups = array();
    for (key, role) in [
        ("authors", "Created by"),
        ("documenters", "Documented by"),
        ("translator-credits", "Translated by"),
        ("artists", "Design by"),
    ] {
        let value = given.field(key);
        if value != NONE && !null(value) {
            append(groups, row(role, value)?)
        }
    }
    Some(groups)
}
