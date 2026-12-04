use super::*;
use std::collections::BTreeMap;

enum Flow {
    Normal,
    Break,
    Continue,
    Return(JValue),
}

fn callee_native(module: &JsModule, node: Ast<'_>) -> Option<Native> {
    if node.kind() == "identifier" {
        return match PackageEvaluator::text(module, node) {
            "createElement" | "createElement" => Some(Native::CreateElement),
            "forwardRef" => Some(Native::ForwardRef),
            "memo" => Some(Native::Memo),
            "createContext" => Some(Native::CreateContext),
            "useContext" => Some(Native::UseContext),
            "useMemo" => Some(Native::UseMemo),
            "jsx" | "jsxs" => Some(Native::Jsx),
            "Boolean" => Some(Native::Boolean),
            "Number" => Some(Native::Number),
            "String" => Some(Native::String),
            _ => None,
        };
    }
    None
}

impl PackageEvaluator {
    fn lookup_global(&self, name: &str) -> Option<JValue> {
        Some(match name {
            "undefined" => JValue::Undefined,
            "NaN" => JValue::Number(f64::NAN),
            "Infinity" => JValue::Number(f64::INFINITY),
            "Object" => JValue::NativeObject("Object"),
            "Array" => JValue::NativeObject("Array"),
            "Boolean" => JValue::Native(Native::Boolean),
            "Number" => JValue::Native(Native::Number),
            "String" => JValue::Native(Native::String),
            _ => return None,
        })
    }

    pub(super) fn module_scope(&mut self, path: &Path) -> EvalResult<Rc<Scope>> {
        if let Some(scope) = self.module_scopes.get(path) {
            return scope.clone().ok_or(EvalFailure);
        }
        if !self.active_modules.insert(path.to_owned()) {
            return fail();
        }
        let result = self.module_scope_inner(path);
        self.active_modules.remove(path);
        self.module_scopes.insert(path.to_owned(), result.clone().ok());
        result
    }

    fn module_scope_inner(&mut self, path: &Path) -> EvalResult<Rc<Scope>> {
        let module = self.parse_module(path)?;
        let scope = Scope::new();
        let root = module.tree.root_node();
        // Function declarations hoist. This is ordinary ES module semantics and is also
        // needed for small mutually referring helper groups.
        for statement in children(root) {
            let target = if statement.kind() == "export_statement" {
                field(statement, "declaration").unwrap_or(statement)
            } else {
                statement
            };
            if target.kind() == "function_declaration"
                && let Some(name) = field(target, "name")
            {
                let value = self.function_value(path, target, &scope);
                scope.define(PackageEvaluator::text(&module, name), value);
            }
        }
        // Static imports bind only the resolved export value. A side-effect-only import is
        // outside the modeled pure subset because package code is never executed.
        for statement in children(root) {
            if statement.kind() != "import_statement" {
                continue;
            }
            let Some(source) = field(statement, "source") else { return fail() };
            let Some(specifier) = Self::string_literal(&module, source) else { return fail() };
            for clause in children(statement) {
                if clause.kind() != "import_clause" {
                    continue;
                }
                for part in children(clause) {
                    match part.kind() {
                        "identifier" => {
                            let alias = Self::text(&module, part).to_owned();
                            let value = self.import_value(path, &specifier, "default")?;
                            scope.define(alias, value);
                        }
                        "namespace_import" => {
                            return fail();
                        }
                        "named_imports" => {
                            for spec in children(part) {
                                if spec.kind() != "import_specifier" {
                                    continue;
                                }
                                let Some(name) = field(spec, "name") else { return fail() };
                                let imported = Self::text(&module, name).to_owned();
                                let alias = field(spec, "alias")
                                    .map(|node| Self::text(&module, node).to_owned())
                                    .unwrap_or_else(|| imported.clone());
                                let value = self.import_value(path, &specifier, &imported)?;
                                scope.define(alias, value);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        for statement in children(root) {
            match self.exec_module_statement(&module, path, statement, &scope)? {
                Flow::Normal => {}
                _ => return fail(),
            }
        }
        Ok(scope)
    }

    fn import_value(&mut self, from: &Path, specifier: &str, export: &str) -> EvalResult<JValue> {
        if specifier == "react" {
            return Ok(match export {
                "createElement" => JValue::Native(Native::CreateElement),
                "forwardRef" => JValue::Native(Native::ForwardRef),
                "memo" => JValue::Native(Native::Memo),
                "createContext" => JValue::Native(Native::CreateContext),
                "useContext" => JValue::Native(Native::UseContext),
                "useMemo" => JValue::Native(Native::UseMemo),
                "default" => return fail(),
                _ => return fail(),
            });
        }
        if specifier == "react/jsx-runtime" {
            return match export {
                "jsx" | "jsxs" => Ok(JValue::Native(Native::Jsx)),
                _ => fail(),
            };
        }
        let target = self.resolve_import_path(from, specifier)?;
        match self.resolve_export(&target, export, 0)? {
            ExportResolution::Local(path, local) => self.exported_value(&path, &local),
            ExportResolution::Host(native) => Ok(JValue::Native(native)),
        }
    }

    fn exec_module_statement(
        &mut self,
        module: &JsModule,
        path: &Path,
        statement: Ast<'_>,
        scope: &Rc<Scope>,
    ) -> EvalResult<Flow> {
        match statement.kind() {
            "import_statement" => Ok(Flow::Normal),
            "export_statement" => {
                if let Some(declaration) = field(statement, "declaration") {
                    return self.exec_module_statement(module, path, declaration, scope);
                }
                if Self::text(module, statement).trim_start().starts_with("export default")
                    && let Some(value) = field(statement, "value")
                {
                    let value = self.eval_expr(module, value, scope, 0)?;
                    scope.define("default", value);
                }
                Ok(Flow::Normal)
            }
            "function_declaration" | "empty_statement" => Ok(Flow::Normal),
            "lexical_declaration" | "variable_declaration" => {
                self.exec_declaration(module, statement, scope)?;
                Ok(Flow::Normal)
            }
            "expression_statement" => {
                if let Some(expr) = first(statement) {
                    // Directive prologues and pure member observations have no effect on the value.
                    if expr.kind() == "string" {
                        return Ok(Flow::Normal);
                    }
                    self.eval_expr(module, expr, scope, 0)?;
                    Ok(Flow::Normal)
                } else {
                    Ok(Flow::Normal)
                }
            }
            _ => fail(),
        }
    }

    fn exec_declaration(
        &mut self,
        module: &JsModule,
        declaration: Ast<'_>,
        scope: &Rc<Scope>,
    ) -> EvalResult<()> {
        for declarator in children(declaration) {
            if declarator.kind() != "variable_declarator" {
                continue;
            }
            let Some(name) = field(declarator, "name") else { return fail() };
            let Some(value_node) = field(declarator, "value") else { return fail() };
            let value = self.eval_expr(module, value_node, scope, 0)?;
            self.bind_pattern(module, name, value, scope, true, 0)?;
        }
        Ok(())
    }

    fn function_value(&self, path: &Path, node: Ast<'_>, scope: &Rc<Scope>) -> JValue {
        JValue::Function(Rc::new(JFunction {
            module: path.to_owned(),
            start: node.start_byte(),
            end: node.end_byte(),
            closure: scope.clone(),
            fields: RefCell::new(BTreeMap::new()),
        }))
    }

    fn bind_pattern(
        &mut self,
        module: &JsModule,
        pattern: Ast<'_>,
        value: JValue,
        scope: &Rc<Scope>,
        define: bool,
        depth: usize,
    ) -> EvalResult<()> {
        self.spend()?;
        if depth > MAX_DEPTH {
            return fail();
        }
        let put = |scope: &Rc<Scope>, name: String, value: JValue| {
            if define {
                scope.define(name, value);
                true
            } else {
                scope.assign(&name, value)
            }
        };
        match pattern.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                let name = Self::text(module, pattern).to_owned();
                if put(scope, name, value) { Ok(()) } else { fail() }
            }
            "assignment_pattern" => {
                let Some(left) = field(pattern, "left") else { return fail() };
                let value = if matches!(value, JValue::Undefined) {
                    let Some(right) = field(pattern, "right") else { return fail() };
                    self.eval_expr(module, right, scope, depth + 1)?
                } else {
                    value
                };
                self.bind_pattern(module, left, value, scope, define, depth + 1)
            }
            "object_assignment_pattern" => {
                let Some(left) = field(pattern, "left") else { return fail() };
                self.bind_pattern(module, left, value, scope, define, depth + 1)
            }
            "object_pattern" => {
                if matches!(value, JValue::Undefined | JValue::Null) {
                    return fail();
                }
                let mut used = BTreeSet::new();
                for part in children(pattern) {
                    match part.kind() {
                        "shorthand_property_identifier_pattern" => {
                            let key = Self::text(module, part).to_owned();
                            used.insert(key.clone());
                            let property = self.get_property(&value, &key)?;
                            self.bind_pattern(module, part, property, scope, define, depth + 1)?;
                        }
                        "pair_pattern" => {
                            let Some(key_node) = field(part, "key") else { return fail() };
                            let key = self.static_property_key(module, key_node, scope)?;
                            used.insert(key.clone());
                            let Some(target) = field(part, "value") else { return fail() };
                            let property = self.get_property(&value, &key)?;
                            self.bind_pattern(module, target, property, scope, define, depth + 1)?;
                        }
                        "object_assignment_pattern" => {
                            let Some(left) = field(part, "left") else { return fail() };
                            if left.kind() != "shorthand_property_identifier_pattern" {
                                return fail();
                            }
                            let key = Self::text(module, left).to_owned();
                            used.insert(key.clone());
                            let property = self.get_property(&value, &key)?;
                            let property = if matches!(property, JValue::Undefined) {
                                let Some(right) = field(part, "right") else { return fail() };
                                self.eval_expr(module, right, scope, depth + 1)?
                            } else {
                                property
                            };
                            let name = Self::text(module, left).to_owned();
                            if !put(scope, name, property) {
                                return fail();
                            }
                        }
                        "rest_pattern" => {
                            let Some(target) = first(part) else { return fail() };
                            let mut rest = BTreeMap::new();
                            if let JValue::Object(object) = &value {
                                for (key, item) in object.fields.borrow().iter() {
                                    if !used.contains(key) {
                                        rest.insert(key.clone(), item.clone());
                                    }
                                }
                            }
                            self.bind_pattern(
                                module,
                                target,
                                self.object_value(rest),
                                scope,
                                define,
                                depth + 1,
                            )?;
                        }
                        _ => return fail(),
                    }
                }
                Ok(())
            }
            "array_pattern" => {
                let items = self.iter_values(&value)?;
                let mut index = 0usize;
                for part in children(pattern) {
                    if part.kind() == "rest_pattern" {
                        let Some(target) = first(part) else { return fail() };
                        let rest = items.iter().skip(index).cloned().collect::<Vec<_>>();
                        self.bind_pattern(
                            module,
                            target,
                            JValue::Array(Rc::new(RefCell::new(rest))),
                            scope,
                            define,
                            depth + 1,
                        )?;
                        continue;
                    }
                    let item = items.get(index).cloned().unwrap_or(JValue::Undefined);
                    self.bind_pattern(module, part, item, scope, define, depth + 1)?;
                    index += 1;
                }
                Ok(())
            }
            "rest_pattern" => {
                let Some(target) = first(pattern) else { return fail() };
                self.bind_pattern(module, target, value, scope, define, depth + 1)
            }
            _ => fail(),
        }
    }

    fn static_property_key(
        &mut self,
        module: &JsModule,
        node: Ast<'_>,
        scope: &Rc<Scope>,
    ) -> EvalResult<String> {
        match node.kind() {
            "property_identifier" | "private_property_identifier" | "number" => {
                Ok(Self::text(module, node).to_owned())
            }
            "string" => Self::string_literal(module, node).ok_or(EvalFailure),
            "computed_property_name" => {
                let Some(expr) = first(node) else { return fail() };
                let value = self.eval_expr(module, expr, scope, 0)?;
                js_string(&value).ok_or(EvalFailure)
            }
            _ => fail(),
        }
    }

    fn iter_values(&mut self, value: &JValue) -> EvalResult<Vec<JValue>> {
        match value {
            JValue::Array(items) => {
                if items.borrow().len() > MAX_COLLECTION {
                    fail()
                } else {
                    Ok(items.borrow().clone())
                }
            }
            JValue::Set(items) => {
                if items.borrow().len() > MAX_COLLECTION {
                    fail()
                } else {
                    Ok(items.borrow().clone())
                }
            }
            JValue::String(text) => Ok(text.chars().map(|ch| JValue::String(ch.to_string())).collect()),
            _ => fail(),
        }
    }

    fn get_property(&mut self, value: &JValue, key: &str) -> EvalResult<JValue> {
        self.spend()?;
        Ok(match value {
            JValue::Undefined | JValue::Null => return fail(),
            JValue::Object(object) => object
                .fields
                .borrow()
                .get(key)
                .cloned()
                .unwrap_or(JValue::Undefined),
            JValue::Function(function) => function
                .fields
                .borrow()
                .get(key)
                .cloned()
                .unwrap_or(JValue::Undefined),
            JValue::Array(items) if key == "length" => {
                JValue::Number(items.borrow().len() as f64)
            }
            JValue::Array(items) => key
                .parse::<usize>()
                .ok()
                .and_then(|index| items.borrow().get(index).cloned())
                .unwrap_or(JValue::Undefined),
            JValue::Set(items) if key == "size" => JValue::Number(items.borrow().len() as f64),
            JValue::String(text) if key == "length" => {
                JValue::Number(text.encode_utf16().count() as f64)
            }
            JValue::String(text) => key
                .parse::<usize>()
                .ok()
                .and_then(|index| text.chars().nth(index))
                .map(|ch| JValue::String(ch.to_string()))
                .unwrap_or(JValue::Undefined),
            JValue::Context(context) if key == "Provider" => JValue::Provider(context.clone()),
            JValue::NativeObject("Object") if key == "prototype" => JValue::NativeObject("Object.prototype"),
            other => return Ok(JValue::BoundMethod(Rc::new(other.clone()), key.to_owned())),
        })
    }

    fn eval_expr(
        &mut self,
        module: &JsModule,
        node: Ast<'_>,
        scope: &Rc<Scope>,
        depth: usize,
    ) -> EvalResult<JValue> {
        self.spend()?;
        if depth > MAX_DEPTH {
            return fail();
        }
        let mut node = node;
        while node.kind() == "parenthesized_expression" {
            let Some(inner) = first(node) else { return fail() };
            node = inner;
        }
        match node.kind() {
            "string" => Ok(JValue::String(
                Self::string_literal(module, node).ok_or(EvalFailure)?,
            )),
            "number" => Self::text(module, node)
                .parse::<f64>()
                .map(JValue::Number)
                .map_err(|_| EvalFailure),
            "true" => Ok(JValue::Bool(true)),
            "false" => Ok(JValue::Bool(false)),
            "null" => Ok(JValue::Null),
            "undefined" => Ok(JValue::Undefined),
            "regex" => {
                let Some(pattern) = field(node, "pattern") else { return fail() };
                let flags = field(node, "flags")
                    .map(|node| Self::text(module, node).to_owned())
                    .unwrap_or_default();
                if flags.chars().any(|flag| !matches!(flag, 'g' | 'i')) {
                    return fail();
                }
                Ok(JValue::Regex(Rc::new(RegexValue {
                    pattern: Self::text(module, pattern).to_owned(),
                    flags,
                })))
            }
            "identifier" | "shorthand_property_identifier" => {
                let name = Self::text(module, node);
                scope
                    .get(name)
                    .or_else(|| self.lookup_global(name))
                    .ok_or(EvalFailure)
            }
            "array" => {
                let mut out = Vec::new();
                for child in children(node) {
                    if child.kind() == "spread_element" {
                        let Some(value) = first(child) else { return fail() };
                        let value = self.eval_expr(module, value, scope, depth + 1)?;
                        out.extend(self.iter_values(&value)?);
                    } else {
                        out.push(self.eval_expr(module, child, scope, depth + 1)?);
                    }
                    if out.len() > MAX_COLLECTION {
                        return fail();
                    }
                }
                Ok(JValue::Array(Rc::new(RefCell::new(out))))
            }
            "object" => {
                let object = JObject::new();
                for child in children(node) {
                    match child.kind() {
                        "pair" => {
                            let Some(key_node) = field(child, "key") else { return fail() };
                            let key = self.static_property_key(module, key_node, scope)?;
                            let Some(value_node) = field(child, "value") else { return fail() };
                            let value = self.eval_expr(module, value_node, scope, depth + 1)?;
                            object.fields.borrow_mut().insert(key, value);
                        }
                        "shorthand_property_identifier" => {
                            let key = Self::text(module, child).to_owned();
                            let value = scope
                                .get(&key)
                                .or_else(|| self.lookup_global(&key))
                                .ok_or(EvalFailure)?;
                            object.fields.borrow_mut().insert(key, value);
                        }
                        "spread_element" => {
                            let Some(value_node) = first(child) else { return fail() };
                            let value = self.eval_expr(module, value_node, scope, depth + 1)?;
                            match value {
                                JValue::Object(source) => object
                                    .fields
                                    .borrow_mut()
                                    .extend(source.fields.borrow().iter().map(|(k, v)| (k.clone(), v.clone()))),
                                JValue::Undefined | JValue::Null | JValue::Bool(_) => {}
                                _ => return fail(),
                            }
                        }
                        _ => return fail(),
                    }
                }
                Ok(JValue::Object(object))
            }
            "template_string" => {
                let mut out = String::new();
                for child in children(node) {
                    match child.kind() {
                        "string_fragment" => out.push_str(Self::text(module, child)),
                        "escape_sequence" => {
                            let raw = Self::text(module, child);
                            out.push_str(&unescape_js(raw).ok_or(EvalFailure)?);
                        }
                        "template_substitution" => {
                            let Some(expr) = first(child) else { return fail() };
                            let value = self.eval_expr(module, expr, scope, depth + 1)?;
                            out.push_str(&js_string(&value).ok_or(EvalFailure)?);
                        }
                        _ => return fail(),
                    }
                }
                Ok(JValue::String(out))
            }
            "ternary_expression" => {
                let condition = self.eval_expr(
                    module,
                    field(node, "condition").ok_or(EvalFailure)?,
                    scope,
                    depth + 1,
                )?;
                let branch = if truthy(&condition) {
                    field(node, "consequence")
                } else {
                    field(node, "alternative")
                };
                self.eval_expr(module, branch.ok_or(EvalFailure)?, scope, depth + 1)
            }
            "binary_expression" => self.eval_binary(module, node, scope, depth),
            "unary_expression" => {
                let operator = field(node, "operator")
                    .map(|node| Self::text(module, node))
                    .unwrap_or("");
                let value = self.eval_expr(
                    module,
                    field(node, "argument").ok_or(EvalFailure)?,
                    scope,
                    depth + 1,
                )?;
                match operator {
                    "!" => Ok(JValue::Bool(!truthy(&value))),
                    "-" => js_number(&value).map(|v| JValue::Number(-v)).ok_or(EvalFailure),
                    "+" => js_number(&value).map(JValue::Number).ok_or(EvalFailure),
                    "typeof" => Ok(JValue::String(type_of(&value).into())),
                    "void" => Ok(JValue::Undefined),
                    _ => fail(),
                }
            }
            "arrow_function" | "function_expression" | "function_declaration" => {
                Ok(self.function_value(self.module_path_for_node(module)?, node, scope))
            }
            "call_expression" => {
                let function = field(node, "function").ok_or(EvalFailure)?;
                let callee = self.eval_expr(module, function, scope, depth + 1)?;
                let mut arguments = Vec::new();
                if let Some(list) = field(node, "arguments") {
                    for argument in children(list) {
                        if argument.kind() == "spread_element" {
                            let Some(value) = first(argument) else { return fail() };
                            let value = self.eval_expr(module, value, scope, depth + 1)?;
                            arguments.extend(self.iter_values(&value)?);
                        } else {
                            arguments.push(self.eval_expr(module, argument, scope, depth + 1)?);
                        }
                        if arguments.len() > MAX_COLLECTION {
                            return fail();
                        }
                    }
                }
                self.invoke(&callee, arguments, depth + 1)
            }
            "member_expression" => {
                let object_node = field(node, "object").ok_or(EvalFailure)?;
                let object = self.eval_expr(module, object_node, scope, depth + 1)?;
                if field(node, "optional_chain").is_some()
                    && matches!(object, JValue::Undefined | JValue::Null)
                {
                    return Ok(JValue::Undefined);
                }
                let Some(property) = field(node, "property") else { return fail() };
                self.get_property(&object, Self::text(module, property))
            }
            "subscript_expression" => {
                let object = self.eval_expr(
                    module,
                    field(node, "object").ok_or(EvalFailure)?,
                    scope,
                    depth + 1,
                )?;
                if field(node, "optional_chain").is_some()
                    && matches!(object, JValue::Undefined | JValue::Null)
                {
                    return Ok(JValue::Undefined);
                }
                let key = self.eval_expr(
                    module,
                    field(node, "index").ok_or(EvalFailure)?,
                    scope,
                    depth + 1,
                )?;
                let key = js_string(&key).ok_or(EvalFailure)?;
                self.get_property(&object, &key)
            }
            "new_expression" => {
                let constructor = field(node, "constructor").ok_or(EvalFailure)?;
                let name = if constructor.kind() == "identifier" {
                    Self::text(module, constructor)
                } else {
                    return fail();
                };
                match name {
                    "Set" => Ok(JValue::Set(Rc::new(RefCell::new(Vec::new())))),
                    _ => fail(),
                }
            }
            "assignment_expression" | "augmented_assignment_expression" => {
                self.eval_assignment(module, node, scope, depth)
            }
            "update_expression" => {
                let argument = field(node, "argument").ok_or(EvalFailure)?;
                let old = self.eval_expr(module, argument, scope, depth + 1)?;
                let Some(number) = js_number(&old) else { return fail() };
                let delta = if Self::text(module, node).contains("++") { 1.0 } else { -1.0 };
                let new = JValue::Number(number + delta);
                self.assign_target(module, argument, new.clone(), scope, depth + 1)?;
                Ok(if Self::text(module, node).starts_with(['+', '-']) { new } else { old })
            }
            "sequence_expression" => {
                let mut out = JValue::Undefined;
                for child in children(node) {
                    out = self.eval_expr(module, child, scope, depth + 1)?;
                }
                Ok(out)
            }
            _ => fail(),
        }
    }

    fn module_path_for_node(&self, module: &JsModule) -> EvalResult<PathBuf> {
        self.modules
            .iter()
            .find(|(_, candidate)| std::ptr_eq(candidate.as_ref(), module))
            .map(|(path, _)| path.clone())
            .ok_or(EvalFailure)
    }

    fn eval_binary(
        &mut self,
        module: &JsModule,
        node: Ast<'_>,
        scope: &Rc<Scope>,
        depth: usize,
    ) -> EvalResult<JValue> {
        let operator = field(node, "operator")
            .map(|node| Self::text(module, node).to_owned())
            .ok_or(EvalFailure)?;
        let left_node = field(node, "left").ok_or(EvalFailure)?;
        let right_node = field(node, "right").ok_or(EvalFailure)?;
        if operator == "&&" {
            let left = self.eval_expr(module, left_node, scope, depth + 1)?;
            return if truthy(&left) {
                self.eval_expr(module, right_node, scope, depth + 1)
            } else {
                Ok(left)
            };
        }
        if operator == "||" {
            let left = self.eval_expr(module, left_node, scope, depth + 1)?;
            return if truthy(&left) {
                Ok(left)
            } else {
                self.eval_expr(module, right_node, scope, depth + 1)
            };
        }
        if operator == "??" {
            let left = self.eval_expr(module, left_node, scope, depth + 1)?;
            return if matches!(left, JValue::Undefined | JValue::Null) {
                self.eval_expr(module, right_node, scope, depth + 1)
            } else {
                Ok(left)
            };
        }
        let left = self.eval_expr(module, left_node, scope, depth + 1)?;
        let right = self.eval_expr(module, right_node, scope, depth + 1)?;
        match operator.as_str() {
            "+" => {
                if matches!(left, JValue::String(_)) || matches!(right, JValue::String(_)) {
                    let left = js_string(&left).ok_or(EvalFailure)?;
                    let right = js_string(&right).ok_or(EvalFailure)?;
                    Ok(JValue::String(format!("{left}{right}")))
                } else {
                    Ok(JValue::Number(
                        js_number(&left).ok_or(EvalFailure)? + js_number(&right).ok_or(EvalFailure)?,
                    ))
                }
            }
            "-" | "*" | "/" | "%" => {
                let a = js_number(&left).ok_or(EvalFailure)?;
                let b = js_number(&right).ok_or(EvalFailure)?;
                let value = match operator.as_str() {
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    _ => a % b,
                };
                Ok(JValue::Number(value))
            }
            "===" => Ok(JValue::Bool(strict_equal(&left, &right))),
            "!==" => Ok(JValue::Bool(!strict_equal(&left, &right))),
            "==" => Ok(JValue::Bool(loose_equal(&left, &right))),
            "!=" => Ok(JValue::Bool(!loose_equal(&left, &right))),
            ">" | ">=" | "<" | "<=" => {
                let result = match (&left, &right) {
                    (JValue::String(a), JValue::String(b)) => match operator.as_str() {
                        ">" => a > b,
                        ">=" => a >= b,
                        "<" => a < b,
                        _ => a <= b,
                    },
                    _ => {
                        let a = js_number(&left).ok_or(EvalFailure)?;
                        let b = js_number(&right).ok_or(EvalFailure)?;
                        match operator.as_str() {
                            ">" => a > b,
                            ">=" => a >= b,
                            "<" => a < b,
                            _ => a <= b,
                        }
                    }
                };
                Ok(JValue::Bool(result))
            }
            "in" => {
                let JValue::String(key) = left else { return fail() };
                let JValue::Object(object) = right else { return fail() };
                Ok(JValue::Bool(object.fields.borrow().contains_key(&key)))
            }
            _ => fail(),
        }
    }

    fn eval_assignment(
        &mut self,
        module: &JsModule,
        node: Ast<'_>,
        scope: &Rc<Scope>,
        depth: usize,
    ) -> EvalResult<JValue> {
        let left = field(node, "left").ok_or(EvalFailure)?;
        let right = field(node, "right").ok_or(EvalFailure)?;
        let mut value = self.eval_expr(module, right, scope, depth + 1)?;
        if node.kind() == "augmented_assignment_expression" {
            let operator = field(node, "operator")
                .map(|node| Self::text(module, node))
                .ok_or(EvalFailure)?;
            let old = self.eval_expr(module, left, scope, depth + 1)?;
            value = match operator {
                "+=" => {
                    if matches!(old, JValue::String(_)) || matches!(value, JValue::String(_)) {
                        JValue::String(format!(
                            "{}{}",
                            js_string(&old).ok_or(EvalFailure)?,
                            js_string(&value).ok_or(EvalFailure)?
                        ))
                    } else {
                        JValue::Number(
                            js_number(&old).ok_or(EvalFailure)?
                                + js_number(&value).ok_or(EvalFailure)?,
                        )
                    }
                }
                "-=" => JValue::Number(
                    js_number(&old).ok_or(EvalFailure)? - js_number(&value).ok_or(EvalFailure)?,
                ),
                _ => return fail(),
            };
        }
        self.assign_target(module, left, value.clone(), scope, depth + 1)?;
        Ok(value)
    }

    fn assign_target(
        &mut self,
        module: &JsModule,
        target: Ast<'_>,
        value: JValue,
        scope: &Rc<Scope>,
        depth: usize,
    ) -> EvalResult<()> {
        match target.kind() {
            "identifier" => {
                if scope.assign(Self::text(module, target), value.clone()) {
                    Ok(())
                } else {
                    fail()
                }
            }
            "member_expression" => {
                let object = self.eval_expr(
                    module,
                    field(target, "object").ok_or(EvalFailure)?,
                    scope,
                    depth + 1,
                )?;
                let Some(property) = field(target, "property") else { return fail() };
                let key = Self::text(module, property);
                match object {
                    JValue::Object(object) => {
                        object.fields.borrow_mut().insert(key.into(), value);
                        Ok(())
                    }
                    JValue::Function(function) => {
                        function.fields.borrow_mut().insert(key.into(), value);
                        Ok(())
                    }
                    _ => fail(),
                }
            }
            "subscript_expression" => {
                let object = self.eval_expr(
                    module,
                    field(target, "object").ok_or(EvalFailure)?,
                    scope,
                    depth + 1,
                )?;
                let key = self.eval_expr(
                    module,
                    field(target, "index").ok_or(EvalFailure)?,
                    scope,
                    depth + 1,
                )?;
                let key = js_string(&key).ok_or(EvalFailure)?;
                match object {
                    JValue::Object(object) => {
                        object.fields.borrow_mut().insert(key, value);
                        Ok(())
                    }
                    JValue::Array(items) => {
                        let index = key.parse::<usize>().map_err(|_| EvalFailure)?;
                        if index >= items.borrow().len() || index >= MAX_COLLECTION {
                            return fail();
                        }
                        items.borrow_mut()[index] = value;
                        Ok(())
                    }
                    _ => fail(),
                }
            }
            "object_pattern" | "array_pattern" => {
                self.bind_pattern(module, target, value, scope, false, depth + 1)
            }
            _ => fail(),
        }
    }
}
