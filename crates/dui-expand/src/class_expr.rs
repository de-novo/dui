//! Conservative finite evaluation of class expressions. The evaluator never guesses an
//! opaque runtime value; it only unions finite source arms and keeps opaque tails open.

mod parse;
mod parsed;
mod text;
mod utilities;

use crate::expander::state::Expander;
use crate::runtime::js_value::{runtime_string, truthy};
use crate::runtime::value::{ClassText, Eval, RuntimeValue, Scope};
use dui_core::source_model as sm;
use parse::parse_finite;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use text::MAX_ALTERNATIVES;
use utilities::merge_class_list_alternative;

pub(crate) fn is_class_prop(name: &str) -> bool {
    name == "class" || name == "className" || name.ends_with("ClassName")
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Use {
    ClassItem,
    Concat,
}

fn scalar(value: &RuntimeValue, use_: Use) -> Option<String> {
    match value {
        RuntimeValue::String(text) => Some(text.clone()),
        RuntimeValue::Number(_) => runtime_string(value),
        RuntimeValue::Bool(value) => match use_ {
            Use::ClassItem => Some(String::new()),
            _ => Some(value.to_string()),
        },
        RuntimeValue::Null => match use_ {
            Use::ClassItem => Some(String::new()),
            Use::Concat => Some("null".into()),
        },
        RuntimeValue::Undefined => match use_ {
            Use::ClassItem => Some(String::new()),
            Use::Concat => Some("undefined".into()),
        },
        RuntimeValue::Unknown
        | RuntimeValue::Array(_)
        | RuntimeValue::LocalArray(_)
        | RuntimeValue::LocalMap(_)
        | RuntimeValue::Object(_)
        | RuntimeValue::NodeContent(_)
        | RuntimeValue::FunctionContent(_)
        | RuntimeValue::PureFunction(_) => None,
    }
}

/// What the left side of `&&` adds when it is falsey. In a class-item context every falsey
/// result collapses to the empty class contribution. In concatenation falsey JavaScript values
/// still have a finite set of string conversions.
fn falsey_class_text(class_item: bool) -> ClassText {
    if class_item {
        return ClassText::empty();
    }
    let mut out = ClassText::unknown();
    for falsey in ["", "0", "NaN", "false", "null", "undefined"] {
        out = out.union(&ClassText::literal(falsey));
    }
    out.open = false;
    out
}

impl<'a> Expander<'a> {
    pub(super) fn class_from_eval(&mut self, value: Eval, use_: Use) -> ClassText {
        if !value.known {
            return ClassText::unknown();
        }
        scalar(&value.value, use_).map_or_else(ClassText::unknown, ClassText::literal)
    }

    pub(crate) fn eval_class_text(
        &mut self,
        expr: &sm::Expr,
        scope: &Scope,
        use_: bool,
        budget: &mut usize,
    ) -> ClassText {
        if *budget == 0 {
            return ClassText::unknown();
        }
        *budget -= 1;
        let item_use = if use_ { Use::ClassItem } else { Use::Concat };
        match expr {
            sm::Expr::Literal { value } => self.class_from_eval(
                Eval::known(crate::runtime::json::json_runtime(value)),
                item_use,
            ),
            sm::Expr::Undefined => {
                self.class_from_eval(Eval::known(RuntimeValue::Undefined), item_use)
            }
            sm::Expr::Slot { slot, path } if path.is_empty() => {
                if let Some(value) = scope.class_slots.get(slot) {
                    return value.clone();
                }
                let value = self.eval_expr(expr, scope, None, budget);
                self.class_from_eval(value, item_use)
            }
            sm::Expr::Array { items } => {
                let mut out = ClassText::empty();
                for item in items {
                    out = out.join_classes(&self.eval_class_text(item, scope, true, budget));
                }
                out
            }
            sm::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let condition_value = self.eval_expr(condition, scope, None, budget);
                if condition_value.known {
                    return self.eval_class_text(
                        if truthy(&condition_value.value) {
                            consequent
                        } else {
                            alternate
                        },
                        scope,
                        use_,
                        budget,
                    );
                }
                let yes = self.eval_class_text(consequent, scope, use_, budget);
                let no = self.eval_class_text(alternate, scope, use_, budget);
                yes.union(&no)
            }
            sm::Expr::Binary {
                operator,
                left,
                right,
            } if operator == "+" => {
                let left = self.eval_class_text(left, scope, false, budget);
                let right = self.eval_class_text(right, scope, false, budget);
                left.concat(&right)
            }
            sm::Expr::Binary {
                operator,
                left,
                right,
            } if operator == "&&" => {
                let left = self.eval_expr(left, scope, None, budget);
                if left.known && !truthy(&left.value) {
                    return self.class_from_eval(left, item_use);
                }
                let right = self.eval_class_text(right, scope, use_, budget);
                if left.known {
                    return right;
                }
                falsey_class_text(use_).union(&right)
            }
            sm::Expr::Binary { operator, .. }
                if matches!(
                    operator.as_str(),
                    "||" | "??" | "===" | "!==" | ">" | ">=" | "<" | "<=" | "in"
                ) =>
            {
                let value = self.eval_expr(expr, scope, None, budget);
                self.class_from_eval(value, item_use)
            }
            sm::Expr::Opaque { text, reads } => {
                let value = self.eval_expr(expr, scope, None, budget);
                if value.known {
                    return self.class_from_eval(value, item_use);
                }
                if let Some(parsed) = parse_finite(text) {
                    return self.eval_parsed_class(&parsed, reads, scope, use_, budget);
                }
                ClassText::unknown()
            }
            sm::Expr::RegistryClass { registry_class } => {
                self.eval_registry_class(registry_class, scope, budget)
            }
            _ => {
                let value = self.eval_expr(expr, scope, None, budget);
                self.class_from_eval(value, item_use)
            }
        }
    }

    fn eval_clsx_input(&mut self, expr: &sm::Expr, scope: &Scope, budget: &mut usize) -> ClassText {
        match expr {
            sm::Expr::Literal { value } => Self::clsx_json(value),
            sm::Expr::Array { items } => {
                let mut out = ClassText::empty();
                for item in items {
                    out = out.join_classes(&self.eval_clsx_input(item, scope, budget));
                }
                out
            }
            sm::Expr::Object { properties } => {
                let mut out = ClassText::empty();
                for (class, condition) in properties {
                    let value = self.eval_expr(condition, scope, None, budget);
                    if value.known {
                        if truthy(&value.value) {
                            out = out.join_classes(&ClassText::literal(class.clone()));
                        }
                    } else {
                        out = out.join_classes(
                            &ClassText::empty().union(&ClassText::literal(class.clone())),
                        );
                    }
                }
                out
            }
            sm::Expr::Conditional { .. } | sm::Expr::Binary { .. } | sm::Expr::Unary { .. } => {
                self.eval_class_text(expr, scope, true, budget)
            }
            _ => {
                let value = self.eval_expr(expr, scope, None, budget);
                if !value.known {
                    return self.eval_class_text(expr, scope, true, budget);
                }
                Self::clsx_runtime(&value.value)
            }
        }
    }

    fn clsx_json(value: &Value) -> ClassText {
        match value {
            Value::String(text) => {
                if text.is_empty() {
                    ClassText::empty()
                } else {
                    ClassText::literal(text.clone())
                }
            }
            Value::Number(number) => {
                if number.as_f64().is_some_and(|value| value != 0.0) {
                    ClassText::literal(number.to_string())
                } else {
                    ClassText::empty()
                }
            }
            Value::Array(items) => {
                let mut out = ClassText::empty();
                for item in items {
                    out = out.join_classes(&Self::clsx_json(item));
                }
                out
            }
            Value::Object(entries) => {
                let mut out = ClassText::empty();
                for (class, enabled) in entries {
                    if truthy(&crate::runtime::json::json_runtime(enabled)) {
                        out = out.join_classes(&ClassText::literal(class.clone()));
                    }
                }
                out
            }
            Value::Null | Value::Bool(_) => ClassText::empty(),
        }
    }

    fn clsx_runtime(value: &RuntimeValue) -> ClassText {
        match value {
            RuntimeValue::String(text) => {
                if text.is_empty() {
                    ClassText::empty()
                } else {
                    ClassText::literal(text.clone())
                }
            }
            RuntimeValue::Number(number) => {
                if *number != 0.0 && number.is_finite() {
                    ClassText::literal(number.to_string())
                } else {
                    ClassText::empty()
                }
            }
            RuntimeValue::Array(items) => {
                let mut out = ClassText::empty();
                for item in items.clone() {
                    out = out.join_classes(&Self::clsx_runtime(&item));
                }
                out
            }
            RuntimeValue::LocalArray(items) => {
                let mut out = ClassText::empty();
                for item in items.borrow().clone() {
                    out = out.join_classes(&Self::clsx_runtime(&item));
                }
                out
            }
            RuntimeValue::Object(object) => {
                let mut out = ClassText::empty();
                for (class, enabled) in object.fields.clone() {
                    if matches!(enabled, RuntimeValue::Unknown) {
                        out = out.join_classes(
                            &ClassText::empty().union(&ClassText::literal(class.clone())),
                        );
                    } else if truthy(&enabled) {
                        out = out.join_classes(&ClassText::literal(class));
                    }
                }
                if !object.closed {
                    out.open = true;
                }
                out
            }
            RuntimeValue::Unknown
            | RuntimeValue::Undefined
            | RuntimeValue::Null
            | RuntimeValue::Bool(_)
            | RuntimeValue::LocalMap(_)
            | RuntimeValue::NodeContent(_)
            | RuntimeValue::FunctionContent(_)
            | RuntimeValue::PureFunction(_) => ClassText::empty(),
        }
    }

    fn variant_key(value: &RuntimeValue) -> Option<String> {
        match value {
            RuntimeValue::String(value) => Some(value.clone()),
            RuntimeValue::Bool(value) => Some(value.to_string()),
            RuntimeValue::Number(_) => runtime_string(value),
            _ => None,
        }
    }

    fn eval_cva_class(
        &mut self,
        registry_class: &sm::RegistryClass,
        config: &sm::RegistryClassConfig,
        scope: &Scope,
        budget: &mut usize,
    ) -> ClassText {
        let sm::RegistryClassConfig::Cva {
            base,
            variants,
            default_variants,
            compound_variants,
        } = config
        else {
            return ClassText::unknown();
        };
        let Some(input) = registry_class.arguments.first() else {
            return ClassText::unknown();
        };
        let object_value = self.eval_expr(input, scope, None, budget);
        if !object_value.known {
            return ClassText::unknown();
        }
        let RuntimeValue::Object(object) = &object_value.value else {
            return ClassText::unknown();
        };
        let mut out = base
            .as_ref()
            .map_or_else(ClassText::empty, |base| ClassText::literal(base.clone()));
        let mut chosen: BTreeMap<String, Option<String>> = BTreeMap::new();
        for (group, choices) in variants {
            let raw = object.fields.get(group);
            let missing = matches!(raw, None | Some(RuntimeValue::Undefined));
            let selected = if missing {
                default_variants.get(group).cloned()
            } else {
                raw.and_then(Self::variant_key)
            };
            chosen.insert(group.clone(), selected.clone());
            if let Some(selected) = selected {
                if let Some(classes) = choices.get(&selected) {
                    out = out.join_classes(&ClassText::literal(classes.clone()));
                }
            } else {
                let mut any = ClassText::empty();
                for classes in choices.values() {
                    any = any.union(&ClassText::literal(classes.clone()));
                }
                out = out.join_classes(&any);
            }
        }
        for compound in compound_variants {
            let mut certain = true;
            let mut matches = true;
            for (group, accepted) in &compound.variants {
                match chosen.get(group).cloned().flatten() {
                    Some(value) if accepted.contains(&value) => {}
                    Some(_) => matches = false,
                    None => certain = false,
                }
            }
            if matches && certain {
                for classes in &compound.classes {
                    out = out.join_classes(&ClassText::literal(classes.clone()));
                }
            } else if matches && !certain {
                let mut optional = ClassText::empty();
                for classes in &compound.classes {
                    optional = optional.join_classes(&ClassText::literal(classes.clone()));
                }
                out = out.join_classes(&ClassText::empty().union(&optional));
            }
        }
        if let sm::Expr::Object { properties } = input {
            for key in ["class", "className"] {
                if let Some(value) = properties.get(key) {
                    out = out.join_classes(&self.eval_clsx_input(value, scope, budget));
                }
            }
        } else {
            for key in ["class", "className"] {
                if let Some(value) = object.fields.get(key) {
                    out = out.join_classes(&Self::clsx_runtime(value));
                }
            }
        }
        if !object.closed {
            out.open = true;
        }
        out
    }

    fn eval_registry_class(
        &mut self,
        registry_class: &sm::RegistryClass,
        scope: &Scope,
        budget: &mut usize,
    ) -> ClassText {
        match registry_class.helper {
            sm::RegistryClassHelper::Clsx => {
                let mut out = ClassText::empty();
                for argument in &registry_class.arguments {
                    out = out.join_classes(&self.eval_clsx_input(argument, scope, budget));
                }
                out
            }
            sm::RegistryClassHelper::Cva => {
                let Some(config) = &registry_class.config else {
                    return ClassText::unknown();
                };
                self.eval_cva_class(registry_class, config, scope, budget)
            }
            sm::RegistryClassHelper::TailwindMerge | sm::RegistryClassHelper::Cn => {
                let mut merged_input = if registry_class.helper == sm::RegistryClassHelper::Cn {
                    ClassText::empty()
                } else {
                    ClassText::unknown()
                };
                if registry_class.helper == sm::RegistryClassHelper::Cn {
                    for argument in &registry_class.arguments {
                        merged_input = merged_input
                            .join_classes(&self.eval_clsx_input(argument, scope, budget));
                    }
                } else {
                    merged_input = ClassText::empty();
                    for argument in &registry_class.arguments {
                        merged_input = merged_input
                            .join_classes(&self.eval_class_text(argument, scope, true, budget));
                    }
                }
                self.merge_tailwind_classes(&merged_input, registry_class.config.as_ref())
            }
        }
    }

    fn merge_tailwind_classes(
        &mut self,
        input: &ClassText,
        config: Option<&sm::RegistryClassConfig>,
    ) -> ClassText {
        let theme = match config {
            Some(sm::RegistryClassConfig::TailwindMerge { theme }) => Some(theme),
            _ => None,
        };
        let mut alternatives = BTreeSet::new();
        let mut uncertain = input.uncertain.clone();
        for alternative in &input.alternatives {
            let (merged, merge_uncertain) = merge_class_list_alternative(alternative, theme);
            alternatives.insert(merged);
            uncertain.extend(merge_uncertain);
            if alternatives.len() > MAX_ALTERNATIVES {
                return ClassText {
                    alternatives: BTreeSet::new(),
                    required: BTreeSet::new(),
                    uncertain,
                    open: true,
                    sources: input.sources.clone(),
                };
            }
        }
        ClassText {
            alternatives,
            // An opaque tail can merge away earlier utility classes, so tailwind-merge
            // cannot preserve presence facts unless the input is closed (where the
            // finite alternatives themselves already provide the evidence).
            required: BTreeSet::new(),
            uncertain,
            open: input.open,
            sources: input.sources.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
