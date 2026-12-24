//! Solve the constraints of the children of one constraint layout with the Cassowary
//! simplex solver of [`super::simplex`].
//!
//! Every child has a left, top, width and height in the content box of the parent. Its
//! measured size stays unless constraints change it, with the Auto Layout defaults: content
//! hugging at priority 250 and compression resistance at 750. A size the style fixes is
//! required. A child no rule places on an axis stays at the start of that axis, where
//! Android ConstraintLayout draws an unconstrained view, and is reported as ambiguous. A
//! required rule that cannot hold together with the others is left out and reported. Where
//! rules leave several layouts equally good, which Auto Layout leaves undefined, the solver
//! takes the same one every time: the first it reaches with the variables in model order.

use std::collections::BTreeMap;

use super::simplex::{Expression, Operator, Solver, Strength, Variable};

use super::super::placed_children::Frame;
use super::grammar::{Attribute, Chain, ChainStyle, Relation, Rule, Target};

pub(in crate::engine) const UNSATISFIABLE: &str =
    "an edge constraint cannot hold together with the required ones; it is left out";
pub(in crate::engine) const AMBIGUOUS_X: &str =
    "no edge constraint places the box horizontally; it stays at the start edge";
pub(in crate::engine) const AMBIGUOUS_Y: &str =
    "no edge constraint places the box vertically; it stays at the top edge";
pub(in crate::engine) const UNKNOWN_TARGET: &str =
    "an edge constraint names a box that is not a child of the same constraint layout";
pub(in crate::engine) const NO_BASELINE: &str =
    "an edge constraint reads the baseline of a box without text; it is left out";

/// How strongly a box keeps to its measured width, then height: against growing past it
/// (content hugging) and against shrinking below it (compression resistance).
#[derive(Clone, Copy, Debug)]
pub(super) struct Keeps {
    pub(super) hugging: [f64; 2],
    pub(super) resistance: [f64; 2],
}

impl Default for Keeps {
    fn default() -> Self {
        Self {
            hugging: [250.0; 2],
            resistance: [750.0; 2],
        }
    }
}

/// A child as measured with its content.
#[derive(Clone, Debug)]
pub(super) struct Child {
    pub(super) id: String,
    pub(super) rtl: bool,
    pub(super) size: [f64; 2],
    /// Whether the style fixes the width, then the height.
    pub(super) fixed: [bool; 2],
    pub(super) keeps: Keeps,
    /// The first baseline below the top of the box.
    pub(super) baseline: Option<f64>,
    pub(super) rules: Vec<Rule>,
}

#[derive(Clone, Copy)]
struct Vars {
    left: Variable,
    top: Variable,
    width: Variable,
    height: Variable,
}

struct System<'a> {
    solver: Solver,
    vars: Vec<Vars>,
    children: &'a [Child],
    index: BTreeMap<&'a str, usize>,
    content: [f64; 2],
    reasons: Vec<(usize, &'static str)>,
}

/// The frames of `children` in a content box of `content` (width, height), and the
/// reasons per child that something was left out or not decided.
pub(super) fn solve(
    content: [f64; 2],
    chains: &[Chain],
    children: &[Child],
) -> (Vec<Frame>, Vec<(usize, &'static str)>) {
    let mut solver = Solver::new();
    let vars = children
        .iter()
        .map(|_| Vars {
            left: solver.variable(),
            top: solver.variable(),
            width: solver.variable(),
            height: solver.variable(),
        })
        .collect();
    let mut system = System {
        solver,
        vars,
        children,
        index: children
            .iter()
            .enumerate()
            .map(|(at, child)| (child.id.as_str(), at))
            .collect(),
        content,
        reasons: Vec::new(),
    };
    for at in 0..children.len() {
        system.sizes(at);
    }
    let chained = system.chains(chains);
    for (at, child) in children.iter().enumerate() {
        for rule in &child.rules {
            system.rule(at, rule);
        }
        system.unplaced(at, &chained);
    }
    let frames = system
        .vars
        .iter()
        .map(|vars| Frame {
            x: system.solver.value(vars.left),
            y: system.solver.value(vars.top),
            width: system.solver.value(vars.width),
            height: system.solver.value(vars.height),
        })
        .collect();
    (frames, system.reasons)
}

fn strength(priority: f64) -> Strength {
    if priority >= 1000.0 {
        Strength::Required
    } else {
        Strength::Weight(priority)
    }
}

fn var(variable: Variable, factor: f64) -> (Variable, f64) {
    (variable, factor)
}

impl System<'_> {
    fn add(&mut self, at: usize, expression: Expression, op: Operator, priority: f64) {
        if self
            .solver
            .add(&expression, op, strength(priority))
            .is_err()
        {
            self.reasons.push((at, UNSATISFIABLE));
        }
    }

    /// The measured size, kept with Auto Layout's hugging and compression priorities.
    fn sizes(&mut self, at: usize) {
        let vars = self.vars[at];
        let child = &self.children[at];
        for (axis, variable) in [vars.width, vars.height].into_iter().enumerate() {
            let size = child.size[axis];
            let minus = |constant: f64| Expression::new(vec![var(variable, 1.0)], -constant);
            self.add(at, minus(0.0), Operator::GreaterOrEqual, 1000.0);
            if child.fixed[axis] {
                self.add(at, minus(size), Operator::Equal, 1000.0);
            } else {
                self.add(
                    at,
                    minus(size),
                    Operator::LessOrEqual,
                    child.keeps.hugging[axis],
                );
                self.add(
                    at,
                    minus(size),
                    Operator::GreaterOrEqual,
                    child.keeps.resistance[axis],
                );
            }
        }
    }

    /// The terms and constant of an attribute of `target` as seen from child `at`.
    fn attribute(
        &mut self,
        at: usize,
        target: &Target,
        attribute: Attribute,
    ) -> Option<Expression> {
        let rtl = self.children[at].rtl;
        let of = match target {
            Target::Parent => return Some(self.parent(attribute)),
            Target::Itself => at,
            Target::Sibling(id) => match self.index.get(id.as_str()) {
                Some(&sibling) => sibling,
                None => {
                    self.reasons.push((at, UNKNOWN_TARGET));
                    return None;
                }
            },
        };
        let vars = self.vars[of];
        let terms = |pairs: &[(Variable, f64)]| {
            pairs
                .iter()
                .map(|&(variable, factor)| var(variable, factor))
                .collect()
        };
        Some(match attribute {
            Attribute::Left => Expression::new(terms(&[(vars.left, 1.0)]), 0.0),
            Attribute::Right => Expression::new(terms(&[(vars.left, 1.0), (vars.width, 1.0)]), 0.0),
            // Start and end are measured from the start edge, as Auto Layout's leading and
            // trailing are: in right-to-left text they grow to the left.
            Attribute::Start if rtl => Expression::new(
                terms(&[(vars.left, -1.0), (vars.width, -1.0)]),
                self.content[0],
            ),
            Attribute::End if rtl => Expression::new(terms(&[(vars.left, -1.0)]), self.content[0]),
            Attribute::Start => Expression::new(terms(&[(vars.left, 1.0)]), 0.0),
            Attribute::End => Expression::new(terms(&[(vars.left, 1.0), (vars.width, 1.0)]), 0.0),
            Attribute::CenterX => {
                Expression::new(terms(&[(vars.left, 1.0), (vars.width, 0.5)]), 0.0)
            }
            Attribute::Top => Expression::new(terms(&[(vars.top, 1.0)]), 0.0),
            Attribute::Bottom => {
                Expression::new(terms(&[(vars.top, 1.0), (vars.height, 1.0)]), 0.0)
            }
            Attribute::CenterY => {
                Expression::new(terms(&[(vars.top, 1.0), (vars.height, 0.5)]), 0.0)
            }
            Attribute::Width => Expression::new(terms(&[(vars.width, 1.0)]), 0.0),
            Attribute::Height => Expression::new(terms(&[(vars.height, 1.0)]), 0.0),
            Attribute::Baseline => match self.children[of].baseline {
                Some(offset) => Expression::new(terms(&[(vars.top, 1.0)]), offset),
                None => {
                    self.reasons.push((at, NO_BASELINE));
                    return None;
                }
            },
        })
    }

    /// The parent's content box, whose start is at 0. Its start and end are measured from
    /// the start edge, as a child's are.
    fn parent(&self, attribute: Attribute) -> Expression {
        let [width, height] = self.content;
        Expression::constant(match attribute {
            Attribute::Left | Attribute::Start | Attribute::Top | Attribute::Baseline => 0.0,
            Attribute::Right | Attribute::End | Attribute::Width => width,
            Attribute::CenterX => width / 2.0,
            Attribute::Bottom | Attribute::Height => height,
            Attribute::CenterY => height / 2.0,
        })
    }

    fn rule(&mut self, at: usize, rule: &Rule) {
        let Some(mut expression) = self.attribute(at, &Target::Itself, rule.attribute) else {
            return;
        };
        expression.constant -= rule.constant;
        for term in &rule.terms {
            let Some(other) = self.attribute(at, &term.target, term.attribute) else {
                return;
            };
            for (variable, coefficient) in other.terms {
                expression
                    .terms
                    .push(var(variable, -coefficient * term.factor));
            }
            expression.constant -= other.constant * term.factor;
        }
        let op = match rule.relation {
            Relation::Equal => Operator::Equal,
            Relation::AtMost => Operator::LessOrEqual,
            Relation::AtLeast => Operator::GreaterOrEqual,
        };
        self.add(at, expression, op, rule.priority);
    }

    /// Chains: the gaps of one chain are one variable. Returns the children each chain
    /// places, horizontally then vertically.
    fn chains(&mut self, chains: &[Chain]) -> [Vec<usize>; 2] {
        let mut placed = [Vec::new(), Vec::new()];
        for chain in chains {
            let members: Option<Vec<usize>> = chain
                .ids
                .iter()
                .map(|id| self.index.get(id.as_str()).copied())
                .collect();
            let Some(members) = members else {
                for id in &chain.ids {
                    if let Some(&at) = self.index.get(id.as_str()) {
                        self.reasons.push((at, UNKNOWN_TARGET));
                    }
                }
                continue;
            };
            self.chain(chain, &members);
            placed[usize::from(!chain.horizontal)].extend(members);
        }
        placed
    }

    fn chain(&mut self, chain: &Chain, members: &[usize]) {
        let gap = self.solver.variable();
        let axis = usize::from(!chain.horizontal);
        let start = |vars: Vars| -> (Variable, Variable) {
            if chain.horizontal {
                (vars.left, vars.width)
            } else {
                (vars.top, vars.height)
            }
        };
        let (first, last) = (members[0], members[members.len() - 1]);
        let outer = self.solver.variable();
        // The room before the first box and after the last one.
        let (before, after) = match chain.style {
            ChainStyle::Spread => (gap, gap),
            ChainStyle::SpreadInside | ChainStyle::Packed => (outer, outer),
        };
        let between = match chain.style {
            ChainStyle::Spread | ChainStyle::SpreadInside => Some(gap),
            ChainStyle::Packed => None,
        };
        let (first_start, _) = start(self.vars[first]);
        let lead = Expression::new(vec![var(first_start, 1.0), var(before, -1.0)], 0.0);
        self.add(first, lead, Operator::Equal, 1000.0);
        for pair in members.windows(2) {
            let (left_start, left_size) = start(self.vars[pair[0]]);
            let (right_start, _) = start(self.vars[pair[1]]);
            let mut room = vec![
                var(right_start, 1.0),
                var(left_start, -1.0),
                var(left_size, -1.0),
            ];
            if let Some(gap) = between {
                room.push(var(gap, -1.0));
            }
            self.add(pair[1], Expression::new(room, 0.0), Operator::Equal, 1000.0);
        }
        let (last_start, last_size) = start(self.vars[last]);
        let tail = Expression::new(
            vec![var(last_start, 1.0), var(last_size, 1.0), var(after, 1.0)],
            -self.content[axis],
        );
        self.add(last, tail, Operator::Equal, 1000.0);
        if chain.style == ChainStyle::SpreadInside {
            let flush = Expression::new(vec![var(outer, 1.0)], 0.0);
            self.add(first, flush, Operator::Equal, 1000.0);
        }
    }

    /// Report a child that nothing places on an axis, and keep it at the start there.
    fn unplaced(&mut self, at: usize, chained: &[Vec<usize>; 2]) {
        let rules = &self.children[at].rules;
        let vars = self.vars[at];
        for (axis, variable, reason) in [(0, vars.left, AMBIGUOUS_X), (1, vars.top, AMBIGUOUS_Y)] {
            let placed = chained[axis].contains(&at)
                || rules.iter().any(|rule| {
                    if axis == 0 {
                        rule.attribute.horizontal()
                    } else {
                        rule.attribute.vertical()
                    }
                });
            if !placed {
                self.reasons.push((at, reason));
                let start = Expression::new(vec![var(variable, 1.0)], 0.0);
                self.add(at, start, Operator::Equal, 1.0);
            }
        }
    }
}
