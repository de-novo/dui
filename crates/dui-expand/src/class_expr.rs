//! Conservative finite evaluation of class expressions. The evaluator never guesses an
//! opaque runtime value; it only unions finite source arms and keeps opaque tails open.

use crate::{Eval, Expander, RuntimeValue, Scope, runtime_string, same_json, truthy};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::BTreeSet;

const MAX_ALTERNATIVES: usize = 96;

#[derive(Clone, Debug)]
pub(crate) struct ClassText {
    /// Exact finite alternatives when `open` is false. When `open` is true these are
    /// known examples only, never a closed enumeration.
    pub(crate) alternatives: BTreeSet<String>,
    pub(crate) open: bool,
    pub(crate) sources: Vec<sm::CallerClassSource>,
}

impl ClassText {
    pub(crate) fn literal(text: impl Into<String>) -> Self {
        Self {
            alternatives: BTreeSet::from([text.into()]),
            open: false,
            sources: Vec::new(),
        }
    }
    fn unknown() -> Self {
        Self {
            alternatives: BTreeSet::new(),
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
            open: self.open || other.open || overflowed,
            sources: merge_sources(&self.sources, &other.sources),
        }
    }
    pub(crate) fn concat(&self, other: &Self) -> Self {
        if self.open || other.open {
            return Self {
                alternatives: BTreeSet::new(),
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
                        open: true,
                        sources: merge_sources(&self.sources, &other.sources),
                    };
                }
            }
        }
        Self {
            alternatives: out,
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
                        open: true,
                        sources: merge_sources(&self.sources, &other.sources),
                    };
                }
            }
        }
        Self {
            alternatives: out,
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
        (!self.open && self.alternatives.len() == 1)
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
        let mut facts = Vec::new();
        // An open class set cannot prove presence from a finite sample either: the
        // opaque portion may be the whole runtime value. Keep static tokens as `maybe`
        // evidence only; absence is still impossible because `closed` is false.
        let present: BTreeSet<String> = if self.open { BTreeSet::new() } else { yes };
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
enum Use {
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
        | RuntimeValue::Object(_)
        | RuntimeValue::NodeContent(_)
        | RuntimeValue::FunctionContent(_) => None,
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
            sm::Expr::Literal { value } => {
                self.class_from_eval(Eval::known(crate::json_runtime(value)), item_use)
            }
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
            _ => {
                let value = self.eval_expr(expr, scope, None, budget);
                self.class_from_eval(value, item_use)
            }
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
            PExpr::Literal(value) => {
                self.class_from_eval(Eval::known(crate::json_runtime(value)), item_use)
            }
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
            _ => {
                let old = self.eval_parsed_class(expr, reads, scope, false, budget);
                old
            }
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
            PExpr::Literal(value) => Eval::known(crate::json_runtime(value)),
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

#[derive(Clone, Debug)]
enum PExpr {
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
        loop {
            let Some(Tok::Op(op)) = self.peek() else {
                break;
            };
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
            left = PExpr::Binary(op.into(), Box::new(left), Box::new(right));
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
