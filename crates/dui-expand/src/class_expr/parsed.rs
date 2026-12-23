//! Evaluates class expressions that were read from their source text.

use super::Use;
use super::parse::PExpr;
use crate::expander::state::Expander;
use crate::runtime::js_value::{same_json, truthy};
use crate::runtime::value::{ClassText, Eval, RuntimeValue, Scope};
use dui_core::source_model as sm;
use serde_json::Value;

impl<'a> Expander<'a> {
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

    pub(super) fn eval_parsed_class(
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
