//! Math functions computed against the font and container sizes of an element.

use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::calculation;
use sm::LengthExpressionNode as Node;

/// References a length calculation can resolve against at computed-value time.
/// Any basis left `None` keeps its terms symbolic, per CSS Values and Units 4
/// §10.11: a math function is computed only to the extent possible.
#[derive(Clone, Copy, Debug)]
pub(super) struct ComputedMathContext {
    /// The font size `em` resolves against: the parent font for `font-size`
    /// itself, the element's own font for every other property.
    pub(super) em_px: Option<f64>,
    /// The basis a percentage resolves against. Most length properties keep
    /// percentages symbolic at computed-value time because their basis is the
    /// containing block, which is layout information. Font-relative consumers
    /// pass the reference font size instead.
    pub(super) percent_px: Option<f64>,
    pub(super) root_px: Option<f64>,
    pub(super) viewport: Option<Viewport>,
}

/// A number with the powers of the units it is counted in.
#[derive(Clone, Copy, Debug)]
pub(super) struct Quantity {
    value: f64,
    length_power: i32,
    percent_power: i32,
}

impl Quantity {
    fn new(value: f64, length_power: i32, percent_power: i32) -> Self {
        Self {
            value: normalize_math_zero(value),
            length_power,
            percent_power,
        }
    }

    fn scalar(value: f64) -> Self {
        Self::new(value, 0, 0)
    }

    fn length(value: f64) -> Self {
        Self::new(value, 1, 0)
    }

    fn percentage(value: f64) -> Self {
        Self::new(value, 0, 1)
    }

    fn with_value(self, value: f64) -> Self {
        Self::new(value, self.length_power, self.percent_power)
    }

    fn unit_powers(self) -> (i32, i32) {
        (self.length_power, self.percent_power)
    }

    /// The unit a literal of this quantity has: `None` outside for a quantity no literal
    /// can express, `None` inside for a plain number.
    fn literal_unit(self) -> Option<Option<sm::LengthUnit>> {
        match self.unit_powers() {
            (0, 0) => Some(None),
            (1, 0) => Some(Some(sm::LengthUnit::Px)),
            (0, 1) => Some(Some(sm::LengthUnit::Percent)),
            _ => None,
        }
    }

    fn as_node(self) -> Option<Node> {
        let value = self.value;
        Some(match self.literal_unit()? {
            Some(unit) => Node::dimension(value, unit),
            None => Node::number(value),
        })
    }

    /// The quantity as one length or percentage, the result of a whole calculation.
    pub(super) fn as_length(self) -> Option<sm::Length> {
        let unit = self.literal_unit()??;
        let value = calculation::result_within(self.value, calculation::LENGTH_LIMIT);
        Some(sm::Length { value, unit })
    }
}

/// One evaluated node: either a number with its unit signature, or a partially
/// simplified symbolic node for the parts whose basis is unproven.
#[derive(Clone, Debug)]
pub(super) enum ComputedMath {
    Numeric(Quantity),
    Symbolic(Node),
}

impl ComputedMath {
    fn quantity(&self) -> Option<Quantity> {
        match self {
            ComputedMath::Numeric(quantity) => Some(*quantity),
            ComputedMath::Symbolic(_) => None,
        }
    }

    pub(super) fn is_percentage(&self) -> bool {
        (self.quantity()).is_some_and(|quantity| quantity.unit_powers() == (0, 1))
    }

    /// Re-embed a numeric outcome as a node inside a symbolic parent. Only the
    /// unit signatures a dimension or number literal can express are
    /// representable; anything else means the partial simplification cannot be
    /// written down faithfully and the original subtree must be kept.
    fn as_node(&self) -> Option<Node> {
        match self {
            ComputedMath::Numeric(quantity) => quantity.as_node(),
            ComputedMath::Symbolic(node) => Some(node.clone()),
        }
    }

    fn negate(self) -> Self {
        match self {
            ComputedMath::Numeric(operand) => {
                ComputedMath::Numeric(operand.with_value(-operand.value))
            }
            ComputedMath::Symbolic(inner) => ComputedMath::Symbolic(Node::Negate {
                value: Box::new(inner),
            }),
        }
    }

    fn invert(self) -> Self {
        match self {
            ComputedMath::Numeric(operand) => ComputedMath::Numeric(Quantity {
                value: 1.0 / operand.value,
                length_power: -operand.length_power,
                percent_power: -operand.percent_power,
            }),
            ComputedMath::Symbolic(inner) => ComputedMath::Symbolic(Node::Invert {
                value: Box::new(inner),
            }),
        }
    }
}

fn normalize_math_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

/// The quantities of `operands` when all are known and count in the same units.
fn same_type(operands: &[ComputedMath]) -> Option<(Quantity, Vec<Quantity>)> {
    let quantities: Option<Vec<Quantity>> = operands.iter().map(ComputedMath::quantity).collect();
    let mut quantities = quantities?.into_iter();
    let first = quantities.next()?;
    let rest: Vec<Quantity> = quantities.collect();
    rest.iter()
        .all(|next| next.unit_powers() == first.unit_powers())
        .then_some((first, rest))
}

fn nodes(operands: &[ComputedMath]) -> Option<Vec<Node>> {
    operands.iter().map(ComputedMath::as_node).collect()
}

/// A sum, minimum or maximum. `None` when the simplified operands cannot be written down.
fn fold(
    operands: &[ComputedMath],
    combine: fn(f64, f64) -> f64,
    node: fn(Vec<Node>) -> Node,
) -> Option<ComputedMath> {
    if let Some((first, rest)) = same_type(operands) {
        let value = (rest.iter()).fold(first.value, |total, next| combine(total, next.value));
        return Some(ComputedMath::Numeric(first.with_value(value)));
    }
    Some(ComputedMath::Symbolic(node(nodes(operands)?)))
}

/// Known factors multiply through; scalars never change the units of the others.
fn product(factors: &[ComputedMath]) -> Option<ComputedMath> {
    let known: Option<Vec<Quantity>> = factors.iter().map(ComputedMath::quantity).collect();
    if let Some(known) = known {
        let product = known
            .iter()
            .fold(Quantity::scalar(1.0), |total, next| Quantity {
                value: total.value * next.value,
                length_power: total.length_power + next.length_power,
                percent_power: total.percent_power + next.percent_power,
            });
        return Some(ComputedMath::Numeric(product.with_value(product.value)));
    }
    let mut scalar = None;
    let mut rest = Vec::new();
    for factor in factors {
        match factor.quantity() {
            Some(quantity) if quantity.unit_powers() == (0, 0) => {
                scalar = Some(scalar.unwrap_or(1.0) * quantity.value);
            }
            _ => rest.push(factor.as_node()?),
        }
    }
    match (scalar, rest.as_slice()) {
        (Some(1.0), [only]) => return Some(ComputedMath::Symbolic(only.clone())),
        (Some(scalar), _) if scalar != 1.0 => {
            rest.insert(0, Node::number(normalize_math_zero(scalar)));
        }
        _ => {}
    }
    Some(ComputedMath::Symbolic(Node::Product { factors: rest }))
}

/// CSS Values and Units 4 §10.10: clamp(MIN, VAL, MAX) is max(MIN, min(VAL, MAX)); the
/// minimum wins when the bounds are not ordered.
fn clamp(operands: [ComputedMath; 3]) -> Option<ComputedMath> {
    if let Some((min, rest)) = same_type(&operands)
        && let [preferred, max] = rest.as_slice()
    {
        let value = calculation::between(min.value, preferred.value, max.value);
        return Some(ComputedMath::Numeric(min.with_value(value)));
    }
    let [min, preferred, max] = operands.map(|operand| operand.as_node().map(Box::new));
    Some(ComputedMath::Symbolic(Node::Clamp {
        min: min?,
        preferred: preferred?,
        max: max?,
    }))
}

/// CSS Values and Units 4 §10.3. A step of zero gives no number, so the calculation stays.
fn round(strategy: sm::RoundStrategy, operands: [ComputedMath; 2]) -> Option<ComputedMath> {
    if let Some((value, rest)) = same_type(&operands)
        && let [step] = rest.as_slice()
        // The basis of a percentage is not known here, and it decides what is whole.
        && value.unit_powers() != (0, 1)
        && step.value != 0.0
    {
        let rounded = strategy.round(value.value, step.value);
        return Some(ComputedMath::Numeric(value.with_value(rounded)));
    }
    let [value, step] = operands.map(|operand| operand.as_node().map(Box::new));
    Some(ComputedMath::Symbolic(Node::Round {
        strategy,
        value: value?,
        step: step?,
    }))
}

impl ComputedMathContext {
    fn dimension(&self, value: f64, unit: sm::LengthUnit) -> ComputedMath {
        use sm::LengthUnit as U;
        let symbolic =
            || ComputedMath::Symbolic(sm::LengthExpressionNode::Dimension { value, unit });
        let px = |v: f64| ComputedMath::Numeric(Quantity::length(v));
        match unit {
            U::Px | U::Dp => px(value),
            U::Pt => px(value * 96.0 / 72.0),
            U::Em => self.em_px.map_or_else(symbolic, |em| px(value * em)),
            U::Rem => self.root_px.map_or_else(symbolic, |root| px(value * root)),
            U::Percent => self.percent_px.map_or_else(
                || ComputedMath::Numeric(Quantity::percentage(value)),
                |reference| px(value * reference / 100.0),
            ),
            U::Vw | U::Svw | U::Lvw | U::Dvw => self
                .viewport
                .map_or_else(symbolic, |vp| px(value * vp.width / 100.0)),
            U::Vh | U::Svh | U::Lvh | U::Dvh => self
                .viewport
                .and_then(|vp| vp.height)
                .map_or_else(symbolic, |height| px(value * height / 100.0)),
            U::Vmin => self
                .viewport
                .and_then(|vp| vp.height.map(|height| vp.width.min(height)))
                .map_or_else(symbolic, |edge| px(value * edge / 100.0)),
            U::Vmax => self
                .viewport
                .and_then(|vp| vp.height.map(|height| vp.width.max(height)))
                .map_or_else(symbolic, |edge| px(value * edge / 100.0)),
            U::Ch
            | U::Ex
            | U::Cap
            | U::Ic
            | U::Lh
            | U::Rlh
            | U::Rex
            | U::Rch
            | U::Rcap
            | U::Ric
            | U::Sp
            | U::Cqw
            | U::Cqh
            | U::Cqi
            | U::Cqb
            | U::Cqmin
            | U::Cqmax => symbolic(),
        }
    }

    /// Evaluate one math-expression node as far as computed-value-time references
    /// allow. Numeric folding follows the CSS Values and Units 4 §10.9 type algebra:
    /// sums, minima and maxima require one shared unit signature, products scale
    /// signatures, and a percentage never mixes numerically with an absolute length
    /// because the two bases differ.
    pub(super) fn eval(&self, node: &Node, depth: usize) -> ComputedMath {
        if depth > 16 {
            return ComputedMath::Symbolic(node.clone());
        }
        let one = |operand: &Node| self.eval(operand, depth + 1);
        let all = |operands: &[Node]| operands.iter().map(one).collect::<Vec<_>>();
        let simplified = match node {
            Node::Dimension { value, unit } => Some(self.dimension(*value, *unit)),
            Node::Number { value } => Some(ComputedMath::Numeric(Quantity::scalar(*value))),
            Node::Negate { value } => Some(one(value).negate()),
            Node::Invert { value } => Some(one(value).invert()),
            Node::Sum { terms } => fold(
                &all(terms),
                |total, term| total + term,
                |terms| Node::Sum { terms },
            ),
            Node::Min { values } => fold(&all(values), calculation::least, |values| Node::Min {
                values,
            }),
            Node::Max { values } => fold(&all(values), calculation::greatest, |values| Node::Max {
                values,
            }),
            Node::Product { factors } => product(&all(factors)),
            Node::Clamp {
                min,
                preferred,
                max,
            } => clamp([one(min), one(preferred), one(max)]),
            Node::Round {
                strategy,
                value,
                step,
            } => round(*strategy, [one(value), one(step)]),
            // An anchor is known only after in-flow layout, so the calculation stays symbolic.
            Node::Anchor { .. } => None,
        };
        simplified.unwrap_or_else(|| ComputedMath::Symbolic(node.clone()))
    }
}

/// CSS Values and Units 4 §10.11 applied to one length calculation: evaluate
/// the expression against the proven computed-value-time references. A fully
/// numeric absolute result becomes a plain length, a fully numeric percentage
/// stays a percentage (its layout basis is unknown here), and a partially
/// symbolic result stays a length expression with only the unproven terms left
/// symbolic.
pub(super) fn computed_length_expression_value(
    expression: &Node,
    context: &ComputedMathContext,
) -> Option<sm::StyleValue> {
    match context.eval(expression, 0) {
        ComputedMath::Numeric(quantity) => {
            let sm::Length { value, unit } = quantity.as_length()?;
            Some(sm::StyleValue::Length { value, unit })
        }
        ComputedMath::Symbolic(simplified) => {
            (simplified != *expression).then_some(sm::StyleValue::LengthExpression {
                expression: simplified,
            })
        }
    }
}

/// A `clamp()` with each argument computed as far as it is known. With every argument in
/// pixels it collapses to one length (CSS Values and Units 4 §10.10).
fn computed_clamp(declared: [&sm::Length; 3], context: &ComputedMathContext) -> sm::StyleValue {
    let [min, preferred, max] = declared.map(|length| {
        let computed = context.dimension(length.value, length.unit).quantity();
        (computed.and_then(Quantity::as_length)).unwrap_or_else(|| length.clone())
    });
    let in_pixels =
        |length: &sm::Length| length.unit == sm::LengthUnit::Px && length.value.is_finite();
    if [&min, &preferred, &max].into_iter().all(in_pixels) {
        return sm::StyleValue::Length {
            value: calculation::between(min.value, preferred.value, max.value),
            unit: sm::LengthUnit::Px,
        };
    }
    sm::StyleValue::Clamp {
        min,
        preferred,
        max,
    }
}

/// Evaluate the length calculation inside one declaration value against the
/// proven computed-value-time references, rewriting it in place. Only math
/// forms change: plain lengths keep their specified units, and anything whose
/// basis is unproven keeps its symbolic terms.
pub(super) fn evaluate_computed_math_value(
    value: &mut sm::StyleValue,
    context: &ComputedMathContext,
) {
    match value {
        sm::StyleValue::LengthExpression { expression } => {
            if let Some(evaluated) = computed_length_expression_value(expression, context) {
                *value = evaluated;
            }
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => *value = computed_clamp([min, preferred, max], context),
        sm::StyleValue::Token { resolved, .. } => {
            if let Some(inner) = resolved.as_deref_mut() {
                evaluate_computed_math_value(inner, context);
            }
        }
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => {}
    }
}
