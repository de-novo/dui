//! Which mutations preserve a proof for an unrelated element. The host
//! observes live handles. The compiled cascade supplies selector names.
//! Invalidating a subtree never turns an absent answer into a measured box.
use super::super::{protocol::protocol, utf16};
use std::{borrow::Cow, cell::RefCell, collections::BTreeSet};

#[path = "equivalence/tree.rs"]
mod tree;

protocol! {
    DISCARD=0, RETAIN=1, INVALIDATE=2, CLASSES=3, TIMING=4,
    LAYOUT_ATTRIBUTE=1, VISUAL_ATTRIBUTE=2, LAYOUT_CLASS=3, VISUAL_CLASS=4,
    ABSENT=0, UNPROVEN=1, PROVEN=2,
    EMPTY=0, TEXT=1, OTHER=2,
}

#[derive(Default)]
struct Cascade {
    complete: bool,
    timing: bool,
    attributes: BTreeSet<Vec<u16>>,
    visual_attributes: BTreeSet<Vec<u16>>,
    classes: BTreeSet<Vec<u16>>,
    visual_classes: BTreeSet<Vec<u16>>,
    tree: tree::Tree,
}
thread_local! {static CASCADE:RefCell<Cascade>=RefCell::default();}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_start(complete: bool, timing: bool) {
    CASCADE.replace(Cascade {
        complete,
        timing,
        ..Cascade::default()
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_selector(kind: u32) {
    CASCADE.with_borrow_mut(|data| {
        let names = match kind {
            LAYOUT_ATTRIBUTE => &mut data.attributes,
            VISUAL_ATTRIBUTE => &mut data.visual_attributes,
            LAYOUT_CLASS => &mut data.classes,
            VISUAL_CLASS => &mut data.visual_classes,
            _ => return,
        };
        names.insert(utf16::read(<[u16]>::to_vec));
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_revision(
    same_css: bool,
    same_control: bool,
    same_url: bool,
) -> bool {
    CASCADE.with_borrow_mut(|data| data.tree.begin_records());
    same_css && same_control && same_url
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_watch(sweep: bool, checking: bool, children: u32) -> bool {
    if sweep {
        checking
    } else {
        children <= super::SIBLING_LIMIT
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_batch(
    same_element: bool,
    same_css: bool,
    same_url: bool,
    same_scroll: bool,
    changed: bool,
) -> bool {
    same_element && same_css && same_url && same_scroll && !changed
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_intersection(
    scroll: bool,
    present: bool,
    scheduled: bool,
    finite: bool,
    size_only: bool,
) -> u32 {
    if scroll || (!present && !scheduled) {
        ABSENT
    } else if present && finite && !size_only {
        PROVEN
    } else {
        UNPROVEN
    }
}

fn accepts_text(contained: bool, inside: bool, old_text: bool, new_text: bool) -> bool {
    contained
        && inside
        && old_text
        && new_text
        && utf16::read(|units| {
            !matches!(
                String::from_utf16_lossy(units).as_str(),
                "style" | "script" | "textarea" | "title"
            )
        })
}

fn equal(units: &[u16], name: &str) -> bool {
    units.iter().copied().eq(name.encode_utf16())
}

// The host transfers the original DOMString. Lowercase each run of Unicode
// scalars as a string, preserving context (e.g. final sigma) and lone units.
fn attribute_name(raw: &[u16]) -> Cow<'_, [u16]> {
    if raw
        .iter()
        .all(|&c| c < 128 && !(c as u8).is_ascii_uppercase())
    {
        return Cow::Borrowed(raw);
    }
    let mut scalars = String::new();
    let mut name = Vec::with_capacity(raw.len());
    for unit in char::decode_utf16(raw.iter().copied()) {
        match unit {
            Ok(scalar) => scalars.push(scalar),
            Err(surrogate) => {
                name.extend(scalars.to_lowercase().encode_utf16());
                scalars.clear();
                name.push(surrogate.unpaired_surrogate());
            }
        }
    }
    name.extend(scalars.to_lowercase().encode_utf16());
    Cow::Owned(name)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_attribute(
    id: usize,
    html: bool,
    namespaced: bool,
    new_value: bool,
) -> u32 {
    CASCADE.with_borrow(|data| {
        utf16::read(|raw| {
            if !data.complete || !html || namespaced {
                return DISCARD;
            }
            let normalized = attribute_name(raw);
            let name = normalized.as_ref();
            // Only this case requires the live class value. Exact equality
            // must be checked before consulting even a [class] selector.
            if equal(name, "class") {
                return CLASSES;
            }
            if data.attributes.contains(name) {
                return DISCARD;
            }
            if equal(name, "style") && data.timing {
                return if data.tree.timing_added(id) {
                    INVALIDATE
                } else if new_value {
                    TIMING
                } else {
                    DISCARD
                };
            }
            let safe = ["aria-", "data-"]
                .iter()
                .any(|prefix| name.get(..prefix.len()).is_some_and(|s| equal(s, prefix)))
                || ["no-intersect", "role", "title"]
                    .iter()
                    .any(|key| equal(name, key));
            if !safe {
                DISCARD
            } else if data.visual_attributes.contains(name) {
                INVALIDATE
            } else {
                RETAIN
            }
        })
    })
}

pub(super) fn tokens(text: &[u16]) -> BTreeSet<&[u16]> {
    text.split(|ch| matches!(ch, 9 | 10 | 12 | 13 | 32))
        .filter(|s| !s.is_empty())
        .collect()
}

/// Class tokens use HTML ASCII whitespace. Keep DOM strings exact, including
/// an embedded NUL or an unpaired surrogate in the token.
#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_classes(old_length: usize, unchanged: bool) -> u32 {
    CASCADE.with_borrow(|data| {
        if unchanged {
            return RETAIN;
        }
        let class = b"class".map(u16::from);
        if data.attributes.contains(class.as_slice()) {
            return DISCARD;
        }
        utf16::read(|text| {
            let Some((old, new)) = text.split_at_checked(old_length) else {
                return DISCARD;
            };
            let mut visual = data.visual_attributes.contains(class.as_slice());
            for key in tokens(old).symmetric_difference(&tokens(new)) {
                if data.classes.contains(*key) {
                    return DISCARD;
                }
                visual |= data.visual_classes.contains(*key);
            }
            if visual { INVALIDATE } else { RETAIN }
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_equivalence_delay() -> bool {
    utf16::read(|name| {
        matches!(
            String::from_utf16_lossy(name).as_str(),
            "animation-delay"
                | "animation-delay-start"
                | "animation-delay-end"
                | "transition-delay"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::tree::*;
    use super::*;
    #[test]
    fn attribute_names_fold_before_matching_but_class_values_remain_exact() {
        dui_equivalence_start(true, false);
        utf16::write("data-ος");
        dui_equivalence_selector(LAYOUT_ATTRIBUTE);
        utf16::write("DATA-ΟΣ");
        assert_eq!(dui_equivalence_attribute(1, true, false, false), DISCARD);
        utf16::write("DaTa-Value");
        assert_eq!(dui_equivalence_attribute(1, true, false, false), RETAIN);
        assert_eq!(dui_equivalence_attribute(1, false, false, false), DISCARD);
        let units = [65, 0xd800, 90, 0xdc00];
        assert_eq!(attribute_name(&units).as_ref(), &[97, 0xd800, 122, 0xdc00]);

        utf16::write("class");
        dui_equivalence_selector(VISUAL_ATTRIBUTE);
        utf16::write("CLASS");
        assert_eq!(dui_equivalence_attribute(1, true, false, false), CLASSES);
        assert_eq!(dui_equivalence_classes(0, true), RETAIN);
        // An absent attribute and an empty string have the same tokens.
        utf16::write("");
        assert_eq!(dui_equivalence_classes(0, false), INVALIDATE);
    }

    #[test]
    fn exact_string_precedes_selector_tests_and_incomplete_cascades_stay_unknown() {
        let attribute = |same| match dui_equivalence_attribute(1, true, false, false) {
            CLASSES => dui_equivalence_classes(0, same),
            action => action,
        };
        utf16::write("class");
        dui_equivalence_start(false, false);
        assert_eq!(attribute(true), DISCARD);
        dui_equivalence_start(true, false);
        dui_equivalence_selector(LAYOUT_ATTRIBUTE);
        assert_eq!(attribute(true), RETAIN);
        assert_eq!(attribute(false), DISCARD);
        utf16::write("aria-label");
        assert_eq!(attribute(false), RETAIN);
        assert_eq!(dui_equivalence_attribute(1, true, true, false), DISCARD);
        dui_equivalence_selector(VISUAL_ATTRIBUTE);
        assert_eq!(attribute(false), INVALIDATE);
        utf16::write("hidden");
        assert_eq!(attribute(false), DISCARD);
    }

    #[test]
    fn class_changes_preserve_whitespace_rules_and_discard_beats_visual() {
        dui_equivalence_start(true, false);
        utf16::write("move");
        dui_equivalence_selector(VISUAL_CLASS);
        utf16::write("wide");
        dui_equivalence_selector(LAYOUT_CLASS);
        let compare = |old: &str, new: &str| {
            utf16::write(&format!("{old}{new}"));
            dui_equivalence_classes(old.encode_utf16().count(), old == new)
        };
        assert_eq!(compare("🕐 move", "move\u{c}🕐 move"), RETAIN);
        assert_eq!(compare("", "move\u{a0}wide"), RETAIN);
        assert_eq!(compare("wide", "wide move"), INVALIDATE);
        assert_eq!(compare("move", "wide"), DISCARD);
        assert_eq!(compare("wide", "move"), DISCARD);
        dui_equivalence_start(true, false);
        assert_eq!(compare("wide", "move"), RETAIN);
    }

    #[test]
    fn only_observed_delay_writes_and_contained_text_are_local() {
        dui_equivalence_start(true, true);
        let id = dui_equivalence_element(0, true);
        utf16::write("style");
        assert_eq!(dui_equivalence_attribute(id, true, false, true), TIMING);
        assert_eq!(dui_equivalence_attribute(id, true, false, false), DISCARD);
        assert!(dui_equivalence_apply(id, TIMING));
        assert_eq!(
            dui_equivalence_attribute(id, true, false, false),
            INVALIDATE
        );
        assert!(dui_equivalence_revision(true, true, true));
        assert_eq!(dui_equivalence_attribute(id, true, false, false), DISCARD);
        assert!(!dui_equivalence_text(id, false, TEXT, TEXT));
        utf16::write("div");
        assert!(!dui_equivalence_text(id, true, TEXT, TEXT));
        assert!(dui_equivalence_text(id, false, TEXT, TEXT));
        for name in [
            "animation-delay",
            "animation-delay-start",
            "animation-delay-end",
            "transition-delay",
        ] {
            utf16::write(name);
            assert!(dui_equivalence_delay());
        }
        utf16::write("transition-duration");
        assert!(!dui_equivalence_delay());
    }

    #[test]
    fn scheduled_missing_and_invalidated_targets_remain_distinct() {
        dui_equivalence_start(true, false);
        let id = dui_equivalence_element(0, false);
        assert!(dui_equivalence_target(id, true));
        assert_eq!(
            dui_equivalence_intersection(false, false, false, false, false),
            ABSENT
        );
        assert_eq!(
            dui_equivalence_intersection(false, false, true, false, false),
            UNPROVEN
        );
        assert_eq!(
            dui_equivalence_intersection(false, true, false, true, false),
            PROVEN
        );
        assert_eq!(
            dui_equivalence_intersection(false, true, true, true, true),
            UNPROVEN
        );
        assert_eq!(
            dui_equivalence_intersection(true, true, true, true, false),
            ABSENT
        );
        assert!(!dui_equivalence_target(id, false));
        assert!(dui_equivalence_apply(id, INVALIDATE));
        assert!(!dui_equivalence_target(id, true));
        assert!(!dui_equivalence_batch(true, true, true, true, true));
        assert!(!dui_equivalence_revision(true, false, true));
    }
}
