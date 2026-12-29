//! Keeps what is drawn for each window size apart, for as long as a window asks for it.

use super::Frame;
use std::time::{Duration, Instant};

/// A phone, a tablet and a desktop side by side. Each keeps a page of 0.5 GB open.
const MOST: usize = 3;
/// A window that is open asks again before this, also while it draws.
const IN_USE: Duration = Duration::from_secs(20);
/// Coming back to a size within this time finds its pictures.
const KEPT: Duration = Duration::from_secs(60);
/// The last one stays longer: a window out of sight can ask only once a minute, and to draw all
/// screens again takes time.
const LAST_KEPT: Duration = Duration::from_secs(300);

pub(super) struct Views<T> {
    known: Vec<View<T>>,
}

struct View<T> {
    frame: Frame,
    asked: Instant,
    drawn: T,
}

impl<T> Default for Views<T> {
    fn default() -> Self {
        Self { known: Vec::new() }
    }
}

impl<T> Views<T> {
    pub(super) fn len(&self) -> usize {
        self.known.len()
    }

    pub(super) fn sizes(&mut self) -> impl Iterator<Item = (&Frame, &mut T)> {
        self.known
            .iter_mut()
            .map(|view| (&view.frame, &mut view.drawn))
    }

    /// What is drawn for `frame`, which somebody asks for `now`. The sizes that nobody asked
    /// for since long end with that.
    pub(super) fn ask(&mut self, frame: &Frame, now: Instant) -> Option<&mut T> {
        self.known
            .retain(|view| view.frame == *frame || now.duration_since(view.asked) < KEPT);
        let view = self.known.iter_mut().find(|view| view.frame == *frame)?;
        view.asked = now;
        Some(&mut view.drawn)
    }

    /// Ends all of them once no window has asked for any for long. False when none is left.
    pub(super) fn end_unasked(&mut self, now: Instant) -> bool {
        let is_open = |view: &View<T>| now.duration_since(view.asked) < LAST_KEPT;
        if !self.known.iter().any(is_open) {
            self.known.clear();
        }
        !self.known.is_empty()
    }

    /// The first answer that a view has. Its window is still there.
    pub(super) fn find<A>(&mut self, now: Instant, answer: impl Fn(&T) -> Option<A>) -> Option<A> {
        self.known.iter_mut().find_map(|view| {
            let found = answer(&view.drawn)?;
            view.asked = now;
            Some(found)
        })
    }

    /// Makes room for one more size. False when as many as can be drawn are all in use.
    pub(super) fn make_room(&mut self, now: Instant) -> bool {
        if self.known.len() < MOST {
            return true;
        }
        let views = self.known.iter().enumerate();
        let oldest = views.min_by_key(|(_, view)| view.asked);
        let left = oldest.filter(|(_, view)| now.duration_since(view.asked) >= IN_USE);
        let Some(index) = left.map(|(index, _)| index) else {
            return false;
        };
        self.known.remove(index);
        true
    }

    pub(super) fn add(&mut self, frame: Frame, now: Instant, drawn: T) {
        self.known.push(View {
            frame,
            asked: now,
            drawn,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: f64) -> Frame {
        Frame {
            run: "run".to_owned(),
            width,
            height: 844.0,
        }
    }

    #[test]
    fn a_second_size_leaves_the_pictures_of_the_first() {
        let start = Instant::now();
        let mut views = Views::default();
        for (width, drawn) in [(390.0, "phone"), (1440.0, "desktop")] {
            assert_eq!(views.ask(&frame(width), start), None);
            assert!(views.make_room(start));
            views.add(frame(width), start, drawn);
        }
        // Both windows ask in turn, as two open viewers do.
        for second in (0..200).step_by(8) {
            let now = start + Duration::from_secs(second);
            assert_eq!(views.ask(&frame(390.0), now), Some(&mut "phone"));
            assert_eq!(views.ask(&frame(1440.0), now), Some(&mut "desktop"));
        }
    }

    #[test]
    fn a_size_ends_when_no_window_asks_for_it_any_more() {
        let start = Instant::now();
        let mut views = Views::default();
        views.add(frame(390.0), start, "phone");
        // The only one stays while its window sleeps.
        let late = start + KEPT * 2;
        assert_eq!(views.ask(&frame(390.0), late), Some(&mut "phone"));
        views.add(frame(1440.0), late, "desktop");
        assert!(views.ask(&frame(1440.0), late + KEPT / 2).is_some());
        assert_eq!(views.len(), 2);
        assert!(views.ask(&frame(1440.0), late + KEPT).is_some());
        assert_eq!(views.len(), 1);
    }

    #[test]
    fn all_sizes_end_some_time_after_the_last_window_closed() {
        let start = Instant::now();
        let mut views = Views::default();
        assert!(!views.end_unasked(start));
        views.add(frame(390.0), start, "phone");
        views.add(frame(1440.0), start + KEPT, "desktop");
        // One open window is enough for all.
        assert!(views.end_unasked(start + LAST_KEPT));
        assert_eq!(views.len(), 2);
        assert!(!views.end_unasked(start + KEPT + LAST_KEPT));
        assert_eq!(views.len(), 0);
    }

    #[test]
    fn a_new_size_takes_the_place_of_one_out_of_use_and_of_no_other() {
        let start = Instant::now();
        let mut views = Views::default();
        for index in 0..MOST {
            assert!(views.make_room(start));
            views.add(frame(index as f64), start, index);
        }
        assert!(!views.make_room(start + IN_USE / 2));
        let later = start + IN_USE;
        // Reading a picture is a sign of life as well.
        assert_eq!(
            views.find(later, |index| (*index == 0).then_some(())),
            Some(())
        );
        assert!(views.make_room(later));
        assert_eq!(views.len(), MOST - 1);
        assert!(views.ask(&frame(0.0), later).is_some());
    }
}
