//! Sheet sizing. A fixed frame overrides a descendant that would have
//! expanded. A fitted axis offers no extra room in the first place.
use super::{
    F,
    bindings::{last, list},
};

const AXES: [&str; 2] = ["wide", "high"];

fn class(node: &F) -> &str {
    let name = node.string("type").unwrap_or_default();
    name.strip_prefix("SwiftUI.")
        .or_else(|| name.strip_prefix("SwiftUICore."))
        .unwrap_or(name)
}

fn includes(values: &F, name: &str) -> bool {
    values.items().iter().any(|v| v.text() == Some(name))
}

fn axes(node: &F, rule: &F) -> [bool; 2] {
    if !node.is_object() {
        return [false; 2];
    }
    let name = class(node);
    let args = node.at("arguments");
    let styled = rule.at("styled").field(name).is_some_and(|style| {
        style
            .pairs()
            .iter()
            .all(|(k, v)| args.string(k).map(last) == v.text())
    });
    let mut taken = AXES.map(|key| styled || includes(rule.at(key), name));
    let along = rule.at("along").string(name);
    let modified = node.string("type") == Some("modified");
    if modified || along.is_some() || includes(rule.at("around"), name) {
        let children = [args.at("content"), node.at("children")]
            .into_iter()
            .flat_map(list)
            .flat_map(list)
            .filter(|v| v.is_object());
        for child in children {
            let more = if along.is_some() && Some(class(child)) == rule.string("spacer") {
                AXES.map(|key| Some(key) == along)
            } else {
                axes(child, rule)
            };
            for i in 0..2 {
                taken[i] |= more[i]
            }
            if modified {
                break;
            }
        }
    }
    for fact in node.at("facts").items() {
        let value = fact.at("value");
        for (i, size, most) in [(0, "width", "maxWidth"), (1, "height", "maxHeight")] {
            if value.string(most).map(last) == Some("infinity") {
                taken[i] = true
            } else if value.at(size) != &F::Null {
                taken[i] = false
            }
        }
    }
    taken
}

fn sizing(value: &F) -> (Option<&str>, [bool; 2]) {
    if !value.is_object() {
        let word = value.text().map(last);
        return (word, [word == Some("fitted"); 2]);
    }
    let args = value.at("arguments");
    let name = value.string("type");
    let (word, mut fitted) = args.field("self").map_or_else(
        || {
            (
                name.map(|s| last(s.split('(').next().unwrap_or_default())),
                [false; 2],
            )
        },
        sizing,
    );
    if name.is_some_and(|n| n.contains(".fitted(")) {
        for (i, key) in ["horizontal", "vertical"].iter().enumerate() {
            fitted[i] |= args.at(key) == &F::Bool(true)
        }
    }
    (word, fitted)
}

pub fn starts<'a>(rule: &'a F, value: &F) -> Option<&'a F> {
    rule.at("startsAs")
        .field(sizing(value).0.unwrap_or_default())
}

pub fn offered(content: &[F], rule: &F, size: &F) -> F {
    let mut result = F::object([]);
    if let [node] = content {
        let taken = axes(node, rule);
        let fitted = sizing(size).1;
        for (i, name) in AXES.iter().enumerate() {
            if taken[i] && !fitted[i] {
                result.put(name, F::numeric(1.))
            }
        }
    }
    result
}
