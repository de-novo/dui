//! Browser input decisions, independent of browser event lifetimes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Touch {
    pub id: i32,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, PartialEq)]
pub(super) struct Wheel {
    pub x: f64,
    pub y: f64,
    pub steps: u32,
    pub delta: f64,
}

#[derive(Default, Debug, PartialEq)]
pub(super) struct Action {
    pub consume: bool,
    pub cancel: Option<Touch>,
    pub wheel: Option<Wheel>,
}

#[derive(Default)]
pub(super) struct Gesture {
    touches: Vec<Touch>,
    anchor: Option<(f64, f64)>,
    span: f64,
}

impl Gesture {
    pub fn has_touch(&self) -> bool {
        !self.touches.is_empty()
    }
    pub fn update(&mut self, kind: &str, t: Touch) -> Action {
        let mut action = Action::default();
        let index = self.touches.iter().position(|p| p.id == t.id);
        match (kind, index) {
            ("pointerdown", _) => {
                if let Some(i) = index {
                    self.touches[i] = t
                } else {
                    self.touches.push(t)
                }
                if self.touches.len() < 2 {
                    return action;
                }
                self.span = 0.;
                if self.anchor.is_none() {
                    let [a, b, ..] = self.touches[..] else {
                        return action;
                    };
                    self.anchor = Some(((a.x + b.x) / 2., (a.y + b.y) / 2.));
                    self.span = (a.x - b.x).hypot(a.y - b.y);
                    action.cancel = Some(a);
                }
            }
            (_, None) => return action,
            ("pointermove", Some(i)) => {
                self.touches[i] = t;
                if let (Some((x, y)), [a, b]) = (self.anchor, self.touches.as_slice()) {
                    let span = (a.x - b.x).hypot(a.y - b.y);
                    if span > 0. && self.span > 0. && span != self.span {
                        // GPUI clamps each wheel exponent to [-1,1].
                        let exponent = (span / self.span).ln();
                        let steps = exponent.abs().ceil() as u32;
                        action.wheel = Some(Wheel {
                            x,
                            y,
                            steps,
                            delta: -exponent / f64::from(steps) / 0.002,
                        });
                    }
                    self.span = span;
                }
            }
            (_, Some(i)) => {
                let old = self.touches.remove(i);
                if self.anchor.is_none() && kind == "lostpointercapture" {
                    action.cancel = Some(old)
                }
                self.span = 0.;
                action.consume = self.anchor.is_some();
                if self.touches.is_empty() {
                    self.anchor = None
                }
                return action;
            }
        }
        action.consume = self.anchor.is_some();
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn finger(id: i32, x: f64) -> Touch {
        Touch { id, x, y: 8. }
    }
    #[test]
    fn single_touch_stays_native_until_pinch() {
        let mut g = Gesture::default();
        assert!(!g.has_touch());
        assert_eq!(g.update("pointerdown", finger(1, 0.)), Action::default());
        assert_eq!(g.update("pointermove", finger(1, 1.)), Action::default());
        assert_eq!(
            g.update("lostpointercapture", finger(1, 0.)).cancel,
            Some(finger(1, 1.))
        );
        assert!(!g.has_touch());
    }
    #[test]
    fn zoom_splits_large_exponents_and_keeps_initial_midpoint() {
        let mut g = Gesture::default();
        g.update("pointerdown", finger(1, 0.));
        let start = g.update("pointerdown", finger(2, 10.));
        assert!(start.consume);
        assert_eq!(start.cancel, Some(finger(1, 0.)));
        let w = g
            .update("pointermove", finger(2, 100.))
            .wheel
            .expect("zoom");
        assert_eq!((w.x, w.y, w.steps), (5., 8., 3));
        assert!(((-w.delta * 0.002 * 3.).exp() - 10.).abs() < 1e-10);
        assert!(g.update("pointercancel", finger(2, 100.)).consume);
        assert!(g.update("pointermove", finger(1, 10.)).consume);
        assert!(g.update("pointerup", finger(1, 10.)).consume);
        assert!(!g.has_touch());
    }
    #[test]
    fn third_finger_and_zero_span_restart_measurement() {
        let mut g = Gesture::default();
        for id in 1..=3 {
            g.update("pointerdown", finger(id, 0.));
        }
        g.update("pointerup", finger(3, 0.));
        for x in [0., 5., 5.] {
            assert!(g.update("pointermove", finger(2, x)).wheel.is_none())
        }
        assert!(
            g.update("pointermove", finger(2, 4.))
                .wheel
                .expect("shrink")
                .delta
                > 0.
        );
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Key {
    Pass,
    Trap,
    Map,
    Clear,
    Search,
}
pub(super) fn key_action(
    key: &str,
    search: bool,
    editing: bool,
    composing_comment: bool,
    inspector: bool,
) -> Key {
    match key {
        "Tab" if inspector => Key::Trap,
        "Escape" if editing && !composing_comment => Key::Map,
        _ if editing => Key::Pass,
        "/" if !search => Key::Search,
        "Escape" if search => Key::Clear,
        "Enter" if search => Key::Map,
        _ => Key::Pass,
    }
}
pub(super) fn submit(key: &str, code: u32, composing: bool) -> bool {
    key == "Enter" && code != 229 && !composing
}
#[cfg(test)]
#[test]
fn editing_and_ime_own_their_keys() {
    assert_eq!(key_action("/", false, true, false, false), Key::Pass);
    assert_eq!(key_action("Escape", false, true, true, false), Key::Pass);
    assert_eq!(key_action("Escape", true, false, false, false), Key::Clear);
    assert_eq!(key_action("Tab", false, false, false, true), Key::Trap);
    assert_eq!(key_action("/", false, false, false, false), Key::Search);
    assert!(!submit("Enter", 229, false));
    assert!(!submit("Enter", 13, true));
    assert!(submit("Enter", 13, false));
}
