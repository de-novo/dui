//! GTK cell pulses use a round trip for bars and a full rotation for spinners.
#[derive(Debug, PartialEq)]
pub(super) enum Pulse {
    Invalid,
    Value,
    Complete,
    Bar(Option<f64>),
    Turn(f64),
}

pub(super) fn bounce(pulse: f64, steps: f64) -> f64 {
    let at = pulse % (2. * steps);
    (if at <= steps { at } else { 2. * steps - at }) / steps
}

pub(super) fn pulse(turn: bool, value: f64, steps: impl FnOnce() -> f64) -> Pulse {
    if value.fract() != 0. {
        return Pulse::Invalid;
    }
    if turn {
        if value < 0. {
            return Pulse::Invalid;
        }
        let n = steps();
        return Pulse::Turn((value % n) / n);
    }
    if value < 0. {
        Pulse::Value
    } else if value == f64::from(i32::MAX) {
        Pulse::Complete
    } else {
        Pulse::Bar((value > 0.).then(|| bounce(value, steps())))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        assert_eq!(
            [0., 3., 12., 15., 24., 30.].map(|n| bounce(n, 12.)),
            [0., 0.25, 1., 0.75, 0., 0.5]
        );
    }
    #[test]
    fn bar_states() {
        let bar = |n| pulse(false, n, || 12.);
        assert_eq!(bar(-1.), Pulse::Value);
        assert_eq!(bar(0.), Pulse::Bar(None));
        assert_eq!(bar(6.), Pulse::Bar(Some(0.5)));
        assert_eq!(bar(2147483647.), Pulse::Complete);
        for n in [1.5, f64::NAN, f64::INFINITY] {
            assert_eq!(bar(n), Pulse::Invalid)
        }
    }
    #[test]
    fn spinner() {
        let turn = |n| pulse(true, n, || 12.);
        assert_eq!(
            [0., 3., 15.].map(turn),
            [Pulse::Turn(0.), Pulse::Turn(0.25), Pulse::Turn(0.25)]
        );
        assert_eq!(turn(-1.), Pulse::Invalid);
    }
}
