//! The picture that shows while a card moves and its newest picture has gaps. A card that was
//! first painted when the window already cut it off, as after a change of its file while the map
//! is zoomed in, has none. It gets one while the map rests.

use super::{Card, Kept, Look, Next, Pace, Picture};
use crate::pen::Place;
use crate::shared::PlacedCard;
use crate::turns::Progress;
use gpui::{App, Point, Window, px};

impl Kept {
    /// Whether the card has gaps when it moves, and may have another picture against that.
    fn needs_whole(&self, look: &Look) -> bool {
        let cut = (self.picture.as_ref()).is_some_and(|picture| picture.recording.cut);
        let has = (self.whole.as_ref()).is_some_and(|whole| whole.fits(look));
        cut && !has && !self.sparing
    }
}

impl Card {
    /// Goes on with a picture that has no gaps when the card moves, if it needs one. Call this
    /// for the cards in view after all of them were painted: it does nothing while one of them is
    /// not exact yet. `pace` tells whether it needs another frame.
    pub fn prepare_to_move(&self, pace: &mut Pace, window: &mut Window, cx: &mut App) {
        let mut kept = self.kept.borrow_mut();
        let look = self.look(kept.last.unwrap_or(Place::HOME), window);
        if !kept.needs_whole(&look) {
            kept.next_whole = None;
            return;
        }
        pace.unprepared += 1;
        if pace.inexact > 0 || !pace.take() {
            return;
        }
        let next = (kept.next_whole.take()).filter(|next| next.picture.fits(&look));
        let next = next.unwrap_or_else(|| self.begin_whole(&look, window));
        match self.go_on(next, pace.until, window, cx) {
            Ok(picture) => {
                kept.whole = Some(picture);
                pace.unprepared -= 1;
            }
            Err(next) => kept.next_whole = Some(next),
        }
    }

    /// As large as the map shows the card, but no wider than the window.
    fn begin_whole(&self, look: &Look, window: &Window) -> Box<Next> {
        let widest = f32::from(look.shown.size.width) / self.env.width;
        let place = Place {
            origin: Point::default(),
            zoom: look.place.zoom.min(widest),
        };
        let area = self.area(place.origin, place.zoom);
        let look = Look {
            place,
            device: look.device,
            shown: area.dilate(px(1.0)),
            scrolled: look.scrolled.clone(),
        };
        Box::new(Next {
            card: PlacedCard::new(self.screen(), (place.origin, place.zoom), window),
            progress: Progress::default(),
            picture: Picture::new(&look, area),
        })
    }
}
