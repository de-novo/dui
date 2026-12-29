//! Run one control per fresh bridge instance after installation.
use crate::{
    Output, capture::capture_routes, get, navigation::drive, object, observation::finish_probe,
};
use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;

fn field(value: &JsValue, key: &str, expected: &str) -> Result<(), JsValue> {
    let actual = get(value, key)?;
    if actual.as_string().as_deref() != Some(expected) {
        return Err(format!("expected {key} = {expected}, got {actual:?}").into());
    }
    Ok(())
}

fn list(value: &JsValue, key: &str, count: u32) -> Result<Array, JsValue> {
    let items = get(value, key)?
        .dyn_into::<Array>()
        .map_err(|_| JsValue::from_str(&format!("expected array {key}")))?;
    if items.length() != count {
        return Err(format!("expected {count} {key}, got {}", items.length()).into());
    }
    Ok(items)
}

fn route(path: &str) -> Output {
    object(&[
        ("type", "Route".into()),
        ("props", object(&[("path", path.into())])?),
    ])
}

async fn finalized(route: &str, reason: &str) -> Output {
    finish_probe().await?;
    let probe = get(&js_sys::global(), "__duiRouteProbe")?;
    if get(&probe, "status")?.as_string().as_deref() != Some("ok") {
        return Err(format!("probe failed: {:?}", get(&probe, "error")?).into());
    }
    let result = get(&probe, "result")?;
    let gap = list(&result, "unsupportedGenerators", 1)?.get(0);
    field(&gap, "route", route)?;
    field(&gap, "reason", reason)?;
    if Reflect::own_keys(&gap)?.length() != 2 {
        return Err("unexpected unsupported generator fields".into());
    }
    list(&result, "captures", 1)?;
    Ok(result)
}

fn siblings(info: &JsValue) -> Result<(), JsValue> {
    let routes = list(info, "routes", 2)?;
    for (item, path) in routes.iter().zip(["/app/first", "/app/last"]) {
        field(&item, "path", path)?;
        if Reflect::own_keys(&item)?.length() != 1 {
            return Err(format!("unexpected fields on {path}").into());
        }
    }
    Ok(())
}

async fn nesting(array: bool, depth: usize) -> Result<(), JsValue> {
    let mut tree = route("too-deep")?;
    for _ in 0..depth {
        tree = if array {
            Array::of1(&tree).into()
        } else {
            object(&[
                ("type", "div".into()),
                ("props", object(&[("children", tree)])?),
            ])?
        };
    }
    let children = Array::of3(&Array::of1(&route("first")?), &tree, &route("last")?);
    let context = object(&[("pathnameBase", "/app".into())])?;
    for _ in 0..2 {
        siblings(&capture_routes(
            children.clone().into(),
            context.clone(),
            "".into(),
            JsValue::UNDEFINED,
        )?)?;
    }
    let result = finalized(
        "/app",
        "route element nesting exceeded the deterministic enumeration bound",
    )
    .await?;
    siblings(&list(&result, "captures", 1)?.get(0))
}

async fn navigation() -> Result<(), JsValue> {
    let children = Array::new();
    for path in [
        "/:id",
        "/a/b",
        "/z",
        "/b",
        "/x/:id/$slug/*",
        "/w/*",
        "/f",
        "/e",
        "/d",
        "/c",
        "/a",
    ] {
        children.push(&route(path)?);
    }
    capture_routes(
        children.into(),
        JsValue::UNDEFINED,
        "".into(),
        JsValue::UNDEFINED,
    )?;
    let expected = [
        "/w",
        "/x/mock/mock",
        "/a",
        "/b",
        "/c",
        "/d",
        "/e",
        "/f",
        "/z",
        "/a/b",
    ];
    for path in expected {
        field(&drive()?, "to", path)?;
    }
    if !drive()?.is_null() {
        return Err("expected navigation to stop after ten visits".into());
    }
    let result = finalized(
        "/:id",
        "dynamic route generator exceeds the deterministic navigation bound",
    )
    .await?;
    let exploration = get(&result, "exploration")?;
    let visits = list(&exploration, "navigations", 10)?;
    for (visit, path) in visits.iter().zip(expected) {
        field(&visit, "to", path)?;
        field(&visit, "url", path)?;
        field(&visit, "mode", "path")?;
    }
    let mock = visits.get(1);
    field(&mock, "template", "/x/:id/$slug/*")?;
    field(&mock, "parameterValue", "mock")?;
    field(
        &mock,
        "provenance",
        "mock: deterministic route-template parameter value",
    )
}

async fn factory_probe(routes: &Array) -> Output {
    crate::observation::capture_factory("test".into(), Array::of1(routes), JsValue::UNDEFINED)?;
    finish_probe().await?;
    get(&js_sys::global(), "__duiRouteProbe")
}

async fn getter_throw() -> Result<(), JsValue> {
    let routes = Array::new_with_length(1);
    let getter =
        Closure::<dyn Fn() -> Result<(), JsValue>>::new(|| Err("route getter failed".into()));
    let descriptor = object(&[("get", getter.as_ref().clone())])?;
    if !Reflect::define_property(
        routes.unchecked_ref::<Object>(),
        &0.into(),
        descriptor.unchecked_ref::<Object>(),
    )? {
        return Err("could not install route getter".into());
    }
    let probe = factory_probe(&routes).await?;
    field(&probe, "status", "error")?;
    field(&probe, "error", "route getter failed")
}

async fn sparse_siblings() -> Result<(), JsValue> {
    let routes = Array::new_with_length(6);
    routes.set(0, object(&[("path", "/first".into())])?);
    routes.set(3, JsValue::UNDEFINED);
    routes.set(4, object(&[("path", "/last".into())])?);
    let prototype = Array::new();
    prototype.set(2, object(&[("path", "/inherited".into())])?);
    if !Reflect::set_prototype_of(routes.unchecked_ref::<Object>(), &prototype)? {
        return Err("could not install inherited route".into());
    }
    let probe = factory_probe(&routes).await?;
    field(&probe, "status", "ok")?;
    let capture = list(&get(&probe, "result")?, "captures", 1)?.get(0);
    let records = list(&capture, "routes", 6)?;
    if Reflect::has(&records, &1.into())? || Reflect::has(&records, &5.into())? {
        return Err("absent routes became records".into());
    }
    field(&records.get(0), "path", "/first")?;
    field(&records.get(2), "path", "/inherited")?;
    field(&records.get(3), "kind", "invalid-route")?;
    field(&records.get(4), "path", "/last")
}

#[wasm_bindgen(js_name=checkProbe)]
pub async fn check_probe(case: &str) -> Result<(), JsValue> {
    match case {
        "route-getter-throw" => getter_throw().await,
        "sparse-route-siblings" => sparse_siblings().await,
        "array-50" => nesting(true, 50).await,
        "array-20000" => nesting(true, 20_000).await,
        "element-50" => nesting(false, 50).await,
        "element-20000" => nesting(false, 20_000).await,
        "navigation" => navigation().await,
        "same-output" => crate::host::checks::same_output().await,
        "changed-directory" => crate::host::checks::changed_directory(),
        "pending-timer" => crate::host::checks::failed_build().await,
        _ => Err(format!("unknown probe check: {case}").into()),
    }
}
