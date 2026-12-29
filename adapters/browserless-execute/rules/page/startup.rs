//! The order in which a document starts: its own styles, the bootstrap, the
//! document scripts and the module graph. The host runs one step at a time,
//! since the page can change what a later step reads.
use super::super::protocol::protocol;
use std::cell::RefCell;

protocol! {
    BOOTSTRAP = 1, DOCUMENT_SCRIPTS = 2, ARCHIVED = 4, OVERRIDE = 8,
    MOUNTED = 16, SERVED = 32, SHELL = 64,
    CHECK_LOADED = 0, AWAIT_LOAD = 1, REPORT_LOADED = 2, CHECK_DEFERRED = 3, RUN_BOOTSTRAP = 4,
    OBSERVE_MOUNT = 5, PLAN = 6, REPLACE_ENTRY = 7, RUN_SCRIPTS = 8, OPEN_DIALOG = 9,
    REPORT_SCRIPTS = 10, CHECK_ENTRY = 11, DONE = 12,
    FAIL_BOOTSTRAP = 13, FAIL_MOUNTED = 14, FAIL_ENTRY = 15,
    HAS_MODULE = 1, HAS_CLASSIC = 2, RAN_EXTERNAL = 4,
}

pub fn failures() -> std::collections::BTreeMap<u32, &'static str> {
    [
        (FAIL_BOOTSTRAP, "deferred-bootstrap-unproven"),
        (
            FAIL_MOUNTED,
            "mounted assets require document-owned scripts",
        ),
        (FAIL_ENTRY, "no module script entry in HTML"),
    ]
    .into()
}

struct Start {
    input: u32,
    step: u32,
}

impl Start {
    fn has(&self, flag: u32) -> bool {
        self.input & flag != 0
    }

    fn after_bootstrap(&self) -> u32 {
        if self.has(ARCHIVED) {
            OBSERVE_MOUNT
        } else {
            PLAN
        }
    }

    /// `answer` is what the host found in the step before.
    fn next(&self, answer: u32) -> u32 {
        match self.step {
            CHECK_LOADED if answer == 0 => AWAIT_LOAD,
            CHECK_LOADED | AWAIT_LOAD => REPORT_LOADED,
            REPORT_LOADED if !self.has(BOOTSTRAP) => self.after_bootstrap(),
            // A bootstrap could replace a deferred request before the queue is bound.
            REPORT_LOADED if self.has(DOCUMENT_SCRIPTS) => CHECK_DEFERRED,
            CHECK_DEFERRED if answer != 0 => FAIL_BOOTSTRAP,
            REPORT_LOADED | CHECK_DEFERRED => RUN_BOOTSTRAP,
            RUN_BOOTSTRAP => self.after_bootstrap(),
            OBSERVE_MOUNT => PLAN,
            PLAN if answer == 0 => REPORT_SCRIPTS,
            PLAN if !self.has(OVERRIDE) => RUN_SCRIPTS,
            PLAN if self.has(MOUNTED) => FAIL_MOUNTED,
            PLAN => REPLACE_ENTRY,
            REPLACE_ENTRY => RUN_SCRIPTS,
            RUN_SCRIPTS => OPEN_DIALOG,
            OPEN_DIALOG => REPORT_SCRIPTS,
            // A server can answer for a route with a page that has no script at all.
            REPORT_SCRIPTS if !self.has(OVERRIDE) && !self.has(SERVED) => CHECK_ENTRY,
            CHECK_ENTRY => {
                let started = answer & (HAS_MODULE | HAS_CLASSIC) != 0
                    || self.has(DOCUMENT_SCRIPTS)
                    || self.has(SHELL) && answer & RAN_EXTERNAL != 0;
                if started { DONE } else { FAIL_ENTRY }
            }
            _ => DONE,
        }
    }
}

thread_local! {
    static START: RefCell<Start> = const { RefCell::new(Start { input: 0, step: DONE }) };
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_startup_begin(input: u32) -> u32 {
    START.set(Start {
        input,
        step: CHECK_LOADED,
    });
    CHECK_LOADED
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_startup_next(answer: u32) -> u32 {
    START.with_borrow_mut(|start| {
        start.step = start.next(answer);
        start.step
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The steps after the first one when the host finds these answers.
    fn steps(input: u32, answers: &[(u32, u32)]) -> Vec<u32> {
        let mut step = dui_startup_begin(input);
        let mut taken = Vec::new();
        while step < DONE {
            let known = answers.iter().find(|(at, _)| *at == step);
            step = dui_startup_next(known.map_or(1, |(_, answer)| *answer));
            taken.push(step);
        }
        taken
    }

    #[test]
    fn a_plain_page_waits_for_its_styles_and_needs_a_script() {
        let scripts = [PLAN, RUN_SCRIPTS, OPEN_DIALOG, REPORT_SCRIPTS];
        let through = |before: &[u32], after: &[u32]| [before, &scripts, after].concat();
        assert_eq!(
            steps(0, &[(CHECK_LOADED, 0)]),
            through(&[AWAIT_LOAD, REPORT_LOADED], &[CHECK_ENTRY, DONE])
        );
        assert_eq!(steps(SERVED, &[]), through(&[REPORT_LOADED], &[DONE]));
        assert_eq!(
            steps(ARCHIVED, &[]),
            through(&[REPORT_LOADED, OBSERVE_MOUNT], &[CHECK_ENTRY, DONE])
        );
        for (input, found, end) in [
            (0, 0, FAIL_ENTRY),
            (0, HAS_CLASSIC, DONE),
            (0, RAN_EXTERNAL, FAIL_ENTRY),
            (SHELL, RAN_EXTERNAL, DONE),
            (SHELL, 0, FAIL_ENTRY),
            (DOCUMENT_SCRIPTS, 0, DONE),
        ] {
            let taken = steps(input, &[(PLAN, 0), (CHECK_ENTRY, found)]);
            assert_eq!(taken.last(), Some(&end), "{input} {found}");
        }
    }

    #[test]
    fn a_bootstrap_never_replaces_a_deferred_request() {
        let both = BOOTSTRAP | DOCUMENT_SCRIPTS;
        assert_eq!(
            steps(both, &[]),
            [REPORT_LOADED, CHECK_DEFERRED, FAIL_BOOTSTRAP]
        );
        assert_eq!(
            steps(both, &[(CHECK_DEFERRED, 0)])[..4],
            [REPORT_LOADED, CHECK_DEFERRED, RUN_BOOTSTRAP, PLAN]
        );
        assert_eq!(
            steps(BOOTSTRAP | ARCHIVED, &[])[..3],
            [REPORT_LOADED, RUN_BOOTSTRAP, OBSERVE_MOUNT]
        );
    }

    #[test]
    fn a_named_entry_replaces_the_one_of_the_document_unless_assets_are_mounted() {
        assert_eq!(
            steps(OVERRIDE, &[]),
            [
                REPORT_LOADED,
                PLAN,
                REPLACE_ENTRY,
                RUN_SCRIPTS,
                OPEN_DIALOG,
                REPORT_SCRIPTS,
                DONE
            ]
        );
        assert_eq!(
            steps(OVERRIDE | MOUNTED, &[]),
            [REPORT_LOADED, PLAN, FAIL_MOUNTED]
        );
        assert_eq!(steps(OVERRIDE | MOUNTED, &[(PLAN, 0)]).last(), Some(&DONE));
        assert_eq!(failures().len(), 3);
    }
}
