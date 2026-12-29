//! Keep the first furthest point when several are equally far from
//! interpolation. An explicit stack also handles very asymmetric cuts.
use super::*;
pub(super) fn keep(
    n: usize,
    seen: f64,
    miss: impl Fn(usize, usize, usize) -> f64,
) -> Read<Vec<usize>> {
    if n == 0 || n > MAX_ROWS {
        return Err(LIMIT.into());
    }
    let mut kept = vec![false; n];
    kept[0] = true;
    kept[n - 1] = true;
    let mut pending = vec![(0, n - 1)];
    let mut left = 64 * MAX_ROWS;
    while let Some((a, b)) = pending.pop() {
        left = left.checked_sub(b - a - 1).ok_or(LIMIT)?;
        let mut far = seen;
        let mut selected = None;
        for i in a + 1..b {
            let off = miss(i, a, b);
            if off > far {
                far = off;
                selected = Some(i)
            }
        }
        if let Some(i) = selected {
            kept[i] = true;
            pending.extend([(a, i), (i, b)]);
        }
    }
    Ok(kept
        .into_iter()
        .enumerate()
        .filter_map(|(i, take)| take.then_some(i))
        .collect())
}
pub(super) fn column<const N: usize>(
    rows: &[[f64; N]],
    axis: usize,
    seen: f64,
) -> Read<Vec<usize>> {
    keep(rows.len(), seen, |i, a, b| {
        let share = (rows[i][0] - rows[a][0]) / (rows[b][0] - rows[a][0]);
        (rows[i][axis] - rows[a][axis] - share * (rows[b][axis] - rows[a][axis])).abs()
    })
}
pub(super) fn indices(v: &F) -> Read<F> {
    let input = v.at("rows").items();
    let width = input.first().ok_or(INVALID)?.items().len();
    if width < 2 || input.len() > MAX_ROWS || input.len().saturating_mul(width) > MAX_ROWS * 8 {
        return Err(LIMIT.into());
    }
    let rows = input
        .iter()
        .map(|row| {
            if row.items().len() != width {
                return Err(INVALID.into());
            }
            row.items().iter().map(scalar).collect::<Read<Vec<_>>>()
        })
        .collect::<Read<Vec<_>>>()?;
    let kept = keep(rows.len(), get(v, "seen")?, |i, a, b| {
        let share = (rows[i][0] - rows[a][0]) / (rows[b][0] - rows[a][0]);
        (1..width)
            .map(|j| (rows[i][j] - rows[a][j] - share * (rows[b][j] - rows[a][j])).abs())
            .fold(0., f64::max)
    })?;
    Ok(numbers(kept.into_iter().map(|i| i as f64)))
}
