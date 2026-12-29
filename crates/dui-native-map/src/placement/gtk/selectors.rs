//! Match one GTK CSS node against an ordered list of provider keys.
//! https://docs.gtk.org/gtk4/css-overview.html
//! Only a node name and its style classes are known. A parent, sibling,
//! widget ID or pseudo-class must never become an unconditional match.
use super::*;

fn identifier(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c == '-' || c == '_' || c.is_alphanumeric())
}

fn specificity(selector: &str, node: Option<&str>, classes: &[&str]) -> Option<(usize, bool)> {
    let mut parts = selector.trim().split('.');
    let name = parts.next()?;
    let typed = !matches!(name, "" | "*");
    if typed && (!identifier(name) || Some(name) != node) {
        return None;
    }
    let mut count = 0;
    for class in parts {
        if !identifier(class) || !classes.contains(&class) {
            return None;
        }
        count += 1;
    }
    (!name.is_empty() || count > 0).then_some((count, typed))
}

pub(super) fn matching(v: &F) -> Result<F> {
    let node = v.string("name");
    if v.has("name") && node.is_none_or(str::is_empty) {
        return Err("Widget.css-name is not a node name".into());
    }
    let classes = match v.field("classes") {
        Some(F::List(items)) => items.as_slice(),
        Some(class) => std::slice::from_ref(class),
        None => &[],
    };
    let names = classes
        .iter()
        .map(|item| {
            item.text()
                .filter(|name| !name.is_empty())
                .ok_or("Widget.css-classes contains an invalid class")
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut matched = Vec::new();
    for (index, selector) in v.at("selectors").items().iter().enumerate() {
        let Some(key) = selector.text() else { continue };
        // Commas inside a function, quoted string or escape are not
        // separators. Those selectors require facts we do not have.
        if key.contains(['(', ')', '\\', '"', '\'', '[', ']']) {
            continue;
        }
        // A comma list contributes its declarations once, at the
        // specificity of its most specific matching selector.
        if let Some(rank) = key
            .split(',')
            .filter_map(|part| specificity(part, node, &names))
            .max()
        {
            matched.push((rank, index));
        }
    }
    // Equal specificity follows provider order, never class-list order.
    matched.sort_unstable();
    Ok(F::List(
        matched
            .into_iter()
            .map(|((count, _), i)| obj([("index", n(i as f64)), ("byClass", F::Bool(count != 0))]))
            .collect(),
    ))
}
