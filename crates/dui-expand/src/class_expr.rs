//! Conservative finite evaluation of class expressions. The evaluator never guesses an
//! opaque runtime value; it only unions finite source arms and keeps opaque tails open.

use crate::expander::state::Expander;
use crate::runtime::js_value::{runtime_string, same_json, truthy};
use crate::runtime::value::ClassText;
use crate::runtime::value::{Eval, RuntimeValue, Scope};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const MAX_ALTERNATIVES: usize = 96;

fn class_tokens(text: &str) -> BTreeSet<String> {
    text.split_ascii_whitespace().map(str::to_owned).collect()
}

impl ClassText {
    pub(crate) fn literal(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            alternatives: BTreeSet::from([text.clone()]),
            required: class_tokens(&text),
            uncertain: BTreeSet::new(),
            open: false,
            sources: Vec::new(),
        }
    }
    pub(crate) fn unknown() -> Self {
        Self {
            alternatives: BTreeSet::new(),
            required: BTreeSet::new(),
            uncertain: BTreeSet::new(),
            open: true,
            sources: Vec::new(),
        }
    }
    fn empty() -> Self {
        Self::literal("")
    }
    fn union(&self, other: &Self) -> Self {
        let mut alternatives = self.alternatives.clone();
        alternatives.extend(other.alternatives.iter().cloned());
        if alternatives.len() > MAX_ALTERNATIVES {
            alternatives.clear();
        }
        let overflowed = alternatives.is_empty();
        Self {
            alternatives,
            required: self
                .required
                .intersection(&other.required)
                .cloned()
                .collect(),
            uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
            open: self.open || other.open || overflowed,
            sources: merge_sources(&self.sources, &other.sources),
        }
    }
    pub(crate) fn concat(&self, other: &Self) -> Self {
        if self.open || other.open {
            return Self {
                alternatives: BTreeSet::new(),
                required: BTreeSet::new(),
                uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
                open: true,
                sources: merge_sources(&self.sources, &other.sources),
            };
        }
        let mut out = BTreeSet::new();
        for left in &self.alternatives {
            for right in &other.alternatives {
                out.insert(format!("{left}{right}"));
                if out.len() > MAX_ALTERNATIVES {
                    return Self {
                        alternatives: BTreeSet::new(),
                        required: BTreeSet::new(),
                        uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
                        open: true,
                        sources: merge_sources(&self.sources, &other.sources),
                    };
                }
            }
        }
        Self {
            alternatives: out,
            required: BTreeSet::new(),
            uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
            open: false,
            sources: merge_sources(&self.sources, &other.sources),
        }
    }
    /// Join two class-helper inputs as class lists. Empty finite inputs contribute no
    /// token and no extra separator. When either side is open the result is open, but
    /// finite samples from the other side remain visible as `maybe` evidence instead of
    /// silently dropping authored or package-documented class facts.
    fn join_classes(&self, other: &Self) -> Self {
        let sample = |value: &Self| {
            if value.alternatives.is_empty() {
                BTreeSet::from([String::new()])
            } else {
                value.alternatives.clone()
            }
        };
        let mut out = BTreeSet::new();
        for left in sample(self) {
            for right in sample(other) {
                let joined = match (left.is_empty(), right.is_empty()) {
                    (true, true) => String::new(),
                    (false, true) => left.clone(),
                    (true, false) => right.clone(),
                    (false, false) => format!("{left} {right}"),
                };
                out.insert(joined);
                if out.len() > MAX_ALTERNATIVES {
                    return Self {
                        alternatives: BTreeSet::new(),
                        required: self.required.union(&other.required).cloned().collect(),
                        uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
                        open: true,
                        sources: merge_sources(&self.sources, &other.sources),
                    };
                }
            }
        }
        Self {
            alternatives: out,
            required: self.required.union(&other.required).cloned().collect(),
            uncertain: self.uncertain.union(&other.uncertain).cloned().collect(),
            open: self.open || other.open,
            sources: merge_sources(&self.sources, &other.sources),
        }
    }
    pub(crate) fn add_source(&mut self, source: sm::CallerClassSource) {
        if !self.sources.contains(&source) {
            self.sources.push(source);
            self.sources.sort_by(|a, b| {
                (&a.instance, &a.prop, a.location.start).cmp(&(
                    &b.instance,
                    &b.prop,
                    b.location.start,
                ))
            });
        }
    }
    pub(crate) fn exact(&self) -> Option<String> {
        (!self.open && self.uncertain.is_empty() && self.alternatives.len() == 1)
            .then(|| self.alternatives.iter().next().cloned())
            .flatten()
    }
    pub(crate) fn evidence(&self) -> sm::ElementClassEvidence {
        let split = |text: &str| {
            text.split_ascii_whitespace()
                .map(str::to_owned)
                .collect::<BTreeSet<_>>()
        };
        let mut yes: Option<BTreeSet<String>> = None;
        let mut possible = BTreeSet::new();
        for alternative in &self.alternatives {
            let classes = split(alternative);
            possible.extend(classes.iter().cloned());
            yes = Some(match yes {
                None => classes,
                Some(previous) => previous.intersection(&classes).cloned().collect(),
            });
        }
        let yes = yes.unwrap_or_default();
        possible.extend(self.uncertain.iter().cloned());
        let mut facts = Vec::new();
        // A finite sample of an open class set does not by itself prove presence:
        // the opaque portion may be the whole runtime value. Array/clsx joining does,
        // however, preserve tokens known to be separate contributions; those are in
        // `required`. Absence is still impossible because `closed` is false.
        let mut present = self.required.clone();
        if !self.open {
            present.extend(yes);
        }
        present.retain(|name| !self.uncertain.contains(name));
        for name in &present {
            facts.push(sm::ElementClassFact {
                name: name.clone(),
                presence: sm::ElementClassPresence::Present,
                sources: self.sources.clone(),
            });
        }
        for name in possible.difference(&present) {
            facts.push(sm::ElementClassFact {
                name: name.clone(),
                presence: sm::ElementClassPresence::Maybe,
                sources: self.sources.clone(),
            });
        }
        sm::ElementClassEvidence {
            closed: !self.open,
            classes: facts,
        }
    }
}

fn merge_sources(
    left: &[sm::CallerClassSource],
    right: &[sm::CallerClassSource],
) -> Vec<sm::CallerClassSource> {
    let mut out = left.to_vec();
    for source in right {
        if !out.contains(source) {
            out.push(source.clone());
        }
    }
    out.sort_by(|a, b| {
        (&a.instance, &a.prop, a.location.start).cmp(&(&b.instance, &b.prop, b.location.start))
    });
    out
}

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

impl<'a> Expander<'a> {
    fn class_from_eval(&mut self, value: Eval, use_: Use) -> ClassText {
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
                let left_value = self.eval_expr(left, scope, None, budget);
                if left_value.known {
                    if truthy(&left_value.value) {
                        return self.eval_class_text(right, scope, use_, budget);
                    }
                    return self.class_from_eval(left_value, item_use);
                }
                if use_ {
                    // In a class-item context every falsey result collapses to the empty
                    // class contribution; the truthy case is exactly the right operand.
                    return ClassText::empty()
                        .union(&self.eval_class_text(right, scope, use_, budget));
                }
                // In concatenation falsey JavaScript values still have a finite set of
                // string conversions. Keep those arms explicit rather than guessing.
                let mut out = ClassText::unknown();
                for falsey in ["", "0", "NaN", "false", "null", "undefined"] {
                    out = out.union(&ClassText::literal(falsey));
                }
                out.open = false;
                out.union(&self.eval_class_text(right, scope, use_, budget))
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

    fn resolve_read<'b>(name: &str, reads: &'b [sm::Expr]) -> Option<&'b sm::Expr> {
        if reads.len() == 1 {
            return reads.first();
        }
        let base = name.split('.').next().unwrap_or(name);
        let mut matches = reads.iter().filter(|read| match read {
            sm::Expr::Slot { slot, path } => {
                slot.rsplit('.').next() == Some(base)
                    && (name == base
                        || path.join(".")
                            == name.split_once('.').map(|(_, rest)| rest).unwrap_or(""))
            }
            sm::Expr::Binding {
                name: binding,
                path,
            } => {
                binding == base
                    && (name == base
                        || path.join(".")
                            == name.split_once('.').map(|(_, rest)| rest).unwrap_or(""))
            }
            _ => false,
        });
        let first = matches.next()?;
        if matches.next().is_none() {
            Some(first)
        } else {
            None
        }
    }

    fn eval_parsed_class(
        &mut self,
        expr: &PExpr,
        reads: &[sm::Expr],
        scope: &Scope,
        use_: bool,
        budget: &mut usize,
    ) -> ClassText {
        let item_use = if use_ { Use::ClassItem } else { Use::Concat };
        match expr {
            PExpr::Literal(value) => self.class_from_eval(
                Eval::known(crate::runtime::json::json_runtime(value)),
                item_use,
            ),
            PExpr::Unknown => ClassText::unknown(),
            PExpr::Dynamic(name) => {
                let Some(read) = Self::resolve_read(name, reads) else {
                    return ClassText::unknown();
                };
                self.eval_class_text(read, scope, use_, budget)
            }
            PExpr::Array(_) => ClassText::unknown(),
            PExpr::Join(items, separator) => {
                let mut out = ClassText::empty();
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out = out.concat(&ClassText::literal(separator.clone()));
                    }
                    let piece = self.eval_parsed_join_item(item, reads, scope, budget);
                    out = out.concat(&piece);
                }
                out
            }
            PExpr::Unary(_, _) => {
                let value = self.eval_parsed_runtime(expr, reads, scope, budget);
                self.class_from_eval(value, item_use)
            }
            PExpr::Conditional(condition, yes, no) => {
                let condition = self.eval_parsed_runtime(condition, reads, scope, budget);
                if condition.known {
                    return self.eval_parsed_class(
                        if truthy(&condition.value) { yes } else { no },
                        reads,
                        scope,
                        use_,
                        budget,
                    );
                }
                let yes = self.eval_parsed_class(yes, reads, scope, use_, budget);
                let no = self.eval_parsed_class(no, reads, scope, use_, budget);
                yes.union(&no)
            }
            PExpr::Binary(operator, left, right) if operator == "+" => {
                let left = self.eval_parsed_class(left, reads, scope, false, budget);
                let right = self.eval_parsed_class(right, reads, scope, false, budget);
                left.concat(&right)
            }
            PExpr::Binary(operator, left, right) if operator == "&&" => {
                let left_value = self.eval_parsed_runtime(left, reads, scope, budget);
                if left_value.known {
                    if truthy(&left_value.value) {
                        return self.eval_parsed_class(right, reads, scope, use_, budget);
                    }
                    return self.class_from_eval(left_value, item_use);
                }
                if use_ {
                    ClassText::empty()
                        .union(&self.eval_parsed_class(right, reads, scope, use_, budget))
                } else {
                    let mut out = ClassText::empty();
                    for falsey in ["0", "NaN", "false", "null", "undefined"] {
                        out = out.union(&ClassText::literal(falsey));
                    }
                    out.union(&self.eval_parsed_class(right, reads, scope, use_, budget))
                }
            }
            PExpr::Binary(_, _, _) => {
                let value = self.eval_parsed_runtime(expr, reads, scope, budget);
                self.class_from_eval(value, item_use)
            }
        }
    }

    fn eval_parsed_join_item(
        &mut self,
        expr: &PExpr,
        reads: &[sm::Expr],
        scope: &Scope,
        budget: &mut usize,
    ) -> ClassText {
        // `Array.prototype.join` stringifies nullish entries as empty strings. The
        // generic evaluator is conservative for the rest; registry class helpers are
        // deliberately not modeled here.
        match expr {
            PExpr::Literal(Value::Null) => ClassText::empty(),
            _ => self.eval_parsed_class(expr, reads, scope, false, budget),
        }
    }

    fn eval_parsed_runtime(
        &mut self,
        expr: &PExpr,
        reads: &[sm::Expr],
        scope: &Scope,
        budget: &mut usize,
    ) -> Eval {
        match expr {
            PExpr::Literal(value) => Eval::known(crate::runtime::json::json_runtime(value)),
            PExpr::Dynamic(name) => {
                let Some(read) = Self::resolve_read(name, reads) else {
                    return Eval::unknown();
                };
                self.eval_expr(read, scope, None, budget)
            }
            PExpr::Unary(operator, value) if operator == "!" => {
                let value = self.eval_parsed_runtime(value, reads, scope, budget);
                if value.known {
                    Eval::known(RuntimeValue::Bool(!truthy(&value.value)))
                } else {
                    Eval::unknown()
                }
            }
            PExpr::Binary(operator, left, right) => {
                let left_value = self.eval_parsed_runtime(left, reads, scope, budget);
                if operator == "&&" {
                    if left_value.known && !truthy(&left_value.value) {
                        return left_value;
                    }
                    let right_value = self.eval_parsed_runtime(right, reads, scope, budget);
                    return if left_value.known {
                        right_value
                    } else {
                        Eval::unknown()
                    };
                }
                if operator == "||" {
                    if left_value.known && truthy(&left_value.value) {
                        return left_value;
                    }
                    let right_value = self.eval_parsed_runtime(right, reads, scope, budget);
                    return if left_value.known {
                        right_value
                    } else {
                        Eval::unknown()
                    };
                }
                if !left_value.known {
                    return Eval::unknown();
                }
                let right_value = self.eval_parsed_runtime(right, reads, scope, budget);
                if !right_value.known {
                    return Eval::unknown();
                }
                match operator.as_str() {
                    "??" => {
                        if matches!(
                            left_value.value,
                            RuntimeValue::Null | RuntimeValue::Undefined
                        ) {
                            right_value
                        } else {
                            left_value
                        }
                    }
                    "===" => Eval::known(RuntimeValue::Bool(same_json(
                        &left_value.value,
                        &right_value.value,
                    ))),
                    "!==" => Eval::known(RuntimeValue::Bool(!same_json(
                        &left_value.value,
                        &right_value.value,
                    ))),
                    "+" => match (&left_value.value, &right_value.value) {
                        (RuntimeValue::String(a), RuntimeValue::String(b)) => {
                            Eval::known(RuntimeValue::String(format!("{a}{b}")))
                        }
                        (RuntimeValue::Number(a), RuntimeValue::Number(b)) => {
                            Eval::known(RuntimeValue::Number(a + b))
                        }
                        _ => Eval::unknown(),
                    },
                    _ => Eval::unknown(),
                }
            }
            PExpr::Conditional(condition, yes, no) => {
                let condition = self.eval_parsed_runtime(condition, reads, scope, budget);
                if !condition.known {
                    return Eval::unknown();
                }
                self.eval_parsed_runtime(
                    if truthy(&condition.value) { yes } else { no },
                    reads,
                    scope,
                    budget,
                )
            }
            _ => Eval::unknown(),
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum UtilityCertainty {
    Exact,
    Uncertain,
    NonConflicting,
}

fn last_modifier_colon(token: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut last = None;
    for (index, character) in token.char_indices() {
        match character {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => last = Some(index),
            _ => {}
        }
    }
    last
}

fn split_class_modifiers(token: &str) -> &str {
    last_modifier_colon(token).map_or(token, |index| &token[index + 1..])
}

fn class_modifiers(token: &str) -> &str {
    last_modifier_colon(token).map_or("", |index| &token[..index])
}

fn utility_group(
    token: &str,
    theme: Option<&std::collections::BTreeMap<String, Vec<String>>>,
) -> (&'static str, UtilityCertainty) {
    let base = split_class_modifiers(token)
        .trim_start_matches('!')
        .trim_end_matches('!')
        .trim_start_matches('-');
    if base.is_empty() {
        return ("unknown", UtilityCertainty::NonConflicting);
    }
    if base.starts_with('[') {
        return ("arbitrary-property", UtilityCertainty::NonConflicting);
    }
    let exact = |group: &'static str| (group, UtilityCertainty::Exact);
    if matches!(
        base,
        "block"
            | "inline-block"
            | "inline"
            | "flex"
            | "inline-flex"
            | "grid"
            | "inline-grid"
            | "hidden"
            | "table"
            | "contents"
            | "flow-root"
            | "list-item"
    ) {
        return exact("display");
    }
    if matches!(
        base,
        "static" | "fixed" | "absolute" | "relative" | "sticky"
    ) {
        return exact("position");
    }
    if matches!(base, "visible" | "invisible" | "collapse") {
        return exact("visibility");
    }
    if base.starts_with("z-") {
        return exact("z");
    }
    if base.starts_with("order-") {
        return exact("order");
    }
    if base.starts_with("col-") {
        return exact("grid-column");
    }
    if base.starts_with("row-") {
        return exact("grid-row");
    }
    if matches!(
        base,
        "flex-row" | "flex-row-reverse" | "flex-col" | "flex-col-reverse"
    ) {
        return exact("flex-direction");
    }
    if matches!(base, "flex-wrap" | "flex-wrap-reverse" | "flex-nowrap") {
        return exact("flex-wrap");
    }
    if base.starts_with("grow") {
        return exact("grow");
    }
    if base.starts_with("shrink") {
        return exact("shrink");
    }
    if base.starts_with("basis-") {
        return exact("basis");
    }
    if matches!(base, "flex-1" | "flex-auto" | "flex-initial" | "flex-none") {
        return exact("flex");
    }
    for (prefix, group) in [
        ("justify-items-", "justify-items"),
        ("justify-self-", "justify-self"),
        ("items-", "align-items"),
        ("content-", "align-content"),
        ("self-", "align-self"),
        ("justify-", "justify-content"),
        ("place-content-", "place-content"),
        ("place-items-", "place-items"),
        ("place-self-", "place-self"),
    ] {
        if base.starts_with(prefix) {
            return exact(group);
        }
    }
    if base.starts_with("gap-x-") {
        return exact("column-gap");
    }
    if base.starts_with("gap-y-") {
        return exact("row-gap");
    }
    if base.starts_with("gap-") {
        return exact("gap");
    }
    for (prefix, group) in [
        ("size-", "size"),
        ("min-w-", "min-width"),
        ("max-w-", "max-width"),
        ("min-h-", "min-height"),
        ("max-h-", "max-height"),
        ("w-", "width"),
        ("h-", "height"),
    ] {
        if base.starts_with(prefix) {
            return exact(group);
        }
    }
    for (prefix, group) in [
        ("m-", "margin"),
        ("mx-", "margin-x"),
        ("my-", "margin-y"),
        ("ms-", "margin-inline-start"),
        ("me-", "margin-inline-end"),
        ("mt-", "margin-top"),
        ("mr-", "margin-right"),
        ("mb-", "margin-bottom"),
        ("ml-", "margin-left"),
        ("p-", "padding"),
        ("px-", "padding-x"),
        ("py-", "padding-y"),
        ("ps-", "padding-inline-start"),
        ("pe-", "padding-inline-end"),
        ("pt-", "padding-top"),
        ("pr-", "padding-right"),
        ("pb-", "padding-bottom"),
        ("pl-", "padding-left"),
    ] {
        if base.starts_with(prefix) {
            return exact(group);
        }
    }
    for (prefix, group) in [
        ("inset-x-", "inset-x"),
        ("inset-y-", "inset-y"),
        ("inset-", "inset"),
        ("top-", "top"),
        ("right-", "right"),
        ("bottom-", "bottom"),
        ("left-", "left"),
        ("start-", "inset-inline-start"),
        ("end-", "inset-inline-end"),
    ] {
        if base.starts_with(prefix) {
            return exact(group);
        }
    }
    if base == "border" || base.starts_with("border-") {
        if base.starts_with("border-spacing-") {
            return exact("border-spacing");
        }
        if base.starts_with("border-collapse") || base == "border-separate" {
            return exact("border-collapse");
        }
        if matches!(
            base,
            "border-solid"
                | "border-dashed"
                | "border-dotted"
                | "border-double"
                | "border-hidden"
                | "border-none"
        ) {
            return exact("border-style");
        }
        if base == "border-t"
            || base.starts_with("border-t-") && !base.starts_with("border-transparent")
        {
            return ("border-top", UtilityCertainty::Uncertain);
        }
        if base == "border-r" || base.starts_with("border-r-") {
            return ("border-right", UtilityCertainty::Uncertain);
        }
        if base == "border-b" || base.starts_with("border-b-") {
            return ("border-bottom", UtilityCertainty::Uncertain);
        }
        if base == "border-l" || base.starts_with("border-l-") {
            return ("border-left", UtilityCertainty::Uncertain);
        }
        if base.starts_with("border-x-") {
            return exact("border-x-width");
        }
        if base.starts_with("border-y-") {
            return exact("border-y-width");
        }
        if matches!(
            base,
            "border" | "border-0" | "border-2" | "border-4" | "border-8"
        ) || base.starts_with("border-[")
        {
            return exact("border-width");
        }
        return exact("border-color");
    }
    if base.starts_with("rounded-") || base == "rounded" {
        return exact("border-radius");
    }
    if base.starts_with("outline-") {
        return exact("outline");
    }
    if base.starts_with("ring-") || base == "ring" {
        return ("ring", UtilityCertainty::Uncertain);
    }
    if base.starts_with("bg-") {
        if base.starts_with("bg-clip-") {
            return exact("background-clip");
        }
        if base.starts_with("bg-origin-") {
            return exact("background-origin");
        }
        if base.starts_with("bg-fixed")
            || base.starts_with("bg-local")
            || base.starts_with("bg-scroll")
        {
            return exact("background-attachment");
        }
        if base.starts_with("bg-gradient")
            || base.starts_with("bg-radial")
            || base.starts_with("bg-conic")
            || base.starts_with("bg-[image:")
        {
            return exact("background-image");
        }
        if base.starts_with("bg-cover")
            || base.starts_with("bg-contain")
            || base.starts_with("bg-[size:")
            || base.starts_with("bg-[length:")
        {
            return exact("background-size");
        }
        if base.starts_with("bg-center")
            || base.starts_with("bg-top")
            || base.starts_with("bg-bottom")
            || base.starts_with("bg-left")
            || base.starts_with("bg-right")
            || base.starts_with("bg-[position:")
        {
            return exact("background-position");
        }
        if base.starts_with("bg-repeat") || base.starts_with("bg-no-repeat") {
            return exact("background-repeat");
        }
        if base.starts_with("bg-[") && !base.starts_with("bg-[color:") {
            return ("background-arbitrary", UtilityCertainty::NonConflicting);
        }
        return exact("background-color");
    }
    if let Some(suffix) = base.strip_prefix("text-") {
        if matches!(
            base,
            "text-left" | "text-center" | "text-right" | "text-justify" | "text-start" | "text-end"
        ) {
            return exact("text-align");
        }
        if base.starts_with("text-[length:") || base.starts_with("text-[size:") {
            return exact("font-size");
        }
        if base.starts_with("text-[color:") {
            return exact("text-color");
        }
        if let Some(theme) = theme {
            if theme
                .get("text")
                .is_some_and(|keys| keys.iter().any(|key| key == suffix))
            {
                return exact("font-size");
            }
            if theme
                .get("color")
                .is_some_and(|keys| keys.iter().any(|key| key == suffix))
            {
                return exact("text-color");
            }
        }
        if matches!(
            base,
            "text-xs"
                | "text-sm"
                | "text-base"
                | "text-lg"
                | "text-xl"
                | "text-2xl"
                | "text-3xl"
                | "text-4xl"
                | "text-5xl"
                | "text-6xl"
                | "text-7xl"
                | "text-8xl"
                | "text-9xl"
        ) {
            return exact("font-size");
        }
        if base.starts_with("text-[") {
            return ("text-arbitrary", UtilityCertainty::Uncertain);
        }
        return exact("text-color");
    }
    if base.starts_with("font-") {
        if matches!(
            base,
            "font-thin"
                | "font-extralight"
                | "font-light"
                | "font-normal"
                | "font-medium"
                | "font-semibold"
                | "font-bold"
                | "font-extrabold"
                | "font-black"
        ) {
            return exact("font-weight");
        }
        return exact("font-family");
    }
    if base.starts_with("leading-") {
        return exact("line-height");
    }
    if base.starts_with("tracking-") {
        return exact("letter-spacing");
    }
    if base.starts_with("whitespace-") {
        return exact("white-space");
    }
    if base == "truncate" || base.starts_with("text-ellipsis") || base.starts_with("text-clip") {
        return exact("text-overflow");
    }
    if base.starts_with("underline-offset-") {
        return exact("text-underline-offset");
    }
    if matches!(
        base,
        "underline" | "overline" | "line-through" | "no-underline"
    ) {
        return exact("text-decoration-line");
    }
    if base.starts_with("decoration-") {
        return exact("text-decoration");
    }
    if base.starts_with("opacity-") {
        return exact("opacity");
    }
    if base.starts_with("shadow-") || base == "shadow" {
        return ("shadow", UtilityCertainty::Uncertain);
    }
    if base.starts_with("transition") {
        return exact("transition");
    }
    if base.starts_with("duration-") {
        return exact("transition-duration");
    }
    if base.starts_with("ease-") {
        return exact("transition-timing");
    }
    if base.starts_with("delay-") {
        return exact("transition-delay");
    }
    if base.starts_with("animate-") {
        return exact("animation");
    }
    if matches!(
        base,
        "select-none" | "select-text" | "select-all" | "select-auto"
    ) {
        return exact("user-select");
    }
    if matches!(base, "appearance-none" | "appearance-auto") {
        return exact("appearance");
    }
    if base.starts_with("pointer-events-") {
        return exact("pointer-events");
    }
    if base.starts_with("cursor-") {
        return exact("cursor");
    }
    if base.starts_with("overflow-x-") {
        return exact("overflow-x");
    }
    if base.starts_with("overflow-y-") {
        return exact("overflow-y");
    }
    if base.starts_with("overflow-") {
        return exact("overflow");
    }
    if base.starts_with("translate-x-") {
        return exact("translate-x");
    }
    if base.starts_with("translate-y-") {
        return exact("translate-y");
    }
    if base.starts_with("translate-") {
        return exact("translate");
    }
    if base.starts_with("rotate-") {
        return exact("rotate");
    }
    if base.starts_with("scale-x-") {
        return exact("scale-x");
    }
    if base.starts_with("scale-y-") {
        return exact("scale-y");
    }
    if base.starts_with("scale-") {
        return exact("scale");
    }
    if base.starts_with("transform") {
        return exact("transform");
    }
    if base.starts_with("sr-only") || base.starts_with("not-sr-only") {
        return exact("sr");
    }
    if base.starts_with("isolate") || base.starts_with("isolation-") {
        return exact("isolation");
    }
    if base.contains('/') && !base.contains('[') {
        return ("named-group", UtilityCertainty::NonConflicting);
    }
    ("unknown", UtilityCertainty::Uncertain)
}

fn same_conflict_group(left: &str, right: &str) -> bool {
    left == right
}

fn possible_conflict_group(left: &str, right: &str) -> bool {
    if same_conflict_group(left, right) {
        return true;
    }
    let margin = |group: &str| group.starts_with("margin");
    let padding = |group: &str| group.starts_with("padding");
    if margin(left) && margin(right) || padding(left) && padding(right) {
        // A partial box-side utility never removes an earlier partial or overall utility:
        // the earlier utility still controls at least one side. A later overall utility
        // is a definite removal and is handled in merge_class_list_alternative.
        return false;
    }
    let sizing = |group: &str| matches!(group, "size" | "width" | "height");
    if sizing(left) && sizing(right) {
        return false;
    }
    let border_width = |group: &str| {
        matches!(
            group,
            "border-width"
                | "border-x-width"
                | "border-y-width"
                | "border-top"
                | "border-right"
                | "border-bottom"
                | "border-left"
        )
    };
    if border_width(left) && border_width(right) {
        if left == "border-width" || right == "border-width" {
            return true;
        }
        let horizontal =
            |group: &str| matches!(group, "border-x-width" | "border-right" | "border-left");
        let vertical =
            |group: &str| matches!(group, "border-y-width" | "border-top" | "border-bottom");
        return (horizontal(left) && horizontal(right)) || (vertical(left) && vertical(right));
    }
    let font_metrics =
        |group: &str| matches!(group, "font-size" | "line-height" | "text-arbitrary");
    if font_metrics(left) && font_metrics(right) {
        return true;
    }
    left == "unknown" || right == "unknown"
}

fn later_fully_overrides_earlier(earlier: &str, later: &str) -> bool {
    let box_overall = |overall: &str, prefix: &str| {
        later == overall && earlier.starts_with(prefix) && earlier != overall
    };
    box_overall("padding", "padding")
        || box_overall("margin", "margin")
        || (later == "size" && matches!(earlier, "width" | "height"))
        || (later == "border-width"
            && matches!(
                earlier,
                "border-x-width"
                    | "border-y-width"
                    | "border-top"
                    | "border-right"
                    | "border-bottom"
                    | "border-left"
            ))
}

fn merge_class_list_alternative(
    alternative: &str,
    theme: Option<&std::collections::BTreeMap<String, Vec<String>>>,
) -> (String, BTreeSet<String>) {
    let tokens: Vec<&str> = alternative.split_ascii_whitespace().collect();
    if tokens.len() < 2 {
        return (alternative.to_owned(), BTreeSet::new());
    }
    let classified: Vec<_> = tokens
        .iter()
        .map(|token| (class_modifiers(token), utility_group(token, theme)))
        .collect();
    let mut definite = vec![false; tokens.len()];
    let mut uncertain = BTreeSet::new();
    for earlier in 0..tokens.len() {
        for later in earlier + 1..tokens.len() {
            let (left_modifiers, (left_group, left_certainty)) = classified[earlier];
            let (right_modifiers, (right_group, right_certainty)) = classified[later];
            if left_modifiers != right_modifiers
                || left_certainty == UtilityCertainty::NonConflicting
                || right_certainty == UtilityCertainty::NonConflicting
            {
                continue;
            }
            if left_certainty == UtilityCertainty::Exact
                && right_certainty == UtilityCertainty::Exact
                && (same_conflict_group(left_group, right_group)
                    || later_fully_overrides_earlier(left_group, right_group))
            {
                definite[earlier] = true;
            } else if possible_conflict_group(left_group, right_group) {
                uncertain.insert(tokens[earlier].to_owned());
            }
        }
    }
    let kept = tokens
        .iter()
        .enumerate()
        .filter(|(index, _)| !definite[*index])
        .map(|(_, token)| *token)
        .collect::<Vec<_>>()
        .join(" ");
    (kept, uncertain)
}

#[derive(Clone, Debug)]
pub(crate) enum PExpr {
    Literal(Value),
    Dynamic(String),
    Array(Vec<PExpr>),
    Join(Vec<PExpr>, String),
    Unary(String, Box<PExpr>),
    Binary(String, Box<PExpr>, Box<PExpr>),
    Conditional(Box<PExpr>, Box<PExpr>, Box<PExpr>),
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Str(String),
    Num(f64),
    Ident(String),
    Op(&'static str),
    LP,
    RP,
    LB,
    RB,
    Comma,
    Question,
    Colon,
    Unknown,
}

fn lex(text: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0usize;
    let mut out = Vec::new();
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            at += 1;
            continue;
        }
        if c == '"' || c == '\'' || c == '`' {
            let quote = c;
            at += 1;
            let mut value = String::new();
            loop {
                if at >= chars.len() {
                    return None;
                }
                let ch = chars[at];
                at += 1;
                if ch == quote {
                    break;
                }
                if ch == '\\' {
                    if at >= chars.len() {
                        return None;
                    }
                    let escaped = chars[at];
                    at += 1;
                    value.push(match escaped {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        'b' => '\u{8}',
                        'f' => '\u{c}',
                        'v' => '\u{b}',
                        '0' => '\0',
                        other => other,
                    });
                } else {
                    if quote == '`' && ch == '$' && at < chars.len() && chars[at] == '{' {
                        // Interpolated templates are normally structured extractor data.
                        // Treat one appearing inside an opaque concatenation as opaque.
                        out.push(Tok::Unknown);
                        let mut depth = 1usize;
                        while at < chars.len() && depth > 0 {
                            if chars[at] == '{' {
                                depth += 1;
                            }
                            if chars[at] == '}' {
                                depth -= 1;
                            }
                            at += 1;
                        }
                        // Skip to the closing backtick conservatively.
                        while at < chars.len() && chars[at] != '`' {
                            at += 1;
                        }
                        if at < chars.len() {
                            at += 1;
                        }
                        break;
                    }
                    value.push(ch);
                }
            }
            if !matches!(out.last(), Some(Tok::Unknown)) || !value.is_empty() {
                if value.is_empty() && matches!(out.last(), Some(Tok::Unknown)) {
                } else {
                    out.push(Tok::Str(value));
                }
            }
            continue;
        }
        if c.is_ascii_digit() {
            let start = at;
            while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                at += 1;
            }
            let text: String = chars[start..at].iter().collect();
            out.push(Tok::Num(text.parse().ok()?));
            continue;
        }
        if c.is_alphabetic() || c == '_' || c == '$' {
            let start = at;
            while at < chars.len()
                && (chars[at].is_alphanumeric() || matches!(chars[at], '_' | '$'))
            {
                at += 1;
            }
            out.push(Tok::Ident(chars[start..at].iter().collect()));
            continue;
        }
        let rest: String = chars[at..].iter().take(3).collect();
        let mut matched = None;
        for op in [
            "===", "!==", "&&", "||", "??", ">=", "<=", "+", ">", "<", "!", ".",
        ] {
            if rest.starts_with(op) {
                matched = Some(op);
                break;
            }
        }
        if let Some(op) = matched {
            out.push(Tok::Op(op));
            at += op.chars().count();
            continue;
        }
        match c {
            '(' => out.push(Tok::LP),
            ')' => out.push(Tok::RP),
            '[' => out.push(Tok::LB),
            ']' => out.push(Tok::RB),
            ',' => out.push(Tok::Comma),
            '?' => out.push(Tok::Question),
            ':' => out.push(Tok::Colon),
            _ => return None,
        }
        at += 1;
    }
    Some(out)
}

struct Parser {
    tokens: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.at)
    }
    fn take(&mut self) -> Option<Tok> {
        let token = self.tokens.get(self.at).cloned();
        if token.is_some() {
            self.at += 1;
        }
        token
    }
    fn op(&mut self, op: &'static str) -> bool {
        if self.peek() == Some(&Tok::Op(op)) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn parse(&mut self) -> Option<PExpr> {
        let out = self.ternary(0)?;
        (self.at == self.tokens.len()).then_some(out)
    }
    fn ternary(&mut self, depth: usize) -> Option<PExpr> {
        if depth > 32 {
            return None;
        }
        let condition = self.binary(1, depth + 1)?;
        if self.peek() == Some(&Tok::Question) {
            self.at += 1;
            let yes = self.ternary(depth + 1)?;
            if self.take() != Some(Tok::Colon) {
                return None;
            }
            let no = self.ternary(depth + 1)?;
            return Some(PExpr::Conditional(
                Box::new(condition),
                Box::new(yes),
                Box::new(no),
            ));
        }
        Some(condition)
    }
    fn binary(&mut self, min: u8, depth: usize) -> Option<PExpr> {
        if depth > 32 {
            return None;
        }
        let mut left = self.unary(depth + 1)?;
        while let Some(Tok::Op(op)) = self.peek() {
            let precedence = match *op {
                "||" | "??" => 1,
                "&&" => 2,
                "===" | "!==" => 3,
                ">" | ">=" | "<" | "<=" => 4,
                "+" => 5,
                _ => break,
            };
            if precedence < min {
                break;
            }
            let op = (*op).to_owned();
            self.at += 1;
            let right = self.binary(precedence + 1, depth + 1)?;
            left = PExpr::Binary(op, Box::new(left), Box::new(right));
        }
        Some(left)
    }
    fn unary(&mut self, depth: usize) -> Option<PExpr> {
        if self.op("!") {
            return Some(PExpr::Unary("!".into(), Box::new(self.unary(depth + 1)?)));
        }
        self.primary(depth + 1)
    }
    fn primary(&mut self, depth: usize) -> Option<PExpr> {
        if depth > 32 {
            return None;
        }
        let mut out = match self.take()? {
            Tok::Str(value) => PExpr::Literal(Value::String(value)),
            Tok::Num(value) => PExpr::Literal(Value::Number(serde_json::Number::from_f64(value)?)),
            Tok::Ident(name) if name == "true" => PExpr::Literal(Value::Bool(true)),
            Tok::Ident(name) if name == "false" => PExpr::Literal(Value::Bool(false)),
            Tok::Ident(name) if name == "null" => PExpr::Literal(Value::Null),
            Tok::Ident(name) if name == "undefined" => PExpr::Literal(Value::Null),
            Tok::Ident(name) => PExpr::Dynamic(name),
            Tok::Unknown => PExpr::Unknown,
            Tok::LP => {
                let inner = self.ternary(depth + 1)?;
                if self.take() != Some(Tok::RP) {
                    return None;
                }
                inner
            }
            Tok::LB => {
                let mut items = Vec::new();
                if self.peek() != Some(&Tok::RB) {
                    loop {
                        items.push(self.ternary(depth + 1)?);
                        if self.take() != Some(Tok::Comma) {
                            break;
                        }
                    }
                    self.at = self.at.saturating_sub(1);
                }
                if self.take() != Some(Tok::RB) {
                    return None;
                }
                PExpr::Array(items)
            }
            _ => return None,
        };
        // Recognize exactly `<array>.join("literal")`. Other calls/member reads are opaque.
        while self.op(".") {
            let Some(Tok::Ident(member)) = self.take() else {
                return None;
            };
            if self.peek() == Some(&Tok::LP) {
                self.at += 1;
                if member == "join" {
                    let mut args = Vec::new();
                    if self.peek() != Some(&Tok::RP) {
                        loop {
                            args.push(self.ternary(depth + 1)?);
                            if self.take() != Some(Tok::Comma) {
                                break;
                            }
                        }
                        self.at = self.at.saturating_sub(1);
                    }
                    if self.take() != Some(Tok::RP) {
                        return None;
                    }
                    if let (PExpr::Array(items), [PExpr::Literal(Value::String(separator))]) =
                        (out.clone(), args.as_slice())
                    {
                        out = PExpr::Join(items, separator.clone());
                    } else {
                        out = PExpr::Unknown;
                    }
                } else {
                    // Parse and discard balanced arguments approximately; unsupported calls stay opaque.
                    let mut nested = 0usize;
                    while let Some(token) = self.take() {
                        match token {
                            Tok::LP => nested += 1,
                            Tok::RP if nested == 0 => break,
                            Tok::RP => nested -= 1,
                            _ => {}
                        }
                    }
                    out = PExpr::Unknown;
                }
            } else if let PExpr::Dynamic(name) = out {
                out = PExpr::Dynamic(format!("{name}.{member}"));
            } else {
                out = PExpr::Unknown;
            }
        }
        Some(out)
    }
}

fn parse_finite(text: &str) -> Option<PExpr> {
    if text.len() > 4_096 {
        return None;
    }
    let tokens = lex(text)?;
    let mut parser = Parser { tokens, at: 0 };
    parser.parse()
}

#[cfg(test)]
mod tests {
    use crate::tests::support::{
        class_evidence, component, element, expand, expand_class_expr, location, model,
        registry_class, root_component, slot, slot_expr,
    };
    use dui_core::source_model as sm;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    #[test]
    fn clsx_combines_strings_arrays_objects_and_unproven_inputs() {
        let clsx = registry_class(
            "clsx",
            vec![
                json!({"kind":"literal","value":"base"}),
                json!({"kind":"array","items":[{"kind":"literal","value":"nested"},{"kind":"literal","value":false}]}),
                json!({"kind":"object","properties":{"on":{"kind":"literal","value":true},"off":{"kind":"literal","value":false}}}),
                json!({"kind":"object","properties":{"maybe":slot_expr("root","flag")}}),
                slot_expr("root", "className"),
            ],
            Value::Null,
        );
        let expanded = expand_class_expr(
            clsx,
            BTreeMap::from([("root.className".to_owned(), json!("caller"))]),
        );
        let evidence = class_evidence(&expanded);
        assert!(evidence.classes.iter().any(
            |class| class.name == "base" && class.presence == sm::ElementClassPresence::Present
        ));
        assert!(
            evidence.classes.iter().any(|class| class.name == "nested"
                && class.presence == sm::ElementClassPresence::Present)
        );
        assert!(
            evidence
                .classes
                .iter()
                .any(|class| class.name == "on"
                    && class.presence == sm::ElementClassPresence::Present)
        );
        assert!(
            evidence.classes.iter().any(|class| class.name == "caller"
                && class.presence == sm::ElementClassPresence::Present)
        );
        assert!(evidence.classes.iter().any(
            |class| class.name == "maybe" && class.presence == sm::ElementClassPresence::Maybe
        ));
        assert!(!evidence.classes.iter().any(|class| class.name == "off"));
    }

    #[test]
    fn cva_evaluates_proven_variants_passthrough_and_compounds() {
        let cva = registry_class(
            "cva",
            vec![
                json!({"kind":"object","properties":{"tone":slot_expr("root","tone"),"className":{"kind":"literal","value":"pass"}}}),
            ],
            json!({
                "kind":"cva",
                "base":"base",
                "variants":{"tone":{"plain":"tone-plain","loud":"tone-loud"}},
                "defaultVariants":{"tone":"plain"},
                "compoundVariants":[{"variants":{"tone":["loud"]},"classes":["compound"]}],
            }),
        );
        let expanded = expand_class_expr(
            cva,
            BTreeMap::from([("root.tone".to_owned(), json!("loud"))]),
        );
        let evidence = class_evidence(&expanded);
        for class in ["base", "pass"] {
            assert!(
                evidence.classes.iter().any(|entry| entry.name == class
                    && entry.presence == sm::ElementClassPresence::Present),
                "{class} must be proven present"
            );
        }
        for class in ["tone-loud", "compound"] {
            assert!(
                evidence.classes.iter().any(|entry| entry.name == class
                    && entry.presence == sm::ElementClassPresence::Present),
                "{class} must be selected by the proven variant"
            );
        }
        assert!(
            !evidence
                .classes
                .iter()
                .any(|entry| entry.name == "tone-plain")
        );
    }

    #[test]
    fn tailwind_merge_removes_later_conflicts_without_crossing_modifier_boundaries() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"px-2 md:px-3 px-4"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            root.props.get("className"),
            Some(&sm::Expr::Literal {
                value: json!("md:px-3 px-4")
            }),
            "the later unmodified padding wins while the media-modified class remains"
        );
    }

    #[test]
    fn tailwind_merge_preserves_partial_box_side_classes() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"px-3 pr-8"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let evidence = class_evidence(&expanded);
        for name in ["px-3", "pr-8"] {
            assert!(
                evidence.classes.iter().any(|class| class.name == name
                    && class.presence == sm::ElementClassPresence::Present),
                "{name} remains because horizontal padding and one side are not full conflicts: {evidence:#?}"
            );
        }

        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"px-3 p-4"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let evidence = class_evidence(&expanded);
        assert!(
            !evidence.classes.iter().any(|class| class.name == "px-3"),
            "the later all-side padding fully overrides horizontal padding: {evidence:#?}"
        );
        assert!(
            evidence
                .classes
                .iter()
                .any(|class| class.name == "p-4"
                    && class.presence == sm::ElementClassPresence::Present),
            "{evidence:#?}"
        );
    }

    #[test]
    fn extended_theme_keys_and_merge_output_are_deterministic() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"text-caption text-caption text-body"})],
            json!({"kind":"tailwindMerge","theme":{"text":["caption","body"]}}),
        );
        let first = expand_class_expr(merge.clone(), BTreeMap::new());
        let second = expand_class_expr(merge, BTreeMap::new());
        assert_eq!(
            serde_json::to_value(&first.model).expect("json"),
            serde_json::to_value(&second.model).expect("json")
        );
        let sm::Node::Element(root) = &root_component(&first.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            root.props.get("className"),
            Some(&sm::Expr::Literal {
                value: json!("text-body")
            })
        );
    }

    #[test]
    fn omitted_class_props_are_empty_in_closed_instances() {
        let mut child_element = element("child@0", "section", vec![]);
        child_element["props"] = json!({
            "className":{"kind":"array","items":[
                {"kind":"literal","value":"base"},
                slot_expr("child", "className"),
            ]}
        });
        let child = component(
            "child",
            child_element,
            vec![slot("child", "className", "prop")],
        );
        let instance = json!({
            "kind":"instance",
            "id":"root@instance",
            "component":"child",
            "props":{},
            "location":location(),
        });
        let root = component("root", element("root@0", "div", vec![instance]), vec![]);
        let source = model(vec![child, root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let [sm::Node::Element(child)] = root.children.as_slice() else {
            panic!("instance must become one element")
        };
        let evidence = child.class_evidence.as_ref().expect("class evidence");
        assert!(evidence.closed, "{evidence:#?}");
        assert!(evidence.classes.iter().any(
            |class| class.name == "base" && class.presence == sm::ElementClassPresence::Present
        ));
    }

    #[test]
    fn uncertain_merge_conflicts_do_not_contaminate_unrelated_classes() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"inline-flex border border-border"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let evidence = class_evidence(&expanded);
        assert!(
            evidence
                .classes
                .iter()
                .any(|class| class.name == "inline-flex"
                    && class.presence == sm::ElementClassPresence::Present)
        );
    }

    #[test]
    fn appearance_utilities_do_not_make_width_uncertain() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"w-full appearance-none"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let evidence = class_evidence(&expanded);
        for name in ["w-full", "appearance-none"] {
            assert!(
                evidence.classes.iter().any(|class| class.name == name
                    && class.presence == sm::ElementClassPresence::Present),
                "{name} must stay proven: {evidence:#?}"
            );
        }
    }
}
