//! Owns expressions that write: assignments and `++` or `--`.

use super::{
    interpreter::Interpreter,
    operators::{Assigned, compound_assignment},
    syntax::field,
    value::{Scope, V, numeric, object_key, set_item},
};
use tree_sitter::Node as Ast;

impl<'a> Interpreter<'a> {
    pub(super) fn eval_assignment(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let (Some(target), Some(right)) = (field(node, "left"), field(node, "right")) else {
            return self.unknown(node, scope);
        };
        let operator = node.child(1).map_or("=", |operator| scope.text(operator));
        let right = self.eval(right, scope);
        let value = if operator == "=" {
            right
        } else {
            let current = self.eval(target, scope);
            match compound_assignment(operator, current, right) {
                Assigned::New(value) => value,
                Assigned::Kept(current) => return current,
            }
        };
        if self.write(target, value.clone(), scope) {
            value
        } else {
            self.unknown(node, scope)
        }
    }

    /// Writes to an assignment target. Returns whether the model supports the target.
    fn write(&mut self, target: Ast<'a>, value: V<'a>, scope: &Scope<'a>) -> bool {
        match target.kind() {
            "identifier" => {
                scope.assign(scope.text(target), value);
                true
            }
            "member_expression" => {
                let (Some(object), Some(property)) =
                    (field(target, "object"), field(target, "property"))
                else {
                    return false;
                };
                let object = self.eval(object, scope);
                let property = scope.text(property);
                let written = self.set_property(object.clone(), property, value);
                if !written {
                    self.invalidate_assignment_target(object, property);
                }
                written
            }
            "subscript_expression" => {
                let (Some(object), Some(index)) = (field(target, "object"), field(target, "index"))
                else {
                    return false;
                };
                let object = self.eval(object, scope);
                let key = self.eval(index, scope);
                write_indexed(&object, key, value)
            }
            _ => false,
        }
    }

    pub(super) fn eval_update(&mut self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        let Some(argument) = field(node, "argument").filter(|arg| arg.kind() == "identifier")
        else {
            return self.unknown(node, scope);
        };
        let name = scope.text(argument);
        let Some(number) = numeric(&self.global_value(name)) else {
            return V::unknown("unproven update operand");
        };
        let increments = field(node, "operator").is_some_and(|op| scope.text(op) == "++");
        let new = V::Number(number + if increments { 1.0 } else { -1.0 });
        scope.assign(name, new.clone());
        new
    }
}

fn write_indexed<'a>(object: &V<'a>, key: V<'a>, value: V<'a>) -> bool {
    match (object, key) {
        (V::Object(fields), key) => {
            let Some(key) = object_key(key) else {
                return false;
            };
            fields.borrow_mut().insert(key, value);
            true
        }
        (V::Array(items), V::Number(index)) if index >= 0.0 => {
            set_item(&mut items.borrow_mut(), index as usize, value);
            true
        }
        _ => false,
    }
}
