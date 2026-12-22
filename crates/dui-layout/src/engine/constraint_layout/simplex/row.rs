//! One row of the simplex tableau: a constant plus a sum of symbols times coefficients, kept
//! in symbol order so that every walk over it is the same in every run.

use std::collections::BTreeMap;

/// Coefficients and constants closer to zero than this are zero.
pub(super) const EPSILON: f64 = 1e-8;

pub(super) fn near_zero(value: f64) -> bool {
    value.abs() < EPSILON
}

/// What a symbol stands for. External symbols are the variables the caller reads and may
/// take any value; the others are at least zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    External,
    /// The room an inequality leaves.
    Slack,
    /// How far a constraint that is not required is from holding.
    Error,
    /// The marker of a required equality, which never takes a value.
    Dummy,
    /// The variable of phase one while a row has no subject yet.
    Artificial,
}

/// A symbol of the tableau, ordered by the order in which it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Symbol {
    pub(super) id: usize,
    pub(super) kind: Kind,
}

impl Symbol {
    pub(super) fn restricted(self) -> bool {
        self.kind != Kind::External
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Row {
    pub(super) constant: f64,
    pub(super) cells: BTreeMap<Symbol, f64>,
}

impl Row {
    pub(super) fn constant(constant: f64) -> Self {
        Self {
            constant,
            cells: BTreeMap::new(),
        }
    }

    pub(super) fn coefficient(&self, symbol: Symbol) -> f64 {
        self.cells.get(&symbol).copied().unwrap_or(0.0)
    }

    /// Add `coefficient × symbol`, dropping the cell when it cancels out.
    pub(super) fn add(&mut self, symbol: Symbol, coefficient: f64) {
        let cell = self.cells.entry(symbol).or_insert(0.0);
        *cell += coefficient;
        if near_zero(*cell) {
            self.cells.remove(&symbol);
        }
    }

    /// Add `coefficient × other`.
    pub(super) fn add_row(&mut self, other: &Row, coefficient: f64) {
        self.constant += other.constant * coefficient;
        for (&symbol, &value) in &other.cells {
            self.add(symbol, value * coefficient);
        }
    }

    pub(super) fn reverse_sign(&mut self) {
        self.constant = -self.constant;
        for value in self.cells.values_mut() {
            *value = -*value;
        }
    }

    /// Turn `0 = row` into `symbol = row'`, where `symbol` is in the row.
    pub(super) fn solve_for(&mut self, symbol: Symbol) {
        let Some(coefficient) = self.cells.remove(&symbol) else {
            return;
        };
        let factor = -1.0 / coefficient;
        self.constant *= factor;
        for value in self.cells.values_mut() {
            *value *= factor;
        }
    }

    /// Turn `basic = row` into `entering = row'`.
    pub(super) fn solve_for_pair(&mut self, basic: Symbol, entering: Symbol) {
        self.add(basic, -1.0);
        self.solve_for(entering);
    }

    /// Replace `symbol` by `row`.
    pub(super) fn substitute(&mut self, symbol: Symbol, row: &Row) {
        if let Some(coefficient) = self.cells.remove(&symbol) {
            self.add_row(row, coefficient);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: Symbol = Symbol {
        id: 0,
        kind: Kind::External,
    };
    const S: Symbol = Symbol {
        id: 1,
        kind: Kind::Slack,
    };

    #[test]
    fn cells_cancel_and_solve() {
        // 0 = 6 - 2x + s, so x = 3 + s/2.
        let mut row = Row::constant(6.0);
        row.add(X, -2.0);
        row.add(S, 1.0);
        row.add(S, 0.0);
        row.solve_for(X);
        assert_eq!(row.constant, 3.0);
        assert_eq!(row.coefficient(S), 0.5);
        row.add(S, -0.5);
        assert!(row.cells.is_empty());
    }

    #[test]
    fn a_substitution_folds_the_other_row_in() {
        let mut row = Row::constant(1.0);
        row.add(X, 2.0);
        let mut x = Row::constant(4.0);
        x.add(S, -1.0);
        row.substitute(X, &x);
        assert_eq!(row.constant, 9.0);
        assert_eq!(row.coefficient(S), -2.0);
        assert_eq!(row.coefficient(X), 0.0);
    }
}
