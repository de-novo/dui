use super::super::decisions::{Key, key_action};
use super::{Browser, Event, JsCast, JsValue, Reflect, Result, document, node, window};
use std::rc::Rc;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    CompositionEvent, HtmlInputElement, HtmlSelectElement, KeyboardEvent, MouseEvent,
    js_sys::Function,
};

pub(super) fn input(selector: &str) -> HtmlInputElement {
    node(selector).unchecked_into()
}
pub(super) fn select(selector: &str) -> HtmlSelectElement {
    node(selector).unchecked_into()
}

impl Browser {
    pub(super) fn dispatch(&self, key: &str, value: &str) -> Result {
        self.dispatch
            .get()
            .expect("dispatch installed")
            .as_ref()
            .unchecked_ref::<Function>()
            .call2(&JsValue::UNDEFINED, &key.into(), &value.into())?;
        Ok(())
    }
    pub(super) fn controls(self: &Rc<Self>) -> Result {
        let search = input("#find");
        self.listen(&search, "compositionstart", false, |b, _| {
            let s = input("#find");
            let text = web_sys::js_sys::JsString::from(s.value());
            let before = text.slice(0, s.selection_start()?.unwrap_or_default());
            let after = text.slice(s.selection_end()?.unwrap_or_default(), text.length());
            b.composition
                .replace(Some((String::from(before), String::from(after))));
            Ok(())
        })?;
        self.listen(&search, "compositionupdate", false, |b, e| {
            let data = e
                .unchecked_into::<CompositionEvent>()
                .data()
                .unwrap_or_default();
            let phrase = b
                .composition
                .borrow()
                .as_ref()
                .map(|(before, after)| format!("{before}{data}{after}"));
            if let Some(text) = phrase {
                b.dispatch("filter", &text)?
            }
            Ok(())
        })?;
        self.listen(&search, "compositionend", false, |b, _| {
            b.composition.take();
            b.dispatch("filter", &input("#find").value())
        })?;
        self.listen(&search, "input", false, |b, _| {
            b.dispatch("filter", &input("#find").value())
        })?;
        self.listen(&document(), "keydown", true, |b, e| b.key(e))?;
        for id in ["theme", "viewport"] {
            self.listen(&node(&format!("#{id}")), "click", false, move |b, e| {
                b.dispatch(id, "")?;
                if e.unchecked_into::<MouseEvent>().detail() != 0 {
                    node("textarea").focus()?
                }
                Ok(())
            })?;
        }
        self.listen(&node("#field"), "change", false, |b, _| b.show_value())?;
        self.listen(&node("#value"), "focus", false, |_, _| {
            input("#value").select();
            Ok(())
        })?;
        self.listen(&node("#copy"), "click", false, |b, _| {
            let field = input("#value");
            field.focus()?;
            field.select();
            let weak = Rc::downgrade(b);
            let copied = copy(&field.value());
            spawn_local(async move {
                let ok = match copied {
                    Ok(task) => task.await.is_ok(),
                    Err(_) => false,
                };
                if weak.upgrade().is_some() {
                    node("#status").set_text_content(Some(if ok {
                        "Copied"
                    } else {
                        "Text selected. Use the system copy command."
                    }))
                }
            });
            Ok(())
        })
    }

    fn key(&self, event: Event) -> Result {
        let e = event.unchecked_into::<KeyboardEvent>();
        if e.is_composing()
            || self.composition.borrow().is_some()
            || e.ctrl_key()
            || e.meta_key()
            || e.alt_key()
        {
            return Ok(());
        }
        let Some(target) = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        else {
            return Ok(());
        };
        let find = target.matches("#find")?;
        let editing = !find && target.matches("input, select")?;
        let map = target.matches("textarea, body, canvas")?;
        let state = snapshot()?;
        let trap = map
            && state["tab"] == "inspect"
            && !state["selected"].is_null()
            && ["slotDetails", "lists", "states", "overlays"]
                .iter()
                .any(|k| state[*k].as_array().is_some_and(|v| !v.is_empty()));
        match key_action(&e.key(), find, editing, self.comment_composing.get(), trap) {
            Key::Pass => return Ok(()),
            Key::Trap => {
                e.prevent_default();
                return Ok(());
            }
            Key::Search => {
                let s = input("#find");
                s.focus()?;
                s.select()
            }
            Key::Clear => {
                input("#find").set_value("");
                self.dispatch("filter", "")?;
                node("textarea").focus()?
            }
            Key::Map => node("textarea").focus()?,
        }
        e.prevent_default();
        e.stop_propagation();
        Ok(())
    }
    pub(super) fn show_value(&self) -> Result {
        let key = select("#field").value();
        let selected = snapshot()?["selection"].clone();
        let field = input("#value");
        field.set_value(selected[&key].as_str().unwrap_or_default());
        field.set_attribute(
            "aria-label",
            if key == "text" {
                "Selected node text"
            } else {
                "Source location"
            },
        )
    }
}
// The API can be missing on an insecure origin or throw before returning a promise.
fn copy(text: &str) -> Result<JsFuture> {
    let clipboard = window().navigator().clipboard();
    let write = Reflect::get(&clipboard, &"writeText".into())?.dyn_into::<Function>()?;
    Ok(JsFuture::from(
        write
            .call1(&clipboard, &text.into())?
            .dyn_into::<web_sys::js_sys::Promise>()?,
    ))
}

fn snapshot() -> Result<serde_json::Value> {
    let text = node("html")
        .get_attribute("data-dui-gpui")
        .ok_or("viewer state")?;
    serde_json::from_str(&text).map_err(|e| e.to_string().into())
}
