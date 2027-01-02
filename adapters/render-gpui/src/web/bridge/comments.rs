use super::super::{decisions::submit, review::signature};
use super::{
    Browser, JsCast, Result,
    controls::{input, select},
    document, node, window,
};
use serde_json::{Value, json};
use std::rc::{Rc, Weak};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Headers, HtmlOptionElement, KeyboardEvent, RequestCache, RequestInit, Response, js_sys,
};

async fn request(url: &str, body: Option<Value>) -> Result<String> {
    let init = RequestInit::new();
    if let Some(body) = body {
        init.set_method("POST");
        let headers = Headers::new()?;
        headers.set("content-type", "application/json")?;
        init.set_headers_headers(&headers);
        init.set_body_opt_str(Some(&body.to_string()));
    } else {
        init.set_cache(RequestCache::NoStore)
    }
    let response = JsFuture::from(window().fetch_with_str_and_init(url, &init))
        .await?
        .dyn_into::<Response>()?;
    if !response.ok() {
        return Err(format!("HTTP {}", response.status()).into());
    }
    if init.get_method().is_some() {
        return Ok(String::new());
    }
    Ok(JsFuture::from(response.text()?)
        .await?
        .as_string()
        .unwrap_or_default())
}

async fn refresh(owner: &Weak<Browser>, run: String) -> Result {
    let key = js_sys::encode_uri_component(&run);
    let text = request(&format!("/api/comments?run={key}"), None).await?;
    if let Some(b) = owner.upgrade()
        && b.project() == run
        && b.comments_text.borrow().as_deref() != Some(&text)
    {
        b.comments_text.replace(Some(text.clone()));
        b.dispatch("comments", &text)?;
    }
    Ok(())
}

async fn write(owner: &Weak<Browser>, body: Value) -> Result {
    request("/api/comments", Some(body)).await?;
    let Some(run) = owner.upgrade().map(|b| b.project()) else {
        return Ok(());
    };
    refresh(owner, run).await
}

impl Browser {
    fn project(&self) -> String {
        self.state.borrow()["activeProject"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    pub(super) fn comments(self: &Rc<Self>) -> Result {
        for (kind, active) in [("compositionstart", true), ("compositionend", false)] {
            self.listen(&input("#comment"), kind, false, move |b, _| {
                b.comment_composing.set(active);
                Ok(())
            })?;
        }
        self.listen(&input("#comment"), "keydown", false, |b, e| {
            let e = e.unchecked_into::<KeyboardEvent>();
            if submit(
                &e.key(),
                e.key_code(),
                e.is_composing() || b.comment_composing.get(),
            ) {
                e.prevent_default();
                b.change(true)?;
            }
            Ok(())
        })?;
        self.listen(&node("#send"), "click", false, |b, _| b.change(true))?;
        self.listen(&node("#resolve"), "click", false, |b, _| b.change(false))?;
        self.listen(&node("#thread"), "change", false, |b, _| b.show_thread())?;
        self.listen(&node("#reload"), "click", false, |_, _| {
            window().location().reload()
        })
    }

    fn change(self: &Rc<Self>, add: bool) -> Result {
        let state = self.state.borrow().clone();
        if self.busy.get() || state["writableComments"] != true {
            return Ok(());
        }
        let (button, body, success, failure) = if add {
            let text = input("#comment").value();
            let text = text.trim();
            let Some(route) = state["selection"]["route"]
                .as_str()
                .filter(|r| !r.is_empty())
            else {
                return Ok(());
            };
            if self.comment_composing.get() || text.is_empty() {
                return Ok(());
            }
            (
                "#send",
                json!({"op":"add","run":state["activeProject"],"author":"reviewer","body":text,"target":{"kind":"screen","path":route}}),
                format!("Comment added on {route}"),
                "Comment not saved",
            )
        } else {
            let Some(item) = self.current_thread() else {
                return Ok(());
            };
            let (op, done) = if item["status"] == "resolved" {
                ("reopen", "reopened")
            } else {
                ("resolve", "resolved")
            };
            (
                "#resolve",
                json!({"op":op,"id":item["id"]}),
                format!("Comment {done}"),
                "Comment not updated",
            )
        };
        node(button).set_attribute("disabled", "")?;
        self.busy.set(true);
        let owner = Rc::downgrade(self);
        spawn_local(async move {
            let result = write(&owner, body).await;
            let Some(b) = owner.upgrade() else { return };
            let message = match result {
                Ok(()) => {
                    if add {
                        input("#comment").set_value("")
                    }
                    success
                }
                Err(e) => {
                    let detail = e
                        .as_string()
                        .or_else(|| {
                            js_sys::Reflect::get(&e, &"message".into())
                                .ok()?
                                .as_string()
                        })
                        .unwrap_or_default();
                    format!("{failure}: {detail}")
                }
            };
            let _ = b.announce(message);
            b.busy.set(false);
            let _ = node(button).remove_attribute("disabled");
        });
        Ok(())
    }

    fn current_thread(&self) -> Option<Value> {
        let id = select("#thread").value();
        self.state.borrow()["screenThreads"]
            .as_array()?
            .iter()
            .find(|v| v["id"] == id)
            .cloned()
    }
    fn show_thread(&self) -> Result {
        let action = if self
            .current_thread()
            .is_some_and(|v| v["status"] == "resolved")
        {
            "Reopen"
        } else {
            "Resolve"
        };
        let button = node("#resolve");
        button.set_text_content(Some(action));
        button.set_attribute("aria-label", &format!("{action} selected comment"))
    }
    pub(super) fn show_threads(&self, state: &Value) -> Result {
        let items = state["screenThreads"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        node("#threads").set_hidden(items.is_empty());
        let list = select("#thread");
        let keep = list.value();
        let mut options = vec![];
        for item in items {
            let word = |k: &str| item[k].as_str().unwrap_or_default();
            let body = js_sys::JsString::from(word("body")).slice(0, 60);
            options.push((
                word("id"),
                format!("{} · {}: {body}", word("status"), word("author")),
            ));
        }
        let unchanged = list.length() as usize == options.len()
            && options.iter().enumerate().all(|(i, (id, label))| {
                list.item(i as u32).is_some_and(|el| {
                    let option = el.unchecked_into::<HtmlOptionElement>();
                    option.value() == *id && option.text() == *label
                })
            });
        if !unchanged {
            let children = js_sys::Array::new();
            for (id, label) in options {
                let option =
                    HtmlOptionElement::new_with_text_and_value_and_default_selected_and_selected(
                        &label,
                        id,
                        false,
                        id == keep,
                    )?;
                children.push(&option);
            }
            list.replace_children_with_node(&children);
        }
        self.show_thread()
    }

    pub(super) fn poll(self: &Rc<Self>, initial: bool) {
        if !initial
            && (document().visibility_state() != web_sys::VisibilityState::Visible
                || self.busy.get())
        {
            return;
        }
        let owner = Rc::downgrade(self);
        spawn_local(async move {
            let Ok(text) = request("/archive/runs.json", None).await else {
                return;
            };
            let Ok(runs) = serde_json::from_str(&text) else {
                return;
            };
            let next = signature(&runs);
            let Some(b) = owner.upgrade() else { return };
            let changed = b.signature.borrow_mut().get_or_insert_with(|| next.clone()) != &next;
            if initial {
                return;
            }
            let reload = node("#reload");
            if changed && reload.hidden() {
                reload.set_hidden(false);
                let _ = b.announce("Archive updated. Reload to open the new run.".into());
            }
            if b.state.borrow()["writableComments"] == true {
                let run = b.project();
                drop(b);
                let _ = refresh(&owner, run).await;
            }
        });
    }
}
