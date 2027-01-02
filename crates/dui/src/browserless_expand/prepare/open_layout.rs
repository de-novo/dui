//! Owns the layouts of a document that stays open. Its scripts measure it again after a message
//! of the server, and only the document of that moment can answer them.

use super::{
    super::{
        live_snapshots::{AnswerTools, AnsweredPages, SnapshotRoutes},
        probe_context::ProbeContext,
    },
    live_replies::{LiveLayout, LiveReplies},
};
use crate::archive_text::FontSession;
use dui_core::source_model::SourceModel;
use dui_expand::ExpandOptions;
use dui_ports::OpenLayout;
use dui_render_browserless::{MORE_TEXTS, is_further_text};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// How long the layouts of one message may take together. No further one begins after that.
const TIME: Duration = Duration::from_secs(2);
/// The documents that are laid out for one message. The worker has its own, lower limits.
const LAYOUTS: u32 = 13;

/// The font files that a page loaded, for the layouts of what it does next.
#[derive(Default)]
pub(super) struct LoadedFonts(Mutex<Fonts>);

#[derive(Default)]
struct Fonts {
    files: BTreeMap<String, Vec<u8>>,
    /// They changed since the last layout.
    changed: bool,
    /// A layout used them.
    used: bool,
}

impl LoadedFonts {
    fn lock(&self) -> MutexGuard<'_, Fonts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes what a document loaded by now. False when a layout already answered without that.
    pub(super) fn take_in(&self, files: BTreeMap<String, Vec<u8>>) -> bool {
        let mut fonts = self.lock();
        if fonts.files.keys().eq(files.keys()) {
            fonts.used = false;
            return true;
        }
        fonts.files = files;
        fonts.changed = true;
        !std::mem::take(&mut fonts.used)
    }
}

pub(super) struct OpenDocument<'a> {
    pub(super) context: &'a ProbeContext,
    pub(super) source: &'a SourceModel,
    pub(super) routes: SnapshotRoutes<'a>,
    pub(super) options: ExpandOptions,
    pub(super) model_path: &'a Path,
    pub(super) loaded: &'a LoadedFonts,
    /// The answers of the execution that the opening page repeats. They stay over what the server
    /// says meanwhile and end with [`OpenLayout::report`], when the page settles for the first time.
    pub(super) repeated: Cell<Option<Arc<LiveReplies>>>,
    /// The server said something since the opening began, so the page may be another one.
    pub(super) has_heard: bool,
    /// The worker may ask for more, smaller documents.
    pub(super) compact: bool,
    pub(super) work: Work<'a>,
}

/// What one message of the server set off.
pub(super) struct Work<'a> {
    fonts: FontSession<'a>,
    pages: AnsweredPages,
    replies: LiveReplies,
    spent: Duration,
    layouts: u32,
    /// Further texts in pages that were laid out. They have a limit of their own.
    texts: usize,
    refused: Option<&'static str>,
}

impl<'a> Work<'a> {
    pub(super) fn new(model_path: &'a Path) -> Self {
        Self {
            fonts: FontSession::executing(model_path),
            pages: AnsweredPages::default(),
            replies: LiveReplies::new(),
            spent: Duration::ZERO,
            layouts: 0,
            texts: 0,
            refused: None,
        }
    }

    /// Why no further layout, or further text in a page that is laid out, may begin.
    fn limit(&self, cancelled: bool, is_text: bool) -> Option<&'static str> {
        let is_full = if is_text {
            self.texts >= MORE_TEXTS
        } else {
            self.layouts >= LAYOUTS
        };
        if cancelled {
            Some("cancelled")
        } else if is_full {
            Some("layout-limit")
        } else if self.spent >= TIME {
            Some("time-limit")
        } else {
            None
        }
    }
}

impl OpenLayout for OpenDocument<'_> {
    fn begin(&mut self) {
        self.has_heard = true;
        let work = &mut self.work;
        work.replies = LiveReplies::new();
        work.spent = Duration::ZERO;
        work.layouts = 0;
        work.texts = 0;
        work.refused = None;
    }

    fn measure(&mut self, snapshot: &Value) -> Option<Value> {
        let bytes = if snapshot["sameTextPage"].is_string() {
            serde_json::to_vec(snapshot).map_or(usize::MAX, |bytes| bytes.len())
        } else {
            usize::MAX
        };
        self.measure_frame(snapshot, bytes)
    }

    fn measure_frame(&mut self, snapshot: &Value, bytes: usize) -> Option<Value> {
        if let Some(repeated) = self.repeated.get_mut() {
            if !self.has_heard {
                return repeated.known(snapshot);
            }
            // A server speaks of much that is no change, and a word may not cost the page a
            // size that is still right.
            if !repeated.files_are_unchanged() {
                self.repeated.set(None);
            } else if let Some(answer) = repeated.known(snapshot) {
                self.loaded.lock().used = true;
                return Some(answer);
            }
        }
        let is_text = is_further_text(snapshot, bytes);
        if let Some(limit) = self.work.limit(self.context.is_cancelled(), is_text) {
            self.work.refused = Some(limit);
            return None;
        }
        let since = Instant::now();
        let work = &mut self.work;
        {
            let mut loaded = self.loaded.lock();
            loaded.used = true;
            if std::mem::take(&mut loaded.changed) {
                work.fonts = FontSession::executing(self.model_path);
                work.fonts.set_runtime_fonts(loaded.files.clone());
            }
        }
        // The root carries how far the page scrolls.
        let mut paths = BTreeSet::from(["/html[1]".to_owned()]);
        paths.extend(snapshot["rectanglePath"].as_str().map(str::to_owned));
        let answer = LiveLayout {
            context: self.context,
            source: self.source,
            routes: &self.routes,
            options: &self.options,
            tools: AnswerTools {
                fonts: &mut work.fonts,
                pages: &mut work.pages,
            },
            replies: &mut work.replies,
            compact_retry: self.compact,
            reply_paths: &paths,
        }
        .answer(snapshot);
        if is_text {
            work.texts += 1;
        } else {
            work.layouts += 1;
        }
        work.spent += since.elapsed();
        answer
    }

    fn report(&self) -> Option<Value> {
        // The page settled, so the opening is over.
        self.repeated.set(None);
        let work = &self.work;
        (work.layouts > 0 || work.refused.is_some()).then(|| {
            json!({
                "count": work.layouts,
                "ms": work.spent.as_secs_f64() * 1000.0,
                "refused": work.refused,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layouts_of_one_message_are_limited_in_number_and_time() {
        let mut work = Work::new(Path::new("/model"));
        assert_eq!(work.limit(false, false), None);
        assert_eq!(work.limit(true, false), Some("cancelled"));
        work.spent = TIME;
        assert_eq!(work.limit(false, false), Some("time-limit"));
        assert_eq!(work.limit(false, true), Some("time-limit"));
        work.layouts = LAYOUTS;
        assert_eq!(work.limit(false, false), Some("layout-limit"));
        work.spent = Duration::ZERO;
        assert_eq!(work.limit(false, true), None, "it needs no layout");
        work.texts = MORE_TEXTS;
        assert_eq!(work.limit(false, true), Some("layout-limit"));
    }

    #[test]
    fn a_font_that_came_after_a_layout_makes_its_answers_worthless() {
        let fonts = |names: &[&str]| {
            let files = names.iter().map(|name| ((*name).to_owned(), Vec::new()));
            files.collect::<BTreeMap<_, _>>()
        };
        let loaded = LoadedFonts::default();
        assert!(
            loaded.take_in(fonts(&["a"])),
            "nobody used the earlier ones"
        );
        loaded.lock().used = true;
        assert!(loaded.take_in(fonts(&["a"])));
        loaded.lock().used = true;
        assert!(!loaded.take_in(fonts(&["a", "b"])));
        assert!(loaded.take_in(fonts(&["a", "b"])));
    }
}
