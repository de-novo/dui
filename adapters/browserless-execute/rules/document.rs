//! Classify DOM facts for the worker. The host keeps object references. A
//! position in a captured list is an identity token, never a DOM attribute.
//! https://dom.spec.whatwg.org/#dom-node-nodetype
//! https://dom.spec.whatwg.org/#concept-tree-order

use super::protocol::protocol;

#[path = "document/accessors.rs"]
pub mod accessors;
#[path = "document/api_use.rs"]
pub mod api_use;
#[path = "document/fields.rs"]
pub mod fields;
#[path = "document/gesture.rs"]
pub mod gesture;
#[path = "document/handlers.rs"]
pub mod handlers;
#[path = "document/history.rs"]
pub mod history;
#[path = "document/keyboard.rs"]
pub mod keyboard;
#[path = "document/mount.rs"]
pub mod mount;
#[path = "document/mutations.rs"]
pub mod mutations;
#[path = "document/painted.rs"]
pub mod painted;
#[path = "document/paths.rs"]
pub mod paths;
#[path = "document/remote.rs"]
pub mod remote;
#[path = "document/rendered_text.rs"]
pub mod rendered_text;
#[path = "document/replay.rs"]
pub mod replay;
#[path = "document/routing.rs"]
pub mod routing;
#[path = "document/stream.rs"]
pub mod stream;
#[path = "document/survey.rs"]
pub mod survey;
#[path = "document/targets.rs"]
pub mod targets;
#[path = "document/traversal.rs"]
pub mod traversal;
#[path = "document/window.rs"]
pub mod window;

protocol! {
    REMOTE_SHEET=0, REMOTE_SCRIPT=1, REMOTE_IMAGE=2,
    ACCESS_KEEP=0, ACCESS_INSTALL=1, ACCESS_WRAP=2, ACCESS_REPORT=3,
    TEXT_EMPTY=0, TEXT_CONTENT=1, TEXT_FRAME=2, TEXT_MEASURE=3, TEXT_UNKNOWN=4,
    FRAME_DISPOSE = 1, FRAME_ATTACH = 2,
    DIALOG_IGNORE = 0, DIALOG_THROW = 1, DIALOG_BEFORE = 2, DIALOG_OPEN = 3,
    DIALOG_RESTORE = 4, DIALOG_CANCEL = 5, DIALOG_BLOCK = 6, DIALOG_CLOSE = 7, DIALOG_REPLACE = 8,
    ABSENT = 0, ELEMENT = 1, TEXT = 2, DOCUMENT = 3, FRAGMENT = 4, OTHER = 5,
    REPLAY_FOCUS = 1, REPLAY_INPUT = 2, REPLAY_CLICK = 3,
    REPLAY_DISABLED = 4, REPLAY_READ_ONLY = 5,
    REPLAY_MISSING = 6, REPLAY_AMBIGUOUS = 7, REPLAY_UNSUPPORTED = 8,
    REPLAY_SELECT = 9, REPLAY_DESELECT = 10, REPLAY_KEEP = 11, REPLAY_MAX_OPTIONS = 128,
    REPLAY_KEY = 12, REPLAY_NOT_FOCUSED = 13, REPLAY_MAX_KEY_EVENTS = 64,
    REPLAY_GESTURE = 14, REPLAY_MISSED = 15,
    REPLAY_BACK = 16, REPLAY_FORWARD = 17,
    REPLAY_BLOCKED_NAVIGATION = 18, REPLAY_DOCUMENT_UNAVAILABLE = 19, REPLAY_HISTORY_UNAVAILABLE = 20,
    HISTORY_OBSERVE = 21, HISTORY_PUSH = 22, HISTORY_REPLACE = 23, HISTORY_FRAGMENT = 24,
    GESTURE_HOVER = 1, GESTURE_LEAVE = 2, GESTURE_PRESS = 3, GESTURE_RELEASE = 4,
    GESTURE_CANCEL = 5, GESTURE_DRAG = 6, GESTURE_TOUCH = 7, GESTURE_SCROLL = 8,
    GESTURE_RESIZE = 9, GESTURE_EVENTS = 32,
    EVENT_BUBBLES = 1, EVENT_CANCELABLE = 2, EVENT_DOWN = 4, EVENT_MOVE = 8,
    EVENT_DROPPING = 16, EVENT_AT_END = 32, EVENT_DRAGGED = 64, EVENT_CONTACT = 128,
    EVENT_NEEDS_NODE = 256, EVENT_UNCAPTURE = 512, EVENT_HOLD = 1024, EVENT_FOCUS = 2048,
    EVENT_PREVENT = 4096, EVENT_ACCEPT = 8192, EVENT_SCROLL = 16384,
    EVENT_PLAIN = 0, EVENT_WHEEL = 1, EVENT_TOUCH = 2, EVENT_POINTER = 3, EVENT_MOUSE = 4,
    CONTACT_STARTS = 1, CONTACT_CAPTURES = 2, CONTACT_ENDS = 4, CONTACT_ENTERS = 8,
    CONTACT_LEAVES = 16,
    INTEREST_HOVER = 1, INTEREST_PRESS = 2, INTEREST_TOUCH = 4,
    CONTROL_BUTTON = 1, CONTROL_LINK = 2, CONTROL_FIELD = 3, CONTROL_LIMIT = 128,
    KEY_CANCELLED = 0, KEY_PRESS = 1, KEY_TRAVERSE = 2, KEY_ACTIVATE = 3,
    KEY_ARM = 4, KEY_IMPLICIT = 5, KEY_NONE = 6, KEY_UNSUPPORTED = 7,
    KEY_DOWN = 0, KEY_PRESSED = 1, KEY_UP = 2,
    KEY_TEXT = 1, KEY_BUTTON = 2, KEY_TOGGLE = 3, KEY_OTHER = 4,
    TAB_LIMIT = 4096, TAB_EXCLUDE = 0, TAB_ACTIVE = 1, TAB_STYLE = 2,
    TARGET_ID_UNITS = 256,
    FORM_INPUT = 1, FORM_TEXTAREA = 2, FORM_SELECT = 3, FORM_OPTION = 4,
    FORM_NONE = 0, FORM_VALUE = 1, FORM_CHECKED = 2, FORM_MIXED = 4,
    FORM_INDEX = 8, FORM_SELECTED = 16, FORM_EMPTY = 32,
    TARGET_LIMIT = 4096, TARGET_DEPTH = 48, TARGET_SHADOW = 0, TARGET_FRAME = 65535,
    TARGET_ELIGIBLE = 1, TARGET_DISABLED = 2, TARGET_INVISIBLE = 3,
    TARGET_POINTER_EVENTS = 4, TARGET_CLIPPED = 5, TARGET_OUTSIDE = 6,
    TARGET_OCCLUDED = 7, TARGET_UNKNOWN = 8,
    OMIT_LIMIT = 1, OMIT_INERT = 2, OMIT_HIDDEN = 3, OMIT_UNASSIGNED = 4,
    OMIT_CLOSED_SHADOW = 5, OMIT_FRAME = 6, OMIT_ADDRESS = 7, OMIT_COLLISION = 8,
    OMIT_UNSUPPORTED = 9,
    CLIPS_X = 1, CLIPS_Y = 2, CLIP_UNKNOWN = 4,
    HANDLER_IGNORE = 0, HANDLER_COMPILE = 1, HANDLER_CLEAR = 2,
    MARKUP = 1, SHELL_CHILD = 2, DESCEND = 4,
    EMPTY = 1, SCRIPT_ONLY = 2,
    MAPPED = 1, ARCHIVED_CLASSIC = 2, CAPTURE_BODY = 4,
    HASH = 1, PATH = 2, HASH_LINKS = 4, RETAINED_PATH = 8,
    RETAINED_ROUTE = 16, HASH_CHANGED = 32, RETAINED_BODY = 64,
    SCAN_LINKS = 128, LINK_FRAGMENT = 2, LINK_ELSEWHERE = 4,
    ADD = 1, COMPACT = 2, TRACK_TEXT = 4,
    REPLACED = 1, SERVER_MARKUP = 2, CLIENT_MOUNTED = 4,
    INLINE_DATA = 1, INLINE_CLASSIC = 2,
    FOLLOW = 1, REMEMBER = 2,
    TIMER_ADD = 1, TIMER_REMOVE = 2, TIMER_EDIT = 3, TIMER_TEXT = 4,
    TO_ELEMENT = 1, TO_PARENT = 2, TO_INSERTED = 4, LATE = 8,
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_kind(raw: u32) -> u32 {
    match raw {
        0 => ABSENT,
        1 => ELEMENT,
        3 => TEXT,
        9 => DOCUMENT,
        11 => FRAGMENT,
        _ => OTHER,
    }
}

// The shell is the shipped content *inside* body-level containers. A
// nonempty direct text node also counts. Never descend into inert resources.
pub fn content(kind: u32, local_name: Option<&[u8]>, has_text: bool) -> u32 {
    match kind {
        ELEMENT
            if !matches!(
                local_name,
                Some(b"script" | b"style" | b"template" | b"link" | b"meta" | b"noscript")
            ) =>
        {
            MARKUP | DESCEND
        }
        TEXT if has_text => MARKUP | SHELL_CHILD,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_binding(
    path_matches: bool,
    digest_matches: bool,
    has_prefix: bool,
    scripts: bool,
    archive: bool,
    entry: bool,
    module: bool,
) -> u32 {
    let mut result = 0;
    if path_matches && digest_matches {
        result |= MAPPED;
        if has_prefix && scripts {
            result |= CAPTURE_BODY;
        }
    }
    if archive && !entry && !scripts && !module {
        result |= ARCHIVED_CLASSIC;
    }
    result
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_script(external: bool, classic: bool, nonempty: bool) -> u32 {
    if external {
        return 0;
    }
    (u32::from(classic) * INLINE_CLASSIC) | (u32::from(nonempty) * INLINE_DATA)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_container(
    boot: bool,
    children: u32,
    meaningful: u32,
    data_scripts: u32,
) -> u32 {
    if children == 0 && meaningful == 0 {
        EMPTY
    } else if boot && children > 0 && meaningful == 0 && data_scripts == children {
        SCRIPT_ONLY
    } else {
        0
    }
}

// Element and text handles are numbered from one in the original tree.
// Zero identifies an addition. A new wrapper may surround an original
// subtree. A replacement with the same text must never pass as the original.
#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_visit(
    visited: i32,
    original: i32,
    same_text: bool,
    initial_flags: u32,
    flags: u32,
) -> i32 {
    if original == 0 {
        return visited;
    }
    if visited < 0
        || visited.checked_add(1) != Some(original)
        || !same_text
        || initial_flags != flags
    {
        return -1;
    }
    original
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_retained(same_body: bool, count: i32, visited: i32) -> bool {
    same_body && count > 1 && count == visited
}

// Select a single visible heading outside article cards. One heading
// inside an article can by itself identify a main with its own body text.
#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_heading(
    primary: i32,
    count: u32,
    index: i32,
    in_article: bool,
    hidden: bool,
    nonempty: bool,
) -> i32 {
    if primary < 0 || !nonempty || hidden {
        return -1;
    }
    if count > 1 && in_article {
        return primary;
    }
    if primary != 0 {
        return -1;
    }
    index
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_main(mains: u32, primary: i32, title_only: bool) -> bool {
    mains == 1 && primary > 0 && !title_only
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_heading_matches(
    primary: bool,
    same_node: bool,
    same_article: bool,
    same_title: bool,
) -> bool {
    same_node && (primary || (same_article && same_title))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dom_index(
    measuring: bool,
    shadow: bool,
    position: usize,
    emitted: usize,
) -> bool {
    !measuring || shadow || position != emitted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_roles_distinguish_a_document_from_serializable_text() {
        let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
        assert_eq!(codes.len(), CODES.len());
        assert_eq!(dui_dom_kind(0), codes["ABSENT"]);
        assert_eq!(dui_dom_kind(1), ELEMENT);
        assert_eq!(dui_dom_kind(3), TEXT);
        assert_eq!(dui_dom_kind(9), DOCUMENT);
        assert_eq!(dui_dom_kind(11), FRAGMENT);
        for raw in [2, 4, 7, 8, 10] {
            assert_eq!(dui_dom_kind(raw), OTHER);
        }
        for name in ["script", "style", "template", "link", "meta", "noscript"] {
            assert_eq!(content(ELEMENT, Some(name.as_bytes()), true), 0);
        }
        assert_eq!(content(ELEMENT, Some(b"my-panel"), false), MARKUP | DESCEND);
        assert_eq!(content(ELEMENT, None, false), MARKUP | DESCEND);
        assert_eq!(content(TEXT, None, true), MARKUP | SHELL_CHILD);
        assert_eq!(content(TEXT, None, false), 0);
        assert_eq!(content(OTHER, None, true), 0);
    }

    #[test]
    fn additive_wrappers_do_not_authorize_replacement_reordering_or_visibility_changes() {
        let visit = |v, i| dui_dom_visit(v, i, true, 0, 0);
        let walk = |ids: &[i32]| ids.iter().copied().fold(0, visit);
        assert!(dui_dom_retained(true, 3, walk(&[1, 0, 0, 2, 3, 0])));
        for ids in [&[1, 0, 3][..], &[1, 3, 2], &[1, 2, 0], &[1, 1, 2, 3], &[]] {
            assert!(!dui_dom_retained(true, 3, walk(ids)));
        }
        assert!(!dui_dom_retained(false, 3, walk(&[1, 2, 3])));
        assert!(!dui_dom_retained(true, 1, walk(&[1])));
        assert_eq!(dui_dom_visit(1, 2, false, 0, 0), -1);
        for flags in [1, 2, 4, 8] {
            assert_eq!(dui_dom_visit(1, 2, true, 0, flags), -1);
            assert_eq!(dui_dom_visit(1, 2, true, flags, 0), -1);
        }
        assert_eq!(visit(i32::MAX, 1), -1);
    }

    #[test]
    fn article_and_page_headings_have_distinct_identity_requirements() {
        let heading = |p, i, article| dui_dom_heading(p, 3, i, article, false, true);
        let first = heading(0, 1, true);
        let primary = heading(first, 2, false);
        assert_eq!(heading(primary, 3, true), 2);
        assert_eq!(heading(primary, 3, false), -1);
        assert_eq!(dui_dom_heading(0, 1, 1, true, false, true), 1);
        assert_eq!(dui_dom_heading(0, 1, 1, false, true, true), -1);
        assert_eq!(dui_dom_heading(0, 1, 1, false, false, false), -1);
        assert!(dui_dom_main(1, primary, false));
        assert!(!dui_dom_main(2, primary, false));
        assert!(!dui_dom_main(1, primary, true));
        assert!(!dui_dom_main(1, 0, false));
        assert!(!dui_dom_heading_matches(false, true, false, true));
        assert!(!dui_dom_heading_matches(false, true, true, false));
        assert!(dui_dom_heading_matches(true, true, false, false));
    }

    #[test]
    fn empty_and_script_only_containers_remain_distinct() {
        assert_eq!(
            dui_dom_binding(true, true, true, true, true, false, false),
            MAPPED | CAPTURE_BODY
        );
        assert_eq!(
            dui_dom_binding(true, false, true, true, true, false, false),
            0
        );
        assert_eq!(
            dui_dom_binding(false, false, false, false, true, false, false),
            ARCHIVED_CLASSIC
        );
        assert_eq!(
            dui_dom_binding(false, false, false, false, true, false, true),
            0
        );
        assert_eq!(dui_dom_script(true, true, true), 0);
        assert_eq!(
            dui_dom_script(false, true, true),
            INLINE_CLASSIC | INLINE_DATA
        );
        assert_eq!(dui_dom_container(true, 0, 0, 0), EMPTY);
        assert_eq!(dui_dom_container(true, 2, 0, 2), SCRIPT_ONLY);
        assert_eq!(dui_dom_container(false, 2, 0, 2), 0);
        assert_eq!(dui_dom_container(true, 1, 1, 1), 0);
        assert!(!dui_dom_index(true, false, 0, 0));
        assert!(dui_dom_index(true, true, 0, 0));
        assert!(dui_dom_index(true, false, 2, 1));
        assert!(dui_dom_index(false, false, 1, 1));
    }
}
