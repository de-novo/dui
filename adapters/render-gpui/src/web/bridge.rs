//! Browser controls have the lifetime of the single GPUI web window.
#[path = "bridge/comments.rs"]
mod comments;
#[path = "bridge/controls.rs"]
mod controls;
#[path = "bridge/sync.rs"]
mod sync;
use super::decisions::{Gesture, Touch};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt, closure::Closure};
use web_sys::{
    Document, Event, EventTarget, HtmlElement, PointerEvent, PointerEventInit, WheelEvent,
    WheelEventInit, Window, js_sys::Reflect,
};
type Result<T = ()> = std::result::Result<T, JsValue>;
type Listener = Closure<dyn Fn(Event)>;

struct Binding {
    target: EventTarget,
    kind: &'static str,
    capture: bool,
    handler: Listener,
}
impl Drop for Binding {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback_and_bool(
            self.kind,
            self.handler.as_ref().unchecked_ref(),
            self.capture,
        );
    }
}

#[derive(Default)]
struct Browser {
    dispatch: std::cell::OnceCell<Closure<dyn FnMut(String, String)>>,
    composition: RefCell<Option<(String, String)>>,
    state: RefCell<Rc<serde_json::Value>>,
    selection: RefCell<serde_json::Value>,
    comment_composing: std::cell::Cell<bool>,
    busy: std::cell::Cell<bool>,
    signature: RefCell<Option<String>>,
    comments_text: RefCell<Option<String>>,
    notice: RefCell<String>,
    timeout: RefCell<Option<sync::Timer>>,
    interval: RefCell<Option<sync::Timer>>,
    observer: RefCell<Option<sync::Observer>>,
    listeners: RefCell<Vec<Binding>>,
    gesture: RefCell<Gesture>,
    cancelling: RefCell<Option<Event>>,
}

thread_local! {
    static ACTIVE:RefCell<Option<Rc<Browser>>>=const { RefCell::new(None) };
}
fn window() -> Window {
    web_sys::window().unwrap_throw()
}
fn document() -> Document {
    window().document().unwrap_throw()
}
fn node(selector: &str) -> HtmlElement {
    document()
        .query_selector(selector)
        .unwrap_throw()
        .unwrap_throw()
        .unchecked_into()
}

impl Browser {
    fn listen(
        self: &Rc<Self>,
        target: &EventTarget,
        kind: &'static str,
        capture: bool,
        call: impl Fn(&Rc<Self>, Event) -> Result + 'static,
    ) -> Result {
        let weak = Rc::downgrade(self);
        // Fn, not FnMut: dispatching pointercancel synchronously re-enters this listener.
        let handler = Listener::new(move |event| {
            if let Some(owner) = weak.upgrade()
                && let Err(error) = call(&owner, event)
            {
                wasm_bindgen::throw_val(error)
            }
        });
        target.add_event_listener_with_callback_and_bool(
            kind,
            handler.as_ref().unchecked_ref(),
            capture,
        )?;
        self.listeners.borrow_mut().push(Binding {
            target: target.clone(),
            kind,
            capture,
            handler,
        });
        Ok(())
    }
    fn pointer(&self, event: Event) -> Result {
        if self.cancelling.borrow().as_ref() == Some(&event) {
            return Ok(());
        }
        let p = event.unchecked_into::<PointerEvent>();
        if p.pointer_type() != "touch" {
            return Ok(());
        }
        let canvas = node("canvas");
        let kind = p.type_();
        let id = p.pointer_id();
        if kind == "pointerdown"
            && self.gesture.borrow().has_touch()
            && p.is_trusted()
            && !canvas.has_pointer_capture(id)
            && let Err(e) = canvas.set_pointer_capture(id)
        {
            if Reflect::get(&e, &"name".into())? == "NotFoundError" {
                return Ok(());
            }
            return Err(e);
        }
        let coord = |key: &str| {
            Reflect::get(&p, &key.into())
                .unwrap_throw()
                .as_f64()
                .unwrap_throw()
        };
        let t = Touch {
            id,
            x: coord("clientX"),
            y: coord("clientY"),
        };
        let action = self.gesture.borrow_mut().update(&kind, t);
        if let Some(old) = action.cancel {
            let init = PointerEventInit::new();
            init.set_view(Some(&window()));
            init.set_pointer_id(old.id);
            init.set_pointer_type("touch");
            coords(&init, old.x, old.y)?;
            let cancel = PointerEvent::new_with_event_init_dict("pointercancel", &init)?;
            self.cancelling.replace(Some(cancel.clone().into()));
            let sent = canvas.dispatch_event(&cancel);
            self.cancelling.take();
            sent?;
        }
        if let Some(w) = action.wheel {
            let init = WheelEventInit::new();
            init.set_view(Some(&window()));
            coords(&init, w.x, w.y)?;
            init.set_delta_y(w.delta);
            init.set_cancelable(true);
            for _ in 0..w.steps {
                let event = WheelEvent::new_with_event_init_dict("wheel", &init)?;
                canvas.dispatch_event(&event)?;
            }
        }
        if action.consume {
            p.prevent_default();
            p.stop_immediate_propagation()
        }
        Ok(())
    }
}
// Keep fractional coordinates. The typed setters truncate the initial midpoint.
fn coords(init: &JsValue, x: f64, y: f64) -> Result {
    Reflect::set(init, &"clientX".into(), &x.into())?;
    Reflect::set(init, &"clientY".into(), &y.into())?;
    Ok(())
}
pub fn connect(dispatch: Closure<dyn FnMut(String, String)>) -> Result {
    let owner = Rc::new(Browser::default());
    for kind in [
        "pointerdown",
        "pointermove",
        "pointerup",
        "pointercancel",
        "lostpointercapture",
    ] {
        owner.listen(&node("canvas"), kind, true, |b, e| b.pointer(e))?;
    }
    let _ = owner.dispatch.set(dispatch);
    owner.controls()?;
    owner.comments()?;
    owner.observe()?;
    ACTIVE.with(|active| active.replace(Some(owner)));
    Ok(())
}
