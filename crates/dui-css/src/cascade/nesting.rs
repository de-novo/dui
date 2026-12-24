//! Nested style rules (CSS Nesting 1): the selector of a nested rule, written out against the
//! selector list of the rule around it.

use super::selector::{parse_selector, selector_subject_is_pseudo_element, split_selector_list};

/// The selector list that `nested` stands for inside a rule for `parent`, or nothing when it
/// can match no element.
pub(crate) fn nested_selector(parent: &str, nested: &str) -> Option<String> {
    // `&` stands for elements only, so a pseudo-element of the outer rule matches nothing.
    let parents: Vec<&str> = split_selector_list(parent)
        .into_iter()
        .filter(|selector| !selector_subject_is_pseudo_element(&parse_selector(selector).0))
        .collect();
    if parents.is_empty() {
        return None;
    }
    let list: Vec<String> = split_selector_list(nested)
        .into_iter()
        .map(|selector| written_out(&parents, selector))
        .collect();
    Some(list.join(", "))
}

fn written_out(parents: &[&str], selector: &str) -> String {
    let places = nesting_selectors(selector);
    // A relative selector starts at the outer rule's elements.
    let relative = selector.starts_with(['>', '+', '~']);
    let start = if relative || places.is_empty() {
        format!("{} ", in_place(parents, "", " "))
    } else {
        String::new()
    };
    let mut out = start;
    let mut from = 0;
    for place in places {
        out.push_str(&selector[from..place]);
        let parent = in_place(parents, &out, &selector[place + 1..]);
        out.push_str(&parent);
        from = place + 1;
    }
    out.push_str(&selector[from..]);
    out
}

/// The outer rule between `before` and `after`. `&` is `:is(…)` with the outer selector list;
/// one selector alone is written as it is where that means the same.
fn in_place(parents: &[&str], before: &str, after: &str) -> String {
    let joins = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '\\') || !c.is_ascii();
    let plain = match parents {
        [parent] => {
            let compound = parse_selector(parent).0.compounds.len() == 1;
            let named = parent.starts_with(|c| c == '*' || joins(c));
            let starts_compound = before.is_empty() || before.ends_with([' ', '>', '+', '~']);
            !after.starts_with(joins)
                && (before.is_empty() || compound && (starts_compound || !named))
        }
        _ => false,
    };
    if plain {
        parents.concat()
    } else {
        format!(":is({})", parents.join(", "))
    }
}

/// Where `&` stands for the outer rule: not in a string, an attribute or an escape.
fn nesting_selectors(selector: &str) -> Vec<usize> {
    let mut places = Vec::new();
    let mut quote = None;
    let mut brackets = 0usize;
    let mut escaped = false;
    for (index, c) in selector.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (c, quote) {
            ('\\', _) => escaped = true,
            (_, Some(mark)) => {
                if c == mark {
                    quote = None;
                }
            }
            ('"' | '\'', None) => quote = Some(c),
            ('[', None) => brackets += 1,
            (']', None) => brackets = brackets.saturating_sub(1),
            ('&', None) if brackets == 0 => places.push(index),
            _ => {}
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use super::nested_selector;

    #[test]
    fn a_nested_selector_is_written_out_against_the_outer_rule() {
        for (parent, nested, expected) in [
            (".a", "&:hover", ".a:hover"),
            (".a .b", "&:hover", ".a .b:hover"),
            (".a", "& > *", ".a > *"),
            (".a", ".b", ".a .b"),
            (".a", "> .b", ".a > .b"),
            (".a", "+ &", ".a + .a"),
            (".a", ":where(.peer) &", ":where(.peer) .a"),
            (".a .b", ".c &", ".c :is(.a .b)"),
            ("p", ".c&", ".c:is(p)"),
            (".a", ":is(.dark &)", ":is(.dark .a)"),
            (".a, #b", "&:hover, .c", ":is(.a, #b):hover, :is(.a, #b) .c"),
            (".a", "&[title='&']", ".a[title='&']"),
            (".a", r"&.x\&y", r".a.x\&y"),
            (".a::after, .b", "&:hover", ".b:hover"),
        ] {
            let written = nested_selector(parent, nested);
            assert_eq!(
                written.as_deref(),
                Some(expected),
                "{parent} {{ {nested} }}"
            );
        }
        assert_eq!(nested_selector(".a::after", "&:hover"), None);
    }
}
