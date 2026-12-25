//! Whether the map stands still, and when there is time for work that nobody waits for. Laying
//! a large screen out takes about a second, so the screens that wait for it are drawn in short
//! parts when nobody moves the map.

use super::{Viewer, camera::Camera};
use gpui::{AsyncWindowContext, Context};
use std::time::Duration;
use web_time::Instant;

/// How long the map stands still before it counts as resting.
const PAUSE: Duration = Duration::from_millis(150);

/// How long one part of a layout takes. A movement, a click or news of a save waits no longer.
const PART: Duration = Duration::from_millis(25);

/// How long a part waits for a moment without other work.
const PATIENCE: Duration = Duration::from_millis(100);

/// Whether the time of one part is over.
pub(super) fn a_while() -> impl FnMut() -> bool {
    let start = Instant::now();
    move || start.elapsed() >= PART
}

/// Lets everything else that is to do go first.
pub(super) async fn idle(cx: &AsyncWindowContext) {
    let executor = cx.foreground_executor();
    executor.spawn_when_idle(Some(PATIENCE), async {}).await;
}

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
