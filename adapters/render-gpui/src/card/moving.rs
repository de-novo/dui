//! A card on a map that moves and zooms. Painting a card from its boxes takes longer than a
//! frame has, so a card keeps what it drew and draws that again at its new place. Once the
//! map rests, the cards are painted from their boxes again, a few in each frame.

use super::Card;
use crate::pen::{self, Place, Recording};
use crate::raster::Failure;
use gpui::{App, Bounds, Pixels, Point, Window};
use std::collections::BTreeMap;

/// The boxes that the cards painted from their boxes in one frame may have together. One
/// card is always painted, so that a map gets ready whatever its cards hold.
const BOXES: usize = 1500;

/// How far a kept picture may be enlarged or reduced before a moving card is painted anew.
const STRETCH: f32 = 2.0;

/// What one frame of a map has still time for. Make one for each frame.
pub struct Pace {
    boxes: usize,
    painted: usize,
    inexact: usize,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            boxes: BOXES,
            painted: 0,
            inexact: 0,
        }
    }
}

impl Pace {
    /// How many cards showed something else than they will when the map rests. Draw another
    /// frame while there are any.
    pub fn inexact(&self) -> usize {
        self.inexact
    }

    /// Whether this frame has time to paint a card with so many boxes.
    fn take(&mut self, boxes: usize) -> bool {
        let fits = self.painted == 0 || boxes <= self.boxes;
        if fits {
            self.painted += 1;
            self.boxes = self.boxes.saturating_sub(boxes);
        }
        fits
    }
}

/// What a card drew, and what the picture depends on besides its place.
pub(super) struct Kept {
    recording: Recording,
    /// Where the card was in the frame before.
    last: Place,
    device: f32,
    /// The part of the window that showed.
    shown: Bounds<Pixels>,
    /// How far its scrollports were scrolled.
    scrolled: BTreeMap<String, f64>,
    refused: Vec<Failure>,
}

/// How a card is drawn in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// The kept calls are the picture.
    Same,
    /// The kept calls stand in for the picture.
    Moved,
    /// From its boxes.
    Anew,
}

impl Kept {
    fn way(&self, place: Place, shown: Bounds<Pixels>) -> Way {
        let own = self.recording.place;
        if place == own && (!self.recording.cut || shown == self.shown) {
            return Way::Same;
        }
        let stretch = place.zoom / own.zoom;
        if place == self.last || !(1.0 / STRETCH..=STRETCH).contains(&stretch) {
            Way::Anew
        } else {
            Way::Moved
        }
    }
}

impl Card {
    /// Paints the screen on a map, as [`Card::paint`] does when the map rests. While the
    /// place changes from frame to frame, what the card drew before stands in, and `pace`
    /// counts it as inexact. A card that drew nothing yet shows only its canvas until a
    /// frame has time for it.
    pub fn paint_on_map(
        &self,
        origin: Point<Pixels>,
        zoom: f32,
        pace: &mut Pace,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Failure> {
        let place = Place { origin, zoom };
        let shown = window.content_mask().bounds;
        let mut kept = self.kept.borrow_mut();
        let known = kept.as_mut().filter(|kept| {
            kept.device == window.scale_factor() && kept.scrolled == *self.context.scroll_x.borrow()
        });
        let way = known
            .as_ref()
            .map_or(Way::Anew, |kept| kept.way(place, shown));
        if way == Way::Anew && pace.take(self.context.nodes.len()) {
            let (refused, recording) = pen::record(place, self.area(origin, zoom), || {
                self.paint(origin, zoom, window, cx)
            });
            *kept = Some(Kept {
                recording,
                last: place,
                device: window.scale_factor(),
                shown,
                scrolled: self.context.scroll_x.borrow().clone(),
                refused: refused.clone(),
            });
            return refused;
        }
        pace.inexact += usize::from(way != Way::Same);
        let Some(known) = known else {
            self.paint_canvas(origin, zoom, window);
            return Vec::new();
        };
        known.last = place;
        known.recording.paint(place, window);
        known.refused.clone()
    }

    /// The bytes that what the card drew last takes, about.
    pub fn kept_bytes(&self) -> usize {
        let kept = self.kept.borrow();
        kept.as_ref().map_or(0, |kept| kept.recording.bytes())
    }

    /// TEMPORARY
    pub fn kept_counts(&self) -> String {
        self.kept
            .borrow()
            .as_ref()
            .map_or_else(String::new, |kept| kept.recording.counts())
    }

    /// Lets go of what the card drew last; it is painted from its boxes when it shows again.
    pub fn let_go(&self) {
        self.kept.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn place(x: f32, zoom: f32) -> Place {
        Place {
            origin: point(px(x), px(0.0)),
            zoom,
        }
    }

    fn kept(cut: bool) -> Kept {
        let area = Bounds::new(Point::default(), size(px(9.0), px(9.0)));
        let ((), mut recording) = pen::record(place(0.0, 1.0), area, || ());
        recording.cut = cut;
        Kept {
            recording,
            last: place(0.0, 1.0),
            device: 2.0,
            shown: area,
            scrolled: BTreeMap::new(),
            refused: Vec::new(),
        }
    }

    #[test]
    fn a_card_is_painted_anew_once_it_rests() {
        let mut kept = kept(false);
        let shown = kept.shown;
        assert_eq!(kept.way(place(0.0, 1.0), shown), Way::Same);
        assert_eq!(kept.way(place(5.0, 1.0), shown), Way::Moved);
        kept.last = place(5.0, 1.0);
        assert_eq!(kept.way(place(5.0, 1.0), shown), Way::Anew);
        assert_eq!(kept.way(place(6.0, 1.9), shown), Way::Moved);
        assert_eq!(kept.way(place(6.0, 2.1), shown), Way::Anew);
        assert_eq!(kept.way(place(6.0, 0.4), shown), Way::Anew);
    }

    #[test]
    fn what_the_window_cut_off_is_painted_when_it_comes_into_view() {
        let kept = kept(true);
        let more = kept.shown.dilate(px(3.0));
        assert_eq!(kept.way(place(0.0, 1.0), kept.shown), Way::Same);
        assert_eq!(kept.way(place(0.0, 1.0), more), Way::Anew);
    }

    #[test]
    fn a_frame_paints_one_card_and_as_many_more_as_it_has_time_for() {
        let mut pace = Pace::default();
        assert!(pace.take(BOXES * 3));
        assert!(!pace.take(1));
        let mut pace = Pace::default();
        assert!(pace.take(BOXES / 2) && pace.take(BOXES / 2));
        assert!(!pace.take(1));
    }
}
