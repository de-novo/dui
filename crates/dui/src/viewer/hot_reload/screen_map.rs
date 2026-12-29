//! Which screens the sources have by now, and which ones they had before. The archive can name
//! more: a router that ran told it of them, and no analysis of the sources takes those back.

use crate::tsx_map::SourceProjection;
use dui_core::source_model::Diagnostic;
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc};

/// The screens and their links as the last analysis found them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::viewer) struct ScreenMap {
    /// In the form of the archive's graph.
    pub(in crate::viewer) nodes: Vec<Value>,
    pub(in crate::viewer) edges: Vec<Value>,
    /// Source IDs from the first analysis. Runtime-only cards stay in the archive.
    initial: Arc<BTreeSet<String>>,
    /// Original screens missing from this snapshot. Later additions can
    /// be reconciled from nodes alone, even after missed notifications.
    pub(in crate::viewer) gone: BTreeSet<String>,
    /// What the last analysis could not read.
    unread: BTreeSet<(String, String)>,
}

impl ScreenMap {
    pub(super) fn new(projection: SourceProjection, diagnostics: &[Diagnostic]) -> Self {
        let mut map = Self {
            initial: Arc::default(),
            nodes: without_places(projection.nodes),
            edges: without_places(projection.edges),
            gone: BTreeSet::new(),
            unread: diagnostics.iter().filter_map(unread).collect(),
        };
        map.initial = Arc::new(map.names());
        map
    }

    /// What `now`, the next analysis, makes of it. One that could not read a file that this one
    /// could says nothing: a source that does not compile for a moment has no fewer screens.
    pub(super) fn follow(&self, now: Self) -> Option<Self> {
        if !now.unread.is_subset(&self.unread) {
            return None;
        }
        let found = now.names();
        let initial = Arc::clone(&self.initial);
        let gone = initial.difference(&found).cloned().collect();
        Some(Self {
            initial,
            gone,
            ..now
        })
    }

    pub(in crate::viewer) fn names(&self) -> BTreeSet<String> {
        self.screens().map(str::to_owned).collect()
    }

    /// The names of the screens, in the order of the sources.
    pub(in crate::viewer) fn screens(&self) -> impl Iterator<Item = &str> {
        let screens = self.nodes.iter().filter(|node| node["kind"] == "screen");
        screens.filter_map(|node| node["id"].as_str())
    }
}

/// A save that only moves a screen in its file changes nothing of the map.
fn without_places(mut parts: Vec<Value>) -> Vec<Value> {
    for part in parts.iter_mut().filter_map(Value::as_object_mut) {
        part.remove("location");
    }
    parts
}

/// What `diagnostic` says could not be read: a file, or one that it imports.
fn unread(diagnostic: &Diagnostic) -> Option<(String, String)> {
    let is_broken = matches!(
        diagnostic.code.as_str(),
        "parse-error" | "unresolved-import"
    );
    let place = diagnostic.location.as_ref().filter(|_| is_broken)?;
    let what = match diagnostic.code.as_str() {
        // The text of the message can name the place, which another save moves.
        "parse-error" => String::new(),
        _ => diagnostic.message.clone(),
    };
    Some((place.file.clone(), what))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn map(names: &[&str], unread: &[&str]) -> ScreenMap {
        ScreenMap {
            initial: Arc::new(names.iter().map(|name| (*name).to_owned()).collect()),
            nodes: names
                .iter()
                .map(|name| json!({"id": name, "kind": "screen"}))
                .collect(),
            unread: (unread.iter())
                .map(|file| ((*file).to_owned(), String::new()))
                .collect(),
            ..ScreenMap::default()
        }
    }

    fn gone(map: &ScreenMap) -> Vec<&str> {
        map.gone.iter().map(String::as_str).collect()
    }

    #[test]
    fn a_screen_is_gone_until_an_analysis_finds_it_again() {
        let first = map(&["/", "/a", "/b"], &[]);
        let second = first.follow(map(&["/", "/c"], &[])).expect("a map");
        assert_eq!(gone(&second), ["/a", "/b"]);
        let third = second.follow(map(&["/", "/a", "/c"], &[])).expect("a map");
        assert_eq!(gone(&third), ["/b"]);
    }

    #[test]
    fn renames_only_keep_the_original_ids_and_the_latest_map() {
        let mut current = map(&["/", "/original"], &[]);
        for n in 0..1000 {
            let replacement = format!("/moved-{n}");
            current = current
                .follow(map(&["/", &replacement], &[]))
                .expect("a map");
            assert_eq!(gone(&current), ["/original"]);
            assert_eq!(current.initial.len(), 2);
            assert_eq!(current.nodes.len(), 2);
        }
        current = current.follow(map(&["/original"], &[])).expect("a map");
        assert_eq!(gone(&current), ["/"]);
    }

    #[test]
    fn a_source_that_cannot_be_read_takes_no_screen_away() {
        let first = map(&["/", "/a"], &["odd.ts"]);
        assert_eq!(first.follow(map(&["/"], &["odd.ts", "routes.ts"])), None);
        let repaired = first.follow(map(&["/", "/a"], &["odd.ts"])).expect("a map");
        assert!(repaired.gone.is_empty());
        // What nobody could read before is no reason to stay with the old map.
        let next = first.follow(map(&["/"], &["odd.ts"])).expect("a map");
        assert_eq!(gone(&next), ["/a"]);
    }
}
