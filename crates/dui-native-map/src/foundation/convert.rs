//! One element's resolved facts as the model's style (convertNativeStyles of style-facts.mjs).
//! The caller owns element identity, modifier order, resource resolution and source locations.

use super::fact::{FactUnit, FactValue, NativeFact, Unit};
use super::number::js_text;
use super::reason::Reason;
use super::register::{Area, Converted, KindContext, NotPorted, Register, RegisterError, Registered};
use super::rules::{Rule, Rules, TableError};
use dui_core::source_model as sm;
use serde::Serialize;

/// A declaration the element's facts make, with its place among them.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleWrite {
    pub style: sm::StyleDeclaration,
    pub precedence: f64,
    pub input: String,
    pub index: usize,
}

/// A fact that makes no declaration, and why.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleGap {
    pub unresolved_style: sm::UnresolvedStyle,
    pub input: String,
    pub index: usize,
    /// The part of the converter that would convert it is not in Rust yet.
    #[serde(skip)]
    pub not_ported: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum StyleResult {
    Write(StyleWrite),
    Gap(StyleGap),
}

#[derive(Debug, PartialEq)]
pub enum BuildError {
    Table(TableError),
    Register(RegisterError),
}

/// The tables and the register, read and checked once.
pub struct Converter {
    rules: Rules,
    register: Register,
}

/// The parts of the foundation itself that are not in Rust yet, by the name its gaps give.
const FOUNDATION: &str = "foundation";

impl Converter {
    pub fn new(areas: &[&'static Area], not_ported: &'static [NotPorted]) -> Result<Converter, BuildError> {
        let rules = Rules::read().map_err(BuildError::Table)?;
        let register = Register::new(areas, not_ported).map_err(BuildError::Register)?;
        register.check(rules.kinds()).map_err(BuildError::Register)?;
        Ok(Converter { rules, register })
    }

    /// The declarations and gaps of one element's facts, each with the place of its fact.
    pub fn convert_native_styles(&self, facts: &[NativeFact]) -> Vec<StyleResult> {
        facts.iter().enumerate().flat_map(|(index, fact)| self.convert(fact, index)).collect()
    }

    fn convert(&self, fact: &NativeFact, index: usize) -> Vec<StyleResult> {
        let input = fact.input();
        let rule = self.rules.rule(&input);
        let gap = |reason: Reason| vec![gap_of(fact, &input, index, reason)];
        let not_ported = |kind: &str, area: &'static str| gap(Reason::NotPortedYet { kind: kind.to_owned(), area });
        if let Some(problem) = &fact.problem {
            if rule.is_some_and(|rule| rule.keep_unresolved == Some(true)) {
                return not_ported("keepUnresolved", FOUNDATION);
            }
            return gap(Reason::Problem(problem.clone()));
        }
        let Some(rule) = rule else {
            return match self.rules.unconverted(&input) {
                Some(why) => gap(Reason::NotConverted(why.to_owned())),
                None => not_ported("inputs", FOUNDATION),
            };
        };
        if rule.context.is_some() {
            return not_ported("context", FOUNDATION);
        }
        if rule.writes.is_some() {
            return not_ported("writes", FOUNDATION);
        }
        if rule.part.is_some() {
            return not_ported("groups", FOUNDATION);
        }
        let (Some(kind), Some(property)) = (rule.kind.as_deref(), rule.property.as_deref()) else {
            return not_ported("writes", FOUNDATION);
        };
        let converted = match self.register.kind(kind) {
            Some(Registered::NotPorted(entry)) => return not_ported(kind, entry.area),
            Some(Registered::Group(_)) => return not_ported("groups", FOUNDATION),
            Some(Registered::Value(value_kind)) => constant(rule, fact).unwrap_or_else(|| {
                let context = KindContext { platform: &fact.platform, unit: &fact.unit, rule };
                (value_kind.convert)(fact.value.as_ref(), &context)
            }),
            None => return not_ported(kind, FOUNDATION),
        };
        match converted {
            Converted::Nothing => Vec::new(),
            Converted::Value(value) => match write_of(fact, &input, index, rule, property, value) {
                Some(write) => vec![write],
                None => not_ported(&format!("property {property}"), FOUNDATION),
            },
            Converted::Writes(_) => not_ported("writes", FOUNDATION),
            Converted::Unconverted(reason) => self.failed(fact, &input, index, rule, reason),
        }
    }

    fn failed(&self, fact: &NativeFact, input: &str, index: usize, rule: &Rule, reason: Reason) -> Vec<StyleResult> {
        let shaped = matches!(fact.value, Some(FactValue::Record(_) | FactValue::List(_)));
        let reason = match reason {
            // A record or list may hold a shape whose gap an area words.
            Reason::UnresolvedValue if shaped => Reason::NotPortedYet { kind: "gaps".to_owned(), area: "drawing" },
            Reason::UnresolvedValue if rule.keep_unresolved == Some(true) => {
                Reason::NotPortedYet { kind: "keepUnresolved".to_owned(), area: FOUNDATION }
            }
            other => other,
        };
        vec![gap_of(fact, input, index, reason)]
    }
}

/// A constant of the rule's platform by its name or value, which any kind may list. A length
/// of 0 is the same number with and without its unit.
fn constant(rule: &Rule, fact: &NativeFact) -> Option<Converted> {
    let values = rule.values.as_ref()?;
    let zero_dp = fact.unit == FactUnit::Known(Unit::Dp) && fact.value.as_ref().and_then(FactValue::number) == Some(0.0);
    if !(fact.unit == FactUnit::None || zero_dp) {
        return None;
    }
    let key = match fact.value.as_ref()? {
        FactValue::Null => "null".to_owned(),
        FactValue::Bool(flag) => flag.to_string(),
        FactValue::Text(text) => text.clone(),
        FactValue::Number(number) if number.value.is_finite() => js_text(number.value),
        FactValue::Number(_) | FactValue::List(_) | FactValue::Record(_) => return None,
    };
    let meaning = values.field(&key)?;
    Some(match meaning {
        FactValue::Text(text) => Converted::Value(sm::StyleValue::Keyword { value: text.clone() }),
        FactValue::Number(number) => Converted::Value(sm::StyleValue::Number { value: number.value }),
        FactValue::Null | FactValue::Bool(_) | FactValue::List(_) | FactValue::Record(_) => {
            match serde_json::from_value::<sm::StyleValue>(meaning.to_json()) {
                Ok(value) => Converted::Value(value),
                Err(_) => Converted::Unconverted(Reason::NotPortedYet { kind: "constant".to_owned(), area: FOUNDATION }),
            }
        }
    })
}

fn write_of(fact: &NativeFact, input: &str, index: usize, rule: &Rule, property: &str, value: sm::StyleValue) -> Option<StyleResult> {
    let property: sm::StyleProperty = serde_json::from_value(serde_json::Value::String(property.to_owned())).ok()?;
    let style = sm::StyleDeclaration {
        property,
        value,
        important: None,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: fact.from.clone(),
    };
    Some(StyleResult::Write(StyleWrite { style, precedence: rule.precedence.unwrap_or(0.0), input: input.to_owned(), index }))
}

fn gap_of(fact: &NativeFact, input: &str, index: usize, reason: Reason) -> StyleResult {
    let not_ported = matches!(reason, Reason::NotPortedYet { .. });
    let unresolved_style = sm::UnresolvedStyle {
        css_property: None,
        syntax: fact.from.syntax,
        text: fact.from.text.clone(),
        reason: reason.to_string(),
        location: fact.from.location.clone(),
    };
    StyleResult::Gap(StyleGap { unresolved_style, input: input.to_owned(), index, not_ported })
}
