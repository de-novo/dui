//! A synchronous dispatch can start another hide, adopt a node, or remove
//! its attribute. Resume the innermost change only after the realm returns.
use super::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Change {
    step: u32,
    id: u32,
    events: bool,
    restore: bool,
    original: u32,
    effective: u32,
    close: u32,
    remember: bool,
    retained: BTreeSet<u32>,
}

impl Change {
    fn after_hints(&self) -> u32 {
        if self.close & AUTO != 0 {
            CLOSE_AUTOS
        } else {
            self.after_stacks()
        }
    }
    fn stacks(&self) -> u32 {
        if self.close & HINT != 0 {
            CLOSE_HINTS
        } else {
            self.after_hints()
        }
    }
    fn after_stacks(&self) -> u32 {
        if self.id == 0 {
            COMPARE_MODE
        } else {
            CHECK_CLOSE
        }
    }
    fn advance(&mut self, layer: &Layer, answer: u32) -> u32 {
        match self.step {
            CHECK_OPEN | BEFORE_OPEN | RECHECK_OPEN | CONFIRM_OPEN | CHECK_CLOSE
            | CONFIRM_CLOSE
                if answer == 0 =>
            {
                DONE
            }
            CHECK_OPEN => BEFORE_OPEN,
            BEFORE_OPEN => RECHECK_OPEN,
            RECHECK_OPEN => READ_MODE,
            READ_MODE => {
                self.original = answer;
                self.effective = answer;
                if matches!(answer, AUTO | HINT) {
                    FIND_PARENT
                } else {
                    INSERT
                }
            }
            FIND_PARENT => {
                self.effective = layer.effective(self.original, answer);
                self.close = if self.effective == AUTO {
                    AUTO | HINT
                } else {
                    HINT
                };
                self.stacks()
            }
            CLOSE_HINTS => self.after_hints(),
            CLOSE_AUTOS => self.after_stacks(),
            COMPARE_MODE if answer != self.original => MODE_ERROR,
            COMPARE_MODE => CONFIRM_OPEN,
            CONFIRM_OPEN => {
                self.remember =
                    layer.list(AUTO).next().is_none() && layer.list(HINT).next().is_none();
                INSERT
            }
            INSERT if self.remember => READ_FOCUS_MODE,
            READ_FOCUS_MODE if answer != NONE => REMEMBER,
            INSERT | REMEMBER | READ_FOCUS_MODE => QUEUE_OPEN,
            CHECK_CLOSE if self.events => BEFORE_CLOSE,
            BEFORE_CLOSE => CONFIRM_CLOSE,
            CHECK_CLOSE => REMOVE_NOW,
            CONFIRM_CLOSE => REMOVE_LATER,
            REMOVE_LATER => QUEUE_CLOSE,
            REMOVE_NOW | QUEUE_CLOSE => READ_PREVIOUS,
            READ_PREVIOUS if self.restore && answer != 0 => RESTORE,
            RESTORE if answer != 0 => FOCUS_PREVIOUS,
            _ => DONE,
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_begin(doc: usize, id: u32, fire: bool, restore: bool) -> u32 {
    layer(doc, |d| {
        let opening = id == 0;
        if opening && !d.changes.is_empty() {
            return DONE;
        }
        let mut change = Change {
            id,
            restore: !opening && restore,
            events: opening || (fire && !d.changes.iter().any(|c| c.id == id)),
            ..Change::default()
        };
        if opening {
            change.step = CHECK_OPEN;
        } else {
            change.close = d.hide_stacks(id);
            change.step = change.stacks();
        }
        let step = change.step;
        d.changes.push(change);
        step
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_advance(doc: usize, answer: u32) -> u32 {
    layer(doc, |d| {
        let Some(mut change) = d.changes.pop() else {
            return DONE;
        };
        let step = change.advance(d, answer);
        change.step = step;
        d.changes.push(change);
        step
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_events(doc: usize) -> bool {
    layer(doc, |d| d.changes.last().is_some_and(|c| c.events))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_insertion(doc: usize) -> u32 {
    layer(doc, |d| d.changes.last().map_or(NONE, |c| c.effective))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_finish(doc: usize) {
    layer(doc, |d| {
        if d.changes.pop().is_some_and(|change| change.id != 0) {
            d.update(FLUSH, 0, 0, 0);
        }
    })
}

/// First close the original suffix. A second, silent pass catches remaining
/// entries above the endpoint, even if callbacks have reordered the stack.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_sweep(doc: usize, until: u32, second: bool) -> usize {
    layer(doc, |d| {
        let Some(change) = d.changes.last() else {
            return 0;
        };
        let kind = match change.step {
            CLOSE_HINTS => HINT,
            CLOSE_AUTOS => AUTO,
            _ => return 0,
        };
        let mut ids = d.snapshot(kind, 0);
        if second {
            ids.retain(|id| !change.retained.contains(id));
        } else {
            let count = ids.iter().position(|id| *id == until).unwrap_or(ids.len());
            if let Some(c) = d.changes.last_mut() {
                c.retained = ids.drain(count..).collect();
            }
        }
        let count = ids.len();
        SNAPSHOT.with_borrow_mut(|s| *s = ids);
        count
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(doc: usize, steps: &[(u32, u32)]) {
        for &(answer, expected) in steps {
            assert_eq!(dui_popover_advance(doc, answer), expected);
        }
    }
    fn open(doc: usize, mode: u32) {
        assert_eq!(dui_popover_begin(doc, 0, false, true), CHECK_OPEN);
        run(
            doc,
            &[
                (1, BEFORE_OPEN),
                (1, RECHECK_OPEN),
                (1, READ_MODE),
                (mode, FIND_PARENT),
            ],
        );
    }
    fn snapshot(doc: usize, until: u32, second: bool) -> Vec<u32> {
        let count = dui_popover_sweep(doc, until, second);
        SNAPSHOT.with_borrow(|ids| {
            assert_eq!(ids.len(), count);
            ids.clone()
        })
    }
    #[test]
    fn cancellation_and_unwinding_release_the_correct_document() {
        let doc = dui_popover_document();
        assert_eq!(dui_popover_begin(doc, 0, false, true), CHECK_OPEN);
        run(doc, &[(1, BEFORE_OPEN)]);
        assert_eq!(dui_popover_begin(doc, 0, true, true), DONE);
        let other = dui_popover_document();
        assert_eq!(dui_popover_begin(other, 0, true, false), CHECK_OPEN);
        dui_popover_finish(other);
        run(doc, &[(0, DONE)]);
        dui_popover_finish(doc);
        assert_eq!(dui_popover_begin(doc, 0, false, true), CHECK_OPEN);
        run(
            doc,
            &[
                (1, BEFORE_OPEN),
                (1, RECHECK_OPEN),
                (1, READ_MODE),
                (MANUAL, INSERT),
                (0, QUEUE_OPEN),
            ],
        );
        dui_popover_finish(doc);
    }
    #[test]
    fn auto_rechecks_mode_after_closing_and_remembers_focus_only_for_first_entry() {
        for existing in [MANUAL, AUTO] {
            let doc = dui_popover_document();
            dui_popover_layer(doc, ADD, 1, existing, 0);
            open(doc, AUTO);
            run(
                doc,
                &[
                    (1, CLOSE_HINTS),
                    (0, CLOSE_AUTOS),
                    (0, COMPARE_MODE),
                    (HINT, MODE_ERROR),
                ],
            );
            dui_popover_finish(doc);
            open(doc, AUTO);
            run(
                doc,
                &[
                    (1, CLOSE_HINTS),
                    (0, CLOSE_AUTOS),
                    (0, COMPARE_MODE),
                    (AUTO, CONFIRM_OPEN),
                    (1, INSERT),
                ],
            );
            assert_eq!(dui_popover_insertion(doc), AUTO);
            if existing == MANUAL {
                run(doc, &[(0, READ_FOCUS_MODE), (AUTO, REMEMBER)]);
            }
            run(doc, &[(0, QUEUE_OPEN)]);
            dui_popover_finish(doc);
        }
    }
    #[test]
    fn nested_hide_is_silent_and_cannot_replace_the_outer_snapshot() {
        let doc = dui_popover_document();
        for id in 1..=3 {
            dui_popover_layer(doc, ADD, id, HINT, 0);
        }
        open(doc, AUTO);
        run(doc, &[(1, CLOSE_HINTS)]);
        assert_eq!(dui_popover_insertion(doc), HINT);
        assert_eq!(snapshot(doc, 1, false), [3, 2]);
        assert_eq!(dui_popover_begin(doc, 3, true, true), CLOSE_HINTS);
        assert!(dui_popover_events(doc));
        assert!(snapshot(doc, 3, false).is_empty());
        run(doc, &[(0, CHECK_CLOSE), (1, BEFORE_CLOSE)]);
        assert_eq!(dui_popover_begin(doc, 3, true, true), CLOSE_HINTS);
        assert!(!dui_popover_events(doc));
        run(
            doc,
            &[
                (0, CHECK_CLOSE),
                (1, REMOVE_NOW),
                (0, READ_PREVIOUS),
                (0, DONE),
            ],
        );
        dui_popover_layer(doc, REMOVE, 3, 0, 0);
        dui_popover_finish(doc);
        run(doc, &[(0, CONFIRM_CLOSE), (0, DONE)]);
        dui_popover_finish(doc);
        dui_popover_layer(doc, ADD, 4, HINT, 0);
        assert_eq!(snapshot(doc, 1, true), [4, 2]);
        run(doc, &[(0, COMPARE_MODE), (AUTO, CONFIRM_OPEN), (0, DONE)]);
        dui_popover_finish(doc);
    }
    #[test]
    fn eventful_hide_defers_removal_until_focus_work_finishes() {
        let doc = dui_popover_document();
        dui_popover_layer(doc, ADD, 7, MANUAL, 0);
        assert_eq!(dui_popover_begin(doc, 7, true, true), CHECK_CLOSE);
        run(
            doc,
            &[(1, BEFORE_CLOSE), (0, CONFIRM_CLOSE), (1, REMOVE_LATER)],
        );
        dui_popover_layer(doc, DEFER, 7, 0, 0);
        assert!(!dui_popover_visible(doc, 7));
        run(
            doc,
            &[
                (0, QUEUE_CLOSE),
                (0, READ_PREVIOUS),
                (1, RESTORE),
                (1, FOCUS_PREVIOUS),
                (0, DONE),
            ],
        );
        assert_eq!(dui_popover_begin(doc, 0, true, true), DONE);
        dui_popover_finish(doc);
        layer(doc, |d| {
            assert!(d.entries.is_empty() && d.changes.is_empty())
        });
    }
}
