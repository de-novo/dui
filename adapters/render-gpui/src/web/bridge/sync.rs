use super::super::review::message;
use super::{Browser, JsCast, JsValue, Reflect, Result, document, node, window};
use serde_json::Value;
use std::rc::Rc;
use wasm_bindgen::{UnwrapThrowExt, closure::Closure};
use web_sys::{
    MutationObserver, MutationObserverInit,
    js_sys::{Array, Function},
};

const DISPATCH: &str = "__duiGpuiDispatch";
pub(super) struct Timer {
    id: i32,
    interval: bool,
    _callback: Closure<dyn Fn()>,
}
impl Drop for Timer {
    fn drop(&mut self) {
        if self.interval {
            window().clear_interval_with_handle(self.id)
        } else {
            window().clear_timeout_with_handle(self.id)
        }
    }
}
pub(super) struct Observer {
    observer: MutationObserver,
    _callback: Closure<dyn Fn()>,
    dispatch: Closure<dyn Fn(JsValue, JsValue)>,
}
impl Drop for Observer {
    fn drop(&mut self) {
        self.observer.disconnect();
        let win = window();
        if Reflect::get(&win, &DISPATCH.into()).ok().as_ref() == Some(self.dispatch.as_ref()) {
            let _ = Reflect::delete_property(&win, &DISPATCH.into());
        }
    }
}

impl Browser {
    pub(super) fn observe(self: &Rc<Self>) -> Result {
        node("textarea").set_attribute(
            "aria-label",
            "Screen map. Use arrows to select a screen, slash to search.",
        )?;
        node("canvas").set_attribute("aria-label", "Screen map")?;
        let weak = Rc::downgrade(self);
        let callback = Closure::<dyn Fn()>::new(move || {
            if let Some(b) = weak.upgrade() {
                b.sync().unwrap_throw()
            }
        });
        let observer = MutationObserver::new(callback.as_ref().unchecked_ref())?;
        let init = MutationObserverInit::new();
        init.set_attribute_filter(&Array::of1(&"data-dui-gpui".into()));
        observer.observe_with_options(&node("html"), &init)?;
        let weak = Rc::downgrade(self);
        let string = Reflect::get(&window(), &"String".into())?.dyn_into::<Function>()?;
        let dispatch =
            Closure::<dyn Fn(JsValue, JsValue)>::new(move |key: JsValue, val: JsValue| {
                if let Some(b) = weak.upgrade() {
                    let text = |v| {
                        string
                            .call1(&JsValue::UNDEFINED, &v)
                            .unwrap_throw()
                            .as_string()
                            .unwrap_throw()
                    };
                    let value = if val.is_undefined() {
                        String::new()
                    } else {
                        text(val)
                    };
                    b.dispatch(&text(key), &value).unwrap_throw()
                }
            });
        Reflect::set(&window(), &DISPATCH.into(), dispatch.as_ref())?;
        self.observer.replace(Some(Observer {
            observer,
            _callback: callback,
            dispatch,
        }));
        self.sync()
    }
    pub(super) fn announce(self: &Rc<Self>, notice: String) -> Result {
        self.notice.replace(notice);
        let weak = Rc::downgrade(self);
        let callback = Closure::<dyn Fn()>::new(move || {
            if let Some(b) = weak.upgrade() {
                b.notice.take();
                b.sync().unwrap_throw()
            }
        });
        let id = window().set_timeout_with_callback_and_timeout_and_arguments_0(
            callback.as_ref().unchecked_ref(),
            6000,
        )?;
        self.timeout.replace(Some(Timer {
            id,
            interval: false,
            _callback: callback,
        }));
        self.sync()
    }
    fn live(self: &Rc<Self>) -> Result {
        if self.interval.borrow().is_some() {
            return Ok(());
        }
        self.poll(true);
        let weak = Rc::downgrade(self);
        let callback = Closure::<dyn Fn()>::new(move || {
            if let Some(b) = weak.upgrade() {
                b.poll(false)
            }
        });
        let id = window().set_interval_with_callback_and_timeout_and_arguments_0(
            callback.as_ref().unchecked_ref(),
            4000,
        )?;
        self.interval.replace(Some(Timer {
            id,
            interval: true,
            _callback: callback,
        }));
        Ok(())
    }
    fn sync(self: &Rc<Self>) -> Result {
        let root = node("html");
        let data = root
            .get_attribute("data-dui-gpui")
            .ok_or("missing viewer state")?;
        let state = Rc::new(serde_json::from_str::<Value>(&data).map_err(|e| e.to_string())?);
        self.state.replace(state.clone());
        let composer = node("#composer");
        let status = node("#status");
        if state["ready"] != true {
            composer.set_hidden(true);
            return Ok(());
        }
        let dimensions = format!("{}×{}", state["viewport"][0], state["viewport"][1]);
        let next = &state["selection"];
        let present = |k: &str| next[k].as_str().is_some_and(|s| !s.is_empty());
        let open = state["inspectorOpen"] == true;
        let writable = state["writableComments"] == true;
        if writable {
            self.live()?
        }
        let commenting = open && writable && present("route") && state["tab"] == "comments";
        if composer.hidden() == commenting {
            if !commenting
                && composer.contains(document().active_element().as_ref().map(|v| v.as_ref()))
            {
                node("textarea").focus()?
            }
            composer.set_hidden(!commenting);
        }
        if commenting {
            let name = if present("name") { "name" } else { "route" };
            node("#comment").set_attribute(
                "aria-label",
                &format!("New comment on {}", next[name].as_str().unwrap_or_default()),
            )?;
            self.show_threads(&state)?;
        }
        let updated = !node("#reload").hidden();
        let text = message(&state, &self.notice.borrow(), updated, &dimensions);
        if status.text_content().as_deref() != Some(&text) {
            status.set_text_content(Some(&text))
        }
        Ok(())
    }
}
