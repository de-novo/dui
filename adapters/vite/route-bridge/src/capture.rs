//! Capture declarative routes while retaining live element and component references.
use crate::{Output, compare_labels, get, is_element, object, optional, set, state};
use js_sys::{Array, Object};
use wasm_bindgen::prelude::*;

const MAX_DEPTH: u32 = 40;
const MAX_CAPTURES: u32 = 96;
const NESTING_LIMIT: &str = "route element nesting exceeded the deterministic enumeration bound";

fn parts(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|s| !s.is_empty())
}

pub(crate) fn normalize(path: &str) -> String {
    let mut result = String::new();
    for part in parts(path) {
        result.push('/');
        result.push_str(part);
    }
    if result.is_empty() {
        result.push('/');
    }
    result
}

fn join(base: &str, path: &str) -> String {
    if path.starts_with('/') && path != "/*" {
        normalize(path)
    } else {
        normalize(&format!("{base}/{path}"))
    }
}

fn matches_pattern(pattern: &str, location: &str) -> bool {
    let mut actual = parts(location);
    for part in parts(pattern) {
        if part.starts_with('*') {
            return true;
        }
        let Some(segment) = actual.next() else {
            return false;
        };
        if !(part.starts_with([':', '$']) && part.len() > 1) && part != segment {
            return false;
        }
    }
    actual.next().is_none()
}

pub(crate) fn unsupported(route: &str, reason: &str) -> Result<(), JsValue> {
    let s = state();
    if s.unsupported_keys
        .borrow_mut()
        .insert(format!("{route}\0{reason}"))
    {
        s.unsupported.push(&object(&[
            ("route", normalize(route).into()),
            ("reason", reason.into()),
        ])?);
    }
    Ok(())
}

fn child_list(
    value: &JsValue,
    base: &str,
    out: &mut Vec<JsValue>,
    depth: u32,
) -> Result<(), JsValue> {
    if Array::is_array(value) {
        if depth >= MAX_DEPTH {
            return unsupported(base, NESTING_LIMIT);
        }
        crate::records::visit_array(value, |item| child_list(&item, base, out, depth + 1))?;
    } else if is_element(value) {
        out.push(value.clone());
    }
    Ok(())
}

fn library_route(child: &JsValue) -> Result<bool, JsValue> {
    let s = state();
    let name = s.route_component.borrow().clone();
    if name.is_empty() {
        return Ok(false);
    }
    let kind = get(child, "type")?;
    Ok(s.library_types.get(kind.unchecked_ref()) == JsValue::from_str(&name))
}

// Record paths in preorder, including markers for pathless parents.
struct Scan<'a> {
    location: &'a str,
    signature: String,
    best: Option<String>,
}

impl Scan<'_> {
    fn record(&mut self, path: Option<&str>, index: bool) {
        self.signature.push('\0');
        self.signature
            .push_str(path.unwrap_or(if index { "(index)" } else { "(layout)" }));
        let Some(path) = path.filter(|p| matches_pattern(p, self.location)) else {
            return;
        };
        let candidate = path
            .strip_suffix("/*")
            .map_or_else(|| path.to_owned(), normalize);
        if self.best.as_ref().is_none_or(|best| {
            candidate
                .encode_utf16()
                .count()
                .cmp(&best.encode_utf16().count())
                .then_with(|| compare_labels(best, &candidate))
                .is_gt()
        }) {
            self.best = Some(candidate);
        }
    }

    fn routes(&mut self, children: &JsValue, base: &str, depth: u32) -> Result<Array, JsValue> {
        let out = Array::new();
        if depth > MAX_DEPTH {
            unsupported(base, NESTING_LIMIT)?;
            return Ok(out);
        }
        let mut list = Vec::new();
        child_list(children, base, &mut list, 0)?;
        for child in list {
            let props = get(&child, "props")?;
            let props = if props.is_object() || props.is_function() {
                props
            } else {
                Object::new().into()
            };
            let library = library_route(&child)?;
            let own = Object::has_own_str(props.unchecked_ref::<Object>(), &"path".into())?;
            let index = get(&props, "index")? == JsValue::TRUE;
            if !library && !own && !index {
                for route in self
                    .routes(&get(&props, "children")?, base, depth + 1)?
                    .iter()
                {
                    out.push(&route);
                }
                continue;
            }
            let path = get(&props, "path")?.as_string();
            let valid = !own || path.is_some();
            if !valid {
                unsupported(base, "route path is not enumerable as a string at runtime")?;
            }
            let full = if own && !index {
                join(base, path.as_deref().unwrap_or_default())
            } else {
                base.to_owned()
            };
            let route = Object::new();
            let visible = (valid && (path.is_some() || index)).then_some(full.as_str());
            self.record(visible, index);
            if visible.is_some() {
                set(&route, "path", &JsValue::from_str(&full))?;
            }
            if index {
                set(&route, "index", &JsValue::TRUE)?;
            }
            if get(&props, "caseSensitive")? == JsValue::TRUE {
                set(&route, "caseSensitive", &JsValue::TRUE)?;
            }
            let element = get(&props, "element")?;
            if is_element(&element) {
                set(&route, "element", &element)?;
            }
            let component = get(&props, "Component")?;
            if component.is_function() {
                set(&route, "Component", &component)?;
            }
            let nested = self.routes(&get(&props, "children")?, &full, depth + 1)?;
            if nested.length() > 0 {
                set(&route, "children", &nested)?;
            }
            out.push(&route);
        }
        Ok(out)
    }
}

#[wasm_bindgen(js_name=captureRoutes)]
pub fn capture_routes(
    children: JsValue,
    context: JsValue,
    stack: JsValue,
    parent: JsValue,
) -> Output {
    let mut base = optional(&parent, "base")?;
    if base.is_falsy() {
        base = optional(&context, "pathnameBase")?;
    }
    let base = normalize(&base.as_string().unwrap_or_default());
    let mut location = optional(&context, "location")?;
    if location.is_falsy() {
        let window = get(&js_sys::global(), "window")?;
        location = optional(&optional(&window, "location")?, "pathname")?;
    }
    let location = normalize(&location.as_string().unwrap_or_default());
    let mut scan = Scan {
        location: &location,
        signature: base.clone(),
        best: None,
    };
    let routes = scan.routes(&children, &base, 0)?;
    let mut depth = optional(&parent, "depth")?;
    if depth.is_falsy() {
        depth = 0.into();
    }
    let info = object(&[
        ("routes", routes.clone().into()),
        ("base", base.as_str().into()),
        ("childBase", scan.best.as_deref().unwrap_or(&base).into()),
        ("depth", depth.clone()),
        ("location", location.as_str().into()),
    ])?;
    if routes.length() == 0 {
        return Ok(info);
    }
    let s = state();
    if s.declarative.length() >= MAX_CAPTURES {
        unsupported(
            &base,
            "runtime route registration exceeded the deterministic enumeration bound",
        )?;
        return Ok(info);
    }
    if s.declarative_keys.borrow_mut().insert(scan.signature) {
        let capture = object(&[
            ("factory", "runtime-router".into()),
            ("routes", routes.into()),
            ("stack", stack),
            ("base", base.into()),
            ("location", location.into()),
            ("depth", depth),
        ])?;
        s.declarative.push(&capture);
        s.captures.push(&capture);
    }
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::{join, matches_pattern, normalize};

    #[test]
    fn normalizes_and_joins_paths() {
        for path in ["", "/", "////"] {
            assert_eq!(normalize(path), "/");
        }
        assert_eq!(normalize("a///b//"), "/a/b");
        assert_eq!(join("/a", "/b"), "/b");
        assert_eq!(join("/a", ""), "/a");
        for path in ["*", "/*"] {
            assert_eq!(join("/a", path), "/a/*");
        }
        assert_eq!(join("/", "x//y"), "/x/y");
    }

    #[test]
    fn patterns_require_complete_segments_until_a_splat() {
        assert!(matches_pattern("/", "///"));
        assert!(matches_pattern("a/:id/$name", "/a//1/b/"));
        assert!(matches_pattern("/a/*", "/a"));
        assert!(matches_pattern("/a/*rest", "/a/b/c"));
        assert!(!matches_pattern("/a/:id", "/a"));
        assert!(!matches_pattern("/a", "/a/b"));
        assert!(!matches_pattern("/:", "/x"));
        assert!(!matches_pattern("/A", "/a"));
    }
}
