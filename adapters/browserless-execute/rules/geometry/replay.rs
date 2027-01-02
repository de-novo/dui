//! Decisions about a live lookup use only the current ordinal and recorded
//! facts. The object comparisons happen where the actual DOM objects live.
use super::{
    ABSENT, CLIENT, COMPANION, CONFIRM, FIRST, OFFSET, PATH, PREVIOUS, READ, RECTANGLES, RETRY,
    SAME,
};
use std::cell::Cell;

thread_local! { static RECOVERED:Cell<bool> = const { Cell::new(false) }; }

/// A recovered rectangle can let script reach another read. It permits a
/// bounded retry, never reuse of the first rectangle's coordinates.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_schedule(
    live: bool,
    capturing: bool,
    follow: bool,
    bounds: bool,
    measured: bool,
    recheck: bool,
    tracked: bool,
    scheduled: bool,
    count: u32,
) -> u32 {
    if capturing {
        return 0;
    }
    let retry = follow && RECOVERED.get() && bounds && !measured && tracked && count < RECTANGLES;
    let mut plan = if retry { RETRY } else { 0 };
    if live && (scheduled || retry) && (!measured || recheck) {
        plan |= READ;
        if recheck {
            plan |= CONFIRM;
        }
    }
    plan
}

/// A missing confirmed measurement replaces the stale answer. A new
/// path that produced no evidence must leave the fallback available.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_measured(plan: u32, measured: bool, bounds: bool) -> bool {
    if plan & READ == 0 {
        return false;
    }
    if measured && bounds {
        RECOVERED.set(true);
    }
    measured || plan & CONFIRM != 0
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_recheck(aligned: bool, recorded: bool, same: bool) -> bool {
    aligned && recorded && same
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_metric(
    kind: u32,
    live: bool,
    blocked: bool,
    moved: bool,
    follow: bool,
    viewport: bool,
    measured: bool,
    path: u32,
    tracked: bool,
    scheduled: bool,
    count: u32,
) -> u32 {
    if kind & (CLIENT | OFFSET) == 0 || !live || blocked {
        return 0;
    }
    let retry = follow
        && RECOVERED.get()
        && !viewport
        && !measured
        && path <= PATH
        && tracked
        && (scheduled || count < RECTANGLES);
    if !(moved || retry) {
        0
    } else if follow {
        READ | RETRY
    } else {
        READ
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_client(live: bool, aligned: bool, recorded: bool) -> bool {
    live && (aligned || super::super::readback::retention::is_open()) && recorded
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_flow(
    live: bool,
    bounds: bool,
    capturing: bool,
    prewrite: bool,
) -> bool {
    live && bounds && !capturing && !prewrite
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_sibling(
    parent: bool,
    connected: bool,
    measured: bool,
    hidden: bool,
    inline: bool,
    seen: bool,
) -> u32 {
    if !parent || !connected {
        return 0;
    }
    match (measured, hidden || inline, seen) {
        (true, false, _) => CONFIRM,
        (false, _, true) => READ,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_in_flow() -> bool {
    super::utf16::read(|position| {
        !super::OUT_OF_FLOW
            .iter()
            .any(|value| position.iter().copied().eq(value.encode_utf16()))
    })
}

/// Siblings can only share evidence about their flow. In particular, a
/// viewport anchor does not move with scrolled document coordinates.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_flow_box(measured: bool, x: bool, y: bool, anchored: bool) -> bool {
    measured && !(anchored && (x || y))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_prewrite(
    read: u32,
    index: f64,
    unknown: bool,
    previous: bool,
    path: bool,
    same_api: bool,
    companion: bool,
) -> u32 {
    if unknown {
        return ABSENT;
    }
    let count = f64::from(read);
    if previous && count + 2. == index {
        return PREVIOUS;
    }
    if !path {
        return SAME;
    }
    if same_api && count + 1. == index {
        return FIRST;
    }
    if companion && count == index {
        return COMPANION;
    }
    SAME
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_replay(
    connected: bool,
    moved: bool,
    truncated: bool,
    same_writes: bool,
) -> bool {
    connected && !moved && !truncated && same_writes
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_proof(
    first: bool,
    current: bool,
    answered: bool,
    digest: bool,
    finite: bool,
) -> u32 {
    if answered {
        if digest && finite { CONFIRM } else { 0 }
    } else if first && !current {
        RETRY
    } else {
        0
    }
}

/// A rejected text probe has no fallback box. A live delivery or flow
/// measurement is already tied to this read and must not be replaced.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_source(
    rejected: bool,
    scheduled_text: bool,
    delivery: bool,
    flow: bool,
    live: bool,
    moved: bool,
    capturing: bool,
) -> u32 {
    use super::{CHECK, CURRENT, DIRECT, NO_TEXT, PROBE_TEXT};
    if rejected {
        NO_TEXT
    } else if scheduled_text {
        PROBE_TEXT
    } else if delivery || flow {
        DIRECT
    } else if live && moved && !capturing {
        CURRENT
    } else {
        CHECK
    }
}

/// A stored rectangle, partial size or repeat can belong to an older string.
/// A scheduled path keeps a row even if the text has disappeared.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_text_plan(
    source: u32,
    text: bool,
    live: bool,
    told: bool,
    recovers: bool,
) -> u32 {
    use super::super::measurement::glyphs::dui_glyph_unannounced;
    use super::{
        CHECK, CHECK_FRESH, CLEAR_STORED, KEEP_OPEN, NO_TEXT, PROBE_TEXT, READ_TEXT, RECORD_TEXT,
    };
    if source == NO_TEXT {
        return CLEAR_STORED;
    }
    let open = if text { KEEP_OPEN } else { 0 };
    if source == PROBE_TEXT {
        return CLEAR_STORED | RECORD_TEXT | open | if text { READ_TEXT } else { 0 };
    }
    if source == CHECK && text && dui_glyph_unannounced(live, told, recovers) {
        return CLEAR_STORED | READ_TEXT | KEEP_OPEN | CHECK_FRESH;
    }
    open
}

/// A failed first probe permits fresh layout evidence without creating a scheduled text row.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_text_result(plan: u32, measured: bool, indexed: bool) -> u32 {
    use super::{CHECK_FRESH, HASH_TEXT, KEEP_OPEN, READ_TEXT, RECORD_TEXT};
    if plan & READ_TEXT == 0 || !measured {
        return plan;
    }
    let digest = if indexed { 0 } else { HASH_TEXT };
    (plan & !(KEEP_OPEN | CHECK_FRESH)) | RECORD_TEXT | digest
}

/// Work out which read a numeric DOM accessor needs before touching
/// the layout bridge. A document client area comes from the selected
/// viewport in standards mode. Its scroll extent still needs evidence.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_access(kind: u32, root: bool, standards: bool) -> u32 {
    use super::{LOOKUP_SIZE, READ_CLIENT, ROOT_CLIENT, ROOT_SCROLL, SCROLL};
    let mut plan = 0;
    if kind & OFFSET != 0 {
        plan |= LOOKUP_SIZE;
    }
    if kind & CLIENT != 0 {
        if !root {
            plan |= LOOKUP_SIZE | READ_CLIENT;
        } else if standards {
            plan |= ROOT_CLIENT;
        }
    }
    if root && kind & SCROLL != 0 {
        plan |= ROOT_SCROLL;
    }
    plan
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_sample_bytes(bytes: f64) -> bool {
    bytes >= 0. && bytes <= super::super::rectangles::wire::FRAME as f64
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_write_matches(
    property: bool,
    read: f64,
    previous_read: f64,
    preceded_by: f64,
    previous_error: f64,
) -> bool {
    property && read == previous_read && preceded_by == previous_error
}

/// Only the replay's host probe measures a target in the current document.
/// A disconnected target always keeps its current empty answer.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_target(measures: bool, disconnected: bool) -> bool {
    measures && !disconnected
}

/// The report reads the last visit once more, after every read of the run before. That
/// document is the settled one, so the settled box at the path of the target is its own.
#[unsafe(no_mangle)]
pub extern "C" fn dui_geometry_settled(measures: bool, prior: u32, recorded: u32) -> bool {
    measures && recorded > 0 && prior >= recorded
}
