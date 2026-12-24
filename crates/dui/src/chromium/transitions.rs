//! Owns replaying one navigation between screens.

use super::{Result, connection::Browser};
use dui_core::transition::{TransitionObservation, TransitionSpec};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

/// Where the page is after an action, and whether it is what the transition expects.
struct Arrival {
    path: String,
    ready: bool,
    text_matched: Option<bool>,
}

impl Browser {
    pub fn replay_transition(
        &mut self,
        base_spec: &Value,
        transition: &TransitionSpec,
        width: u32,
        temp_dir: &Path,
    ) -> Result<TransitionObservation> {
        let spec = start_spec(base_spec, &transition.from);
        let image = temp_dir.join(format!("transition-{width}.png"));
        let (target, session, baseline) = match self.open_page(&spec, &json!({}), width, &image) {
            Ok(opened) => opened,
            Err(error) => {
                return Ok(TransitionObservation {
                    width,
                    started_at: String::new(),
                    landed_at: String::new(),
                    action_executed: false,
                    destination_ready: false,
                    expected_text_matched: None,
                    error: Some(format!("open-initial-failed: {error}")),
                });
            }
        };
        let started_at = baseline["path"].as_str().unwrap_or("").to_owned();
        let action = self
            .call(
                Some(&session),
                "Runtime.evaluate",
                json!({"expression": action_script(transition), "awaitPromise": true, "returnByValue": true}),
            )
            .ok()
            .and_then(|reply| reply["result"].get("value").cloned())
            .unwrap_or_else(|| json!({"executed": false, "error": "action-eval-failed"}));
        let action_executed = action["executed"] == true;
        let mut arrival = Arrival {
            path: started_at.clone(),
            ready: false,
            text_matched: None,
        };
        if action_executed {
            self.await_arrival(&session, transition, &mut arrival);
        }
        let _ = self.call(None, "Target.closeTarget", json!({"targetId": target}));
        Ok(TransitionObservation {
            width,
            started_at,
            landed_at: arrival.path,
            action_executed,
            destination_ready: arrival.ready,
            expected_text_matched: arrival.text_matched,
            error: action["error"].as_str().map(str::to_owned),
        })
    }

    /// Looks at the page until it is the expected destination, for at most about two seconds.
    fn await_arrival(&mut self, session: &str, transition: &TransitionSpec, arrival: &mut Arrival) {
        let script = arrival_script(transition);
        for _ in 0..40 {
            let probe = self
                .call(
                    Some(session),
                    "Runtime.evaluate",
                    json!({"expression": script, "returnByValue": true}),
                )
                .ok()
                .and_then(|reply| reply["result"].get("value").cloned());
            if let Some(page) = probe {
                *arrival = Arrival {
                    path: page["path"].as_str().unwrap_or("").to_owned(),
                    ready: page["ready"] == true,
                    text_matched: page["textMatched"].as_bool(),
                };
                if arrival.path == transition.to
                    && arrival.ready
                    && arrival.text_matched != Some(false)
                {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// The spec of the screen the transition starts from, ready when its own scenario is.
fn start_spec(base_spec: &Value, from: &str) -> Value {
    let mut spec = base_spec.clone();
    spec["path"] = json!(from);
    if let Some(fields) = spec.as_object_mut() {
        fields.remove("routeSelector");
        let ready = base_spec["scenarios"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|scenario| scenario["path"].as_str() == Some(from))
            .and_then(|scenario| scenario.get("readySelector"));
        if let Some(ready) = ready {
            fields.insert("readySelector".into(), ready.clone());
        }
    }
    spec
}

fn action_script(transition: &TransitionSpec) -> String {
    format!(
        r#"(() => {{
                const kind = {kind};
                const selector = {selector};
                if (kind === "navigate") {{
                    window.history.pushState({{}}, "", {to});
                    window.dispatchEvent(new PopStateEvent("popstate"));
                    return {{ executed: true }};
                }}
                const el = document.querySelector(selector);
                if (!el) return {{ executed: false, error: "selector-not-found: " + selector }};
                if (kind === "submit" && typeof el.requestSubmit === "function") {{
                    el.requestSubmit();
                    return {{ executed: true }};
                }}
                if (typeof el.click === "function") {{
                    el.click();
                    return {{ executed: true }};
                }}
                return {{ executed: false, error: "unsupported-action-target" }};
            }})()"#,
        kind = json!(transition.action.kind),
        selector = json!(transition.action.selector),
        to = json!(transition.to),
    )
}

fn arrival_script(transition: &TransitionSpec) -> String {
    format!(
        r#"(() => {{
                    const current = location.pathname + location.search + location.hash;
                    const sel = {expect_sel};
                    const expectedText = {expect_text};
                    const el = sel ? document.querySelector(sel) : document.body;
                    const ready = Boolean(el && (sel || (document.body && document.body.innerText.trim().length > 0)));
                    let textMatched = null;
                    if (expectedText !== null) {{
                        const text = el ? (el.innerText || el.textContent || "") : "";
                        textMatched = text.includes(expectedText);
                    }}
                    return {{ path: current, ready, textMatched }};
                }})()"#,
        expect_sel = json!(transition.expect_selector),
        expect_text = json!(transition.expect_text),
    )
}
