//! One-based ordinals are local to one indexed document. A structural
//! mutation discards the proof, so accepted records preserve parent links.
use super::{CASCADE, EMPTY, INVALIDATE, OTHER, RETAIN, TEXT, TIMING, accepts_text, utf16};
use std::collections::BTreeSet;

#[derive(Default)]
struct Element {
    parent: usize,
    container: usize,
    changed_text: bool,
    changed_visual: bool,
}

#[derive(Default)]
pub(super) struct Tree {
    elements: Vec<Element>,
    visual_changes: bool,
    added_timings: BTreeSet<usize>,
}

impl Tree {
    pub(super) fn begin_records(&mut self) {
        // The final CSSOM only proves a delay-only addition within this delivery.
        self.added_timings.clear();
    }

    pub(super) fn timing_added(&self, id: usize) -> bool {
        self.added_timings.contains(&id)
    }

    fn get(&self, id: usize) -> Option<&Element> {
        self.elements.get(id.checked_sub(1)?)
    }

    fn valid(&self, id: usize) -> bool {
        let mut current = id;
        loop {
            let Some(element) = self.get(current) else {
                return false;
            };
            // A fixed container retains its own geometry after a text
            // change. A visual selector can move the root itself.
            if element.changed_visual || (current != id && element.changed_text) {
                return false;
            }
            if element.parent == 0 {
                return true;
            }
            current = element.parent;
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_element(parent: usize, contained: bool) -> usize {
    CASCADE.with_borrow_mut(|data| {
        let tree = &mut data.tree;
        let id = tree.elements.len() + 1;
        let inherited = match tree.get(parent) {
            Some(entry) => entry.container,
            None if parent == 0 && id == 1 => 0,
            None => return 0,
        };
        tree.elements.push(Element {
            parent,
            container: if contained { id } else { inherited },
            ..Element::default()
        });
        id
    })
}

/// Keep an empty list distinct from nonempty text and from a list with
/// any non-text node. ECMAScript trim excludes U+0085 and includes U+FEFF.
#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_content(previous: u32, text: bool) -> u32 {
    if !text || previous == OTHER {
        return OTHER;
    }
    if previous == TEXT
        || utf16::read(|units| {
            units.iter().any(|unit| {
                char::from_u32(u32::from(*unit))
                    .is_none_or(|ch| ch == '\u{85}' || (!ch.is_whitespace() && ch != '\u{feff}'))
            })
        })
    {
        TEXT
    } else {
        EMPTY
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_text(
    owner: usize,
    child_list: bool,
    removed: u32,
    added: u32,
) -> bool {
    CASCADE.with_borrow_mut(|data| {
        let tree = &mut data.tree;
        let Some(container) = tree.get(owner).map(|node| node.container) else {
            return false;
        };
        // Character data is already a child of its owner. Replacing
        // children of the container directly is a stronger mutation.
        if !accepts_text(
            container != 0,
            !child_list || owner != container,
            removed == TEXT,
            added == TEXT,
        ) {
            return false;
        }
        tree.elements[container - 1].changed_text = true;
        true
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_style(count: usize, exact: bool) -> bool {
    count != 0 && exact
}

/// Apply an attribute decision after any requested CSSOM reads.
#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_apply(id: usize, action: u32) -> bool {
    CASCADE.with_borrow_mut(|data| {
        let tree = &mut data.tree;
        if tree.get(id).is_none() {
            return false;
        }
        match action {
            RETAIN => true,
            INVALIDATE | TIMING => {
                if action == TIMING {
                    tree.added_timings.insert(id);
                }
                tree.visual_changes = true;
                tree.elements[id - 1].changed_visual = true;
                true
            }
            _ => false,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_target(id: usize, same: bool) -> bool {
    same && CASCADE.with_borrow(|data| data.tree.valid(id))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_extent(id: usize, same: bool, extent: f64) -> bool {
    same && extent.is_finite()
        && CASCADE.with_borrow(|data| !data.tree.visual_changes && data.tree.valid(id))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_scroll(displaced: bool, proven: bool) -> bool {
    displaced && !proven
}

#[cfg(test)]
mod tests {
    use super::super::{
        CLASSES, DISCARD, dui_equivalence_batch, dui_equivalence_revision, dui_equivalence_start,
        dui_equivalence_watch,
    };
    use super::*;

    #[test]
    fn text_invalidates_descendants_of_only_the_nearest_fixed_container() {
        dui_equivalence_start(false, false);
        let root = dui_equivalence_element(0, false);
        let outer = dui_equivalence_element(root, true);
        let inner = dui_equivalence_element(outer, true);
        let owner = dui_equivalence_element(inner, false);
        let cousin = dui_equivalence_element(outer, false);
        utf16::write("div");
        assert!(!dui_equivalence_text(root, false, TEXT, TEXT));
        assert!(!dui_equivalence_text(inner, true, TEXT, TEXT));
        assert!(!dui_equivalence_text(owner, true, OTHER, TEXT));
        assert!(!dui_equivalence_text(owner, true, TEXT, EMPTY));
        assert!(dui_equivalence_text(owner, true, TEXT, TEXT));
        assert!(dui_equivalence_extent(inner, true, 0.));
        assert!(dui_equivalence_target(cousin, true));
        assert!(!dui_equivalence_target(owner, true));
        assert!(dui_equivalence_text(outer, false, TEXT, TEXT));
        assert!(!dui_equivalence_target(inner, true));
        assert!(!dui_equivalence_target(cousin, true));
        assert!(dui_equivalence_target(outer, true));
        for tag in ["style", "title", "textarea", "script"] {
            utf16::write(tag);
            assert!(!dui_equivalence_text(owner, true, TEXT, TEXT));
        }
    }

    #[test]
    fn text_lists_preserve_ecmascript_whitespace_and_reject_structural_changes() {
        utf16::write(" \r\n\u{a0}\u{2028}\u{feff}");
        assert_eq!(dui_equivalence_content(EMPTY, true), EMPTY);
        utf16::write("\u{85}");
        assert_eq!(dui_equivalence_content(EMPTY, true), TEXT);
        utf16::write("");
        assert_eq!(dui_equivalence_content(TEXT, true), TEXT);
        assert_eq!(dui_equivalence_content(TEXT, false), OTHER);
        utf16::write("visible");
        assert_eq!(dui_equivalence_content(OTHER, true), OTHER);
        utf16::edit(|units| units.fill(0xd800));
        assert_eq!(dui_equivalence_content(EMPTY, true), TEXT);
    }

    #[test]
    fn visual_changes_reject_the_root_and_all_page_extents_but_leave_sibling_boxes() {
        dui_equivalence_start(true, true);
        let root = dui_equivalence_element(0, false);
        let changed = dui_equivalence_element(root, true);
        let child = dui_equivalence_element(changed, false);
        let sibling = dui_equivalence_element(root, false);
        assert!(dui_equivalence_extent(root, true, 0.));
        assert!(!dui_equivalence_extent(root, false, 0.));
        assert!(!dui_equivalence_extent(root, true, f64::NAN));
        assert!(!dui_equivalence_extent(root, true, f64::INFINITY));
        assert!(dui_equivalence_apply(changed, INVALIDATE));
        assert!(!dui_equivalence_target(changed, true));
        assert!(!dui_equivalence_target(child, true));
        assert!(dui_equivalence_target(sibling, true));
        assert!(!dui_equivalence_extent(sibling, true, 12.));
        dui_equivalence_start(true, true);
        assert!(!dui_equivalence_target(changed, true));
        assert!(!dui_equivalence_target(0, true));
        assert_eq!(dui_equivalence_element(changed, false), 0);
        assert!(!dui_equivalence_apply(0, RETAIN));
        let fresh = dui_equivalence_element(0, false);
        assert!(dui_equivalence_extent(fresh, true, 0.));
        assert!(!dui_equivalence_apply(fresh, DISCARD));
        assert!(!dui_equivalence_apply(fresh, CLASSES));
    }

    #[test]
    fn sibling_sweep_scroll_and_revision_checks_expire_independently() {
        assert!(dui_equivalence_watch(false, false, 256));
        assert!(!dui_equivalence_watch(false, false, 257));
        assert!(!dui_equivalence_watch(true, false, 0));
        assert!(dui_equivalence_watch(true, true, 0));
        assert!(dui_equivalence_revision(true, true, true));
        assert!(!dui_equivalence_revision(false, true, true));
        assert!(!dui_equivalence_revision(true, true, false));
        assert!(dui_equivalence_batch(true, true, true, true, false));
        assert!(!dui_equivalence_batch(false, true, true, true, false));
        assert!(!dui_equivalence_batch(true, true, true, false, false));
        assert!(!dui_equivalence_scroll(false, false));
        assert!(!dui_equivalence_scroll(true, true));
        assert!(dui_equivalence_scroll(true, false));
        assert!(dui_equivalence_style(1, true));
        assert!(!dui_equivalence_style(0, true));
        assert!(!dui_equivalence_style(1, false));
    }
}
