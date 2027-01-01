//! Owns pressing keys in the page and walking its focus order.

use super::{Result, connection::Browser, page_reads};
use serde_json::{Value, json};

#[derive(Clone, Copy)]
pub(super) enum Key {
    Tab,
    Escape,
}

impl Key {
    fn name_and_code(self) -> (&'static str, u32) {
        match self {
            Self::Tab => ("Tab", 9),
            Self::Escape => ("Escape", 27),
        }
    }
}

impl Browser {
    /// Presses and releases a key as trusted input.
    pub(super) fn press_key(&mut self, session: &str, key: Key) -> Result<()> {
        let (name, code) = key.name_and_code();
        for kind in ["keyDown", "keyUp"] {
            self.call(
                Some(session),
                "Input.dispatchKeyEvent",
                json!({"type": kind, "key": name, "code": name,
                       "windowsVirtualKeyCode": code, "nativeVirtualKeyCode": code}),
            )?;
        }
        Ok(())
    }

    /// Walks the focus order with trusted Tab presses and records each stop, so audits can check
    /// that every keyboard target is reached and shows a focus indicator.
    pub(super) fn keyboard_walk(&mut self, session: &str) -> Option<Value> {
        const MAX_STOPS: usize = 500;
        let targets = self
            .evaluate(session, "globalThis.__duiRuntime?.keyboardTargets()")
            .ok()?;
        let targets = page_reads::keyboard_targets(&targets);
        let mut stops: Vec<Value> = Vec::new();
        let mut complete = false;
        for _ in 0..MAX_STOPS {
            self.press_key(session, Key::Tab).ok()?;
            let stop = self
                .evaluate(session, "globalThis.__duiRuntime.focusStop()")
                .ok()?;
            let stop = page_reads::focus_stop(&stop);
            if stop.is_null() {
                // Focus left the document: the walk wrapped around.
                if stops.is_empty() {
                    continue;
                }
                complete = true;
                break;
            }
            if stops
                .first()
                .is_some_and(|first| first["tag"] == stop["tag"] && first["rect"] == stop["rect"])
            {
                complete = true;
                break;
            }
            stops.push(stop);
        }
        let _ = self.evaluate(session, "globalThis.__duiRuntime.resetFocus()");
        Some(json!({"targets": targets, "stops": stops, "complete": complete}))
    }
}
