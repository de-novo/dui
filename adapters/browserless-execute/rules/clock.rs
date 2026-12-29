//! A limit on the displayed choices is independent of the execution budget.

pub(crate) fn complete(beyond: bool, unfinished: f64) -> bool {
    !beyond && unfinished == f64::INFINITY
}

/// Return the index of the last offered deadline. Earlier choices keep their
/// chronological positions. The caller supplies a sorted list of deadlines.
pub(crate) fn last(count: u32, limit: u32, beyond: bool, unfinished: f64) -> Option<u32> {
    if limit == 0 {
        return None;
    }
    let offered = if complete(beyond, unfinished) {
        count
    } else {
        count.min(limit)
    };
    offered.checked_sub(1)
}

pub fn rest(changes: &[f64], settled: f64, horizon: f64) -> Option<f64> {
    let mut previous = settled;
    let mut longest = 0.0_f64;
    for &change in changes {
        if !change.is_finite() || change < previous {
            return None;
        }
        longest = longest.max(change - previous);
        previous = change;
    }
    // An interval which repeats through the horizon cannot have a longer
    // trailing pause. The page in that case is still changing.
    (!changes.is_empty() && settled + horizon - previous > longest).then_some(previous)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_run_can_reserve_the_last_slot() {
        let never = f64::INFINITY;
        assert_eq!(last(9, 7, false, never), Some(8));
        assert_eq!(last(9, 7, true, never), Some(6));
        assert_eq!(last(9, 7, false, 3500.), Some(6));
        assert_eq!(last(9, 7, false, f64::NAN), Some(6));
        for n in 0..=7 {
            assert_eq!(last(n, 7, false, never), n.checked_sub(1));
            assert_eq!(last(n, 0, false, never), None);
        }
    }

    #[test]
    fn trailing_pause_must_exceed_all_previous_gaps() {
        assert_eq!(rest(&[700., 716., 764.], 550., 10000.), Some(764.));
        assert_eq!(rest(&[], 550., 10000.), None);
        assert_eq!(rest(&[1000., 2000.], 0., 3000.), None);
        assert_eq!(rest(&[2000., 1000.], 0., 3000.), None);
        assert_eq!(rest(&[10., f64::NAN], 0., 3000.), None);
    }

    #[test]
    fn regular_repetitions_leave_less_than_a_round_at_the_horizon() {
        for every in (1_500..=10_000).step_by(500) {
            let changes: Vec<_> = (1..=10_000 / every)
                .map(|round| f64::from(500 + round * every))
                .collect();
            assert_eq!(rest(&changes, 500.0, 10_000.0), None, "{every}");
        }
    }
}
