//! The picture that shows while a card moves and its newest picture has gaps. A card that was
//! first painted when the window already cut it off, as after a change of its file while the map
//! is zoomed in, has none. It gets one while the map rests.

use super::{Card, Kept, Look, Next, Pace, Picture, holds};
use crate::pen::Place;
use crate::shared::PlacedCard;
use crate::turns::Progress;
use gpui::{App, Bounds, Pixels, Point, Window, point};

impl Picture {
    /// Whether it has no gaps in the `frame` of a card at `place`.
    fn fills(&self, place: Place, frame: Bounds<Pixels>) -> bool {
        !self.recording.cut || holds(self.covered(place), frame)
    }
}

impl Kept {
    /// Whether the card needs another picture against gaps. Lets go of one that it does not
    /// need any more.
    fn needs_whole(&mut self, look: &Look, frame: Bounds<Pixels>) -> bool {
        if (self.picture.as_ref()).is_none_or(|picture| picture.fills(look.place, frame)) {
            (self.whole, self.next_whole, self.sparing) = (None, None, false);
            return false;
        }
        let fills = |whole: &Picture| whole.fits(look) && whole.fills(look.place, frame);
        !self.sparing && !self.whole.as_ref().is_some_and(fills)
    }
}

impl Card {
    /// Goes on with a picture that has no gaps when the card moves, if it needs one. `frame` is
    /// where the map shows the card, also outside of the window. Call this for the cards in view
    /// after all of them were painted: it does nothing while one of them is not exact yet.
    /// `pace` tells whether it needs another frame.
    pub fn prepare_to_move(
        &self,
        frame: Bounds<Pixels>,
        pace: &mut Pace,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut kept = self.kept.borrow_mut();
        let Some(place) = kept.last else {
            return;
        };
        let look = self.look(place, window);
        if pace.inexact > 0 || !kept.needs_whole(&look, frame) {
            return;
        }
        pace.unprepared += 1;
        if !pace.take() {
            return;
        }
        let next = (kept.next_whole.take()).filter(|next| next.picture.fits(&look));
        let next = next.unwrap_or_else(|| self.begin_whole(&look, frame, window));
        match self.go_on(next, pace.until, window, cx) {
            Ok(picture) => {
                kept.whole = Some(picture);
                pace.unprepared -= 1;
            }
            Err(next) => kept.next_whole = Some(next),
        }
    }

    /// As large as the map shows the card, but no wider than half of the window: it is soft
    /// where it shows, and only until the map rests.
    fn begin_whole(&self, look: &Look, frame: Bounds<Pixels>, window: &Window) -> Box<Next> {
        let widest = f32::from(look.shown.size.width) / 2.0 / self.env.width;
        let place = Place {
            origin: Point::default(),
            zoom: look.place.zoom.min(widest),
        };
        let scale = place.zoom / look.place.zoom;
        let corner = frame.origin - look.place.origin;
        let shown = Bounds {
            origin: point(corner.x * scale, corner.y * scale),
            size: frame.size.map(|side| side * scale),
        };
        let look = Look {
            place,
            device: look.device,
            shown,
            scrolled: look.scrolled.clone(),
        };
        Box::new(Next {
            card: PlacedCard::new(self.screen(), (place.origin, place.zoom), window),
            progress: Progress::default(),
            picture: Picture::new(&look, self.area(place.origin, place.zoom)),
        })
    }
}
