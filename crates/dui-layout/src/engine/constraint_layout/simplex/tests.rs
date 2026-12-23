use super::*;

use Operator::{Equal, GreaterOrEqual, LessOrEqual};
use Strength::{Required, Weight};

fn of(terms: &[(Variable, f64)], constant: f64) -> Expression {
    Expression::new(terms.to_vec(), constant)
}

fn close(value: f64, expected: f64) -> bool {
    (value - expected).abs() < 1e-9
}

#[test]
fn required_rows_hold_and_the_heavier_preference_wins() {
    let mut solver = Solver::new();
    let x = solver.variable();
    assert_eq!(
        solver.add(&of(&[(x, 1.0)], 0.0), GreaterOrEqual, Required),
        Ok(())
    );
    assert_eq!(
        solver.add(&of(&[(x, 1.0)], -100.0), LessOrEqual, Required),
        Ok(())
    );
    assert_eq!(
        solver.add(&of(&[(x, 1.0)], -50.0), Equal, Weight(1.0)),
        Ok(())
    );
    assert!(close(solver.value(x), 50.0));
    assert_eq!(
        solver.add(&of(&[(x, 1.0)], -70.0), Equal, Weight(2.0)),
        Ok(())
    );
    assert!(close(solver.value(x), 70.0));
    // A preference past a required bound stops at the bound.
    assert_eq!(
        solver.add(&of(&[(x, 1.0)], -300.0), Equal, Weight(10.0)),
        Ok(())
    );
    assert!(close(solver.value(x), 100.0));
}

#[test]
fn a_contradicting_required_row_is_refused_and_changes_nothing() {
    let mut solver = Solver::new();
    let x = solver.variable();
    let y = solver.variable();
    assert_eq!(solver.add(&of(&[(x, 1.0)], -10.0), Equal, Required), Ok(()));
    assert_eq!(
        solver.add(&of(&[(x, 1.0)], -20.0), Equal, Required),
        Err(Unsatisfiable)
    );
    assert_eq!(
        solver.add(&of(&[(x, 1.0)], -5.0), LessOrEqual, Required),
        Err(Unsatisfiable)
    );
    assert!(close(solver.value(x), 10.0));
    // y >= x + 5 and y <= x + 2 cannot both hold.
    assert_eq!(
        solver.add(&of(&[(y, 1.0), (x, -1.0)], -5.0), GreaterOrEqual, Required),
        Ok(())
    );
    let tight = of(&[(y, 1.0), (x, -1.0)], -2.0);
    assert_eq!(
        solver.add(&tight, LessOrEqual, Required),
        Err(Unsatisfiable)
    );
    assert!(solver.value(y) >= 15.0 - 1e-9);
    // A redundant required row is accepted.
    assert_eq!(solver.add(&of(&[(x, 2.0)], -20.0), Equal, Required), Ok(()));
}

/// `x + y = 10` with both at least 0 and an equal wish for each to be 0: every split is
/// equally good, and the first symbol in order enters first.
fn tied() -> (f64, f64) {
    let mut solver = Solver::new();
    let x = solver.variable();
    let y = solver.variable();
    let rows = [
        (of(&[(x, 1.0), (y, 1.0)], -10.0), Equal, Required),
        (of(&[(x, 1.0)], 0.0), GreaterOrEqual, Required),
        (of(&[(y, 1.0)], 0.0), GreaterOrEqual, Required),
        (of(&[(x, 1.0)], 0.0), Equal, Weight(1.0)),
        (of(&[(y, 1.0)], 0.0), Equal, Weight(1.0)),
    ];
    for (expression, operator, strength) in &rows {
        assert_eq!(solver.add(expression, *operator, *strength), Ok(()));
    }
    (solver.value(x), solver.value(y))
}

#[test]
fn a_tie_takes_one_vertex_every_time() {
    let (x, y) = tied();
    assert!(close(x + y, 10.0));
    assert!((close(x, 0.0) && close(y, 10.0)) || (close(x, 10.0) && close(y, 0.0)));
    for _ in 0..20 {
        let again = tied();
        assert_eq!(
            (x.to_bits(), y.to_bits()),
            (again.0.to_bits(), again.1.to_bits())
        );
    }
}

#[test]
fn a_unique_solution_does_not_depend_on_the_order_of_the_rows() {
    // a + b = 100, a = 2b + 10, c >= a, c <= 80, with a wish for c to be 0.
    let solve = |order: &[usize]| {
        let mut solver = Solver::new();
        let [a, b, c] = [solver.variable(), solver.variable(), solver.variable()];
        let rows = [
            (of(&[(a, 1.0), (b, 1.0)], -100.0), Equal, Required),
            (of(&[(a, 1.0), (b, -2.0)], -10.0), Equal, Required),
            (of(&[(c, 1.0), (a, -1.0)], 0.0), GreaterOrEqual, Required),
            (of(&[(c, 1.0)], -80.0), LessOrEqual, Required),
            (of(&[(c, 1.0)], 0.0), Equal, Weight(5.0)),
        ];
        for &at in order {
            let (expression, operator, strength) = &rows[at];
            assert_eq!(solver.add(expression, *operator, *strength), Ok(()));
        }
        [solver.value(a), solver.value(b), solver.value(c)]
    };
    let expected = [70.0, 30.0, 70.0];
    for order in [
        [0, 1, 2, 3, 4],
        [4, 3, 2, 1, 0],
        [2, 4, 0, 3, 1],
        [3, 2, 4, 1, 0],
    ] {
        let values = solve(&order);
        assert!(
            values.iter().zip(expected).all(|(&v, e)| close(v, e)),
            "{order:?}: {values:?}"
        );
    }
}
