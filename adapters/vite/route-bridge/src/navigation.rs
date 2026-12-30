//! Deterministic exploration of the bounded declarative route tree.
use std::cmp::Ordering;

use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::prelude::*;

use crate::capture::{normalize, unsupported};
use crate::{Output, compare_labels, error_message, get, lazy, object, optional, set, state};

pub(crate) const MAX_NAVIGATIONS: u32 = 10;
const MOCK: &str = "mock";
const PROVENANCE: &str = "mock: deterministic route-template parameter value";

#[derive(Debug)]
struct Candidate {
    path: String,
    template: String,
    parameterized: bool,
    wildcard: bool,
}

fn concrete(path: &str) -> Candidate {
    let template = normalize(path);
    let mut path = String::new();
    let mut parameterized = false;
    let mut wildcard = false;
    for part in template.split('/').filter(|part| !part.is_empty()) {
        let parameter = part.starts_with([':', '$']) && part.len() > 1;
        // Parameter provenance covers the whole template, including a splat's suffix.
        parameterized |= parameter;
        wildcard |= part.starts_with('*');
        if !wildcard {
            path.push('/');
            path.push_str(if parameter { MOCK } else { part });
        }
    }
    Candidate {
        path: normalize(&path),
        template,
        parameterized,
        wildcard,
    }
}

fn priority(a: &Candidate, b: &Candidate, labels: impl FnOnce(&str, &str) -> Ordering) -> Ordering {
    b.wildcard
        .cmp(&a.wildcard)
        .then_with(|| a.parameterized.cmp(&b.parameterized))
        .then_with(|| a.path.split('/').count().cmp(&b.path.split('/').count()))
        .then_with(|| labels(&a.path, &b.path))
}

fn scan(routes: &Array) -> Result<(), JsValue> {
    let s = state();
    crate::records::visit_array(routes, |route| {
        if let Some(path) = get(&route, "path")?.as_string() {
            let c = concrete(&path);
            let fresh = s.candidate_set.borrow_mut().insert(c.path.clone());
            if fresh {
                s.candidates.push(&object(&[
                    ("path", c.path.into()),
                    ("template", c.template.into()),
                    ("parameterized", c.parameterized.into()),
                    ("wildcard", c.wildcard.into()),
                ])?);
            }
        }
        let children = get(&route, "children")?;
        if Array::is_array(&children) {
            scan(children.unchecked_ref())?;
        }
        Ok(())
    })
}

pub(crate) fn process() -> Result<(), JsValue> {
    let s = state();
    while s.processed.get() < s.declarative.length() {
        let index = s.processed.get();
        let capture = s.declarative.get(index);
        s.processed.set(index + 1);
        scan(&get(&capture, "routes")?.dyn_into::<Array>()?)?;
    }
    Ok(())
}

fn hash_path(hash: &str) -> Option<String> {
    hash.strip_prefix("#/")
        .map(|rest| normalize(rest.split(['?', '#']).next().unwrap_or_default()))
}

fn window() -> Output {
    get(&js_sys::global(), "window")
}

fn current() -> Result<String, JsValue> {
    let hash = optional(&optional(&window()?, "location")?, "hash")?;
    if let Some(path) = hash.as_string().as_deref().and_then(hash_path) {
        return Ok(path);
    }
    let pathname = optional(&optional(&window()?, "location")?, "pathname")?;
    Ok(normalize(&pathname.as_string().unwrap_or_default()))
}

fn dispatch(hash: bool) -> Result<(), JsValue> {
    for name in ["popstate", "hashchange"] {
        if name == "hashchange" && !hash {
            break;
        }
        let target = window()?;
        let handler = optional(&target, "dispatchEvent")?;
        if handler.is_null() || handler.is_undefined() {
            continue;
        }
        let constructor = get(&window()?, "Event")?.dyn_into::<Function>()?;
        let event = Reflect::construct(&constructor, &Array::of1(&name.into()))?;
        handler.dyn_into::<Function>()?.call1(&target, &event)?;
    }
    Ok(())
}

fn navigate(next: &Candidate) -> Output {
    let s = state();
    let hash = s.mode.get() == "hash";
    let mode = if hash { "hash" } else { "path" };
    let url = if hash {
        format!("/#{}", next.path)
    } else {
        next.path.clone()
    };
    let url = JsValue::from_str(&url);
    let history = optional(&window()?, "history")?;
    let push = optional(&history, "pushState")?;
    if !push.is_null() && !push.is_undefined() {
        push.dyn_into::<Function>()?
            .call3(&history, &Object::new(), &"".into(), &url)?;
    }
    // Both event dispatches are best effort within a single exception boundary.
    let _ = dispatch(hash);
    let to = JsValue::from_str(&next.path);
    let record = object(&[
        ("to", to.clone()),
        ("template", JsValue::from_str(&next.template)),
        ("url", url),
        ("mode", mode.into()),
    ])?;
    if next.parameterized {
        set(&record, "parameterValue", &MOCK.into())?;
        set(&record, "provenance", &PROVENANCE.into())?;
    }
    s.navigations.push(&record);
    object(&[("to", to), ("mode", mode.into())])
}

/// One step of the exploration. The host finishes all tasks and asks again until there is none.
pub(crate) fn drive() -> Output {
    let step = next_route()?;
    // A router component gives its routes only when it renders.
    if step.is_null() && lazy::begin()? {
        return Ok(JsValue::TRUE);
    }
    Ok(step)
}

fn next_route() -> Output {
    process()?;
    let s = state();
    if !s.started.replace(true) {
        let path = current()?;
        s.visited.borrow_mut().insert(path);
    }
    let mut best: Option<Candidate> = None;
    for value in s.candidates.iter() {
        let path = get(&value, "path")?.as_string().unwrap_or_default();
        if s.visited.borrow().contains(&path) {
            continue;
        }
        let candidate = Candidate {
            path,
            template: get(&value, "template")?.as_string().unwrap_or_default(),
            wildcard: get(&value, "wildcard")?.is_truthy(),
            parameterized: get(&value, "parameterized")?.is_truthy(),
        };
        if best
            .as_ref()
            .is_none_or(|old| priority(&candidate, old, compare_labels).is_lt())
        {
            best = Some(candidate);
        }
    }
    let Some(next) = best else {
        return Ok(JsValue::NULL);
    };
    if s.navigations.length() >= MAX_NAVIGATIONS {
        unsupported(
            &next.template,
            "dynamic route generator exceeds the deterministic navigation bound",
        )?;
        return Ok(JsValue::NULL);
    }
    s.visited.borrow_mut().insert(next.path.clone());
    match navigate(&next) {
        Ok(result) => Ok(result),
        Err(error) => {
            unsupported(
                &next.template,
                &format!(
                    "navigation to the deterministic route input failed: {}",
                    error_message(&error)
                ),
            )?;
            Ok(JsValue::NULL)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_routes_drop_queries_and_fragments() {
        assert_eq!(hash_path("#//a///b/?c#d").as_deref(), Some("/a/b"));
        assert_eq!(hash_path("#/#fragment").as_deref(), Some("/"));
        assert_eq!(hash_path("#anchor"), None);
    }

    #[test]
    fn template_and_provenance_survive_concretization() {
        let c = concrete("a//:id/$slug/*rest/");
        assert_eq!(c.template, "/a/:id/$slug/*rest");
        assert_eq!(c.path, "/a/mock/mock");
        assert!(c.parameterized && c.wildcard);
        let root = concrete("/*/:id");
        assert_eq!(root.path, "/");
        assert!(root.parameterized && root.wildcard);
        let literal = concrete("/:/$");
        assert_eq!(literal.path, "/:/$");
        assert!(!literal.parameterized);
    }

    #[test]
    fn wildcard_then_literal_then_depth_then_label() {
        let mut routes = ["/:id", "/a/b", "/z", "/b", "/x/:id/*", "/w/*"].map(concrete);
        routes.sort_by(|a, b| priority(a, b, str::cmp));
        assert_eq!(
            routes.each_ref().map(|c| c.template.as_str()),
            ["/w/*", "/x/:id/*", "/b", "/z", "/a/b", "/:id"]
        );
    }
}
