//! The DOM host retains live handles and reports connectivity. Decide
//! which observations survive a replacement and the bounded record budget.
use super::{
    ADD, CLIENT_MOUNTED, COMPACT, ELEMENT, MARKUP, REPLACED, SERVER_MARKUP, TEXT, TRACK_TEXT,
};

const LIMIT: u32 = 128;

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_add(
    kind: u32,
    body: bool,
    shell: bool,
    recorded: u32,
    removed: bool,
) -> u32 {
    match kind {
        TEXT if shell && body => TRACK_TEXT,
        ELEMENT if body && removed && recorded == LIMIT => COMPACT,
        ELEMENT if body && recorded < LIMIT => ADD,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_text(in_shell: bool, parent: u32, text: u32, recorded: u32) -> bool {
    in_shell && parent & MARKUP != 0 && text & MARKUP != 0 && recorded < LIMIT
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_mount(
    initial: u32,
    removed: u32,
    surviving: u32,
    added: u32,
    texts: u32,
) -> u32 {
    let mut flags = if added > 0 { CLIENT_MOUNTED } else { 0 };
    if initial != 0 {
        if surviving == 0 && removed != 0 && (added > 0 || texts > 0) {
            flags |= REPLACED;
        } else {
            flags |= SERVER_MARKUP;
        }
    }
    flags
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_script_mount(
    direct: bool,
    script_container: bool,
    same_parent: bool,
    connected: bool,
    markup: u32,
    children: u32,
    has_text: bool,
) -> bool {
    direct
        && script_container
        && same_parent
        && connected
        && markup & MARKUP != 0
        && (children > 0 || has_text)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_replaced(initial: u32, removed_and_absent: u32) -> bool {
    initial > 0 && initial == removed_and_absent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn additions_and_text_replacements_are_separate_proofs() {
        assert_eq!(dui_dom_mount(0, 0, 0, 0, 0), 0);
        assert_eq!(dui_dom_mount(0, 0, 0, 1, 0), CLIENT_MOUNTED);
        assert_eq!(dui_dom_mount(2, 1, 1, 1, 0), CLIENT_MOUNTED | SERVER_MARKUP);
        assert_eq!(dui_dom_mount(2, 2, 0, 1, 0), CLIENT_MOUNTED | REPLACED);
        assert_eq!(dui_dom_mount(1, 1, 0, 0, 1), REPLACED);
        assert_eq!(dui_dom_mount(1, 1, 0, 0, 0), SERVER_MARKUP);
        assert!(!dui_dom_replaced(0, 0));
        assert!(!dui_dom_replaced(2, 1));
        assert!(dui_dom_replaced(2, 2));
    }

    #[test]
    fn only_live_direct_children_of_script_containers_supply_a_script_mount() {
        assert!(dui_dom_script_mount(
            true, true, true, true, MARKUP, 0, true
        ));
        assert!(dui_dom_script_mount(
            true, true, true, true, MARKUP, 1, false
        ));
        assert!(!dui_dom_script_mount(
            true, true, true, true, MARKUP, 0, false
        ));
        assert!(!dui_dom_script_mount(true, true, true, true, 0, 1, true));
        assert!(!dui_dom_script_mount(
            true, true, false, true, MARKUP, 1, true
        ));
        assert!(!dui_dom_script_mount(
            true, true, true, false, MARKUP, 1, true
        ));
    }

    #[test]
    fn full_records_are_only_rescanned_after_a_removal() {
        assert_eq!(dui_dom_add(ELEMENT, true, false, 127, false), ADD);
        assert_eq!(dui_dom_add(ELEMENT, true, false, 128, false), 0);
        assert_eq!(dui_dom_add(ELEMENT, true, false, 128, true), COMPACT);
        assert_eq!(dui_dom_add(ELEMENT, false, true, 0, true), 0);
        assert_eq!(dui_dom_add(TEXT, true, true, 128, false), TRACK_TEXT);
        assert_eq!(dui_dom_add(TEXT, true, false, 0, false), 0);
        assert!(dui_dom_text(true, MARKUP, MARKUP, 127));
        assert!(!dui_dom_text(true, 0, MARKUP, 0));
        assert!(!dui_dom_text(true, MARKUP, MARKUP, 128));
    }
}
