//! Whether the map stands still. Laying a large screen out holds a frame for seconds, so the
//! screens that wait for it are drawn when nobody moves the map.

use super::{Viewer, camera::Camera};
use gpui::Context;
use std::time::Duration;

/// How long the map stands still before it counts as resting.
const PAUSE: Duration = Duration::from_millis(150);

#[derive(Default)]
pub(super) struct Rest {
    seen: Option<Camera>,
    /// Counts the frames in which the map had moved.
    moves: u64,
    moving: bool,
}

impl Rest {
    /// Whether the map rested in the last frame.
    pub(super) fn rests(&self) -> bool {
        !self.moving
    }

    /// Takes the place of the map in a new frame; whether a movement began with it.
    fn look(&mut self, camera: Camera) -> bool {
        let before = self.seen.replace(camera);
        if before.is_none_or(|before| before == camera) {
            return false;
        }
        self.moves += 1;
        !std::mem::replace(&mut self.moving, true)
    }

    /// Ends the movement, unless the map moved since the count was `moves`.
    fn end(&mut self, moves: u64) -> bool {
        self.moving = self.moves != moves;
        !self.moving
    }
}

impl Viewer {
    /// Whether the map rests in this frame. After a movement another frame follows when it does.
    pub(super) fn map_rests(&mut self, cx: &mut Context<Self>) -> bool {
        if self.rest.look(self.camera) {
            cx.spawn(async move |view, cx| {
                while let Ok(moves) = view.update(cx, |view, _| view.rest.moves) {
                    cx.background_executor().timer(PAUSE).await;
                    let ended = view.update(cx, |view, cx| {
                        let ended = view.drag.is_none() && view.rest.end(moves);
                        if ended {
                            cx.notify();
                        }
                        ended
                    });
                    if ended.unwrap_or(true) {
                        break;
                    }
                }
            })
            .detach();
        }
        self.rest.rests()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_rests_when_it_stood_still_for_a_while() {
        let at = |zoom: f32| Camera {
            zoom,
            ..Camera::default()
        };
        let mut rest = Rest::default();
        assert!(!rest.look(at(1.)), "the first frame is no movement");
        assert!(!rest.moving);
        assert!(rest.look(at(2.)));
        assert!(!rest.look(at(3.)), "one movement, however many frames");
        let moves = rest.moves;
        assert!(!rest.look(at(4.)));
        assert!(!rest.end(moves), "it went on meanwhile");
        assert!(rest.moving);
        assert!(!rest.look(at(4.)));
        assert!(rest.end(rest.moves));
        assert!(rest.look(at(5.)), "the next movement");
    }
}
