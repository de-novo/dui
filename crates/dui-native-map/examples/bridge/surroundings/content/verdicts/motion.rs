//! Resolve motion inventory patterns in source order before consulting
//! animation groups. Keep compiler-generated Compose names as aliases.
use super::*;
const GROUPS: [(&str, &str); 10] = [
    ("curves", "`easing`"),
    ("timings", "`timing`"),
    ("constants", "a number of `timing`"),
    ("transitions", "`presence` animation"),
    ("widgets", "the animations of the widget"),
    ("effects", "tracks of the animation"),
    ("shared", "`geometry` with `matched`"),
    ("paths", "the `path` of `geometry`"),
    ("simulations", "the keyframes of `transform`"),
    ("behaviors", "the keyframes of `transform`"),
];
pub(super) fn plain(path: &str) -> &str {
    let s = path.strip_suffix("$default").unwrap_or(path);
    if let Some((prefix, tail)) = s.split_at_checked(s.len().saturating_sub(8))
        && tail.len() == 8
        && tail.starts_with('-')
        && tail
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || v == b'-' || v == b'_')
    {
        prefix
    } else {
        s
    }
}
pub(super) fn alias(s: &str) -> Js {
    verdict("same-as", s, "the same function under its compiled name")
}
pub(super) fn resolve(platform: Js, path: &str) -> Outcome {
    let normalized = if equal(platform, text("Compose")) {
        let plain = plain(path);
        if plain != path {
            return Ok(alias(plain));
        }
        plain
    } else if path.ends_with(')') {
        path.split_once('(').map_or(path, |(prefix, _)| prefix)
    } else {
        path
    };
    let rule = matching(port("moving"), platform, path);
    let gaps = port("gaps");
    if truth(rule) {
        let note = rule.field("note");
        let detail = fallback(get(port("reasons"), note), || {
            fallback(get(gaps, note), || fallback(note, || text("")))
        });
        return Ok(object([
            ("verdict", rule.field("verdict")),
            ("where", fallback(rule.field("where"), || text(""))),
            ("note", detail),
        ]));
    }
    let table = single(port("motionTable"), platform)?;
    let parts: Vec<_> = normalized.split('.').collect();
    for n in [3, 2, 1] {
        let name = text(&parts[parts.len().saturating_sub(n)..].join("."));
        for (group, place) in GROUPS {
            if member(table.field(group), name) == NONE {
                continue;
            }
            let rule = triple(port("ruleOf"), platform, text(group), name)?;
            let open = rule.field("open");
            if is_string(open) {
                return Ok(object([
                    ("verdict", text("open")),
                    ("where", text("")),
                    ("note", get(gaps, open)),
                ]));
            }
            return Ok(verdict("converted", place, ""));
        }
    }
    Ok(NONE)
}
