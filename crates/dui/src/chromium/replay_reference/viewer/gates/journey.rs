//! Exercise real keyboard, pointer and IME input. Each viewport gets its own
//! isolated browser session and shares only the test's saved Workspace runs.
mod comments;
mod navigation;
use super::super::open::{surface, trace};
use super::{
    Duration, Engine, Frames, Instant, OpenTrace, Path, Reference, Result, STANDARD, Url, Value,
    controls, fs, json, state, static_host::StaticHost, thread, workspace::Workspace,
};
use crate::chromium::open_trace::GateEvents;

pub(super) struct Visit<'a, 'b> {
    pub(super) page: &'a mut Reference<'b>,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) dir: &'a Path,
    pub(super) frames: &'a mut Frames,
}

impl Visit<'_, '_> {
    fn events(&self) -> Result<&GateEvents> {
        let log = trace(self.page)?;
        log.check()?;
        log.gates.as_ref().ok_or_else(|| "missing gate log".into())
    }

    fn observe(&mut self) -> Result<()> {
        let mut log = OpenTrace::default();
        log.gates = Some(GateEvents::default());
        self.page.browser.open_trace = Some((self.page.session.clone(), log));
        for domain in [
            "Page.enable",
            "Network.enable",
            "Runtime.enable",
            "Log.enable",
        ] {
            self.page.call(domain, json!({}))?;
        }
        self.page.call(
            "Emulation.setFocusEmulationEnabled",
            json!({"enabled":true}),
        )?;
        self.page.call("DOM.enable", json!({}))?;
        Ok(())
    }

    fn events_mut(&mut self) -> Result<&mut GateEvents> {
        let session = &self.page.session;
        self.page
            .browser
            .open_trace
            .as_mut()
            .filter(|(id, _)| id == session)
            .and_then(|(_, log)| log.gates.as_mut())
            .ok_or_else(|| "missing input trace".into())
    }

    fn go(&mut self, url: &Url) -> Result<()> {
        let reply = self
            .page
            .call("Page.navigate", json!({"url":url.as_str()}))?;
        if let Some(error) = reply["errorText"].as_str() {
            return Err(error.to_owned().into());
        }
        self.page.call("Page.bringToFront", json!({}))?;
        Ok(())
    }

    fn wait(&mut self, label: &str, ready: impl Fn(&Value) -> bool) -> Result<Value> {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            thread::sleep(Duration::from_millis(80));
            let s = state(self.page)?.unwrap_or_default();
            self.events()?;
            if !s["error"].is_null() {
                return Err(format!("{label}: {}", s["error"]).into());
            }
            if s["ready"] == true && ready(&s) {
                return Ok(s);
            }
            if Instant::now() >= end {
                return Err(format!(
                    "{label} timed out: {}",
                    super::super::open::progress::summary(&s)
                )
                .into());
            }
        }
    }

    fn frame(&mut self, name: &str) -> Result<()> {
        surface::bounds(self.page, self.width, self.height)?;
        let captured = self.page.call(
            "Page.captureScreenshot",
            json!({"format":"png","captureBeyondViewport":false}),
        )?;
        let bytes = STANDARD.decode(captured["data"].as_str().ok_or("missing gate screenshot")?)?;
        let path = self.dir.join(format!("frame-{}.png", self.frames.len()));
        fs::write(&path, bytes)?;
        self.frames.push((self.width, name.into(), path));
        self.events()?;
        Ok(())
    }

    fn key(&mut self, name: &str) -> Result<()> {
        let (code, vk, text) = match name {
            "Enter" => ("Enter", 13, "\r"),
            "Escape" => ("Escape", 27, ""),
            "Tab" => ("Tab", 9, ""),
            "ArrowLeft" => ("ArrowLeft", 37, ""),
            "ArrowRight" => ("ArrowRight", 39, ""),
            "Backspace" => ("Backspace", 8, ""),
            "/" => ("Slash", 191, "/"),
            "1" => ("Digit1", 49, "1"),
            "2" => ("Digit2", 50, "2"),
            "3" => ("Digit3", 51, "3"),
            _ => return Err(format!("unknown viewer key {name}").into()),
        };
        self.page.key(name, code, vk, text, 0)
    }

    // Trace only the native IME operation in this isolated tab. Keep the
    // actual browser dispatch order across the mid-composition checkpoint.
    fn begin_input(&mut self, field: &str) -> Result<()> {
        if controls::active(self.page)? != field {
            return Err(format!("{field} lost input focus").into());
        }
        self.events_mut()?.finished = false;
        self.page.call(
            "Tracing.start",
            json!({"categories":"devtools.timeline","transferMode":"ReportEvents"}),
        )?;
        Ok(())
    }

    fn compose(&mut self, field: &str, steps: &[&str]) -> Result<()> {
        self.events_mut()?.composition.clear();
        self.begin_input(field)?;
        for text in steps {
            let offset = text.encode_utf16().count();
            self.page.call(
                "Input.imeSetComposition",
                json!({"text":text,"selectionStart":offset,"selectionEnd":offset}),
            )?;
            self.events()?;
        }
        Ok(())
    }

    fn composition(&mut self, field: &str, committed: bool) -> Result<Vec<String>> {
        self.page.call("Tracing.end", json!({}))?;
        let end = Instant::now() + Duration::from_secs(5);
        while !self.events()?.finished {
            if Instant::now() >= end {
                return Err("missing browser input trace".into());
            }
            thread::sleep(Duration::from_millis(30));
            self.page.call("Page.getLayoutMetrics", json!({}))?;
        }
        if controls::active(self.page)? != field {
            return Err(format!("unexpected IME target for {field}").into());
        }
        let kinds: Vec<_> = self
            .events()?
            .composition
            .iter()
            .map(String::as_str)
            .collect();
        composition(&kinds, committed)?;
        let events = kinds
            .chunk_by(|a, b| a == b)
            .map(|items| format!("{field}:{}", items[0]))
            .collect();
        if !committed {
            self.begin_input(field)?;
        }
        Ok(events)
    }

    pub(super) fn verify(&mut self, host: &StaticHost, workspace: &Workspace) -> Result<Value> {
        self.observe()?;
        let mut result = json!({"width":self.width,"height":self.height});
        self.city(host.url(), &mut result)?;
        self.inspect(host.url(), &mut result)?;
        // Let the live manifest interval elapse on the static page.
        thread::sleep(Duration::from_millis(4500));
        self.page.call("Page.getLayoutMetrics", json!({}))?;
        host.check()?;
        let requests = self.events()?.static_count(host.url())?;
        result["static"] = json!({"requests":requests,"apiRequests":0,"notFound":0});
        self.comments(workspace, &mut result)?;
        self.events()?;
        result["errors"] = json!([]);
        result["httpErrors"] = json!(0);
        Ok(result)
    }
}

// The diff inspector can move cards outside the map. Only intersecting
// cards are painted. Require all four entries and a settled nonblank draw.
fn comparison_drawn(s: &Value) -> bool {
    s["cards"] == 4
        && s["visible"] == 4
        && s["renderer"] == "gpui"
        && s["painted"].as_u64().is_some_and(|n| (1..=4).contains(&n))
        && s["blank"] == 0
        && s["waiting"] == 0
        && s["loading"] == false
}

#[test]
fn inspector_may_clip_cards_but_never_accepts_a_blank_or_pending_map() {
    let mut state = json!({"renderer":"gpui","cards":4,"visible":4,"painted":2,"blank":0,"waiting":0,"loading":false});
    assert!(comparison_drawn(&state));
    for (key, value) in [
        ("painted", 0),
        ("cards", 3),
        ("visible", 2),
        ("blank", 1),
        ("waiting", 1),
    ] {
        let old = state[key].take();
        state[key] = json!(value);
        assert!(!comparison_drawn(&state));
        state[key] = old;
    }
}

fn composition(events: &[&str], committed: bool) -> Result<()> {
    let Some(("compositionstart", rest)) = events.split_first().map(|(&first, rest)| (first, rest))
    else {
        return Err(format!("composition never started: {events:?}").into());
    };
    let updates = if committed {
        rest.strip_suffix(&["compositionend"])
            .ok_or("composition never committed")?
    } else {
        rest
    };
    if updates.is_empty() || !updates.iter().all(|v| *v == "compositionupdate") {
        return Err(format!("unexpected IME sequence: {events:?}").into());
    }
    Ok(())
}

#[test]
fn composition_requires_ordered_browser_events() {
    let events = [
        "compositionstart",
        "compositionupdate",
        "compositionupdate",
        "compositionend",
    ];
    assert!(composition(&events[..3], false).is_ok());
    assert!(composition(&events, true).is_ok());
    assert!(composition(&events[..3], true).is_err());
    assert!(composition(&events, false).is_err());
    assert!(composition(&events[1..], true).is_err());
    assert!(composition(&["compositionstart", "compositionend"], true).is_err());
}
