//! Layout requests and answers at a specific observed document revision.
//! Scheduled paths affect which answers to return, never the document key.
//! A full layout cache can still prove a hit for a restored document.
use super::{protocol::protocol, readback::retention};
use std::{cell::Cell, collections::BTreeMap};

#[path = "rectangles/equivalence.rs"]
pub mod equivalence;
#[path = "rectangles/history.rs"]
pub(crate) mod history;
#[path = "rectangles/wire.rs"]
pub mod wire;

protocol! {
    ELEMENTS=16384, HTML_UNITS=524288, ATTEMPTS=128, SIBLING_LIMIT=256,
    NORMAL_LAYOUTS=6, SAMPLING_LAYOUTS=4,
    ACCEPT=0, ELEMENT_LIMIT=1, HTML_LIMIT=2, BYTE_LIMIT=3, COMPRESS=4,
    RECTANGLE=1, CLIENT=2, INTERSECTION=3, SIBLINGS=4, FLOW=5, EXTENT=6,
    FULL=1, SKIP=2, SHARED_CLIENT=4, OBSERVE=8, RETRY=16,
    PRIORITY=1, INITIAL=2,
    NONE=0, BOX=1, PAGE=2, NO_REPLY=3, MISSING_BOX=4,
    CACHED=1, NEW_LAYOUT=2, LIMITED=3, STOP=4,
    MEASURE=1, CHECK_SCROLL=2,
    CLIENT_SAMPLE=1, RECENT_SAMPLE=2, REQUEST_SAMPLE=3,
    KEEP_SIBLINGS=1, KEEP_SWEEP=2, KEEP_EQUIVALENT=4,
    SCHEDULED=1, LEARNED=2, MOVED_METRIC=3, MOVED_TARGET=4, REPLIES=5,
}

pub fn purposes() -> BTreeMap<&'static str, u32> {
    BTreeMap::from([
        ("rectangle", RECTANGLE),
        ("clientSize", CLIENT),
        ("intersection", INTERSECTION),
        ("siblings", SIBLINGS),
        ("flow", FLOW),
        ("extent", EXTENT),
    ])
}

pub fn reasons() -> BTreeMap<u32, &'static str> {
    BTreeMap::from([
        (ELEMENT_LIMIT, "delivery-element-limit"),
        (HTML_LIMIT, "delivery-html-limit"),
        (BYTE_LIMIT, "delivery-byte-limit"),
    ])
}

thread_local! {static ATTEMPT:Cell<u32>=const{Cell::new(0)};}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_attempt() -> bool {
    let count = ATTEMPT.get();
    if count >= ATTEMPTS {
        return false;
    }
    ATTEMPT.set(count + 1);
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_source(elements: u32, units: u32, bytes: usize) -> u32 {
    if elements > ELEMENTS {
        ELEMENT_LIMIT
    } else if units > HTML_UNITS {
        HTML_LIMIT
    } else if bytes > wire::FRAME {
        BYTE_LIMIT
    } else {
        ACCEPT
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_frame(bytes: usize) -> u32 {
    if bytes > wire::DECODED {
        BYTE_LIMIT
    } else if bytes > wire::FRAME {
        COMPRESS
    } else {
        ACCEPT
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_reply(length: usize) -> bool {
    (1..=wire::REPLY).contains(&length)
}

/// Only these reads can cross a scrolled element. On a cache miss the
/// host must check the actual ancestors before measuring either one.
fn checks_scroll(purpose: u32) -> bool {
    matches!(purpose, FLOW | INTERSECTION)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_allowed(
    purpose: u32,
    current: bool,
    capturing: bool,
    scroll: bool,
    viewport: bool,
) -> bool {
    current
        && !capturing
        && (!scroll || checks_scroll(purpose))
        && (!viewport || matches!(purpose, SIBLINGS | INTERSECTION))
}

/// The paired read reserves the following ordinal too. A captured sample
/// remains live until the report takes ownership of the pre-write answer.
#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_sampling(
    pending: bool,
    compact: bool,
    captured: bool,
    count: f64,
    index: f64,
    pair: bool,
) -> bool {
    pending && (!compact || captured || count < index + f64::from(pair))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_plan(
    purpose: u32,
    follow: bool,
    compact: bool,
    sampling: bool,
    count: usize,
) -> u32 {
    let mut plan = 0;
    let extended = compact && !sampling && matches!(purpose, RECTANGLE | CLIENT);
    let limit = if sampling {
        SAMPLING_LAYOUTS as usize
    } else if extended {
        wire::COMPACT_LAYOUTS
    } else {
        NORMAL_LAYOUTS as usize
    };
    if purpose == INTERSECTION {
        plan |= OBSERVE;
    }
    if purpose == RECTANGLE && (follow || retention::is_open()) {
        plan |= RETRY;
    }
    if extended && purpose == CLIENT {
        plan |= SHARED_CLIENT;
    }
    if count >= limit {
        plan |= FULL;
        if plan & (OBSERVE | RETRY) != 0 {
            plan |= SKIP;
        }
    }
    plan
}

/// A negative prefilter rules out a hit only when no queued delivery can
/// answer. An equal count alone never accepts a previous layout.
#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_skip(plan: u32, can_deliver: bool, possible_hit: bool) -> bool {
    plan & SKIP != 0 && !can_deliver && !possible_hit
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_action(
    purpose: u32,
    plan: u32,
    bytes: usize,
    count: usize,
    cached: bool,
) -> u32 {
    if bytes > wire::DECODED {
        return STOP;
    }
    if cached {
        return CACHED;
    }
    if plan & FULL != 0 || (bytes > wire::COMPACT && count >= NORMAL_LAYOUTS as usize) {
        if purpose == EXTENT { STOP } else { LIMITED }
    } else {
        NEW_LAYOUT
    }
}

/// Never use an unrelated delivery over a cached answer, including a
/// recorded failure. Only the compact client request can use width alone.
#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_delivery(
    plan: u32,
    cached: bool,
    limited: bool,
    sampling: bool,
) -> u32 {
    if cached {
        NONE
    } else if limited {
        if sampling { NONE } else { REQUEST_SAMPLE }
    } else if plan & SHARED_CLIENT != 0 {
        CLIENT_SAMPLE
    } else if plan & OBSERVE != 0 {
        RECENT_SAMPLE
    } else {
        NONE
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_sample(
    source: u32,
    finite: bool,
    size_only: bool,
    width: bool,
) -> bool {
    match source {
        CLIENT_SAMPLE => size_only && width,
        RECENT_SAMPLE | REQUEST_SAMPLE => finite && !size_only,
        _ => false,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_retain(purpose: u32, reply: bool) -> u32 {
    let keep = if reply { KEEP_EQUIVALENT } else { 0 };
    match purpose {
        SIBLINGS => KEEP_SIBLINGS,
        INTERSECTION => KEEP_SWEEP | keep,
        EXTENT => keep,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_metadata(
    purpose: u32,
    follow: bool,
    requested: bool,
    scheduled: bool,
    initial: bool,
) -> u32 {
    let mut flags = 0;
    if purpose == CLIENT || retention::is_open() || (follow && requested && !scheduled) {
        flags |= PRIORITY;
    }
    // Any request can come first. Later checks of the same document share its reply.
    if initial {
        flags |= INITIAL;
    }
    flags
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_layout_answer(
    purpose: u32,
    retry: bool,
    reply: bool,
    finite: bool,
    size_only: bool,
    client: bool,
    extent: bool,
) -> u32 {
    if purpose == EXTENT {
        return if extent { PAGE } else { NONE };
    }
    if (finite && !size_only) || (purpose == CLIENT && size_only && client) {
        return BOX;
    }
    if purpose == RECTANGLE && retry {
        history::miss(if reply { MISSING_BOX } else { NO_REPLY })
    } else {
        NONE
    }
}

#[cfg(test)]
#[path = "rectangles/tests.rs"]
mod tests;
