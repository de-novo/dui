//! When the animations of one element start and end (CSS Animations 1 §4 and CSS Animations 2
//! §3), on the clock of the page. The caller reads the list and sends the events.

/// One animation of the computed list: named, with keyframes, and moved by the clock.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub name: String,
    pub delay_ms: f64,
    pub duration_ms: f64,
    /// `f64::INFINITY` for an animation without an end.
    pub iterations: f64,
    pub paused: bool,
}

impl Listed {
    /// The length of all iterations. No time, however often, is no time.
    fn active(&self) -> f64 {
        if self.duration_ms == 0. {
            0.
        } else {
            self.duration_ms * self.iterations
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Start,
    End,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub kind: Kind,
    pub name: String,
    pub elapsed_ms: f64,
}

#[derive(Clone, Debug)]
struct Running {
    listed: Listed,
    /// The moment of the clock at which its own time was zero. A pause moves it.
    zero: f64,
    /// Its own time, for as long as it is paused.
    held: Option<f64>,
    started: bool,
    ended: bool,
}

impl Running {
    fn new(listed: Listed, now: f64) -> Self {
        Self {
            held: listed.paused.then_some(0.),
            listed,
            zero: now,
            started: false,
            ended: false,
        }
    }

    fn own_time(&self, now: f64) -> f64 {
        self.held.unwrap_or(now - self.zero)
    }

    fn update(&mut self, listed: Listed, now: f64) {
        match (listed.paused, self.held) {
            (true, None) => self.held = Some(now - self.zero),
            (false, Some(own)) => {
                self.zero = now - own;
                self.held = None;
            }
            _ => {}
        }
        self.listed = listed;
    }

    /// The next event and its place on its own time. A negative delay starts at once.
    fn next(&self) -> Option<(f64, Kind)> {
        let start = self.listed.delay_ms.max(0.);
        if !self.started {
            return Some((start, Kind::Start));
        }
        let end = (self.listed.delay_ms + self.listed.active()).max(start);
        (!self.ended && end.is_finite()).then_some((end, Kind::End))
    }

    /// The moment of the clock for the next event. A paused animation reaches only what lies
    /// at or before the time it is held at.
    fn moment(&self) -> Option<(f64, Kind)> {
        let (at, kind) = self.next()?;
        match self.held {
            Some(own) => (at <= own).then_some((self.zero + at, kind)),
            None => Some((self.zero + at, kind)),
        }
    }

    fn elapsed(&self, own: f64) -> f64 {
        (own - self.listed.delay_ms).clamp(0., self.listed.active())
    }
}

/// The animations of one element, in the order of its list.
#[derive(Clone, Debug, Default)]
pub struct Animations(Vec<Running>);

impl Animations {
    /// Takes the list that is computed now. An element that is not rendered has an empty one.
    /// Returns the animations that this ended before their time.
    pub fn update(&mut self, list: Vec<Listed>, now: f64) -> Vec<Event> {
        let mut old = std::mem::take(&mut self.0);
        // Equal names are matched from the last one on.
        for listed in list.into_iter().rev() {
            let known = old.iter().rposition(|one| one.listed.name == listed.name);
            self.0.push(match known {
                Some(index) => {
                    let mut kept = old.remove(index);
                    kept.update(listed, now);
                    kept
                }
                None => Running::new(listed, now),
            });
        }
        self.0.reverse();
        old.retain(|one| !one.ended);
        old.into_iter()
            .map(|one| Event {
                kind: Kind::Cancel,
                elapsed_ms: one.elapsed(one.own_time(now)),
                name: one.listed.name,
            })
            .collect()
    }

    /// When something happens next on the clock. None: nothing without a change of the list.
    pub fn next(&self) -> Option<f64> {
        let moments = self.0.iter().filter_map(|one| Some(one.moment()?.0));
        moments.min_by(f64::total_cmp)
    }

    /// Everything that happened up to now, in its order.
    pub fn due(&mut self, now: f64) -> Vec<Event> {
        let mut found = Vec::new();
        for one in &mut self.0 {
            while let Some((at, kind)) = one.moment().filter(|(at, _)| *at <= now) {
                match kind {
                    Kind::Start => one.started = true,
                    Kind::End | Kind::Cancel => one.ended = true,
                }
                let elapsed_ms = match kind {
                    Kind::Start => one.elapsed(one.listed.delay_ms.max(0.)),
                    Kind::End | Kind::Cancel => one.listed.active(),
                };
                let name = one.listed.name.clone();
                found.push((
                    at,
                    Event {
                        kind,
                        name,
                        elapsed_ms,
                    },
                ));
            }
        }
        // A stable sort keeps the order of the list, and the start before the end.
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, event)| event).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, delay_ms: f64, duration_ms: f64, iterations: f64) -> Listed {
        Listed {
            name: name.into(),
            delay_ms,
            duration_ms,
            iterations,
            paused: false,
        }
    }

    fn said(events: Vec<Event>) -> Vec<String> {
        let text = |e: Event| format!("{:?} {} {}", e.kind, e.name, e.elapsed_ms);
        events.into_iter().map(text).collect()
    }

    #[test]
    fn a_menu_that_closes_cancels_what_it_showed_and_ends_after_its_exit() {
        let mut menu = Animations::default();
        assert!(
            menu.update(vec![one("enter", 0., 150., 1.)], 1000.)
                .is_empty()
        );
        assert_eq!(said(menu.due(1000.)), ["Start enter 0"]);
        assert_eq!(menu.next(), Some(1150.));
        let cancelled = menu.update(vec![one("exit", 0., 150., 1.)], 1050.);
        assert_eq!(said(cancelled), ["Cancel enter 50"]);
        assert_eq!(said(menu.due(1199.)), ["Start exit 0"]);
        assert_eq!(said(menu.due(1200.)), ["End exit 150"]);
        assert_eq!(menu.next(), None);
        // One that ended is not cancelled, and the same list starts nothing again.
        assert!(
            menu.update(vec![one("exit", 0., 150., 1.)], 1300.)
                .is_empty()
        );
        assert!(menu.due(9000.).is_empty());
        assert!(menu.update(Vec::new(), 9000.).is_empty());
    }

    #[test]
    fn delays_and_counts_decide_both_moments() {
        let mut all = Animations::default();
        all.update(
            vec![
                one("later", 100., 50., 2.),
                one("inside", -30., 50., 1.),
                one("over", -80., 50., 1.),
                one("none", 0., 0., f64::INFINITY),
            ],
            0.,
        );
        assert_eq!(
            said(all.due(0.)),
            [
                "Start inside 30",
                "Start over 50",
                "End over 50",
                "Start none 0",
                "End none 0"
            ]
        );
        assert_eq!(all.next(), Some(20.));
        assert_eq!(
            said(all.due(500.)),
            ["End inside 50", "Start later 0", "End later 100"]
        );
    }

    #[test]
    fn an_endless_animation_starts_and_never_ends() {
        let mut spinner = Animations::default();
        spinner.update(vec![one("spin", 0., 1000., f64::INFINITY)], 0.);
        assert_eq!(said(spinner.due(0.)), ["Start spin 0"]);
        assert_eq!(spinner.next(), None);
        assert_eq!(
            said(spinner.update(Vec::new(), 2500.)),
            ["Cancel spin 2500"]
        );
    }

    #[test]
    fn a_pause_keeps_the_time_that_is_left() {
        let mut held = Animations::default();
        let paused = |paused| {
            vec![Listed {
                paused,
                ..one("move", 0., 100., 1.)
            }]
        };
        held.update(paused(false), 0.);
        held.due(0.);
        held.update(paused(true), 40.);
        assert_eq!(held.next(), None);
        assert!(held.due(5000.).is_empty());
        held.update(paused(false), 5000.);
        assert_eq!(held.next(), Some(5060.));
        assert_eq!(said(held.due(5060.)), ["End move 100"]);
    }

    #[test]
    fn equal_names_keep_their_clocks_from_the_last_one_on() {
        let mut twice = Animations::default();
        twice.update(vec![one("fade", 0., 100., 1.)], 0.);
        twice.due(0.);
        twice.update(
            vec![one("fade", 0., 100., 1.), one("fade", 0., 100., 1.)],
            50.,
        );
        assert_eq!(said(twice.due(100.)), ["Start fade 0", "End fade 100"]);
        assert_eq!(twice.next(), Some(150.));
    }
}
