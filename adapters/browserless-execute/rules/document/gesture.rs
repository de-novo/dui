//! Bounded input policy for live DOM objects held in the worker. No plan
//! changes the measured hit target into a trusted browser observation.
use super::{
    GESTURE_CANCEL, GESTURE_DRAG, GESTURE_EVENTS, GESTURE_HOVER, GESTURE_LEAVE, GESTURE_PRESS,
    GESTURE_RELEASE, GESTURE_RESIZE, GESTURE_SCROLL, GESTURE_TOUCH, REPLAY_DISABLED,
    REPLAY_GESTURE, REPLAY_MISSED, REPLAY_UNSUPPORTED, TARGET_CLIPPED, TARGET_DISABLED,
    TARGET_ELIGIBLE, TARGET_OCCLUDED, TARGET_OUTSIDE, TARGET_POINTER_EVENTS,
};
use std::cell::RefCell;

fn hit(access: u32) -> u32 {
    match access {
        TARGET_ELIGIBLE => REPLAY_GESTURE,
        TARGET_DISABLED => REPLAY_DISABLED,
        TARGET_CLIPPED | TARGET_OCCLUDED | TARGET_OUTSIDE | TARGET_POINTER_EVENTS => REPLAY_MISSED,
        _ => REPLAY_UNSUPPORTED,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_gesture_check(
    kind: u32,
    source: u32,
    destination: u32,
    down: bool,
    hovered: bool,
    draggable: bool,
    root: bool,
) -> u32 {
    if kind == GESTURE_RESIZE {
        return if root && !down {
            REPLAY_GESTURE
        } else {
            REPLAY_UNSUPPORTED
        };
    }
    if hit(source) != REPLAY_GESTURE {
        return hit(source);
    }
    match kind {
        GESTURE_HOVER | GESTURE_PRESS | GESTURE_TOUCH | GESTURE_SCROLL if !down => REPLAY_GESTURE,
        GESTURE_LEAVE if hovered && !down => REPLAY_GESTURE,
        GESTURE_RELEASE | GESTURE_CANCEL if down => REPLAY_GESTURE,
        GESTURE_DRAG if !down && draggable => hit(destination),
        _ => REPLAY_UNSUPPORTED,
    }
}

/// Integer interpolation at most eight times, including the destination.
#[unsafe(no_mangle)]
pub extern "C" fn dui_gesture_coordinate(from: i32, to: i32, index: u32, moves: u32) -> i32 {
    if !(1..=8).contains(&moves) || index > moves || from < 0 || to < 0 {
        return -1;
    }
    ((i64::from(from) * i64::from(moves - index) + i64::from(to) * i64::from(index))
        / i64::from(moves)) as i32
}

#[derive(Default)]
struct Dispatch {
    kind: u32,
    capture: bool,
    same: bool,
    prevented: bool,
    accept: bool,
    moves: usize,
}
impl Dispatch {
    fn event(&self, mut i: usize) -> Option<&'static str> {
        let plan: &[&str] = match self.kind {
            GESTURE_HOVER if self.same => &["pointermove", "mousemove"],
            GESTURE_HOVER => &[
                "pointerover",
                "pointerenter",
                "mouseover",
                "mouseenter",
                "pointermove",
                "mousemove",
            ],
            GESTURE_LEAVE => &["pointerout", "pointerleave", "mouseout", "mouseleave"],
            GESTURE_PRESS if self.prevented => &["pointerdown"],
            GESTURE_PRESS => &["pointerdown", "mousedown"],
            GESTURE_CANCEL | GESTURE_RELEASE => {
                let cancel = self.kind == GESTURE_CANCEL;
                let seq = [
                    self.capture.then_some("gotpointercapture"),
                    Some(if cancel { "pointercancel" } else { "pointerup" }),
                    self.capture.then_some("lostpointercapture"),
                    (!cancel && !self.prevented).then_some("mouseup"),
                    (!cancel && self.same).then_some("click"),
                ];
                return seq.into_iter().flatten().nth(i);
            }
            GESTURE_DRAG if self.prevented => &["dragstart"],
            GESTURE_DRAG if (1..=8).contains(&self.moves) => {
                if i == 0 {
                    return Some("dragstart");
                }
                if i <= self.moves {
                    return Some("drag");
                }
                i -= self.moves + 1;
                if self.accept {
                    &["dragenter", "dragover", "drop", "dragend"]
                } else {
                    &["dragenter", "dragover", "dragend"]
                }
            }
            GESTURE_TOUCH => &[
                "pointerdown",
                "touchstart",
                "gotpointercapture",
                "pointerup",
                "lostpointercapture",
                "touchend",
            ],
            GESTURE_SCROLL => &["wheel"],
            GESTURE_RESIZE => &["resize"],
            _ => return None,
        };
        plan.get(i).copied()
    }
}
thread_local! {
    static EVENT:RefCell<Vec<u16>>=const{RefCell::new(Vec::new())};
}
/// Read cancellation from the preceding real dispatch before choosing the next event.
#[unsafe(no_mangle)]
pub extern "C" fn dui_gesture_event(
    kind: u32,
    index: usize,
    capture: bool,
    same: bool,
    prevented: bool,
    accept: bool,
    moves: usize,
) -> usize {
    let data = Dispatch {
        kind,
        capture,
        same,
        prevented,
        accept,
        moves,
    };
    EVENT.with_borrow_mut(|name| {
        name.clear();
        if index < GESTURE_EVENTS as usize
            && let Some(value) = data.event(index)
        {
            name.extend(value.encode_utf16());
        }
        name.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_gesture_units() -> *const u16 {
    EVENT.with_borrow(|name| name.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_wrong_sequence_or_missing_measurement_can_dispatch() {
        let action = |kind, access, down| {
            dui_gesture_check(kind, access, TARGET_OCCLUDED, down, false, true, false)
        };
        assert_eq!(
            action(GESTURE_RELEASE, TARGET_ELIGIBLE, false),
            REPLAY_UNSUPPORTED
        );
        assert_eq!(
            action(GESTURE_PRESS, TARGET_ELIGIBLE, true),
            REPLAY_UNSUPPORTED
        );
        assert_eq!(
            action(GESTURE_HOVER, super::super::TARGET_UNKNOWN, false),
            REPLAY_UNSUPPORTED
        );
        assert_eq!(action(GESTURE_DRAG, TARGET_ELIGIBLE, false), REPLAY_MISSED);
        assert_eq!(action(GESTURE_TOUCH, TARGET_OUTSIDE, false), REPLAY_MISSED);
        assert_eq!(
            action(GESTURE_CANCEL, TARGET_ELIGIBLE, true),
            REPLAY_GESTURE
        );
        assert_eq!(
            action(GESTURE_LEAVE, TARGET_ELIGIBLE, false),
            REPLAY_UNSUPPORTED
        );
    }
    #[test]
    fn bound_movement_and_observe_acceptance_before_dropping() {
        assert_eq!(dui_gesture_coordinate(1, 10, 1, 2), 5);
        assert_eq!(dui_gesture_coordinate(11, 2, 3, 3), 2);
        assert_eq!(dui_gesture_coordinate(0, 42, 1, 9), -1);
        assert_eq!(dui_gesture_coordinate(0, 42, 2, 1), -1);
        let mut cmd = Dispatch {
            kind: GESTURE_DRAG,
            moves: 4,
            ..Dispatch::default()
        };
        assert_eq!(cmd.event(6), Some("dragover"));
        assert_eq!(cmd.event(7), Some("dragend"));
        cmd.accept = true;
        assert_eq!(cmd.event(7), Some("drop"));
        cmd.prevented = true;
        assert_eq!(cmd.event(1), None);
    }
    #[test]
    fn cancelled_press_suppresses_compatibility_mouse_events() {
        let mut cmd = Dispatch {
            kind: GESTURE_PRESS,
            prevented: true,
            ..Dispatch::default()
        };
        assert_eq!(cmd.event(1), None);
        cmd.kind = GESTURE_RELEASE;
        cmd.capture = true;
        assert_eq!(
            (0..6).filter_map(|i| cmd.event(i)).collect::<Vec<_>>(),
            ["gotpointercapture", "pointerup", "lostpointercapture"]
        );
    }
}
