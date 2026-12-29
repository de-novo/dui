//! Static values of navigation targets: literal text, conditional branches and dynamic parts.
use super::{
    modules::Graph,
    resolve::Scope,
    text::{before_query, collapse, has_scheme},
    tree::{Field, Kind, NodeId, Tree},
};
use std::rc::Rc;

/// The conditions of the branches around an expression, outermost first.
pub(super) type Conditions = Rc<[Rc<str>]>;

pub(super) fn with(conditions: &Conditions, next: String) -> Conditions {
    conditions.iter().cloned().chain([Rc::from(next)]).collect()
}

pub(super) fn not(condition: &str) -> String {
    format!("!({condition})")
}

pub(super) fn joined(conditions: &Conditions) -> Option<String> {
    (!conditions.is_empty()).then(|| conditions.join(" && "))
}

pub(super) enum Segment {
    Dynamic,
    Text(String),
}

pub(super) enum Goal {
    /// The source text of a target that no rule resolves.
    Dynamic(String),
    /// A URL that leaves the app.
    External,
    Exact(String),
    /// A path with whole segments that only the running app knows, and how reports show it.
    Pattern(String, Vec<Segment>),
}

pub(super) struct Target {
    pub(super) goal: Goal,
    pub(super) conditions: Conditions,
}

/// What a string argument of a navigation call means.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Meaning {
    Path,
    ScreenName,
}

impl Meaning {
    pub(super) fn exact(self, text: String) -> Goal {
        if self == Self::Path && has_scheme(&text) {
            Goal::External
        } else {
            Goal::Exact(text)
        }
    }
}

/// Work left while text is joined from left to right.
enum Step {
    Text(String),
    Value(Scope, Option<NodeId>),
    /// The right side of `+`. It is read even when the left side has no static value, so that
    /// both sides report a module that cannot be parsed.
    Right(Scope, Option<NodeId>),
    /// The left side of the enclosing `+` had no static value.
    Unknown,
}

impl Graph {
    /// The text that an expression always has.
    pub(super) fn literal(&self, scope: &Scope, expr: Option<NodeId>) -> Option<String> {
        let mut text = String::new();
        let mut steps = vec![Step::Value(scope.clone(), expr)];
        while let Some(step) = steps.pop() {
            let known = match step {
                Step::Text(part) => {
                    text.push_str(&part);
                    Some(())
                }
                Step::Unknown => None,
                Step::Value(scope, expr) | Step::Right(scope, expr) => {
                    self.literal_step(scope, expr, &mut steps)
                }
            };
            if known.is_some() {
                continue;
            }
            loop {
                match steps.pop()? {
                    Step::Right(scope, expr) => {
                        steps.extend([Step::Unknown, Step::Value(scope, expr)]);
                        break;
                    }
                    Step::Text(_) | Step::Value(..) | Step::Unknown => {}
                }
            }
        }
        Some(text)
    }

    fn literal_step(
        &self,
        scope: Scope,
        expr: Option<NodeId>,
        steps: &mut Vec<Step>,
    ) -> Option<()> {
        let module = scope.module.clone();
        let tree = &module.tree;
        let expr = tree.unwrap(expr)?;
        if let Some(text) = tree.string(Some(expr)) {
            steps.push(Step::Text(text.to_owned()));
        } else if tree.is(expr, Kind::TemplateExpression) {
            let (head, spans) = template(tree, expr)?;
            for (value, literal) in spans.into_iter().rev() {
                steps.push(Step::Text(literal));
                steps.push(Step::Value(scope.clone(), value));
            }
            steps.push(Step::Text(head));
        } else if tree.binary_operator(expr) == Some(Kind::PlusToken) {
            steps.push(Step::Right(scope.clone(), tree.one(expr, Field::Right)));
            steps.push(Step::Value(scope, tree.one(expr, Field::Left)));
        } else {
            let (scope, value) = self.constant(&scope, expr)?;
            steps.push(Step::Value(scope, Some(value)));
        }
        Some(())
    }

    /// Every target that the branches of an expression can give, in source order.
    pub(super) fn targets(
        &self,
        scope: &Scope,
        expr: Option<NodeId>,
        conditions: &Conditions,
        meaning: Meaning,
    ) -> Vec<Target> {
        let mut found = Vec::new();
        let mut open = vec![(scope.clone(), expr, conditions.clone())];
        while let Some((scope, expr, conditions)) = open.pop() {
            let module = scope.module.clone();
            let tree = &module.tree;
            let Some(expr) = tree.unwrap(expr) else {
                let goal = Goal::Dynamic("<empty>".to_owned());
                found.push(Target { goal, conditions });
                continue;
            };
            if tree.is(expr, Kind::ConditionalExpression) {
                let test = tree
                    .one(expr, Field::Condition)
                    .map_or_else(String::new, |test| collapse(&tree.source(test), 80));
                open.push((
                    scope.clone(),
                    tree.one(expr, Field::WhenFalse),
                    with(&conditions, not(&test)),
                ));
                open.push((
                    scope,
                    tree.one(expr, Field::WhenTrue),
                    with(&conditions, test),
                ));
                continue;
            }
            if meaning == Meaning::Path
                && tree.is(expr, Kind::ObjectLiteralExpression)
                && let Some(path) = tree.member(Some(expr), "pathname")
            {
                open.push((scope, Some(path), conditions));
                continue;
            }
            let goal = match meaning {
                Meaning::Path => self.path(&scope, expr),
                Meaning::ScreenName => self
                    .literal(&scope, Some(expr))
                    .map(|text| meaning.exact(text)),
            };
            if goal.is_none()
                && (tree.is(expr, Kind::Identifier)
                    || tree.is(expr, Kind::PropertyAccessExpression))
                && let Some((scope, value)) = self.constant(&scope, expr)
            {
                open.push((scope, Some(value), conditions));
                continue;
            }
            let goal = goal.unwrap_or_else(|| Goal::Dynamic(collapse(&tree.source(expr), 160)));
            found.push(Target { goal, conditions });
        }
        found
    }

    fn path(&self, scope: &Scope, expr: NodeId) -> Option<Goal> {
        let tree = &scope.module.tree;
        if tree.is(expr, Kind::TemplateExpression) {
            return self.template_path(scope, expr);
        }
        let text = match tree.string(Some(expr)) {
            Some(text) => text.to_owned(),
            None if tree.binary_operator(expr) == Some(Kind::PlusToken) => {
                self.literal(scope, Some(expr))?
            }
            None => return None,
        };
        Some(Meaning::Path.exact(text))
    }

    fn template_path(&self, scope: &Scope, expr: NodeId) -> Option<Goal> {
        const UNKNOWN: &str = "\0DYN\0";
        let tree = &scope.module.tree;
        let (mut built, spans) = template(tree, expr)?;
        let mut is_dynamic = false;
        for (value, literal) in spans {
            let value = self.literal(scope, value);
            is_dynamic |= value.is_none();
            built.push_str(value.as_deref().unwrap_or(UNKNOWN));
            built.push_str(&literal);
        }
        if has_scheme(&built) {
            return Some(Goal::External);
        }
        let path = before_query(&built);
        if !is_dynamic {
            return Some(Goal::Exact(path.to_owned()));
        }
        if !path.starts_with('/') {
            return None;
        }
        let mut shown = String::new();
        let mut segments = Vec::new();
        for part in path.split('/').filter(|part| !part.is_empty()) {
            shown.push('/');
            if part == UNKNOWN {
                shown.push_str(":param");
                segments.push(Segment::Dynamic);
            } else if part.contains(UNKNOWN) {
                return None;
            } else {
                shown.push_str(part);
                segments.push(Segment::Text(part.to_owned()));
            }
        }
        segments
            .iter()
            .any(|segment| matches!(segment, Segment::Text(_)))
            .then_some(Goal::Pattern(shown, segments))
    }
}

/// The expression of each `${…}` with the text after it.
type Spans = Vec<(Option<NodeId>, String)>;

/// The first text of a template and its spans.
/// `None` when the compiler could not give one of the texts.
pub(super) fn template(tree: &Tree, template: NodeId) -> Option<(String, Spans)> {
    let text = |part: Option<NodeId>| tree.text(part?).map(str::to_owned);
    let spans = tree
        .many(template, Field::TemplateSpans)
        .iter()
        .map(|span| {
            let literal = text(tree.one(*span, Field::Literal))?;
            Some((tree.one(*span, Field::Expression), literal))
        })
        .collect::<Option<Spans>>()?;
    Some((text(tree.one(template, Field::Head))?, spans))
}
