//! Binds the JSON of a response to the `fetch` that asked for it.
use super::{
    extract::Scan,
    host::{Arg, Handle, Step},
    shapes::{Response, written},
    syntax::{At, Tree},
};
use serde_json::{Value, json};

const WRAPPERS: &[&str] = &["ParenthesizedExpression", "AwaitExpression"];

/// A path of the app itself, without a fragment.
fn local(path: &str) -> bool {
    path.starts_with('/') && !path.starts_with("//") && !path.contains(['\\', '#'])
}

/// The local path that a `fetch` call asks for.
fn requested(scan: &Scan<'_>, request: At<'_>) -> Step<Option<String>> {
    let (Some(function), true) = (request.get("expression"), request.is("CallExpression")) else {
        return Ok(None);
    };
    if request.count("arguments") != 1 {
        return Ok(None);
    }
    let fetch = scan.named(function)?.filter(|symbol| {
        let mut files = symbol.declarations.iter().filter_map(|d| d.path.as_deref());
        symbol.name.as_deref() == Some("fetch") && files.any(|file| file.ends_with("/lib.dom.d.ts"))
    });
    let path = request.list("arguments").next();
    let path = path.filter(|path| fetch.is_some() && path.is("StringLiteral"));
    let path = path.and_then(|path| path.text()).filter(|path| local(path));
    Ok(path.map(str::to_owned))
}

/// The path behind the object of `response.json()`. A constant leads to its first value.
fn source(scan: &Scan<'_>, response: At<'_>) -> Step<Option<String>> {
    let Some(request) = response.inside(WRAPPERS) else {
        return Ok(None);
    };
    if !request.is("Identifier") {
        return requested(scan, request);
    }
    let host = scan.host;
    let declared = scan
        .symbol(request)?
        .and_then(|symbol| symbol.value_declaration);
    let declared = host.declaration(declared.as_deref())?.filter(|found| {
        host.enums.kind(found.kind) == "VariableDeclaration"
            && found.list_flags & host.enums.flag("NodeFlags", "Const") != 0
    });
    // The constant can be in another file.
    let Some(tree) = declared
        .map(|found| Tree::below(host, found.id))
        .transpose()?
        .flatten()
    else {
        return Ok(None);
    };
    let value = tree
        .root(&host.enums)
        .and_then(|root| root.get("initializer"));
    match value.and_then(|value| value.inside(WRAPPERS)) {
        Some(request) => requested(scan, request),
        None => Ok(None),
    }
}

/// The type that the code gives to the JSON value.
fn expected(scan: &Scan<'_>, call: At<'_>) -> Step<Option<Handle>> {
    let mut holder = call.parent();
    while let Some(node) = holder.filter(|node| WRAPPERS.contains(&node.kind())) {
        holder = node.parent();
    }
    let Some(holder) = holder else {
        return Ok(None);
    };
    if matches!(
        holder.kind(),
        "AsExpression" | "TypeAssertionExpression" | "VariableDeclaration"
    ) {
        let annotation = holder.get("type");
        let ty = annotation.map(|annotation| written(scan.host, annotation.id()));
        return Ok(ty.transpose()?.flatten());
    }
    if !holder.is("ReturnStatement") {
        return Ok(None);
    }
    let mut function = holder.parent();
    while let Some(node) = function.filter(|node| {
        !matches!(
            node.kind(),
            "FunctionDeclaration" | "ArrowFunction" | "MethodDeclaration" | "FunctionExpression"
        )
    }) {
        function = node.parent();
    }
    let annotation = function.and_then(|function| function.get("type"));
    let promise = annotation.map(|annotation| written(scan.host, annotation.id()));
    let Some(promise) = promise.transpose()?.flatten() else {
        return Ok(None);
    };
    let symbol: Option<Handle> = scan.host.on(&promise, "getSymbol")?;
    if symbol.and_then(|symbol| symbol.name).as_deref() != Some("Promise") {
        return Ok(None);
    }
    let list = scan
        .host
        .checker::<Vec<Handle>>("getTypeArguments", &[Arg::Ref(promise.id)])?;
    Ok(list.unwrap_or_default().into_iter().next())
}

pub(super) fn contract(scan: &Scan<'_>, call: At<'_>) -> Step<Option<Value>> {
    let access = call.get("expression");
    let method = access.and_then(|access| access.get("name")?.text());
    if method != Some("json") || call.count("arguments") != 0 {
        return Ok(None);
    }
    let Some(response) = access.and_then(|access| access.get("expression")) else {
        return Ok(None);
    };
    let Some(path) = source(scan, response)? else {
        return Ok(None);
    };
    let ty = expected(scan, call)?;
    let shape = Response::describe(scan.host, ty.as_ref(), call.id())?;
    Ok(Some(json!({"path":path,"shape":shape})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_path_of_the_app_is_local() {
        for (path, expected) in [
            ("/api", true),
            ("/", true),
            ("/a?b=1\n", true),
            ("//cdn/x", false),
            ("https://x/y", false),
            ("api", false),
            ("/a#b", false),
            ("/a\\b", false),
        ] {
            assert_eq!(local(path), expected, "{path}");
        }
    }
}
