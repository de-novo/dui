//! Keep router calls and React context values in the project's JavaScript realm.
use crate::{call, get, set};
use js_sys::{Array, Function, Object, Reflect};
use wasm_bindgen::prelude::*;

type Output = Result<JsValue, JsValue>;
type Hook = dyn Fn(String, JsValue, JsValue, JsValue) -> Output;
type Triple = dyn Fn(String, JsValue, JsValue) -> Output;

fn optional(value: &JsValue, key: &str) -> Output {
    if value.is_null_or_undefined() {
        Ok(JsValue::UNDEFINED)
    } else {
        get(value, key)
    }
}

fn context(ns: &JsValue) -> Output {
    let window = get(&js_sys::global(), "window")?;
    let path = optional(&optional(&window, "location")?, "pathname")?;
    let current = Object::new();
    set(&current, "pathnameBase", &"/".into())?;
    set(
        &current,
        "location",
        &if path.is_truthy() { path } else { "/".into() },
    )?;

    // useMatches can throw when rendered outside a data router.
    let _ = (|| -> Result<(), JsValue> {
        let matches = call(ns, "useMatches", &[])?;
        let Some(length) = optional(&matches, "length")?.as_f64() else {
            return Ok(());
        };
        let last = Reflect::get(&matches, &(length - 1.0).into())?;
        for (source, target) in [("pathnameBase", "pathnameBase"), ("pathname", "location")] {
            let value = optional(&last, source)?;
            if value.is_truthy() {
                set(&current, target, &value)?;
            }
        }
        Ok(())
    })();
    Ok(current.into())
}

#[derive(Clone)]
struct Router {
    ns: JsValue,
    react: JsValue,
    runtime: JsValue,
    nesting: JsValue,
}

impl Router {
    fn parent(&self) -> Output {
        call(
            &self.react,
            "useContext",
            std::slice::from_ref(&self.nesting),
        )
    }

    fn capture(&self, routes: JsValue, parent: &JsValue, stack: JsValue) -> Output {
        call(
            &self.runtime,
            "captureRoutes",
            &[routes, context(&self.ns)?, stack, parent.clone()],
        )
    }

    fn routes(&self, name: String, props: JsValue, stack: JsValue) -> Output {
        let parent = self.parent()?;
        let captured = self.capture(optional(&props, "children")?, &parent, stack)?;
        let rendered = call(&self.ns, &name, &[props])?;
        let inherited = |key, fallback| {
            let value = optional(&captured, key)?;
            if value.is_null_or_undefined() {
                get(&parent, fallback)
            } else {
                Ok(value)
            }
        };
        let value = Object::new();
        let depth = inherited("depth", "depth")?;
        set(&value, "depth", &(&depth + &JsValue::from(1)))?;
        set(&value, "base", &inherited("childBase", "base")?)?;
        let provider_props = Object::new();
        set(&provider_props, "value", &value)?;
        call(
            &self.react,
            "createElement",
            &[
                get(&self.nesting, "Provider")?,
                provider_props.into(),
                rendered,
            ],
        )
    }
}

#[wasm_bindgen]
pub fn router(ns: JsValue, react: JsValue, runtime: JsValue) -> Result<JsValue, JsValue> {
    let initial = Object::new();
    set(&initial, "depth", &0.into())?;
    set(&initial, "base", &JsValue::NULL)?;
    let nesting = call(&react, "createContext", &[initial.into()])?;
    let bridge = Router {
        ns,
        react,
        runtime,
        nesting,
    };
    let result = Object::new();

    let routes = bridge.clone();
    let routes = Closure::<Triple>::wrap(Box::new(
        move |name: String, props: JsValue, stack: JsValue| routes.routes(name, props, stack),
    ));
    set(&result, "routes", &routes.into_js_value())?;

    let hook = bridge.clone();
    let hook = Closure::<Hook>::wrap(Box::new(
        move |name: String, routes: JsValue, location: JsValue, stack: JsValue| {
            let parent = hook.parent()?;
            hook.capture(routes.clone(), &parent, stack)?;
            call(&hook.ns, &name, &[routes, location])
        },
    ));
    set(&result, "hook", &hook.into_js_value())?;

    let component = bridge.clone();
    let component = Closure::<Triple>::wrap(Box::new(
        move |name: String, mode: JsValue, props: JsValue| {
            call(&component.runtime, "noteRouterMode", &[mode])?;
            call(&component.ns, &name, &[props])
        },
    ));
    set(&result, "component", &component.into_js_value())?;

    let factory = Closure::<Triple>::wrap(Box::new(
        move |name: String, args: JsValue, stack: JsValue| {
            call(
                &bridge.runtime,
                "captureFactory",
                &[JsValue::from_str(&name), args.clone(), stack],
            )?;
            let function = get(&bridge.ns, &name)?.unchecked_into::<Function>();
            function.apply(&bridge.ns, args.unchecked_ref::<Array>())
        },
    ));
    set(&result, "factory", &factory.into_js_value())?;
    Ok(result.into())
}
