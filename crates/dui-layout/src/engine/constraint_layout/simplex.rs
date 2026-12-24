//! An incremental simplex solver for linear equalities and inequalities with priorities,
//! after the Cassowary algorithm (Badros, Borning and Stuckey, "The Cassowary Linear
//! Arithmetic Constraint Solving Algorithm", ACM TOCHI 8(4), 2001).
//!
//! Each constraint is `expression (<= | >= | =) 0`. A required one must hold; any other one
//! adds its weight times how far it is from holding to the objective, which the solver
//! keeps at its minimum. The tableau keeps each basic symbol as a row of the others, and
//! every symbol but the caller's variables stays at least zero.
//!
//! The same input gives the same output: the tableau lives in ordered maps keyed by the
//! order in which symbols were made, and every choice takes the first candidate in that
//! order (Bland's rule). Where several solutions are equally good, that rule picks the
//! vertex the solver reaches first; Auto Layout leaves such an ambiguous layout undefined.
//!
//! A new row goes in by solving it for one of its symbols when that keeps every other row
//! feasible: a variable of the caller, or else its own slack or error. Otherwise phase one
//! of the simplex method places it with an artificial variable, and a required row that
//! cannot reach zero that way contradicts the required rows already in.

mod row;

use std::collections::BTreeMap;

use row::{EPSILON, Kind, Row, Symbol, near_zero};

/// The most pivots of one solve; past it the last constraint counts as not holding.
const MAX_PIVOTS: usize = 100_000;

/// A variable of the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Variable(Symbol);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operator {
    LessOrEqual,
    GreaterOrEqual,
    Equal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Strength {
    Required,
    /// The weight of how far the constraint is from holding, greater than 0.
    Weight(f64),
}

/// `terms + constant`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Expression {
    pub(super) terms: Vec<(Variable, f64)>,
    pub(super) constant: f64,
}

impl Expression {
    pub(super) fn new(terms: Vec<(Variable, f64)>, constant: f64) -> Self {
        Self { terms, constant }
    }

    pub(super) fn constant(constant: f64) -> Self {
        Self::new(Vec::new(), constant)
    }
}

/// A required constraint that cannot hold together with the required ones already added;
/// the solver is left as it was before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Unsatisfiable;

#[derive(Debug, Default)]
pub(super) struct Solver {
    next: usize,
    rows: BTreeMap<Symbol, Row>,
    objective: Row,
    /// The objective of phase one while a row goes in with an artificial variable.
    artificial: Option<Row>,
}

impl Solver {
    pub(super) fn new() -> Self {
        Self::default()
    }

    fn symbol(&mut self, kind: Kind) -> Symbol {
        let symbol = Symbol {
            id: self.next,
            kind,
        };
        self.next += 1;
        symbol
    }

    pub(super) fn variable(&mut self) -> Variable {
        Variable(self.symbol(Kind::External))
    }

    /// The value of `variable` in the current solution.
    pub(super) fn value(&self, variable: Variable) -> f64 {
        self.rows.get(&variable.0).map_or(0.0, |row| row.constant)
    }

    pub(super) fn add(
        &mut self,
        expression: &Expression,
        operator: Operator,
        strength: Strength,
    ) -> Result<(), Unsatisfiable> {
        let (row, markers) = self.row(expression, operator, strength);
        self.insert(row, markers)?;
        self.optimize()
    }

    /// The row of a constraint in terms of the symbols that are not basic, with its marker
    /// symbols, and a constant that is not negative.
    fn row(
        &mut self,
        expression: &Expression,
        operator: Operator,
        strength: Strength,
    ) -> (Row, [Option<Symbol>; 2]) {
        let mut row = Row::constant(expression.constant);
        for &(Variable(symbol), coefficient) in &expression.terms {
            if near_zero(coefficient) {
                continue;
            }
            match self.rows.get(&symbol) {
                Some(basic) => row.add_row(basic, coefficient),
                None => row.add(symbol, coefficient),
            }
        }
        let weight = match strength {
            Strength::Required => None,
            Strength::Weight(weight) => Some(weight),
        };
        let markers = match (operator, weight) {
            (Operator::LessOrEqual | Operator::GreaterOrEqual, _) => {
                let sign = if operator == Operator::LessOrEqual {
                    1.0
                } else {
                    -1.0
                };
                let slack = self.symbol(Kind::Slack);
                row.add(slack, sign);
                let error = weight.map(|weight| {
                    let error = self.symbol(Kind::Error);
                    row.add(error, -sign);
                    self.objective.add(error, weight);
                    error
                });
                [Some(slack), error]
            }
            (Operator::Equal, Some(weight)) => {
                let plus = self.symbol(Kind::Error);
                let minus = self.symbol(Kind::Error);
                row.add(plus, -1.0);
                row.add(minus, 1.0);
                self.objective.add(plus, weight);
                self.objective.add(minus, weight);
                [Some(plus), Some(minus)]
            }
            (Operator::Equal, None) => {
                let dummy = self.symbol(Kind::Dummy);
                row.add(dummy, 1.0);
                [Some(dummy), None]
            }
        };
        if row.constant < 0.0 {
            row.reverse_sign();
        }
        (row, markers)
    }

    fn insert(&mut self, mut row: Row, markers: [Option<Symbol>; 2]) -> Result<(), Unsatisfiable> {
        if let Some(subject) = self.subject(&row, markers) {
            row.solve_for(subject);
            self.substitute(subject, &row);
            self.rows.insert(subject, row);
            return Ok(());
        }
        if row.cells.keys().all(|symbol| symbol.kind == Kind::Dummy) {
            // A required equality of constants: it holds already, or it never can.
            if !near_zero(row.constant) {
                return Err(Unsatisfiable);
            }
            if let Some(dummy) = markers[0].filter(|marker| row.cells.contains_key(marker)) {
                row.solve_for(dummy);
                self.substitute(dummy, &row);
                self.rows.insert(dummy, row);
            }
            return Ok(());
        }
        self.phase_one(row)
    }

    /// The symbol to solve a new row for: the first variable of the caller whose new value
    /// keeps every restricted row at least zero, else the row's own slack or error when its
    /// coefficient is negative, so that it starts at least zero.
    fn subject(&self, row: &Row, markers: [Option<Symbol>; 2]) -> Option<Symbol> {
        let external = row
            .cells
            .iter()
            .filter(|(symbol, _)| !symbol.restricted())
            .find(|&(&symbol, &coefficient)| {
                let value = -row.constant / coefficient;
                self.rows.iter().all(|(basic, other)| {
                    !basic.restricted()
                        || other.constant + other.coefficient(symbol) * value >= -EPSILON
                })
            });
        if let Some((&symbol, _)) = external {
            return Some(symbol);
        }
        markers.into_iter().flatten().find(|&marker| {
            matches!(marker.kind, Kind::Slack | Kind::Error) && row.coefficient(marker) < 0.0
        })
    }

    /// Put a row in with an artificial variable and drive that to zero.
    fn phase_one(&mut self, row: Row) -> Result<(), Unsatisfiable> {
        let artificial = self.symbol(Kind::Artificial);
        self.rows.insert(artificial, row.clone());
        self.artificial = Some(row);
        let optimized = self.optimize();
        let mut reached = optimized.is_ok()
            && self
                .artificial
                .take()
                .is_some_and(|objective| near_zero(objective.constant));
        self.artificial = None;
        if let Some(mut basic) = self.rows.remove(&artificial) {
            // Still basic at zero: another symbol of its row takes its place.
            let entering = basic
                .cells
                .keys()
                .copied()
                .find(|symbol| !matches!(symbol.kind, Kind::Dummy | Kind::Artificial));
            match entering {
                Some(entering) if reached => {
                    basic.solve_for_pair(artificial, entering);
                    self.substitute(entering, &basic);
                    self.rows.insert(entering, basic);
                }
                None if reached => reached = basic.cells.is_empty(),
                _ => reached = false,
            }
        }
        for row in self.rows.values_mut() {
            row.cells.remove(&artificial);
        }
        self.objective.cells.remove(&artificial);
        if reached { Ok(()) } else { Err(Unsatisfiable) }
    }

    /// Primal simplex on the phase-one objective, or else on the objective.
    fn optimize(&mut self) -> Result<(), Unsatisfiable> {
        for _ in 0..MAX_PIVOTS {
            let target = self.artificial.as_ref().unwrap_or(&self.objective);
            let Some((entering, direction)) = entering(target) else {
                return Ok(());
            };
            let leaving = self.leaving(entering, direction).ok_or(Unsatisfiable)?;
            self.pivot(leaving, entering);
        }
        Err(Unsatisfiable)
    }

    /// The first restricted row that limits the move of `entering` most.
    fn leaving(&self, entering: Symbol, direction: f64) -> Option<Symbol> {
        let mut best: Option<(f64, Symbol)> = None;
        for (&basic, row) in &self.rows {
            if !basic.restricted() {
                continue;
            }
            let coefficient = row.coefficient(entering) * direction;
            if coefficient < -EPSILON {
                let ratio = row.constant / -coefficient;
                if best.is_none_or(|(least, _)| ratio < least) {
                    best = Some((ratio, basic));
                }
            }
        }
        best.map(|(_, basic)| basic)
    }

    fn pivot(&mut self, leaving: Symbol, entering: Symbol) {
        let Some(mut row) = self.rows.remove(&leaving) else {
            return;
        };
        row.solve_for_pair(leaving, entering);
        self.substitute(entering, &row);
        self.rows.insert(entering, row);
    }

    fn substitute(&mut self, symbol: Symbol, row: &Row) {
        for other in self.rows.values_mut() {
            other.substitute(symbol, row);
        }
        self.objective.substitute(symbol, row);
        if let Some(artificial) = &mut self.artificial {
            artificial.substitute(symbol, row);
        }
    }
}

/// The first symbol whose move lowers `objective`, and the direction of that move: up for a
/// restricted symbol, either way for a variable of the caller.
fn entering(objective: &Row) -> Option<(Symbol, f64)> {
    objective
        .cells
        .iter()
        .find_map(|(&symbol, &coefficient)| match symbol.kind {
            Kind::Dummy => None,
            Kind::External => Some((symbol, -coefficient.signum())),
            Kind::Slack | Kind::Error | Kind::Artificial => {
                (coefficient < -EPSILON).then_some((symbol, 1.0))
            }
        })
}

#[cfg(test)]
mod tests;
