//! Compute the same path for a single live handle and for a complete
//! sibling list. A tag's ordinal counts only earlier elements of that name.
//! DOM local names are nonempty and cannot contain NUL. Empty fields in a
//! sibling list preserve all non-element slots. In a walk from leaf to root
//! an empty field separates levels. The wire format preserves JS UTF-16.

use std::{cell::RefCell, collections::BTreeMap};

use super::super::utf16;

thread_local! {
    static OUTPUT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

fn segment(output: &mut Vec<u16>, tag: &[u16], index: usize) {
    output.push(b'/' as u16);
    output.extend_from_slice(tag);
    output.push(b'[' as u16);
    output.extend(index.to_string().encode_utf16());
    output.push(b']' as u16);
}

fn siblings(names: &[u16], output: &mut Vec<u16>) {
    let mut ordinals = BTreeMap::<&[u16], usize>::new();
    for (slot, name) in names.split(|unit| *unit == 0).enumerate() {
        if slot != 0 {
            output.push(0);
        }
        if !name.is_empty() {
            let count = ordinals.entry(name).or_default();
            *count += 1;
            segment(output, name, *count);
        }
    }
}

fn ancestors(names: &[u16], output: &mut Vec<u16>) {
    let mut parts = Vec::new();
    let mut fields = names.split(|unit| *unit == 0);
    while let Some(name) = fields.next() {
        if name.is_empty() {
            break;
        }
        let preceding = fields.by_ref().take_while(|tag| !tag.is_empty());
        let ordinal = 1 + preceding.filter(|tag| *tag == name).count();
        parts.push((name, ordinal));
    }
    if parts.is_empty() {
        output.push(b'/' as u16);
    }
    for (tag, index) in parts.into_iter().rev() {
        segment(output, tag, index);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_paths(single: bool) -> usize {
    utf16::read(|names| {
        OUTPUT.with_borrow_mut(|output| {
            output.clear();
            if single {
                ancestors(names, output);
            } else {
                siblings(names, output);
            }
            output.len()
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_result() -> *const u16 {
    OUTPUT.with_borrow(|output| output.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &str, single: bool) -> String {
        utf16::write(names);
        let length = dui_dom_paths(single);
        OUTPUT.with_borrow(|output| {
            assert_eq!(output.len(), length);
            String::from_utf16_lossy(output)
        })
    }

    #[test]
    fn tree_walk_and_serialization_agree_on_names_ordinals_and_gaps() {
        let names = ["", "g", "foreignObject", "", "g", "", "표", "표", ""];
        let result = [
            "",
            "/g[1]",
            "/foreignObject[1]",
            "",
            "/g[2]",
            "",
            "/표[1]",
            "/표[2]",
            "",
        ];
        assert_eq!(paths(&names.join("\0"), false), result.join("\0"));
        for (slot, name) in names.iter().enumerate() {
            if name.is_empty() {
                continue;
            }
            let mut level = names[..=slot]
                .iter()
                .copied()
                .rev()
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>();
            level.extend(["", "svg", "aside", "", "body", "", "html"]);
            assert_eq!(
                paths(&level.join("\0"), true),
                format!("/html[1]/body[1]/svg[1]{}", result[slot])
            );
        }
        assert_eq!(paths("", true), "/");
        assert_eq!(paths("", false), "");
    }

    #[test]
    fn wide_lists_and_long_local_names_are_not_truncated() {
        let long = format!("app-{}", "x".repeat(5000));
        let mut rows = vec!["label"; 10_000];
        rows.push(&long);
        let result = paths(&rows.join("\0"), false);
        assert!(result.ends_with(&format!("/label[10000]\0/{long}[1]")));
        assert_eq!(paths("a", false), "/a[1]");
    }
}
