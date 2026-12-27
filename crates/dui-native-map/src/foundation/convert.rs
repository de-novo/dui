//! Select one converter after resolving the rule's exact constants. The caller
//! still owns argument selection, group ordering and source attribution.
use super::fact::{FactUnit, FactValue, Unit};
use super::number::js_text;
use super::reason::Reason;
use super::register::{
    Area, Converted, KindContext, Register, RegisterError, Registered, ValueKind,
};
use super::rules::{Rules, TableError};
use dui_core::source_model as sm;

#[derive(Debug, PartialEq)]
pub enum BuildError {
    Table(TableError),
    Register(RegisterError),
}

pub struct Converter {
    pub rules: Rules,
    pub register: Register,
}

impl Converter {
    pub fn new(areas: &[&'static Area]) -> Result<Converter, BuildError> {
        let rules = Rules::read().map_err(BuildError::Table)?;
        let register = Register::new(areas).map_err(BuildError::Register)?;
        register
            .check(rules.kinds())
            .map_err(BuildError::Register)?;
        Ok(Converter { rules, register })
    }
}

impl Register {
    /// Resolve a declaration from its defining rule and its observed facts.
    /// Group members must arrive together through the group reader.
    pub fn convert_declaration(
        &self,
        value: Option<&FactValue>,
        owner: Option<&str>,
        context: &KindContext<'_>,
    ) -> Option<Converted> {
        let kind = context.rule.kind.as_deref()?;
        match self.kind(kind)? {
            Registered::Selector(reader) => Some((reader.select)(context.rule, owner)),
            Registered::Value(reader) => Some(reader.read(value, context)),
            Registered::Group(_) => None,
        }
    }

    /// Only ordinary values can consume a mapped argument constant.
    pub fn convert_value(
        &self,
        kind: &str,
        value: Option<&FactValue>,
        context: &KindContext<'_>,
    ) -> Option<Converted> {
        let Registered::Value(entry) = self.kind(kind)? else {
            return None;
        };
        Some(entry.read(value, context))
    }
}

impl ValueKind {
    fn read(&self, value: Option<&FactValue>, context: &KindContext<'_>) -> Converted {
        if self.name != "constant"
            && let Some(values) = &context.rule.values
            && let Some(result) = mapped_constant(values, value, context.unit)
        {
            return result;
        }
        (self.convert)(value, context)
    }
}

/// Exact constants take precedence even when a reader needs element context.
pub(crate) fn mapped_constant(
    values: &FactValue,
    value: Option<&FactValue>,
    unit: &FactUnit,
) -> Option<Converted> {
    let key = constant_key(value?, unit)?;
    Some(constant(values.field(&key)?))
}

fn constant_key(value: &FactValue, unit: &FactUnit) -> Option<String> {
    if *unit != FactUnit::None
        && !(*unit == FactUnit::Known(Unit::Dp) && value.number() == Some(0.0))
    {
        return None;
    }
    match value {
        FactValue::Null => Some("null".to_owned()),
        FactValue::Bool(flag) => Some(flag.to_string()),
        FactValue::Text(text) => Some(text.clone()),
        FactValue::Number(number) => Some(js_text(number.value)),
        FactValue::List(_) | FactValue::Record(_) => None,
    }
}

pub(crate) fn constant(meaning: &FactValue) -> Converted {
    match meaning {
        FactValue::Text(text) => Converted::Value(sm::StyleValue::Keyword {
            value: text.clone(),
        }),
        FactValue::Number(number) => Converted::Value(sm::StyleValue::Number {
            value: number.value,
        }),
        FactValue::Null | FactValue::Bool(_) | FactValue::List(_) | FactValue::Record(_) => {
            serde_json::from_value(meaning.to_json()).map_or(
                Converted::Unconverted(Reason::UnresolvedValue),
                Converted::Value,
            )
        }
    }
}
