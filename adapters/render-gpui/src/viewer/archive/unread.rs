//! Opening a run in a browser reads its index only. The file with the model of a screen is read
//! when the screen is in view or near it, one file at a time, so that a run of many files needs
//! no more memory than what is looked at.

use super::{Archive, frames::NO_ROOM, run::RunIndex, source_inputs::SourceInputs};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    future::Future,
    pin::Pin,
    rc::{Rc, Weak},
};

/// Reads the first of some files that has a model, with the images and fonts it names.
pub type Reader = Rc<dyn Fn(Vec<String>) -> Pin<Box<dyn Future<Output = Result<Archive, String>>>>>;

/// The screens whose model was not read yet.
#[derive(Default)]
pub(super) struct Unread {
    index: Rc<Value>,
    /// The files that may have the model of a card, the one to try first at the front.
    files: BTreeMap<usize, Vec<String>>,
    reader: Option<Reader>,
    /// A loaded preview still needs its first frame before a cached build
    /// can replace it. Each index belongs to this archive alone.
    presented: RefCell<BTreeSet<usize>>,
    /// Alive while a file is being read.
    turn: Weak<Vec<String>>,
    /// What cards get that are read later.
    pub(super) inputs: Option<SourceInputs>,
}

/// One file that is being read.
pub struct Reading {
    files: Rc<Vec<String>>,
    model: Result<Archive, String>,
}

impl Unread {
    pub(super) fn new(index: Value, files: BTreeMap<usize, Vec<String>>, reader: Reader) -> Self {
        Self {
            index: Rc::new(index),
            files,
            reader: Some(reader),
            ..Self::default()
        }
    }

    pub(super) fn reset_presented(&mut self) {
        self.presented.get_mut().clear();
    }

    /// A file may serve several cards. Release its turn only when the last
    /// reader disappeared, so a slow response cannot block the next screen.
    pub(super) fn retire(&mut self, cards: &[usize]) {
        for index in cards {
            self.files.remove(index);
            self.presented.get_mut().remove(index);
        }
        if let Some(files) = self.turn.upgrade()
            && !self.files.values().any(|other| other == files.as_ref())
        {
            self.turn = Weak::new();
        }
    }

    fn has(&self, card: usize) -> bool {
        self.files.contains_key(&card)
    }
}

impl Archive {
    /// What stands in place of a screen that has no picture for this reason.
    pub(in crate::viewer) fn reason_shown<'a>(&self, index: usize, reason: &'a str) -> &'a str {
        if reason == super::WAITING && self.unread.has(index) {
            return super::UNREAD;
        }
        reason
    }

    pub(in crate::viewer) fn awaiting_preview(&self, index: usize) -> bool {
        let Some(card) = self.cards.get(index) else {
            return false;
        };
        if self.unread.reader.is_none()
            || self.unread.presented.borrow().contains(&index)
            || card.frame.as_ref().is_err_and(|reason| reason == NO_ROOM)
        {
            return false;
        }
        if self.unread.has(index) {
            return true;
        }
        self.in_view().contains(&index)
            && (card.frame.is_ok()
                || (card.waits
                    && card.has_model()
                    && card
                        .frame
                        .as_ref()
                        .is_err_and(|reason| reason == super::WAITING)))
    }

    pub(in crate::viewer) fn preview_presented(&self, index: usize) {
        if self.local_build && self.unread.reader.is_some() {
            self.unread.presented.borrow_mut().insert(index);
        }
    }

    /// Begins to read the file of a screen in view, or else of the first one of `near`. None
    /// while another file is read, while a screen in view can be drawn, and without memory.
    pub fn read_next(&mut self, near: &[usize]) -> Option<impl Future<Output = Reading> + use<>> {
        if self.unread.files.is_empty() || self.unread.turn.strong_count() > 0 {
            return None;
        }
        let card = self.next_unread(near)?;
        let files = self.unread.files.get(&card)?.clone();
        let model = self.unread.reader.as_ref()?(files.clone());
        let files = Rc::new(files);
        self.unread.turn = Rc::downgrade(&files);
        Some(async move {
            Reading {
                files,
                model: model.await,
            }
        })
    }

    fn next_unread(&mut self, near: &[usize]) -> Option<usize> {
        for card in self.frames.in_view.clone() {
            if !self.cards.get(card).is_some_and(|card| card.waits) {
                continue;
            }
            if self.unread.has(card) && !self.cards[card].has_model() {
                if self.can_have_room(card) {
                    return Some(card);
                }
                self.cards[card].wait(NO_ROOM);
            } else if self.can_have_room(card) {
                return None;
            }
        }
        if !self.has_room_to_spare() {
            return None;
        }
        near.iter().copied().find(|&card| self.unread.has(card))
    }

    /// Gives the screens of a file that was read their model; they wait for their picture then.
    /// False when the read was retired or belongs to another archive.
    pub fn take_in(&mut self, reading: Reading) -> bool {
        let Reading { files, model } = reading;
        if !Weak::ptr_eq(&self.unread.turn, &Rc::downgrade(&files)) {
            return false;
        }
        let cards: Vec<usize> = self
            .unread
            .files
            .iter()
            .filter(|(_, wanted)| *wanted == files.as_ref())
            .map(|(card, _)| *card)
            .collect();
        let index = self.unread.index.clone();
        let run = RunIndex::new(&index);
        let models = BTreeMap::from([(files.first().cloned().unwrap_or_default(), model)]);
        for &card in &cards {
            self.unread.files.remove(&card);
            let held = &mut self.cards[card];
            let read = run
                .screens()
                .ok()
                .and_then(|mut screens| screens.nth(card))
                .and_then(|screen| run.card(screen, held.id(), &models).ok());
            if let Some(read) = read {
                held.take_in(read);
            }
        }
        drop(models);
        self.finish_cards(&cards);
        true
    }

    /// Adds what comes from beside the model, and then lets the model go until it is drawn.
    fn finish_cards(&mut self, cards: &[usize]) {
        self.link_declared_overlays();
        let inputs = self.unread.inputs.take();
        for &card in cards {
            let card = &mut self.cards[card];
            if let Some(inputs) = &inputs {
                card.attach_source_inputs(inputs, self.local_build);
            }
            card.put_model_away();
        }
        self.unread.inputs = inputs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::archive::frames::WAITING;
    use serde_json::json;
    use std::cell::RefCell;

    const BASIC: &str = include_str!("../../../fixtures/basic.json");

    /// A run of `count` screens with one file each, opened as the browser does, and the files
    /// that are read of it.
    fn run(count: usize) -> (Archive, Rc<RefCell<Vec<String>>>) {
        let nodes: Vec<Value> = (0..count)
            .map(|i| {
                json!({"kind": "screen", "id": format!("s{i}"), "label": format!("/{i}"),
                    "component": "component:App", "sourceModel": format!("{i}.json")})
            })
            .collect();
        let index = json!({"nodes": nodes, "edges": []}).to_string();
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = asked.clone();
        let reader: Reader = Rc::new(move |files| {
            let log = log.clone();
            Box::pin(async move {
                Archive::read_first(&files, async |path| {
                    log.borrow_mut().push(path.to_owned());
                    if path == "3.json" {
                        return Err("404".into());
                    }
                    Ok(BASIC.to_owned())
                })
                .await
            })
        });
        let archive = gpui::block_on(Archive::load_in_turns(
            "graph.json",
            None,
            async |path| {
                assert_eq!(path, "graph.json", "only the index is read");
                Ok(index.clone())
            },
            reader,
        ))
        .expect("run");
        (archive, asked)
    }

    fn read(archive: &mut Archive, near: &[usize]) -> bool {
        let Some(reading) = archive.read_next(near) else {
            return false;
        };
        archive.take_in(gpui::block_on(reading))
    }

    #[test]
    fn only_the_files_of_screens_in_view_and_near_are_read() {
        let (mut archive, asked) = run(100);
        assert_eq!(archive.cards.len(), 100);
        assert!(asked.borrow().is_empty());
        assert!(archive.cards.iter().all(|card| card.waits));
        assert_eq!(archive.cards[7].frame.as_ref().err().unwrap(), WAITING);
        assert_eq!(archive.reason_shown(7, WAITING), super::super::UNREAD);
        assert_eq!(archive.reason_shown(7, NO_ROOM), NO_ROOM);
        archive.show(vec![7]);
        assert!(archive.awaiting_preview(7));
        assert!(read(&mut archive, &[8]));
        assert!(archive.awaiting_preview(7), "read but not yet drawn");
        assert_eq!(archive.reason_shown(7, WAITING), WAITING);
        assert_eq!(*asked.borrow(), ["7.json"]);
        assert!(archive.cards[7].has_model());
        assert!(
            archive.read_next(&[8]).is_none(),
            "the screen in view is drawn before the next file"
        );
        archive.cards[7].waits = false;
        assert!(read(&mut archive, &[8]));
        assert!(!read(&mut archive, &[8]), "nothing near is left");
        assert_eq!(*asked.borrow(), ["7.json", "8.json"]);
        assert_eq!(archive.cards.iter().filter(|c| c.has_model()).count(), 2);
    }

    #[test]
    fn a_visible_build_waits_for_its_first_preview_frame_only() {
        let (mut archive, _) = run(2);
        archive.enable_local_build();
        archive.show(vec![0]);
        assert!(read(&mut archive, &[]));
        assert!(archive.awaiting_preview(0));
        archive.show(vec![1]);
        assert!(!archive.awaiting_preview(0));
        archive.show(vec![0]);
        assert!(archive.awaiting_preview(0));
        archive.preview_presented(0);
        assert!(!archive.awaiting_preview(0));
        archive.cards[0].wait_with_picture();
        assert!(!archive.awaiting_preview(0));
        archive.enable_local_build();
        assert!(archive.awaiting_preview(0), "new project selection");
    }

    #[test]
    fn a_placeholder_does_not_block_a_local_build() {
        let (mut archive, _) = run(1);
        archive.enable_local_build();
        archive.show(vec![0]);
        archive.cards[0].wait(NO_ROOM);
        assert!(!archive.awaiting_preview(0));
        archive.cards[0].wait(WAITING);
        archive.unread.files.remove(&0);
        assert!(!archive.awaiting_preview(0));
        archive.cards[0].frame = Err("Unrenderable".into());
        archive.cards[0].waits = false;
        assert!(!archive.awaiting_preview(0));
    }

    #[test]
    fn one_file_is_read_at_a_time_and_one_given_up_is_read_again() {
        let (mut archive, asked) = run(3);
        archive.show(vec![0, 1]);
        let first = archive.read_next(&[]).expect("a file");
        assert!(archive.read_next(&[]).is_none());
        drop(first);
        assert!(read(&mut archive, &[]));
        assert_eq!(*asked.borrow(), ["0.json"]);
    }

    #[test]
    fn a_file_of_another_run_is_not_taken_in() {
        let (mut first, _) = run(2);
        let (mut second, _) = run(2);
        first.show(vec![0]);
        let reading = gpui::block_on(first.read_next(&[]).expect("a file"));
        assert!(!second.take_in(reading));
        assert!(!second.cards[0].has_model());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_said_once() {
        let (mut archive, asked) = run(5);
        archive.show(vec![3]);
        assert!(read(&mut archive, &[]));
        let card = &archive.cards[3];
        assert!(!card.waits);
        assert!(card.frame.as_ref().err().unwrap().contains("404"));
        assert!(!read(&mut archive, &[]));
        assert_eq!(*asked.borrow(), ["3.json"]);
    }

    #[test]
    fn no_file_is_read_without_memory() {
        let (mut archive, asked) = run(3);
        archive.limit_memory(0);
        archive.show(vec![0, 1]);
        if crate::memory::held() > 0 {
            assert!(archive.read_next(&[2]).is_none());
            assert!(asked.borrow().is_empty());
            assert_eq!(archive.cards[1].frame.as_ref().err().unwrap(), NO_ROOM);
        }
    }

    #[test]
    fn a_removed_screen_retires_its_read_even_if_the_route_returns() {
        for returns in [false, true] {
            let (mut archive, _) = run(2);
            archive.show(vec![0, 1]);
            let late = archive.read_next(&[]).expect("screen 0");
            archive
                .follow_map(&json!({"nodes": [], "edges": [], "gone": ["s0"]}), Some(0))
                .expect("removed");
            if returns {
                let back = json!({"nodes":[{"kind":"screen","id":"s0","label":"/0"}],"edges":[]});
                archive.follow_map(&back, Some(0)).expect("back");
            }
            assert!(!archive.awaiting_preview(0));
            assert!(read(&mut archive, &[]), "next screen can start immediately");
            assert!(archive.cards[1].has_model());
            assert!(!archive.take_in(gpui::block_on(late)));
            let card = &archive.cards[0];
            let reason = if returns {
                WAITING
            } else {
                super::super::REMOVED
            };
            assert_eq!(card.frame.as_ref().err().map(String::as_str), Some(reason));
            assert!(!card.has_model() && !card.waits);
        }
    }

    #[test]
    fn a_shared_file_still_reaches_its_other_screen_after_removal() {
        let (mut archive, _) = run(2);
        archive.unread.files.insert(1, vec!["0.json".into()]);
        Rc::make_mut(&mut archive.unread.index)["nodes"][1]["sourceModel"] = json!("0.json");
        archive.show(vec![0, 1]);
        let late = archive.read_next(&[]).expect("shared file");
        archive
            .follow_map(&json!({"nodes": [], "edges": [], "gone": ["s0"]}), Some(0))
            .expect("removed");
        assert!(archive.read_next(&[]).is_none(), "no duplicate read");
        assert!(archive.take_in(gpui::block_on(late)));
        assert!(!archive.cards[0].has_model());
        assert!(archive.cards[1].has_model());
        assert_eq!(
            archive.cards[0].frame.as_ref().err().map(String::as_str),
            Some(super::super::REMOVED)
        );
    }

    #[test]
    fn a_picture_of_the_server_stays_when_the_file_comes_later() {
        let (mut archive, _) = run(2);
        let mut live = Archive::read(BASIC).expect("model");
        live.cards[0].id = "s1".into();
        archive.replace_picture("s1", live).expect("picture");
        let shown = archive.cards[1].component.clone();
        archive.show(vec![1]);
        archive.cards[1].waits = false;
        assert!(read(&mut archive, &[1]));
        assert!(Rc::ptr_eq(&archive.cards[1].component, &shown));
        assert!(!archive.cards[1].waits);
        assert_eq!(archive.cards[1].route, "/1");
    }
}
