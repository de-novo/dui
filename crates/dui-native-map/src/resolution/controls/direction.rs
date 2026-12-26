//! Physical shapes keep their edges. Logical corners and alignments follow
//! the widget even when the surrounding text reads in the other direction.
use super::*;

fn other(name: &str) -> &str {
    match name {
        "start" => "end",
        "end" => "start",
        "topStart" => "topEnd",
        "topEnd" => "topStart",
        "bottomStart" => "bottomEnd",
        "bottomEnd" => "bottomStart",
        _ => name,
    }
}
fn corner(name: &str, rtl: bool) -> Option<String> {
    for edge in ["top", "bottom"] {
        let Some(rest) = name.strip_prefix(edge) else {
            continue;
        };
        for word in ["Start", "End"] {
            if let Some(suffix) = rest.strip_prefix(word) {
                let side = if (word == "Start") != rtl {
                    "Left"
                } else {
                    "Right"
                };
                return Some(format!("{edge}{side}{suffix}"));
            }
        }
    }
    None
}
pub(super) fn sides(v: &F) -> F {
    let physical = flag(v, "physical");
    let rtl = v.string("own") == Some("rtl");
    if flag(v, "alignment") {
        return F::object([
            ("alignment", F::Bool(true)),
            ("negative", F::Bool(!physical || rtl)),
        ]);
    }
    let mut keys = vec![];
    for name in names(v.at("keys")) {
        if physical {
            if let Some(key) = corner(name, rtl) {
                if !matches!(v.string("own"), Some("ltr" | "rtl")) {
                    return problem(
                        if name.starts_with("topStart") || name.starts_with("bottomStart") {
                            "start"
                        } else {
                            "end"
                        },
                    );
                }
                keys.push(F::Text(key))
            } else {
                keys.push(text(name))
            }
        } else {
            let i = name
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(name.len());
            keys.push(F::Text(format!("{}{}", other(&name[..i]), &name[i..])));
        }
    }
    F::object([("keys", F::List(keys))])
}

pub(super) fn plan(v: &F) -> Option<F> {
    let own = v.string("own");
    let kind = v.string("kind")?;
    if kind == "scrollbarSide" {
        return Some(text(if own == Some("rtl") { "left" } else { "right" }));
    }
    if kind == "ownOffset" {
        return Some(F::Bool(own == Some("rtl")));
    }
    if v.string("outside") == own {
        return None;
    }
    let rule = v.at("rule");
    match kind {
        "ownSides" | "ownColumns" => Some(F::Bool(true)),
        "ownPicture" if flag(v, "turning") => {
            let mut out = F::object([]);
            if own != Some("ltr") {
                // Flutter stores the reflection by columns.
                let matrix = [
                    -1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
                ];
                let zero = F::object([("value", F::numeric(0.))]);
                out.put(
                    "transform",
                    F::List(matrix.into_iter().map(F::numeric).collect()),
                );
                out.put("around", F::object([("x", zero.clone()), ("y", zero)]));
            }
            Some(out)
        }
        "ownOrder" => {
            let Some(axis) = given(v, "axis").or_else(|| rule.field("axis")) else {
                return Some(problem(
                    "It depends on the axis of the children, and the facts do not include direction",
                ));
            };
            let vertical = axis.text() == Some("vertical");
            let mut changes = vec![];
            if vertical || rule.has("axis") {
                for (i, item) in v.at("facts").items().iter().enumerate() {
                    let path = item.string("path")?;
                    if names(rule.at("across"))
                        .any(|key| path.strip_suffix(key).is_some_and(|s| s.ends_with('.')))
                    {
                        let mut change = F::object([("at", pos(i)?)]);
                        if let Some(s) = item.string("value")
                            && other(s) != s
                        {
                            change.put("value", text(other(s)));
                        }
                        changes.push(change);
                    }
                }
            }
            Some(F::object([
                ("reverse", F::Bool(!vertical)),
                ("changes", F::List(changes)),
            ]))
        }
        _ => None,
    }
}
