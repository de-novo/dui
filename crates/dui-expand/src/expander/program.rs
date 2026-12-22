//! Runs bounded local programs: bindings, loops and pure functions.

use super::state::Expander;
use crate::runtime::js_value::{array_items, same_json, truthy};
use crate::runtime::json::exact_json_runtime;
use crate::runtime::value::{
    Eval, ProgramBinding, ProgramEnv, ProgramFlow, RuntimeObject, RuntimeValue, Scope,
};
use dui_core::source_model as sm;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'a> Expander<'a> {
    pub(crate) fn bind_pure_parameters(
        scope: &mut Scope,
        parameters: &[sm::BindingPattern],
        arguments: &[Option<Eval>],
    ) {
        for (index, parameter) in parameters.iter().enumerate() {
            if let sm::BindingPattern::Rest { .. } = parameter {
                let rest = &arguments[index.min(arguments.len())..];
                let argument = if rest
                    .iter()
                    .all(|value| value.as_ref().is_some_and(|value| value.known))
                {
                    Some(Eval::known(RuntimeValue::LocalArray(Rc::new(
                        RefCell::new(
                            rest.iter()
                                .filter_map(|value| value.as_ref().map(|value| value.value.clone()))
                                .collect(),
                        ),
                    ))))
                } else {
                    None
                };
                Self::bind_pure_parameter(scope, parameter, argument);
            } else {
                Self::bind_pure_parameter(
                    scope,
                    parameter,
                    arguments.get(index).cloned().flatten(),
                );
            }
        }
    }

    pub(crate) fn bind_pure_parameter(
        scope: &mut Scope,
        parameter: &sm::BindingPattern,
        argument: Option<Eval>,
    ) {
        fn pattern_names(pattern: &sm::BindingPattern, out: &mut BTreeSet<String>) {
            match pattern {
                sm::BindingPattern::Identifier { name } | sm::BindingPattern::Rest { name } => {
                    out.insert(name.clone());
                }
                sm::BindingPattern::Default { pattern, .. } => pattern_names(pattern, out),
                sm::BindingPattern::Object {
                    properties, rest, ..
                } => {
                    out.extend(properties.values().cloned());
                    if let Some(rest) = rest {
                        out.insert(rest.clone());
                    }
                }
                sm::BindingPattern::Array { items, rest } => {
                    out.extend(items.iter().cloned());
                    if let Some(rest) = rest {
                        out.insert(rest.clone());
                    }
                }
            }
        }
        pattern_names(parameter, &mut scope.pure_parameters);
        match parameter {
            sm::BindingPattern::Identifier { name } => {
                scope.bindings.remove(name);
                if let Some(argument) = argument
                    && argument.known
                {
                    scope.bindings.insert(name.clone(), argument.value);
                }
            }
            sm::BindingPattern::Rest { name } => {
                scope.bindings.remove(name);
                if let Some(argument) = argument
                    && argument.known
                {
                    scope.bindings.insert(name.clone(), argument.value);
                }
            }
            sm::BindingPattern::Default { pattern, default } => {
                let missing = match &argument {
                    None => true,
                    Some(argument) => {
                        argument.known && matches!(argument.value, RuntimeValue::Undefined)
                    }
                };
                let argument = if missing {
                    default
                        .clone()
                        .map(|value| Eval::known(exact_json_runtime(&value)))
                } else {
                    argument
                };
                Self::bind_pure_parameter(scope, pattern, argument);
            }
            sm::BindingPattern::Object {
                properties,
                rest,
                defaults,
                unsupported_defaults,
            } => {
                let object = argument
                    .filter(|argument| argument.known)
                    .and_then(|argument| match argument.value {
                        RuntimeValue::Object(object) => Some(object),
                        _ => None,
                    });
                for (key, name) in properties {
                    scope.bindings.remove(name);
                    let Some(object) = &object else {
                        continue;
                    };
                    let value = object.fields.get(key).cloned().or_else(|| {
                        if object.fields.contains_key(key) {
                            None
                        } else if object.closed {
                            Some(RuntimeValue::Undefined)
                        } else {
                            None
                        }
                    });
                    let value = match value {
                        Some(RuntimeValue::Undefined) | None => {
                            if unsupported_defaults.contains(key) {
                                None
                            } else {
                                defaults.get(key).map(exact_json_runtime).or(value)
                            }
                        }
                        value => value,
                    };
                    if let Some(value) = value
                        && !matches!(value, RuntimeValue::Unknown)
                    {
                        scope.bindings.insert(name.clone(), value);
                    }
                }
                if let Some(rest) = rest {
                    scope.bindings.remove(rest);
                    if let Some(object) = &object {
                        let fields = object
                            .fields
                            .iter()
                            .filter(|(key, _)| !properties.contains_key(*key))
                            .map(|(key, value)| (key.clone(), value.clone()))
                            .collect();
                        let mut excluded_keys = object.excluded_keys.clone();
                        excluded_keys.extend(properties.keys().cloned());
                        scope.bindings.insert(
                            rest.clone(),
                            RuntimeValue::Object(Rc::new(RuntimeObject {
                                excluded_keys,
                                fields,
                                closed: object.closed,
                            })),
                        );
                    }
                }
            }
            sm::BindingPattern::Array { items, rest } => {
                let values = argument
                    .filter(|argument| argument.known)
                    .and_then(|argument| array_items(&argument.value));
                for (index, name) in items.iter().enumerate() {
                    scope.bindings.remove(name);
                    if let Some(values) = &values {
                        scope.bindings.insert(
                            name.clone(),
                            values
                                .get(index)
                                .cloned()
                                .unwrap_or(RuntimeValue::Undefined),
                        );
                    }
                }
                if let Some(rest) = rest {
                    scope.bindings.remove(rest);
                    if let Some(values) = &values {
                        scope.bindings.insert(
                            rest.clone(),
                            RuntimeValue::Array(values.iter().skip(items.len()).cloned().collect()),
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn program_scope(scope: &Scope, env: &ProgramEnv) -> Scope {
        let mut out = scope.clone();
        for frame in env {
            for (name, binding) in frame {
                out.bindings.insert(name.clone(), binding.value.clone());
            }
        }
        out
    }

    pub(crate) fn program_binding<'b>(
        env: &'b ProgramEnv,
        name: &str,
    ) -> Option<&'b ProgramBinding> {
        env.iter().rev().find_map(|frame| frame.get(name))
    }

    pub(crate) fn program_bind_pattern(
        env: &mut ProgramEnv,
        pattern: &sm::BindingPattern,
        value: RuntimeValue,
        mutable: bool,
    ) -> bool {
        let Some(frame) = env.last_mut() else {
            return false;
        };
        match pattern {
            sm::BindingPattern::Identifier { name } => {
                frame.insert(name.clone(), ProgramBinding { value, mutable });
            }
            sm::BindingPattern::Rest { name } => {
                if matches!(value, RuntimeValue::Array(_) | RuntimeValue::LocalArray(_)) {
                    frame.insert(name.clone(), ProgramBinding { value, mutable });
                }
            }
            sm::BindingPattern::Default { pattern, default } => {
                let value = if matches!(value, RuntimeValue::Undefined) {
                    let Some(default) = default else {
                        return false;
                    };
                    exact_json_runtime(default)
                } else {
                    value
                };
                return Self::program_bind_pattern(env, pattern, value, mutable);
            }
            sm::BindingPattern::Object {
                properties,
                rest,
                defaults,
                unsupported_defaults,
            } => {
                let RuntimeValue::Object(object) = &value else {
                    return false;
                };
                for (key, name) in properties {
                    let present = object
                        .fields
                        .get(key)
                        .cloned()
                        .or_else(|| object.closed.then_some(RuntimeValue::Undefined));
                    let value = match present {
                        Some(RuntimeValue::Undefined) | None => {
                            if unsupported_defaults.contains(key) {
                                return false;
                            }
                            defaults
                                .get(key)
                                .map(exact_json_runtime)
                                .or(present)
                                .unwrap_or(RuntimeValue::Unknown)
                        }
                        Some(value) => value,
                    };
                    if matches!(value, RuntimeValue::Unknown) {
                        return false;
                    }
                    frame.insert(name.clone(), ProgramBinding { value, mutable });
                }
                if let Some(rest) = rest {
                    let fields = object
                        .fields
                        .iter()
                        .filter(|(key, _)| !properties.contains_key(*key))
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect();
                    frame.insert(
                        rest.clone(),
                        ProgramBinding {
                            value: RuntimeValue::Object(Rc::new(RuntimeObject {
                                excluded_keys: {
                                    let mut keys = object.excluded_keys.clone();
                                    keys.extend(properties.keys().cloned());
                                    keys
                                },
                                fields,
                                closed: object.closed,
                            })),
                            mutable,
                        },
                    );
                }
            }
            sm::BindingPattern::Array { items, rest } => {
                let Some(values) = array_items(&value) else {
                    return false;
                };
                for (index, name) in items.iter().enumerate() {
                    frame.insert(
                        name.clone(),
                        ProgramBinding {
                            value: values
                                .get(index)
                                .cloned()
                                .unwrap_or(RuntimeValue::Undefined),
                            mutable,
                        },
                    );
                }
                if let Some(rest) = rest {
                    frame.insert(
                        rest.clone(),
                        ProgramBinding {
                            value: RuntimeValue::LocalArray(Rc::new(RefCell::new(
                                values.iter().skip(items.len()).cloned().collect(),
                            ))),
                            mutable,
                        },
                    );
                }
            }
        }
        true
    }

    pub(crate) fn program_expression(
        &mut self,
        expr: &sm::Expr,
        scope: &Scope,
        env: &ProgramEnv,
        budget: &mut usize,
    ) -> Eval {
        // A direct binding preserves object identity. This is what lets `const copy = local`
        // share the same local collection while an input array stays an immutable input value.
        if let sm::Expr::Binding { name, path } = expr
            && path.is_empty()
            && let Some(binding) = Self::program_binding(env, name)
        {
            return Eval::known(binding.value.clone());
        }
        let inner = Self::program_scope(scope, env);
        self.eval_expr(expr, &inner, None, budget)
    }

    pub(crate) fn program_spend(budget: &mut usize) -> bool {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        true
    }

    pub(crate) fn program_statements(
        &mut self,
        statements: &[sm::ProgramStatement],
        scope: &Scope,
        env: &mut ProgramEnv,
        budget: &mut usize,
    ) -> ProgramFlow {
        for statement in statements {
            if !Self::program_spend(budget) {
                return ProgramFlow::Fail;
            }
            match statement {
                sm::ProgramStatement::Declare {
                    pattern,
                    value,
                    mutable,
                } => {
                    let value = if let Some(value) = value {
                        self.program_expression(value, scope, env, budget)
                    } else {
                        Eval::known(RuntimeValue::Undefined)
                    };
                    if !value.known
                        || !Self::program_bind_pattern(env, pattern, value.value, *mutable)
                    {
                        return ProgramFlow::Fail;
                    }
                }
                sm::ProgramStatement::Assign { name, value } => {
                    let value = self.program_expression(value, scope, env, budget);
                    if !value.known {
                        return ProgramFlow::Fail;
                    }
                    let Some(binding) = env.iter_mut().rev().find_map(|frame| frame.get_mut(name))
                    else {
                        return ProgramFlow::Fail;
                    };
                    if !binding.mutable {
                        return ProgramFlow::Fail;
                    }
                    binding.value = value.value;
                }
                sm::ProgramStatement::Evaluate { expression } => {
                    let value = self.program_expression(expression, scope, env, budget);
                    if !value.known {
                        return ProgramFlow::Fail;
                    }
                }
                sm::ProgramStatement::If {
                    condition,
                    consequent,
                    alternate,
                } => {
                    let condition = self.program_expression(condition, scope, env, budget);
                    if !condition.known {
                        return ProgramFlow::Fail;
                    }
                    env.push(BTreeMap::new());
                    let flow = self.program_statements(
                        if truthy(&condition.value) {
                            consequent
                        } else {
                            alternate
                        },
                        scope,
                        env,
                        budget,
                    );
                    env.pop();
                    if !matches!(flow, ProgramFlow::Normal) {
                        return flow;
                    }
                }
                sm::ProgramStatement::ForOf {
                    pattern,
                    source,
                    body,
                } => {
                    let source = self.program_expression(source, scope, env, budget);
                    if !source.known {
                        return ProgramFlow::Fail;
                    }
                    let snapshot = match &source.value {
                        RuntimeValue::Array(items) => Some(items.clone()),
                        _ => None,
                    };
                    let mut index = 0usize;
                    loop {
                        if !Self::program_spend(budget) || index > 16_384 {
                            return ProgramFlow::Fail;
                        }
                        let item = match &source.value {
                            RuntimeValue::LocalArray(items) => {
                                let items = items.borrow();
                                if index >= items.len() {
                                    break;
                                }
                                items[index].clone()
                            }
                            RuntimeValue::LocalMap(entries) => {
                                let entries = entries.borrow();
                                if index >= entries.len() {
                                    break;
                                }
                                let (key, value) = entries[index].clone();
                                RuntimeValue::LocalArray(Rc::new(RefCell::new(vec![key, value])))
                            }
                            RuntimeValue::Array(_) => {
                                let Some(items) = &snapshot else {
                                    return ProgramFlow::Fail;
                                };
                                if index >= items.len() {
                                    break;
                                }
                                items[index].clone()
                            }
                            _ => return ProgramFlow::Fail,
                        };
                        env.push(BTreeMap::new());
                        let bound = Self::program_bind_pattern(env, pattern, item, false);
                        let flow = if bound {
                            self.program_statements(body, scope, env, budget)
                        } else {
                            ProgramFlow::Fail
                        };
                        env.pop();
                        match flow {
                            ProgramFlow::Normal | ProgramFlow::Continue => {}
                            ProgramFlow::Break => break,
                            ProgramFlow::Return(_) | ProgramFlow::Fail => return flow,
                        }
                        index += 1;
                    }
                }
                sm::ProgramStatement::For {
                    init,
                    condition,
                    update,
                    body,
                } => {
                    env.push(BTreeMap::new());
                    let init_flow = self.program_statements(init, scope, env, budget);
                    if !matches!(init_flow, ProgramFlow::Normal) {
                        env.pop();
                        return ProgramFlow::Fail;
                    }
                    let mut iterations = 0usize;
                    let result = loop {
                        if !Self::program_spend(budget) || iterations >= 16_384 {
                            break ProgramFlow::Fail;
                        }
                        if let Some(condition) = condition {
                            let condition = self.program_expression(condition, scope, env, budget);
                            if !condition.known {
                                break ProgramFlow::Fail;
                            }
                            if !truthy(&condition.value) {
                                break ProgramFlow::Normal;
                            }
                        }
                        env.push(BTreeMap::new());
                        let body_flow = self.program_statements(body, scope, env, budget);
                        env.pop();
                        match body_flow {
                            ProgramFlow::Normal | ProgramFlow::Continue => {}
                            ProgramFlow::Break => break ProgramFlow::Normal,
                            ProgramFlow::Return(_) | ProgramFlow::Fail => break body_flow,
                        }
                        let update_flow = self.program_statements(update, scope, env, budget);
                        if !matches!(update_flow, ProgramFlow::Normal) {
                            break ProgramFlow::Fail;
                        }
                        iterations += 1;
                    };
                    env.pop();
                    if !matches!(result, ProgramFlow::Normal) {
                        return result;
                    }
                }
                sm::ProgramStatement::Continue => return ProgramFlow::Continue,
                sm::ProgramStatement::Break => return ProgramFlow::Break,
                sm::ProgramStatement::Return { value } => {
                    let value = if let Some(value) = value {
                        self.program_expression(value, scope, env, budget)
                    } else {
                        Eval::known(RuntimeValue::Undefined)
                    };
                    return if value.known {
                        ProgramFlow::Return(value.value)
                    } else {
                        ProgramFlow::Fail
                    };
                }
                sm::ProgramStatement::Push { target, values } => {
                    let target = self.program_expression(target, scope, env, budget);
                    if !target.known {
                        return ProgramFlow::Fail;
                    }
                    let RuntimeValue::LocalArray(items) = target.value else {
                        return ProgramFlow::Fail;
                    };
                    let mut pushed = Vec::with_capacity(values.len());
                    for value in values {
                        let value = self.program_expression(value, scope, env, budget);
                        if !value.known {
                            return ProgramFlow::Fail;
                        }
                        pushed.push(value.value);
                    }
                    let mut items = items.borrow_mut();
                    if items.len() + pushed.len() > 16_384 {
                        return ProgramFlow::Fail;
                    }
                    items.extend(pushed);
                }
                sm::ProgramStatement::SetAdd { target, value } => {
                    let target = self.program_expression(target, scope, env, budget);
                    let value = self.program_expression(value, scope, env, budget);
                    if !target.known || !value.known {
                        return ProgramFlow::Fail;
                    }
                    let RuntimeValue::LocalArray(items) = target.value else {
                        return ProgramFlow::Fail;
                    };
                    let mut items = items.borrow_mut();
                    if items.len() >= 16_384 {
                        return ProgramFlow::Fail;
                    }
                    if !items.iter().any(|item| same_json(item, &value.value)) {
                        items.push(value.value);
                    }
                }
                sm::ProgramStatement::MapSet { target, key, value } => {
                    let target = self.program_expression(target, scope, env, budget);
                    let key = self.program_expression(key, scope, env, budget);
                    let value = self.program_expression(value, scope, env, budget);
                    if !target.known || !key.known || !value.known {
                        return ProgramFlow::Fail;
                    }
                    let RuntimeValue::LocalMap(entries) = target.value else {
                        return ProgramFlow::Fail;
                    };
                    let mut entries = entries.borrow_mut();
                    if entries.len() >= 16_384
                        && !entries
                            .iter()
                            .any(|(entry, _)| same_json(entry, &key.value))
                    {
                        return ProgramFlow::Fail;
                    }
                    if let Some((_, existing)) = entries
                        .iter_mut()
                        .find(|(entry, _)| same_json(entry, &key.value))
                    {
                        *existing = value.value;
                    } else {
                        entries.push((key.value, value.value));
                    }
                }
            }
        }
        ProgramFlow::Normal
    }

    pub(crate) fn eval_program(
        &mut self,
        statements: &[sm::ProgramStatement],
        scope: &Scope,
        budget: &mut usize,
    ) -> Eval {
        let mut parameters = BTreeMap::new();
        for name in &scope.pure_parameters {
            if let Some(value) = scope.bindings.get(name) {
                parameters.insert(
                    name.clone(),
                    ProgramBinding {
                        value: value.clone(),
                        mutable: true,
                    },
                );
            }
        }
        let mut env = vec![parameters];
        match self.program_statements(statements, scope, &mut env, budget) {
            ProgramFlow::Return(value) => Eval::known(value),
            ProgramFlow::Normal => Eval::known(RuntimeValue::Undefined),
            _ => Eval::unknown(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::support::{component, element, expand, model, root_component};
    use dui_core::source_model as sm;
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn pure_functions_capture_scope_and_builtins_are_bounded() {
        let closure = json!({
            "kind":"call",
            "callee":{
                "kind":"call",
                "callee":{
                    "kind":"function",
                    "parameters":[{"kind":"identifier","name":"prefix"}],
                    "body":{
                        "kind":"function",
                        "parameters":[{"kind":"identifier","name":"value"}],
                        "body":{"kind":"binary","operator":"+","left":{"kind":"binding","name":"prefix"},"right":{"kind":"binding","name":"value"}}
                    }
                },
                "arguments":[{"kind":"literal","value":"pre-"}]
            },
            "arguments":[{"kind":"literal","value":"value"}]
        });
        let map = json!({"kind":"builtin","name":"map","arguments":[
            {"kind":"array","items":[{"kind":"literal","value":1},{"kind":"literal","value":2}]},
            {"kind":"function","parameters":[{"kind":"identifier","name":"n"}],"body":{"kind":"binary","operator":"+","left":{"kind":"binding","name":"n"},"right":{"kind":"literal","value":1}}}
        ]});
        let filter = json!({"kind":"builtin","name":"filter","arguments":[
            {"kind":"array","items":[{"kind":"literal","value":1},{"kind":"literal","value":2},{"kind":"literal","value":3}]},
            {"kind":"function","parameters":[{"kind":"identifier","name":"n"}],"body":{"kind":"binary","operator":">","left":{"kind":"binding","name":"n"},"right":{"kind":"literal","value":1}}}
        ]});
        let find_index = json!({"kind":"builtin","name":"findIndex","arguments":[
            {"kind":"array","items":[{"kind":"literal","value":1},{"kind":"literal","value":2},{"kind":"literal","value":3}]},
            {"kind":"function","parameters":[{"kind":"identifier","name":"n"}],"body":{"kind":"binary","operator":">","left":{"kind":"binding","name":"n"},"right":{"kind":"literal","value":1}}}
        ]});
        let regex = json!({"kind":"object","properties":{
            "$duiPureRegex":{"kind":"literal","value":true},
            "pattern":{"kind":"literal","value":"a"},
            "global":{"kind":"literal","value":true}
        }});
        let regex_test = json!({"kind":"object","properties":{
            "$duiPureRegex":{"kind":"literal","value":true},
            "pattern":{"kind":"literal","value":"(^|\\s)w-auto(\\s|$)"},
            "global":{"kind":"literal","value":false}
        }});
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({
            "data-closure": closure,
            "data-encode": {"kind":"builtin","name":"encodeURIComponent","arguments":[{"kind":"literal","value":"a b#"}]},
            "data-replace": {"kind":"builtin","name":"replace","arguments":[{"kind":"literal","value":"a b a"},regex,{"kind":"literal","value":"x"}]},
            "data-trim": {"kind":"builtin","name":"trim","arguments":[{"kind":"literal","value":"  ok  "}]},
            "data-slice": {"kind":"builtin","name":"slice","arguments":[{"kind":"literal","value":"abcdef"},{"kind":"literal","value":1},{"kind":"literal","value":3}]},
            "data-map": map,
            "data-filter": filter,
            "data-round": {"kind":"builtin","name":"round","arguments":[{"kind":"literal","value":2.5}]},
            "data-boolean": {"kind":"builtin","name":"boolean","arguments":[{"kind":"literal","value":""}]},
            "data-string": {"kind":"builtin","name":"string","arguments":[{"kind":"literal","value":2.0}]},
            "data-math": {"kind":"builtin","name":"math.max","arguments":[{"kind":"literal","value":2},{"kind":"builtin","name":"math.min","arguments":[{"kind":"literal","value":9},{"kind":"literal","value":4}]}]},
            "data-reduce": {"kind":"builtin","name":"reduce","arguments":[{"kind":"array","items":[{"kind":"literal","value":1},{"kind":"literal","value":2},{"kind":"literal","value":3}]},{"kind":"function","parameters":[{"kind":"identifier","name":"sum"},{"kind":"identifier","name":"n"}],"body":{"kind":"binary","operator":"+","left":{"kind":"binding","name":"sum"},"right":{"kind":"binding","name":"n"}}},{"kind":"literal","value":0}]},
            "data-sorted": {"kind":"builtin","name":"toSorted","arguments":[{"kind":"array","items":[{"kind":"literal","value":3},{"kind":"literal","value":1},{"kind":"literal","value":2}]},{"kind":"function","parameters":[{"kind":"identifier","name":"a"},{"kind":"identifier","name":"b"}],"body":{"kind":"binary","operator":"-","left":{"kind":"binding","name":"a"},"right":{"kind":"binding","name":"b"}}}]},
            "data-join": {"kind":"builtin","name":"join","arguments":[{"kind":"array","items":[{"kind":"literal","value":"a"},{"kind":"literal","value":"b"}]},{"kind":"literal","value":"-"}]},
            "data-arithmetic": {"kind":"binary","operator":"-","left":{"kind":"literal","value":10},"right":{"kind":"binary","operator":"*","left":{"kind":"literal","value":4},"right":{"kind":"literal","value":2}}},
            "data-query": {"kind":"builtin","name":"urlSearchParams.get","arguments":[{"kind":"builtin","name":"urlSearchParams","arguments":[{"kind":"literal","value":"?width=390&name=a+b"}]},{"kind":"literal","value":"width"}]},
            "data-spread": {"kind":"builtin","name":"array","arguments":[{"kind":"literal","value":1},{"kind":"builtin","name":"spread","arguments":[{"kind":"builtin","name":"set","arguments":[{"kind":"array","items":[{"kind":"literal","value":2},{"kind":"literal","value":2},{"kind":"literal","value":3}]}]}]}]},
            "data-set-add": {"kind":"builtin","name":"setAdd","arguments":[{"kind":"array","items":[{"kind":"literal","value":2}]},{"kind":"literal","value":2}]},
            "data-number-int": {"kind":"binary","operator":"&&","left":{"kind":"builtin","name":"number.isInteger","arguments":[{"kind":"builtin","name":"number","arguments":[{"kind":"literal","value":"4"}]}]},"right":{"kind":"unary","operator":"typeof","value":{"kind":"literal","value":"x"}}},
            "data-missing-literal-key": {"kind":"binary","operator":"===","left":{"kind":"index","object":{"kind":"literal","value":{"items":[]}},"key":{"kind":"literal","value":"sourceModel"}},"right":{"kind":"undefined"}},
            "data-missing-locale-filter": {"kind":"builtin","name":"filter","arguments":[{"kind":"builtin","name":"map","arguments":[{"kind":"array","items":[{"kind":"literal","value":{"width":390}}]},{"kind":"function","parameters":[{"kind":"identifier","name":"cell"}],"body":{"kind":"index","object":{"kind":"binding","name":"cell"},"key":{"kind":"literal","value":"locale"}}}]},{"kind":"function","parameters":[{"kind":"identifier","name":"locale"}],"body":{"kind":"binary","operator":"===","left":{"kind":"unary","operator":"typeof","value":{"kind":"binding","name":"locale"}},"right":{"kind":"literal","value":"string"}}}]},
        });
        root_element["props"]["data-record-missing-key"] = json!({"kind":"binary","operator":"===","left":{"kind":"index","object":{"kind":"record","base":{"kind":"object","properties":{"width":{"kind":"literal","value":24}}},"fields":{"className":{"kind":"literal","value":"lucide"}}},"key":{"kind":"literal","value":"height"}},"right":{"kind":"undefined"}});
        root_element["props"]["data-record-unknown-field-key"] = json!({"kind":"binary","operator":"in","left":{"kind":"literal","value":"maybe"},"right":{"kind":"record","base":{"kind":"object","properties":{"width":{"kind":"literal","value":24}}},"fields":{"maybe":{"kind":"opaque","text":"unproven-record-field","reads":[]}}}});
        root_element["props"]["data-fixed"] = json!({"kind":"builtin","name":"number.toFixed","arguments":[{"kind":"literal","value":2.675},{"kind":"literal","value":2}]});
        root_element["props"]["data-fixed-tie"] = json!({"kind":"builtin","name":"number.toFixed","arguments":[{"kind":"literal","value":0.125},{"kind":"literal","value":2}]});
        root_element["props"]["data-fixed-negative"] = json!({"kind":"builtin","name":"number.toFixed","arguments":[{"kind":"literal","value":-0.004},{"kind":"literal","value":2}]});
        root_element["props"]["data-fixed-default"] = json!({"kind":"builtin","name":"number.toFixed","arguments":[{"kind":"literal","value":2.5}]});
        root_element["props"]["data-find-index"] = find_index;
        root_element["props"]["data-index-of"] = json!({"kind":"builtin","name":"indexOf","arguments":[{"kind":"literal","value":"alpha/beta?x"},{"kind":"literal","value":"/"}]});
        root_element["props"]["data-split"] = json!({"kind":"builtin","name":"split","arguments":[{"kind":"literal","value":"alpha/beta?x"},{"kind":"literal","value":"?"}]});
        root_element["props"]["data-regex-test"] = json!({"kind":"builtin","name":"regexTest","arguments":[
            regex_test,
            {"kind":"literal","value":"relative w-full"}
        ]});
        let root = component("root", root_element, vec![]);
        let source = model(vec![root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let expected = [
            ("data-closure", json!("pre-value")),
            ("data-encode", json!("a%20b%23")),
            ("data-replace", json!("x b x")),
            ("data-regex-test", json!(false)),
            ("data-trim", json!("ok")),
            ("data-slice", json!("bc")),
            ("data-map", json!([2.0, 3.0])),
            ("data-filter", json!([2.0, 3.0])),
            ("data-find-index", json!(1.0)),
            ("data-index-of", json!(5.0)),
            ("data-split", json!(["alpha/beta", "x"])),
            ("data-round", json!(3.0)),
            ("data-fixed", json!("2.67")),
            ("data-fixed-tie", json!("0.13")),
            ("data-fixed-negative", json!("-0.00")),
            ("data-fixed-default", json!("3")),
            ("data-boolean", json!(false)),
            ("data-string", json!("2")),
            ("data-math", json!(4.0)),
            ("data-reduce", json!(6.0)),
            ("data-sorted", json!([1.0, 2.0, 3.0])),
            ("data-join", json!("a-b")),
            ("data-arithmetic", json!(2.0)),
            ("data-query", json!("390")),
            ("data-spread", json!([1.0, 2.0, 3.0])),
            ("data-set-add", json!([2.0])),
            ("data-number-int", json!("string")),
            ("data-missing-literal-key", json!(true)),
            ("data-record-missing-key", json!(true)),
            ("data-record-unknown-field-key", json!(true)),
            ("data-missing-locale-filter", json!([])),
        ];
        for (key, value) in expected {
            assert_eq!(
                root.props.get(key),
                Some(&sm::Expr::Literal {
                    value: value.clone()
                }),
                "{key}"
            );
        }
    }
}
