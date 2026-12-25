//! Reports of what the pictures do not show, made for the screens that somebody asks about.

use super::{Archive, card::Frame};
use crate::{RenderReport, UnfinishedReport};
use std::rc::{Rc, Weak};

#[derive(Default)]
pub(super) struct Reports {
    /// The picture whose report was asked for last.
    asked: Weak<Frame>,
    /// The report that is being made. The picture tells whether it is still the wanted one.
    begun: Option<(Rc<Frame>, UnfinishedReport)>,
    /// The last report that was there for a screen, with the id of the screen.
    last: Option<(String, Rc<RenderReport>)>,
}

impl Archive {
    /// Whether the picture of `card` is drawn and nobody has made its report yet.
    fn lacks_report(&self, card: usize) -> bool {
        self.cards.get(card).is_some_and(|card| {
            !card.waits
                && card
                    .frame
                    .as_ref()
                    .is_ok_and(|frame| frame.known_report().is_none())
        })
    }

    /// Goes on with the report of the first of `cards` that has none until it is `late`.
    /// Whether anything is left to do. The first call for a picture only notes it: a report opens
    /// the whole model again, and the frame that asks for it shows the new picture before that.
    pub fn go_on_with_reports(&mut self, cards: &[usize], late: impl FnMut() -> bool) -> bool {
        let Some(&next) = cards.iter().find(|&&card| self.lacks_report(card)) else {
            self.reports = Reports {
                last: cards.first().and_then(|&card| self.known_report(card)),
                ..Reports::default()
            };
            return false;
        };
        let card = &self.cards[next];
        let Ok(frame) = &card.frame else {
            return false;
        };
        if !std::ptr::eq(self.reports.asked.as_ptr(), Rc::as_ptr(frame)) {
            self.reports.asked = Rc::downgrade(frame);
            self.reports.begun = None;
            return true;
        }
        let begun = (self.reports.begun.take()).filter(|(of, _)| Rc::ptr_eq(of, frame));
        let mut begun = match begun {
            Some(begun) => begun,
            None => match card.projected(&frame.env) {
                Ok(model) => (frame.clone(), UnfinishedReport::new(frame.clone(), model)),
                // The picture was drawn from this model, so it can be read.
                Err(_) => return false,
            },
        };
        if begun.1.go_on(late).is_none() {
            self.reports.begun = Some(begun);
        }
        true
    }

    /// The report about an earlier picture of the screen `id`, for as long as the one about its
    /// new picture is being made.
    pub fn earlier_report(&self, id: &str) -> Option<Rc<RenderReport>> {
        let (_, report) = self.reports.last.as_ref().filter(|(of, _)| of == id)?;
        Some(report.clone())
    }

    fn known_report(&self, card: usize) -> Option<(String, Rc<RenderReport>)> {
        let card = self.cards.get(card)?;
        let report = card.frame.as_ref().ok()?.known_report()?;
        Some((card.id().to_owned(), report))
    }
}
