//! Bounded input policy for live DOM objects held in the worker. No plan
//! changes the measured hit target into a trusted browser observation.
use super::{
    CONTACT_CAPTURES, CONTACT_ENDS, CONTACT_ENTERS, CONTACT_LEAVES, CONTACT_STARTS, EVENT_ACCEPT,
    EVENT_AT_END, EVENT_BUBBLES, EVENT_CANCELABLE, EVENT_CONTACT, EVENT_DOWN, EVENT_DRAGGED,
    EVENT_DROPPING, EVENT_FOCUS, EVENT_HOLD, EVENT_MOUSE, EVENT_MOVE, EVENT_NEEDS_NODE,
    EVENT_PLAIN, EVENT_POINTER, EVENT_PREVENT, EVENT_SCROLL, EVENT_TOUCH, EVENT_UNCAPTURE,
    EVENT_WHEEL, GESTURE_CANCEL, GESTURE_DRAG, GESTURE_EVENTS, GESTURE_HOVER, GESTURE_LEAVE,
    GESTURE_PRESS, GESTURE_RELEASE, GESTURE_RESIZE, GESTURE_SCROLL, GESTURE_TOUCH, INTEREST_HOVER,
    INTEREST_PRESS, INTEREST_TOUCH, REPLAY_DISABLED, REPLAY_GESTURE, REPLAY_MISSED,
    REPLAY_UNSUPPORTED, TARGET_CLIPPED, TARGET_DISABLED, TARGET_ELIGIBLE, TARGET_OCCLUDED,
    TARGET_OUTSIDE, TARGET_POINTER_EVENTS,
};
use std::cell::RefCell;

pub const KINDS: &[(&str, u32)] = &[
    ("hover", GESTURE_HOVER),
    ("leave", GESTURE_LEAVE),
    ("press", GESTURE_PRESS),
    ("release", GESTURE_RELEASE),
    ("cancel", GESTURE_CANCEL),
    ("drag", GESTURE_DRAG),
    ("touch", GESTURE_TOUCH),
    ("scroll", GESTURE_SCROLL),
    ("resize", GESTURE_RESIZE),
];

pub const HOVERED: &[&str] = &["pointerenter", "pointerover", "mouseenter", "mouseover"];
pub const PRESSED: &[&str] = &["pointerdown"];
pub const TOUCHED: &[&str] = &["touchstart"];
/// Listeners that no single gesture of the next step answers.
pub const MOVED: &[&str] = &["wheel", "dragstart", "dragover", "drop"];

/// The gestures that can follow here, as a bit for each kind. While a contact
/// is held, only its own target can end it.
#[unsafe(no_mangle)]
pub extern "C" fn dui_gesture_interests(held: bool, own: bool, over: bool, listens: u32) -> u32 {
    if held {
        return u32::from(own) * (1 << GESTURE_RELEASE | 1 << GESTURE_CANCEL);
    }
    let hears = |interest, kind| u32::from(listens & interest != 0) << kind;
    let hover = if over {
        1 << GESTURE_LEAVE
    } else {
        hears(INTEREST_HOVER, GESTURE_HOVER)
    };
    hover | hears(INTEREST_PRESS, GESTURE_PRESS) | hears(INTEREST_TOUCH, GESTURE_TOUCH)
}

/// The interface of a synthetic event and what the host does around it.
fn traits(kind: u32, name: &str) -> (u32, u32) {
    let interface = match name {
        "resize" => EVENT_PLAIN,
        "wheel" if kind == GESTURE_SCROLL => EVENT_WHEEL,
        "touchstart" | "touchend" => EVENT_TOUCH,
        "click" => EVENT_POINTER,
        name if name.contains("pointer") => EVENT_POINTER,
        _ => EVENT_MOUSE,
    };
    let mut flags = match name {
        "mouseenter" | "mouseleave" | "pointerenter" | "pointerleave" | "resize" => 0,
        "gotpointercapture" | "lostpointercapture" | "pointercancel" | "dragend" => EVENT_BUBBLES,
        _ => EVENT_BUBBLES | EVENT_CANCELABLE,
    };
    flags |= match name {
        "pointerdown" => EVENT_DOWN | EVENT_HOLD,
        // A pointerdown can remove its own control. Never relay the
        // compatibility mouse event to its replacement.
        "mousedown" => EVENT_DOWN | EVENT_NEEDS_NODE | EVENT_FOCUS,
        "gotpointercapture" => EVENT_DOWN,
        "lostpointercapture" => EVENT_UNCAPTURE,
        "pointermove" => EVENT_MOVE,
        "touchstart" => EVENT_CONTACT,
        "dragstart" => EVENT_PREVENT,
        "drag" => EVENT_DRAGGED,
        "dragenter" | "drop" => EVENT_DROPPING | EVENT_AT_END,
        "dragover" => EVENT_DROPPING | EVENT_AT_END | EVENT_ACCEPT,
        "dragend" => EVENT_AT_END,
        "wheel" if kind == GESTURE_SCROLL => EVENT_SCROLL,
        _ => 0,
    };
    (interface, flags)
}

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

/// What a gesture does to the held contact and the hovered element. A touch
/// captures its target by itself and ends its own contact.
#[unsafe(no_mangle)]
pub extern "C" fn dui_gesture_contact(kind: u32) -> u32 {
    match kind {
        GESTURE_PRESS => CONTACT_STARTS,
        GESTURE_TOUCH => CONTACT_STARTS | CONTACT_CAPTURES | CONTACT_ENDS,
        GESTURE_RELEASE | GESTURE_CANCEL => CONTACT_ENDS,
        GESTURE_HOVER => CONTACT_ENTERS,
        GESTURE_LEAVE => CONTACT_LEAVES,
        _ => 0,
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
#[derive(Default)]
struct Event {
    name: Vec<u16>,
    interface: u32,
    flags: u32,
}
thread_local! {
    static EVENT: RefCell<Event> = RefCell::new(Event::default());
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
    EVENT.with_borrow_mut(|event| {
        event.name.clear();
        if index < GESTURE_EVENTS as usize
            && let Some(value) = data.event(index)
        {
            event.name.extend(value.encode_utf16());
            (event.interface, event.flags) = traits(kind, value);
        }
        event.name.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_gesture_units() -> *const u16 {
    EVENT.with_borrow(|event| event.name.as_ptr())
}
/// The interface of the event that was chosen last.
#[unsafe(no_mangle)]
pub extern "C" fn dui_gesture_interface() -> u32 {
    EVENT.with_borrow(|event| event.interface)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_gesture_flags() -> u32 {
    EVENT.with_borrow(|event| event.flags)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_listener_belongs_to_one_interest() {
        let lists = [HOVERED, PRESSED, TOUCHED, MOVED];
        let names: Vec<_> = lists.into_iter().flatten().collect();
        let distinct: std::collections::BTreeSet<_> = names.iter().collect();
        assert_eq!(names.len(), distinct.len());
        // A listener that these gestures reach is one that their plan sends.
        for (list, kind) in [(HOVERED, GESTURE_HOVER), (PRESSED, GESTURE_PRESS)] {
            let plan = Dispatch {
                kind,
                ..Dispatch::default()
            };
            let sent: Vec<_> = (0..GESTURE_EVENTS as usize)
                .map_while(|i| plan.event(i))
                .collect();
            assert!(list.iter().all(|name| sent.contains(name)), "{sent:?}");
        }
    }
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
    fn only_a_press_leaves_a_contact_behind() {
        for (name, kind) in KINDS {
            let contact = dui_gesture_contact(*kind);
            let holds = contact & CONTACT_STARTS != 0 && contact & CONTACT_ENDS == 0;
            assert_eq!(holds, *name == "press", "{name}");
        }
        assert_eq!(dui_gesture_contact(GESTURE_DRAG), 0);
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

    #[test]
    fn each_chosen_event_has_the_traits_of_its_interface() {
        let chosen = |kind, index, moves| {
            assert_ne!(
                dui_gesture_event(kind, index, false, false, false, true, moves),
                0
            );
            (dui_gesture_interface(), dui_gesture_flags())
        };
        let both = EVENT_BUBBLES | EVENT_CANCELABLE;
        assert_eq!(
            chosen(GESTURE_PRESS, 0, 0),
            (EVENT_POINTER, both | EVENT_DOWN | EVENT_HOLD)
        );
        assert_eq!(
            chosen(GESTURE_PRESS, 1, 0),
            (
                EVENT_MOUSE,
                both | EVENT_DOWN | EVENT_NEEDS_NODE | EVENT_FOCUS
            )
        );
        assert_eq!(chosen(GESTURE_HOVER, 1, 0), (EVENT_POINTER, 0));
        assert_eq!(
            chosen(GESTURE_HOVER, 4, 0),
            (EVENT_POINTER, both | EVENT_MOVE)
        );
        assert_eq!(
            chosen(GESTURE_SCROLL, 0, 0),
            (EVENT_WHEEL, both | EVENT_SCROLL)
        );
        assert_eq!(chosen(GESTURE_RESIZE, 0, 0), (EVENT_PLAIN, 0));
        assert_eq!(
            chosen(GESTURE_TOUCH, 1, 0),
            (EVENT_TOUCH, both | EVENT_CONTACT)
        );
        assert_eq!(chosen(GESTURE_TOUCH, 5, 0), (EVENT_TOUCH, both));
        assert_eq!(
            chosen(GESTURE_TOUCH, 4, 0),
            (EVENT_POINTER, EVENT_BUBBLES | EVENT_UNCAPTURE)
        );
        assert_eq!(
            chosen(GESTURE_DRAG, 1, 1),
            (EVENT_MOUSE, both | EVENT_DRAGGED)
        );
        assert_eq!(
            chosen(GESTURE_DRAG, 3, 1),
            (
                EVENT_MOUSE,
                both | EVENT_DROPPING | EVENT_AT_END | EVENT_ACCEPT
            )
        );
        assert_eq!(
            chosen(GESTURE_DRAG, 5, 1),
            (EVENT_MOUSE, EVENT_BUBBLES | EVENT_AT_END)
        );
    }
    #[test]
    fn a_held_contact_ends_only_where_it_started() {
        let all = INTEREST_HOVER | INTEREST_PRESS | INTEREST_TOUCH;
        let end = 1 << GESTURE_RELEASE | 1 << GESTURE_CANCEL;
        assert_eq!(dui_gesture_interests(true, true, true, all), end);
        assert_eq!(dui_gesture_interests(true, false, true, all), 0);
        assert_eq!(
            dui_gesture_interests(false, false, true, INTEREST_HOVER),
            1 << GESTURE_LEAVE
        );
        assert_eq!(
            dui_gesture_interests(false, false, false, all),
            1 << GESTURE_HOVER | 1 << GESTURE_PRESS | 1 << GESTURE_TOUCH
        );
    }
}
