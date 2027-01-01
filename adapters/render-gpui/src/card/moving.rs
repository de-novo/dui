//! A card on a map that moves and zooms. Painting a card from its boxes takes longer than a
//! frame has, so a card keeps what it drew and draws that again at its new place. Once the
//! map rests, the cards are painted from their boxes again, as much of them in each frame as it
//! has time for.

mod whole;

use super::Card;
use crate::pen::{Place, Recording};
use crate::raster::Failure;
use crate::shared::PlacedCard;
use crate::turns::{self, Progress};
use gpui::{App, Bounds, ContentMask, Pixels, Point, Window, px};
use std::{collections::BTreeMap, time::Duration};
use web_time::Instant;

/// The time one frame has for painting cards from their boxes. Half of a frame at 60 in a
/// second: the rest is for the kept pictures of the other cards and for the window.
const TIME: Duration = Duration::from_millis(8);

/// How far a kept picture may be enlarged or reduced before a moving card is painted anew.
const STRETCH: f32 = 2.0;

/// What one frame of a map has still time for. Make one for each frame.
pub struct Pace {
    time: Duration,
    /// When the time is up. It starts with the first card that asks, because many kept
    /// pictures can take longer than all of it, and then each frame would paint one step.
    until: Option<Instant>,
    inexact: usize,
    blank: usize,
    unprepared: usize,
}

impl Default for Pace {
    fn default() -> Self {
        Self::with_time(TIME)
    }
}

impl Pace {
    /// A frame that may take longer: one of a map that nobody can move smoothly yet.
    pub fn with_time(time: Duration) -> Self {
        Self {
            time,
            until: None,
            inexact: 0,
            blank: 0,
            unprepared: 0,
        }
    }

    /// A frame that may take `time`, but never less than any frame.
    pub fn with_least(time: Duration) -> Self {
        Self::with_time(time.max(TIME))
    }

    /// How many cards showed something else than they will when the map rests.
    pub fn inexact(&self) -> usize {
        self.inexact
    }

    /// How many of those showed only their canvas.
    pub fn blank(&self) -> usize {
        self.blank
    }

    /// Whether something is left to paint. Draw another frame then.
    pub fn needs_frame(&self) -> bool {
        self.inexact > 0 || self.unprepared > 0
    }

    /// Whether this frame has time to paint from boxes. The first card that asks always gets
    /// some, so that a map gets ready however slow its cards are.
    fn take(&mut self) -> bool {
        let first = self.until.is_none();
        let until = self.until();
        first || Instant::now() < until
    }

    fn until(&mut self) -> Instant {
        *self.until.get_or_insert_with(|| Instant::now() + self.time)
    }

    fn is_over(&mut self) -> bool {
        Instant::now() >= self.until()
    }
}

/// What a card drew from its boxes, and what the picture depends on besides its place.
struct Picture {
    recording: Recording,
    deferred_image: bool,
    device: f32,
    /// The part of the window that showed.
    shown: Bounds<Pixels>,
    /// How far its scrollports were scrolled.
    scrolled: BTreeMap<String, f64>,
    refused: Vec<Failure>,
}

/// A picture that is being painted from the boxes.
struct Next {
    card: PlacedCard,
    progress: Progress,
    picture: Picture,
}

/// The pictures of a card on a map.
#[derive(Default)]
pub(super) struct Kept {
    /// The last one that got ready.
    picture: Option<Picture>,
    /// The last one with nothing cut off, while `picture` is not such a one. It shows, soft,
    /// where `picture` has gaps.
    whole: Option<Picture>,
    /// What the screen showed before a change, until the first `picture` of this card is ready.
    before: Option<Picture>,
    next: Option<Box<Next>>,
    /// The next `whole`, for a card without one.
    next_whole: Option<Box<Next>>,
    /// Whether the memory is needed elsewhere, so that no other `whole` is made.
    sparing: bool,
    /// Where the card was in the frame before.
    last: Option<Place>,
}

/// Where a card shows in a frame, and what else its picture depends on.
struct Look {
    place: Place,
    device: f32,
    shown: Bounds<Pixels>,
    scrolled: BTreeMap<String, f64>,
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

impl Picture {
    fn new(look: &Look, area: Bounds<Pixels>) -> Self {
        Self {
            deferred_image: false,
            recording: Recording::new(look.place, area),
            device: look.device,
            shown: look.shown,
            scrolled: look.scrolled.clone(),
            refused: Vec::new(),
        }
    }

    /// Whether this is the picture but for its place.
    fn fits(&self, look: &Look) -> bool {
        self.device == look.device && self.scrolled == look.scrolled
    }

    /// `moves`: the card was elsewhere in the frame before.
    fn way(&self, look: &Look, moves: bool) -> Way {
        if !self.fits(look) {
            return Way::Anew;
        }
        let own = self.recording.place;
        if look.place == own && (!self.recording.cut || look.shown == self.shown) {
            return Way::Same;
        }
        let stretch = look.place.zoom / own.zoom;
        if moves && (1.0 / STRETCH..=STRETCH).contains(&stretch) {
            Way::Moved
        } else {
            Way::Anew
        }
    }

    /// The part of the card, at another place, that the end of the window did not cut off.
    fn covered(&self, place: Place) -> Bounds<Pixels> {
        self.recording.moved(self.shown, place)
    }
}

/// Whether all of `inner` is in `outer`, but for what rounding makes. The edges are compared:
/// the size of an intersection is calculated anew and is rarely the same number.
fn holds(outer: Bounds<Pixels>, inner: Bounds<Pixels>) -> bool {
    let outer = outer.dilate(px(0.01));
    inner.is_empty()
        || inner.left() >= outer.left()
            && inner.top() >= outer.top()
            && inner.right() <= outer.right()
            && inner.bottom() <= outer.bottom()
}

impl Kept {
    /// Takes a new picture in. The one before stays when it is whole and the new one is not.
    fn replace(&mut self, picture: Picture) {
        let cut = picture.recording.cut;
        self.before = None;
        let before = self.picture.replace(picture);
        if cut {
            self.whole = before
                .filter(|before| !before.recording.cut)
                .or(self.whole.take());
        } else {
            (self.whole, self.sparing) = (None, false);
        }
    }

    /// The picture to show, which may be one from before a change.
    fn last_picture(&self) -> Option<&Picture> {
        self.picture.as_ref().or(self.before.as_ref())
    }

    /// Shows what `older` showed last until there is a picture.
    fn stand_in(&mut self, older: Self) {
        if self.picture.is_none() {
            self.before = older.picture.or(older.before);
        }
    }

    /// Draws the last picture at the place of the card. Where it has gaps, the last whole one
    /// shows.
    fn paint(&self, card: Bounds<Pixels>, look: &Look, window: &mut Window) -> bool {
        let Some(picture) = self.last_picture() else {
            return false;
        };
        let covered = picture.covered(look.place);
        match &self.whole {
            Some(whole) if !holds(covered, card.intersect(&look.shown)) => {
                whole.recording.paint(look.place, window);
                let mask = ContentMask { bounds: covered };
                window.with_content_mask(Some(mask), |window| {
                    picture.recording.paint(look.place, window)
                });
            }
            _ => picture.recording.paint(look.place, window),
        }
        true
    }

    /// The picture in the making, if it still helps: one for this place, or for one that a
    /// moving card has just left.
    fn take_next(&mut self, look: &Look, moves: bool) -> Option<Box<Next>> {
        self.next.take().filter(|next| {
            let picture = &next.picture;
            picture.fits(look) && (moves || picture.way(look, moves) == Way::Same)
        })
    }
}

impl Card {
    /// Paints the screen on a map, as [`Card::paint`] does when the map rests. While the
    /// place changes from frame to frame, and until a new picture is ready, what the card drew
    /// before stands in, and `pace` counts it as inexact. A card that drew nothing yet shows
    /// what [`Card::replaces`] gave it, or only its canvas.
    pub fn paint_on_map(
        &self,
        origin: Point<Pixels>,
        zoom: f32,
        pace: &mut Pace,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Failure> {
        let look = self.look(Place { origin, zoom }, window);
        let mut kept = self.kept.borrow_mut();
        let moves = kept.last.replace(look.place) != Some(look.place);
        let way = |picture: &Option<Picture>| {
            let picture = picture.as_ref();
            picture.map_or(Way::Anew, |picture| {
                if !moves && picture.deferred_image {
                    Way::Anew
                } else {
                    picture.way(&look, moves)
                }
            })
        };
        let next = kept.take_next(&look, moves);
        if way(&kept.picture) == Way::Anew {
            if pace.take() {
                match self.further(next, &look, pace, window, cx) {
                    Ok(picture) => kept.replace(picture),
                    Err(next) => kept.next = Some(next),
                }
            } else {
                kept.next = next;
            }
        }
        pace.inexact += usize::from(way(&kept.picture) != Way::Same);
        if !kept.paint(self.area(origin, zoom), &look, window) {
            pace.blank += 1;
            self.paint_canvas(origin, zoom, window);
        }
        let picture = kept.picture.as_ref();
        let refused = picture.map_or_else(Vec::new, |picture| picture.refused.clone());
        self.note_covers(&refused);
        refused
    }

    /// Takes over what `older`, the same screen before a change, drew last. It shows until this
    /// card is painted, which can take several frames. A screen of another size shows nothing
    /// of it.
    pub fn replaces(&self, older: &Self) {
        let size = |card: &Self| (card.env.width.to_bits(), card.env.height.to_bits());
        if size(self) == size(older) {
            self.kept.borrow_mut().stand_in(older.kept.take());
        }
    }

    fn look(&self, place: Place, window: &Window) -> Look {
        Look {
            place,
            device: window.scale_factor(),
            shown: window.content_mask().bounds,
            scrolled: self.context.scroll_x.borrow().clone(),
        }
    }

    /// Gets a picture further: a large card takes a frame to place, another to order, and
    /// several to paint.
    fn further(
        &self,
        next: Option<Box<Next>>,
        look: &Look,
        pace: &mut Pace,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Picture, Box<Next>> {
        let placed = next.is_none();
        let mut next = next.unwrap_or_else(|| self.begin(look, window));
        if placed && pace.is_over() || next.card.order(self.screen()) && pace.is_over() {
            return Err(next);
        }
        self.go_on(next, pace.until(), window, cx)
    }

    fn begin(&self, look: &Look, window: &Window) -> Box<Next> {
        let Place { origin, zoom } = look.place;
        Box::new(Next {
            card: PlacedCard::new(self.screen(), (origin, zoom), window),
            progress: Progress::default(),
            picture: Picture::new(look, self.area(origin, zoom)),
        })
    }

    /// Paints more of a picture, out of sight; the whole of it when it got ready.
    fn go_on(
        &self,
        mut next: Box<Next>,
        until: Instant,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Picture, Box<Next>> {
        let Next {
            card,
            progress,
            picture,
        } = &mut *next;
        let Place { origin, zoom } = picture.recording.place;
        let recording = &mut picture.recording;
        let (ready, refused) = crate::raster::collect(|| {
            recording.go_on(picture.shown, window, |window| {
                turns::run(progress, until, || {
                    turns::step(|| self.paint_canvas(origin, zoom, window));
                    card.paint(self.screen(), window, cx);
                })
            })
        });
        picture.deferred_image |= crate::shared::downsample::take_deferred();
        for failure in refused {
            if !picture.refused.contains(&failure) {
                picture.refused.push(failure);
            }
        }
        if ready {
            picture.recording.finish();
            Ok(next.picture)
        } else {
            Err(next)
        }
    }

    /// The bytes that what the card drew last takes, about.
    pub fn kept_bytes(&self) -> usize {
        let kept = self.kept.borrow();
        let next = kept.next.iter().chain(&kept.next_whole);
        (kept.picture.iter())
            .chain(&kept.whole)
            .chain(&kept.before)
            .chain(next.map(|next| &next.picture))
            .map(|picture| picture.recording.bytes())
            .sum()
    }

    /// Lets go of the older one of two pictures and gives whether there was one. The card shows
    /// the same, but may have gaps when it moves. It gets no other one until it is whole in view.
    pub fn let_go_of_older(&self) -> bool {
        let mut kept = self.kept.borrow_mut();
        (kept.next_whole, kept.sparing) = (None, true);
        kept.whole.take().is_some()
    }

    /// Lets go of all that the card drew; it is painted from its boxes when it shows again.
    pub fn let_go(&self) {
        self.kept.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    fn look(x: f32, zoom: f32) -> Look {
        Look {
            place: Place {
                origin: point(px(x), px(0.0)),
                zoom,
            },
            device: 2.0,
            shown: Bounds::new(Point::default(), size(px(9.0), px(9.0))),
            scrolled: BTreeMap::new(),
        }
    }

    fn picture(cut: bool) -> Picture {
        let mut picture = Picture::new(&look(0.0, 1.0), look(0.0, 1.0).shown);
        picture.recording.cut = cut;
        picture
    }

    #[test]
    fn a_card_is_painted_anew_once_it_rests() {
        let picture = picture(false);
        assert_eq!(picture.way(&look(0.0, 1.0), true), Way::Same);
        assert_eq!(picture.way(&look(5.0, 1.0), true), Way::Moved);
        assert_eq!(picture.way(&look(5.0, 1.0), false), Way::Anew);
        assert_eq!(picture.way(&look(6.0, 1.9), true), Way::Moved);
        assert_eq!(picture.way(&look(6.0, 2.1), true), Way::Anew);
        assert_eq!(picture.way(&look(6.0, 0.4), true), Way::Anew);
    }

    #[test]
    fn what_the_window_cut_off_is_painted_when_it_comes_into_view() {
        let picture = picture(true);
        let mut more = look(0.0, 1.0);
        assert_eq!(picture.way(&more, false), Way::Same);
        more.shown = more.shown.dilate(px(3.0));
        assert_eq!(picture.way(&more, false), Way::Anew);
    }

    #[test]
    fn a_whole_picture_stays_until_there_is_another_one() {
        let zoom = |kept: &Option<Picture>| kept.as_ref().map(|kept| kept.recording.place.zoom);
        let at = |zoom: f32, cut: bool| {
            let mut picture = picture(cut);
            picture.recording.place.zoom = zoom;
            picture
        };
        let mut kept = Kept::default();
        let mut then = |zoomed, cut| {
            kept.replace(at(zoomed, cut));
            (zoom(&kept.picture), zoom(&kept.whole))
        };
        assert_eq!(then(3.0, true), (Some(3.0), None));
        assert_eq!(then(1.0, false), (Some(1.0), None));
        assert_eq!(then(4.0, true), (Some(4.0), Some(1.0)));
        assert_eq!(then(5.0, true), (Some(5.0), Some(1.0)));
        assert_eq!(then(0.5, false), (Some(0.5), None));
    }

    #[test]
    fn the_picture_before_a_change_shows_until_the_new_one_is_ready() {
        let zoom = |kept: &Kept| (kept.last_picture()).map(|shown| shown.recording.place.zoom);
        let at = |zoom: f32| {
            let mut picture = picture(false);
            picture.recording.place.zoom = zoom;
            picture
        };
        let mut old = Kept::default();
        old.replace(at(1.0));
        let mut second = Kept::default();
        second.stand_in(old);
        assert_eq!(zoom(&second), Some(1.0));
        assert!(second.picture.is_none(), "it still has to be painted");
        // Another change before the second one was painted.
        let mut third = Kept::default();
        third.stand_in(second);
        assert_eq!(zoom(&third), Some(1.0));
        third.replace(at(2.0));
        assert_eq!(zoom(&third), Some(2.0));
        assert!(third.before.is_none(), "its memory is free again");
        third.stand_in(Kept::default());
        assert_eq!(zoom(&third), Some(2.0));
    }

    #[test]
    fn a_picture_of_a_whole_card_has_no_gaps_wherever_the_card_is() {
        for step in 0..2000 {
            let at = step as f32 * 1.37;
            let card = Bounds::new(point(px(at), px(at / 3.0)), size(px(134.7), px(291.3)));
            assert!(holds(card, card), "{card:?}");
            let mut less = card;
            less.size.width -= px(0.1);
            assert!(!holds(less, card), "{card:?}");
        }
    }

    #[test]
    fn a_picture_covers_what_the_window_showed_of_it() {
        let picture = picture(true); // of the first nine pixels
        let shown = look(0.0, 1.0).shown;
        assert!(holds(picture.covered(look(0.0, 2.0).place), shown));
        assert!(!holds(picture.covered(look(0.0, 0.5).place), shown));
        assert!(!holds(picture.covered(look(-1.0, 1.0).place), shown));
        assert!(!holds(picture.covered(look(1.0, 1.0).place), shown));
    }

    #[test]
    fn another_scroll_or_screen_needs_another_picture() {
        let mut scrolled = look(0.0, 1.0);
        scrolled.scrolled.insert("list".into(), 4.0);
        assert_eq!(picture(false).way(&scrolled, false), Way::Anew);
        let mut sharper = look(0.0, 1.0);
        sharper.device = 3.0;
        assert_eq!(picture(false).way(&sharper, false), Way::Anew);
    }

    #[test]
    fn a_frame_without_time_still_gets_one_card_further() {
        let mut pace = Pace::with_time(Duration::ZERO);
        assert!(pace.take() && !pace.take());
    }

    #[test]
    fn the_time_starts_with_the_first_card_that_asks() {
        let hour = Duration::from_secs(3600);
        let mut pace = Pace::with_time(hour);
        // What the frame did before does not count.
        assert_eq!(pace.until, None);
        let asked = Instant::now();
        assert!(pace.take());
        let until = pace.until();
        assert!(until >= asked + hour);
        // The other cards share what the first one left.
        assert!(pace.take() && pace.until() == until);
    }
}
