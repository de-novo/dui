//! Reads `definePrimitive` and `usePrimitive` calls: names, state, slots and their conditions.
use super::{
    extract::{Base, Scan, row},
    host::{Arg, Step},
    shapes,
    syntax::{At, Tree, relative},
};
use serde_json::{Value, json};

/// The first option that an expression reads, such as `open` in `!options.open`.
fn option_read(node: At<'_>, parameter: &str) -> Option<String> {
    if let Some(key) = state_key(node, parameter) {
        return Some(key.to_owned());
    }
    node.children()
        .find_map(|child| option_read(child, parameter))
}

/// The name in `parameter.name`.
fn state_key<'t>(node: At<'t>, parameter: &str) -> Option<&'t str> {
    let object = node.get("expression")?;
    let direct = node.is("PropertyAccessExpression")
        && object.is("Identifier")
        && object.text() == Some(parameter);
    node.get("name").filter(|_| direct)?.text()
}

fn parameter<'t>(function: At<'t>) -> Option<&'t str> {
    let name = function.list("parameters").next()?.get("name")?;
    name.text().filter(|_| name.is("Identifier"))
}

/// Which option each state key reads.
fn controls(state: Option<At<'_>>) -> Vec<Value> {
    let read = state.and_then(|state| Some((parameter(state)?, state.returned_object()?)));
    let Some((parameter, object)) = read else {
        return Vec::new();
    };
    let assigned = object
        .list("properties")
        .filter(|p| p.is("PropertyAssignment"));
    let pairs = assigned.map(|property| {
        let key = property.get("name").map(|name| name.label());
        let value = property
            .get("initializer")
            .filter(|_| key.as_deref() != Some(""));
        json!([key, value.and_then(|value| option_read(value, parameter))])
    });
    pairs.collect()
}

impl Scan<'_> {
    /// The condition under which a slot is present.
    fn presence(&self, function: At<'_>) -> Step<Value> {
        let Some(parameter) = parameter(function) else {
            return Ok(json!({}));
        };
        let Some(body) = function.returned() else {
            return Ok(json!({"parameter":parameter}));
        };
        let key = |node: Option<At<'_>>| {
            let key = state_key(node?.plain()?, parameter)?;
            Some(Value::from(key))
        };
        let side = |name: &str| body.get(name);
        let literal = |other: &Option<Value>, name: &str| {
            let other = other.as_ref().and_then(Value::as_str);
            let node = side(name).filter(|_| other.is_some_and(|key| !key.is_empty()));
            node.map(|node| self.literal(node)).transpose()
        };
        let (left, right) = (key(side("left")), key(side("right")));
        let left_literal = literal(&right, "left")?.flatten();
        let right_literal = literal(&left, "right")?.flatten();
        let unary = body.prefix().filter(|_| body.is("PrefixUnaryExpression"));
        let binary = body.get("operatorToken");
        let binary = binary.filter(|_| body.is("BinaryExpression"));
        let read = row([
            ("key", key(Some(body))),
            ("unary", unary.map(Value::from)),
            ("operand", key(side("operand"))),
            ("binary", binary.map(|token| token.listed().into())),
            ("left", left),
            ("right", right),
            ("leftLiteral", left_literal),
            ("rightLiteral", right_literal),
        ]);
        Ok(json!({"parameter":parameter,"body":read}))
    }

    fn entry(&self, property: At<'_>) -> Step<Value> {
        if !property.is("PropertyAssignment") {
            return Ok(json!({}));
        }
        let call = property.get("initializer").and_then(At::plain);
        let argument = call.and_then(|call| call.list("arguments").next()?.plain());
        let present = argument.and_then(|argument| argument.property("present"));
        let present = match (present, present.and_then(At::function)) {
            (_, Some(function)) => Some(self.presence(function)?),
            (Some(_), None) => Some(Value::Null),
            (None, None) => None,
        };
        let is = |node: Option<At<'_>>, kind| Some(node.is_some_and(|node| node.is(kind)).into());
        Ok(row([
            ("name", property.get("name").map(|name| name.label().into())),
            ("start", Some(property.start().into())),
            ("end", Some(property.end().into())),
            ("line", Some(property.line().into())),
            ("call", is(call, "CallExpression")),
            ("object", is(argument, "ObjectLiteralExpression")),
            ("present", present),
        ]))
    }

    /// The type that a state function returns.
    fn state_shape(&self, state: At<'_>) -> Step<Value> {
        let ty = self.host.type_at(state.id())?;
        let signatures = ty.map(|ty| self.host.signatures(&ty, "Call")).transpose()?;
        let signature = signatures.into_iter().flatten().next();
        let returned = signature.map(|signature| {
            let signature = [Arg::Ref(signature.id)];
            self.host.checker("getReturnTypeOfSignature", &signature)
        });
        let returned = returned.transpose()?.flatten();
        shapes::object(self.host, returned.as_ref(), state.id(), 0)
    }

    /// A `definePrimitive` call. The module owns it.
    pub fn primitive(&self, call: At<'_>, base: &Base<'_>, package: &Value) -> Step<Value> {
        let definition = call.list("arguments").next().and_then(At::plain);
        let property = |name: &str| definition?.property(name);
        let name = property("name").filter(|name| name.is("PropertyAssignment"));
        let name = name.and_then(|name| name.get("initializer")?.plain());
        let name = name
            .filter(|name| name.is("StringLiteral"))
            .and_then(|name| name.text());
        let state = property("state").and_then(At::function);
        let slots = property("slots").and_then(At::function);
        let slots = slots.and_then(|slots| slots.returned_object());
        let shape = state.map(|state| self.state_shape(state)).transpose()?;
        let entries = slots.map(|slots| {
            let entries = slots.list("properties").map(|entry| self.entry(entry));
            entries.collect::<Step<Vec<_>>>()
        });
        let object = definition.is_some_and(|value| value.is("ObjectLiteralExpression"));
        let site = row([
            ("object", Some(object.into())),
            ("shape", shape),
            ("controls", Some(controls(state).into())),
            ("entries", entries.transpose()?.map(Value::from)),
        ]);
        let mut fact = base.fact("primitiveObservation", site);
        fact["owner"] = "(module)".into();
        fact["package"] = package.clone();
        if let Some(name) = name.filter(|name| !name.is_empty()) {
            fact["primitive"] = name.into();
        }
        Ok(fact)
    }

    /// The `definePrimitive` call behind the first argument of `usePrimitive`.
    fn definition(&self, call: At<'_>) -> Step<Option<Value>> {
        let host = self.host;
        let name = call
            .list("arguments")
            .next()
            .filter(|name| name.is("Identifier"));
        let symbol = name.map(|name| self.symbol(name)).transpose()?.flatten();
        let declared = symbol.and_then(|symbol| symbol.value_declaration);
        let declared = host.declaration(declared.as_deref())?;
        let declared =
            declared.filter(|found| host.enums.kind(found.kind) == "VariableDeclaration");
        let tree = declared
            .map(|found| Tree::below(host, found.id))
            .transpose()?;
        let Some(tree) = tree.flatten() else {
            return Ok(None);
        };
        let value = tree
            .root(&host.enums)
            .and_then(|root| root.get("initializer"));
        let value = value.filter(|value| value.is("CallExpression"));
        let Some((value, callee)) = value.and_then(|value| Some((value, value.get("expression")?)))
        else {
            return Ok(None);
        };
        let callee = self.named(callee)?.unwrap_or_default();
        Ok(Some(row([
            ("symbol", callee.name.as_deref().map(Value::from)),
            (
                "path",
                Some(callee.declared_in().unwrap_or_default().into()),
            ),
            ("file", Some(relative(self.root, &tree.file).into())),
            ("start", Some(value.start().into())),
            ("end", Some(value.end().into())),
        ])))
    }

    /// A `usePrimitive` call with the variables that its options read.
    pub fn instance(&self, call: At<'_>) -> Step<Option<Value>> {
        let Some(target) = self.definition(call)? else {
            return Ok(None);
        };
        let object = call.list("arguments").nth(1).and_then(At::plain);
        let object = object.filter(|object| object.is("ObjectLiteralExpression"));
        let mut options = Vec::new();
        for property in object.iter().flat_map(|object| object.list("properties")) {
            let name = property.get("name");
            let value = match property.kind() {
                "PropertyAssignment" => property.get("initializer").and_then(At::plain),
                "ShorthandPropertyAssignment" => name,
                _ => None,
            };
            let value = value.filter(|value| value.is("Identifier"));
            let binding = value.map(|value| self.binding(value)).transpose()?;
            options.push(json!([name.map(|name| name.label()), binding]));
        }
        Ok(Some(json!({"target":target,"options":options})))
    }
}
