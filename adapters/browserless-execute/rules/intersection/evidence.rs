//! The two membership bits are carried on a weak DOM key in the host.
//! Removing an observer therefore retains neither a target nor its numeric id.
use super::super::super::utf16;
use super::super::{DELAY, ENTRY, MARGIN, ROOT, TARGET, TRACK_VISIBILITY};
use super::DELIVERY;
use std::fmt::Write;

const KNOWN: u32 = 1;
const UNKNOWN: u32 = 2;

#[derive(Default)]
pub(super) struct Evidence {
    callbacks: u64,
    entries: u64,
    checks: u64,
    targets: u64,
    unknown: u64,
    unknown_targets: u64,
    mixed: u64,
    target: u64,
    root: u64,
    margin: u64,
    delay: u64,
    visibility: u64,
}

impl Evidence {
    pub(super) fn check(&mut self, seen: u32, reason: u32) -> u32 {
        self.checks += 1;
        let bit = match reason {
            TARGET => {
                self.target += 1;
                UNKNOWN
            }
            ROOT => {
                self.root += 1;
                UNKNOWN
            }
            MARGIN => {
                self.margin += 1;
                UNKNOWN
            }
            DELAY => {
                self.delay += 1;
                UNKNOWN
            }
            TRACK_VISIBILITY => {
                self.visibility += 1;
                UNKNOWN
            }
            _ => KNOWN,
        };
        if bit == UNKNOWN {
            self.unknown += 1;
        }
        if seen & bit == 0 {
            if bit == UNKNOWN {
                self.unknown_targets += 1;
            }
            if seen == 0 {
                self.targets += 1;
            } else {
                self.mixed += 1;
            }
        }
        seen | bit
    }

    pub(super) fn callback(&mut self, entries: usize) -> bool {
        if entries == 0 {
            return false;
        }
        self.callbacks += 1;
        self.entries += entries as u64;
        true
    }

    pub(super) fn json(&self, live: [u32; 5]) -> Option<String> {
        if self.checks == 0 {
            return None;
        }
        let mut text = format!(
            concat!(
                r#"{{"callbacks":{},"deliveredEntries":{},"checks":{},"targets":{},"unknownChecks":{},"#,
                r#""unknownTargets":{},"mixedTargets":{},"unknownByReason":{{"target":{},"root":{},"margin":{}"#
            ),
            self.callbacks,
            self.entries,
            self.checks,
            self.targets,
            self.unknown,
            self.unknown_targets,
            self.mixed,
            self.target,
            self.root,
            self.margin
        );
        for (key, count) in [("delay", self.delay), ("trackVisibility", self.visibility)] {
            if count > 0 {
                write!(text, r#","{key}":{count}"#).ok()?;
            }
        }
        text.push('}');
        let [snapshots, shared, attempts, limited, skipped] = live;
        if snapshots != 0 || shared != 0 || attempts != 0 {
            write!(
                text,
                r#","liveLayout":{{"snapshots":{snapshots},"shared":{shared},"#
            )
            .ok()?;
            write!(text, r#""attemptLimit":{attempts},"layoutLimit":{limited}"#).ok()?;
            if skipped > 0 {
                write!(text, r#","skippedSerialization":{skipped}"#).ok()?;
            }
            text.push('}');
        }
        text.push('}');
        Some(text)
    }
}

/// Unknown checks still count toward evidence. They never reset a known
/// threshold, so a later measurement must cross it to earn a notification.
#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_checked(
    ticket: u32,
    previous: u32,
    reason: u32,
    intersects: bool,
    threshold: u32,
) -> u32 {
    DELIVERY.with_borrow_mut(|d| {
        let seen = d.evidence.check(previous & (KNOWN | UNKNOWN), reason);
        if reason == 0 && d.changed(ticket, (intersects, threshold)) {
            seen | ENTRY
        } else {
            seen
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_notify(entries: usize) -> bool {
    DELIVERY.with_borrow_mut(|d| d.evidence.callback(entries))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_intersection_evidence() -> i32 {
    let observations = super::super::super::rectangles::history::observations();
    let Some(text) = DELIVERY.with_borrow(|d| d.evidence.json(observations)) else {
        return 0;
    };
    if utf16::dui_utf16(text.len()).is_null() {
        return -1;
    }
    utf16::edit(|out| {
        for (unit, byte) in out.iter_mut().zip(text.bytes()) {
            *unit = u16::from(byte);
        }
    });
    text.len() as i32
}
