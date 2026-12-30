//! When saved sources are analysed again. An analysis takes a whole core for seconds, so it stands
//! back while the pictures of the developer's running server are made: those show the save first.

use super::{screen_map::ScreenMap, source_scan::SourceScan};
use dui_core::source_model::SourceModel;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

/// How often the files are looked through beside a running server, which itself tells of a save.
pub(super) const LOOK: Duration = Duration::from_secs(1);
/// So long after the last save the server has told its pages what it means for them.
const QUIET: Duration = Duration::from_secs(2);
/// So long after the first save its analysis begins in any case, so that a new screen is on the
/// map within ten seconds also when saves never stop.
const LIMIT: Duration = Duration::from_secs(6);
/// The same for files that came or went. They can be screens, whose pictures begin afterwards. A
/// server that writes a list of them needs a moment for it.
const FILES_LIMIT: Duration = Duration::from_secs(1);
/// Check structural edits again promptly. A quiet second scan can start
/// the first picture while other screens are still being drawn.
const FILES_CHECK: Duration = Duration::from_millis(250);

/// The pictures of a running server, which are made beside the analysis of the sources.
pub(in crate::viewer) trait ServedPictures: Send + Sync {
    /// Whether one of them is being made, or may be needless soon.
    fn are_at_work(&self) -> bool;

    /// These files were saved after the last analysis: what it knows of them is old.
    fn hear_of_saves(&self, files: &BTreeSet<String>);

    /// Hold room for a possible new page until the route analysis ends.
    fn checking_routes(&self, checking: bool);

    /// The sources are what `model` says.
    fn take_sources(&self, model: &SourceModel, map: Option<&ScreenMap>);

    /// Why the list of the routes may be old. None when it is not.
    fn take_routes_note(&self, note: Option<&Value>);
}

/// The saves that no analysis has read yet.
#[derive(Default)]
pub(super) struct Pace(Option<Waiting>);

struct Waiting {
    /// The files when they were looked through last.
    scan: SourceScan,
    since: Instant,
    last_save: Instant,
    /// Its analysis begins so long after `since` at the latest.
    limit: Duration,
}

/// What a look through the files comes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Turn {
    /// The sources are analysed now.
    Analyse,
    /// Something was saved, and its analysis waits.
    Saved,
    /// The analysis goes on waiting.
    Wait,
}

impl Pace {
    /// Whose turn it is when the files are `scan` now, and were `known` at the last analysis.
    pub(super) fn turn(
        &mut self,
        known: &SourceScan,
        scan: &SourceScan,
        are_at_work: bool,
        now: Instant,
    ) -> Turn {
        let limit = if known.keys().eq(scan.keys()) {
            LIMIT
        } else {
            FILES_LIMIT
        };
        let Some(waiting) = &mut self.0 else {
            self.0 = Some(Waiting {
                scan: scan.clone(),
                since: now,
                last_save: now,
                limit,
            });
            return Turn::Saved;
        };
        waiting.limit = waiting.limit.min(limit);
        let is_over = now.duration_since(waiting.since) >= waiting.limit;
        if waiting.scan != *scan {
            waiting.scan.clone_from(scan);
            waiting.last_save = now;
            return if is_over { Turn::Analyse } else { Turn::Saved };
        }
        let quiet = now.duration_since(waiting.last_save);
        let settled = if waiting.limit == FILES_LIMIT {
            quiet >= FILES_CHECK
        } else {
            quiet >= QUIET && !are_at_work
        };
        if is_over || settled {
            Turn::Analyse
        } else {
            Turn::Wait
        }
    }

    /// Nothing waits any more. False when nothing did.
    pub(super) fn end(&mut self) -> bool {
        self.0.take().is_some()
    }

    /// How long nobody has to look.
    pub(super) fn pause(&self, now: Instant) -> Duration {
        self.0.as_ref().map_or(LOOK, |waiting| {
            let rest = waiting
                .limit
                .saturating_sub(now.duration_since(waiting.since));
            if waiting.limit == FILES_LIMIT {
                FILES_CHECK.min(rest)
            } else {
                LOOK.min(rest)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(time: u128) -> SourceScan {
        SourceScan::from([("src/page.tsx".into(), (80, time))])
    }

    fn after(start: Instant, seconds: f64) -> Instant {
        start + Duration::from_secs_f64(seconds)
    }

    #[test]
    fn an_analysis_waits_until_the_pictures_rest() {
        let start = Instant::now();
        let mut pace = Pace::default();
        assert_eq!(pace.turn(&saved(0), &saved(1), false, start), Turn::Saved);
        // The server may not have told its pages yet.
        assert_eq!(
            pace.turn(&saved(0), &saved(1), false, after(start, 1.)),
            Turn::Wait
        );
        assert_eq!(
            pace.turn(&saved(0), &saved(1), true, after(start, 3.)),
            Turn::Wait
        );
        assert_eq!(
            pace.turn(&saved(0), &saved(1), false, after(start, 4.)),
            Turn::Analyse
        );
        assert!(pace.end());
        assert!(!pace.end());
    }

    #[test]
    fn saves_and_pictures_that_never_stop_hold_an_analysis_back_for_six_seconds_only() {
        let start = Instant::now();
        let mut pace = Pace::default();
        for second in 0..6u32 {
            let now = after(start, second.into());
            assert_eq!(
                pace.turn(&saved(0), &saved(second.into()), true, now),
                Turn::Saved
            );
        }
        assert_eq!(
            pace.turn(&saved(0), &saved(6), true, after(start, 6.)),
            Turn::Analyse
        );
        pace.end();
        // The next one has its own time.
        assert_eq!(
            pace.turn(&saved(0), &saved(7), true, after(start, 7.)),
            Turn::Saved
        );
        assert_eq!(
            pace.turn(&saved(0), &saved(7), true, after(start, 12.)),
            Turn::Wait
        );
        assert_eq!(
            pace.turn(&saved(0), &saved(7), true, after(start, 13.)),
            Turn::Analyse
        );
    }

    #[test]
    fn a_file_that_came_or_went_waits_shorter() {
        let start = Instant::now();
        let mut pace = Pace::default();
        assert_eq!(pace.turn(&saved(0), &saved(1), true, start), Turn::Saved);
        let mut added = saved(1);
        added.insert("src/new.tsx".into(), (10, 1));
        let turn = pace.turn(&saved(0), &added, true, after(start, 0.5));
        assert_eq!(turn, Turn::Saved);
        assert_eq!(pace.pause(after(start, 0.75)), Duration::from_millis(250));
        let turn = pace.turn(&saved(0), &added, true, after(start, 1.));
        assert_eq!(turn, Turn::Analyse);
    }

    #[test]
    fn a_new_file_and_a_server_generated_index_settle_together_during_another_load() {
        let start = Instant::now();
        let mut pace = Pace::default();
        let old = saved(0);
        let mut files = old.clone();
        files.insert("src/new.tsx".into(), (18, 1));
        assert_eq!(pace.turn(&old, &files, true, start), Turn::Saved);
        assert_eq!(pace.pause(start), FILES_CHECK);
        files.insert("src/index.ts".into(), (80, 2));
        assert_eq!(
            pace.turn(&old, &files, true, after(start, 0.25)),
            Turn::Saved
        );
        assert_eq!(
            pace.turn(&old, &files, true, after(start, 0.5)),
            Turn::Analyse
        );
    }

    #[test]
    fn the_end_of_the_waiting_is_not_slept_through() {
        let start = Instant::now();
        let mut pace = Pace::default();
        assert_eq!(pace.pause(start), LOOK);
        pace.turn(&saved(0), &saved(1), true, start);
        assert_eq!(pace.pause(after(start, 2.)), LOOK);
        assert_eq!(pace.pause(after(start, 5.5)), Duration::from_millis(500));
        assert_eq!(pace.pause(after(start, 9.)), Duration::ZERO);
    }
}
