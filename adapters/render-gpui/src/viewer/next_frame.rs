//! Whether the map is painted once more. Nobody else asks: a map at rest that asked for no frame
//! stays as it is until somebody touches it, and one that always asks keeps the computer busy.

use std::cell::Cell;

pub(super) struct NextFrame {
    /// Whether the last frame left no picture of a screen in the making.
    pictures_ready: Cell<bool>,
}

impl Default for NextFrame {
    fn default() -> Self {
        Self {
            pictures_ready: Cell::new(true),
        }
    }
}

impl NextFrame {
    /// Whether this frame may lay a waiting screen out: whoever waits sees each screen before
    /// the next one is laid out.
    pub(super) fn may_lay_out(&self) -> bool {
        self.pictures_ready.get()
    }

    /// Whether another frame follows one that left `inexact` pictures in the making, and that
    /// `goes_on` with those or with what the next movement needs.
    pub(super) fn follows(&self, inexact: usize, goes_on: bool) -> bool {
        // This frame looked for no waiting screen when the pictures were not ready before it.
        // When they are now, the next one looks.
        let ready = inexact == 0;
        let was_ready = self.pictures_ready.replace(ready);
        let became_ready = ready && !was_ready;
        goes_on || became_ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_can_wait_does_not_begin_while_a_picture_is_in_the_making() {
        // Regression: a picture in the making was never remembered.
        let next = NextFrame::default();
        assert!(next.may_lay_out());
        assert!(next.follows(1, true));
        assert!(!next.may_lay_out());
        assert!(next.follows(0, false), "the frame for what waited");
        assert!(next.may_lay_out());
        assert!(!next.follows(0, false), "and then none");
    }

    /// A map at rest: the screens that wait, the frames that the pictures in view still need,
    /// and those for what a movement needs.
    struct Map {
        next: NextFrame,
        waiting: usize,
        unfinished: usize,
        unprepared: usize,
    }

    impl Map {
        /// Paints a frame as the viewer does. Whether another one is asked for.
        fn frame(&mut self) -> bool {
            let mut lays_out = false;
            if self.next.may_lay_out() && self.waiting > 0 {
                self.waiting -= 1;
                self.unfinished += 3;
                lays_out = true;
            }
            if self.unfinished > 0 {
                self.unfinished -= 1;
            } else {
                self.unprepared = self.unprepared.saturating_sub(1);
            }
            let goes_on = self.unfinished > 0 || self.unprepared > 0;
            self.next.follows(self.unfinished, goes_on) || lays_out
        }
    }

    #[test]
    fn frames_follow_until_every_screen_in_view_has_its_picture_and_then_none() {
        for waiting in 0..4 {
            for unfinished in 0..4 {
                for unprepared in 0..3 {
                    let mut map = Map {
                        next: NextFrame::default(),
                        waiting,
                        unfinished,
                        unprepared,
                    };
                    // As after a movement, which left pictures in the making.
                    map.next.pictures_ready.set(unfinished == 0);
                    let frames = (1..100).find(|_| !map.frame()).expect("the map rests");
                    let left = (map.waiting, map.unfinished, map.unprepared);
                    assert_eq!(left, (0, 0, 0), "after {frames} frames");
                    assert!(!map.frame(), "a map at rest asks for no frame");
                }
            }
        }
    }
}
