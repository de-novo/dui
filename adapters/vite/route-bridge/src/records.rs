//! Convert live route records to the probe's serializable representation.
use crate::{Output, call, get, is_element, js_string, object, optional, set, state};
use js_sys::{Array, Reflect};
use wasm_bindgen::{JsCast, JsValue};

const LIMIT: usize = 40;

fn kind(name: &str) -> Output {
    object(&[("kind", name.into())])
}

fn named(kind: &str, name: JsValue) -> Output {
    object(&[("kind", kind.into()), ("name", name)])
}

pub(crate) fn source(value: &JsValue) -> Output {
    let prototype = get(&get(&js_sys::global(), "Function")?, "prototype")?;
    call(
        &get(&prototype, "toString")?,
        "call",
        std::slice::from_ref(value),
    )
}

fn fallback(value: JsValue, default: &str) -> JsValue {
    if value.is_truthy() {
        value
    } else {
        default.into()
    }
}

fn identity_ref(value: &JsValue, identity: &JsValue) -> Output {
    let out = object(&[
        ("kind", "component".into()),
        ("module", get(identity, "module")?),
        ("export", get(identity, "export")?),
    ])?;
    if value.is_function() {
        set(&out, "name", &fallback(get(value, "name")?, ""))?;
        if let Ok(text) = source(value) {
            set(&out, "source", &text)?;
        }
    } else {
        for key in ["type", "render"] {
            let inner = get(value, key)?;
            if inner.is_function() {
                set(&out, key, &type_ref(&inner, 8, &mut Vec::new())?)?;
            }
        }
    }
    Ok(out)
}

fn component(value: &JsValue) -> Output {
    type_ref(value, 0, &mut Vec::new())
}

fn type_ref(value: &JsValue, depth: usize, loaders: &mut Vec<JsValue>) -> Output {
    if value.is_string() {
        return named("intrinsic", value.clone());
    }
    if value.is_symbol() {
        return named("symbol", js_string(value)?.into());
    }
    if !value.is_function() && !value.is_object() {
        return object(&[("kind", value.js_typeof())]);
    }
    let state = state();
    let key = value.unchecked_ref();
    let library = state.library_types.get(key);
    if library.is_truthy() {
        return named("library", library);
    }
    let identity = state.identities.get(key);
    if identity.is_truthy() {
        return identity_ref(value, &identity);
    }
    if value.is_function() {
        return object(&[
            ("kind", "function".into()),
            ("name", fallback(get(value, "name")?, "")),
            ("source", source(value)?),
        ]);
    }
    if depth < 6 {
        for (key, tag) in [("type", "memo"), ("render", "forwardRef")] {
            let inner = get(value, key)?;
            if inner.is_function() {
                return object(&[
                    ("kind", tag.into()),
                    (key, type_ref(&inner, depth + 1, loaders)?),
                ]);
            }
        }
    }
    let loader = state.lazy_loaders.get(key);
    if loader.is_truthy() {
        return lazy_resolution(&loader, loaders, true);
    }
    named(
        "object",
        fallback(optional(&get(value, "constructor")?, "name")?, "object"),
    )
}

fn module_component(
    out: &JsValue,
    namespace: &JsValue,
    loaders: &mut Vec<JsValue>,
) -> Result<(), JsValue> {
    if !namespace.is_object() {
        return set(out, "error", &"lazy loader did not return an object".into());
    }
    for key in ["Component", "default"] {
        if Reflect::has(namespace, &key.into())? {
            return set(
                out,
                "component",
                &type_ref(&get(namespace, key)?, 0, loaders)?,
            );
        }
    }
    let keys = call(
        &get(&js_sys::global(), "Object")?,
        "keys",
        std::slice::from_ref(namespace),
    )?
    .unchecked_into::<Array>();
    let exports = Array::new();
    for key in keys.iter() {
        if Reflect::get(namespace, &key)?.is_function() {
            exports.push(&key);
        }
    }
    match exports.length() {
        0 => set(
            out,
            "error",
            &"lazy module exposes no component function".into(),
        ),
        1 => set(
            out,
            "component",
            &type_ref(&Reflect::get(namespace, &exports.get(0))?, 0, loaders)?,
        ),
        _ => set(
            out,
            "error",
            &format!(
                "ambiguous lazy component exports: {}",
                String::from(exports.join(", "))
            )
            .into(),
        ),
    }
}

fn lazy_resolution(loader: &JsValue, loaders: &mut Vec<JsValue>, tagged: bool) -> Output {
    let out = if tagged { kind("lazy")? } else { object(&[])? };
    let result = state().lazy_results.get(loader.unchecked_ref());
    if !result.is_truthy() {
        set(&out, "error", &"lazy loader was not evaluated".into())?;
    } else if get(&result, "status")? == "error" {
        set(&out, "error", &get(&result, "error")?)?;
    } else if loaders.contains(loader) || loaders.len() >= LIMIT {
        set(
            &out,
            "error",
            &"cyclic or excessively nested lazy component".into(),
        )?;
    } else {
        loaders.push(loader.clone());
        module_component(&out, &get(&result, "value")?, loaders)?;
        loaders.pop();
    }
    Ok(out)
}

fn simple_props(props: &JsValue) -> Output {
    let out = object(&[])?;
    for key in ["to", "replace", "caseSensitive", "path", "index"] {
        let value = optional(props, key)?;
        if value.is_string() || value.as_f64().is_some() || value.as_bool().is_some() {
            set(&out, key, &value)?;
        }
    }
    Ok(out)
}

fn read_children(
    child: &JsValue,
    children: &Array,
    depth: usize,
    arrays: &mut Vec<JsValue>,
) -> Result<(), JsValue> {
    if Array::is_array(child) {
        if arrays.len() >= LIMIT || arrays.contains(child) {
            return Err(
                "route element nesting exceeded the deterministic enumeration bound".into(),
            );
        }
        arrays.push(child.clone());
        for index in 0..array_length(child)? {
            if !Reflect::has(child, &index.into())? {
                continue;
            }
            read_children(
                &Reflect::get(child, &index.into())?,
                children,
                depth,
                arrays,
            )?;
        }
        arrays.pop();
    } else if depth < LIMIT && is_element(child) {
        children.push(&element(child, depth + 1, arrays)?);
    }
    Ok(())
}

fn element(value: &JsValue, depth: usize, arrays: &mut Vec<JsValue>) -> Output {
    let children = Array::new();
    let props = get(value, "props")?;
    read_children(&optional(&props, "children")?, &children, depth, arrays)?;
    object(&[
        ("kind", "react-element".into()),
        ("type", component(&get(value, "type")?)?),
        ("props", simple_props(&props)?),
        ("children", children.into()),
    ])
}

pub(crate) fn array_length(array: &JsValue) -> Result<u32, JsValue> {
    get(array, "length")?
        .as_f64()
        .map(|n| n as u32)
        .ok_or_else(|| "invalid array length".into())
}

// Array iteration reads length again after each item, including holes.
pub(crate) fn visit_array(
    array: &JsValue,
    mut visit: impl FnMut(JsValue) -> Result<(), JsValue>,
) -> Result<(), JsValue> {
    let mut index = 0;
    while index < array_length(array)? {
        visit(Reflect::get(array, &index.into())?)?;
        index += 1;
    }
    Ok(())
}

// Array.map snapshots length and skips absent indices, including trailing holes.
pub(crate) fn serialize_array(routes: &JsValue, seen: &mut Vec<JsValue>) -> Result<Array, JsValue> {
    let length = array_length(routes)?;
    let records = Array::new_with_length(length);
    for index in 0..length {
        let key = index.into();
        if Reflect::has(routes, &key)? {
            records.set(index, serialize_route(&Reflect::get(routes, &key)?, seen)?);
        }
    }
    Ok(records)
}

fn serialize_route(route: &JsValue, seen: &mut Vec<JsValue>) -> Output {
    let depth = seen.len();
    if !route.is_object() || depth > LIMIT {
        return kind("invalid-route");
    }
    if seen.contains(route) {
        return kind("circular-route");
    }
    seen.push(route.clone());
    let out = object(&[])?;
    for key in [
        "path",
        "index",
        "caseSensitive",
        "Component",
        "element",
        "lazy",
    ] {
        if !Reflect::has(route, &key.into())? {
            continue;
        }
        let value = get(route, key)?;
        let record = match key {
            "path" if value.is_string() => value,
            "path" => object(&[
                ("kind", "unresolved".into()),
                ("text", js_string(&value)?.into()),
            ])?,
            "index" | "caseSensitive" => (value.as_bool() == Some(true)).into(),
            "Component" => component(&value)?,
            "element" if is_element(&value) => element(&value, depth + 1, &mut Vec::new())?,
            "element" => kind("non-element")?,
            "lazy" if value.is_function() => lazy_resolution(&value, &mut Vec::new(), false)?,
            _ => object(&[("error", "lazy is not a function".into())])?,
        };
        set(&out, key, &record)?;
    }
    let children = get(route, "children")?;
    if Array::is_array(&children) {
        let records = serialize_array(&children, seen)?;
        set(&out, "children", &records)?;
    }
    seen.pop();
    Ok(out)
}
