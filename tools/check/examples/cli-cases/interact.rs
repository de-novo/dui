//! Operate the controls and the canvas of an open map in the GPUI viewer, as a person would with
//! a mouse and keys on a desktop and with fingers on a phone.
use super::{
    Duration, Instant, Result, Value, array, json,
    page::{Page, VIEWPORTS},
    string,
};

const MISS: &str = "zzz-dui-gpui-nomatch";
const STATE: &str = r#"JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")"#;
const LAYOUT: &str = r##"({
  overflow: document.documentElement.scrollWidth - innerWidth,
  width: innerWidth,
  height: innerHeight,
  controls: Object.fromEntries(["#find", "#viewport", "#theme"].map((selector) => {
    const el = document.querySelector(selector);
    const { width = 0, height = 0, left = 0, top = 0, right = 0, bottom = 0 } = el?.getBoundingClientRect() ?? {};
    return [selector, { hidden: !el || el.closest("[hidden]") !== null, width, height, left, top, right, bottom,
      text: el?.textContent ?? "", value: el instanceof HTMLInputElement ? el.value : "" }];
  })),
})"##;
const SECONDS: fn(u64) -> Duration = Duration::from_secs;

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}
fn count(state: &Value, key: &str) -> u64 {
    state[key].as_u64().unwrap_or(0)
}
/// A size or a position. A state without one gives no numbers.
fn pair(value: &Value) -> [f64; 2] {
    match value.as_array().map(Vec::as_slice) {
        Some([x, y]) => [number(x), number(y)],
        _ => [f64::NAN; 2],
    }
}
/// The width and height of the drawn screens, in whole pixels.
fn drawn(state: &Value) -> [f64; 2] {
    pair(&state["viewport"]).map(f64::round)
}

struct Screen<'a> {
    page: &'a mut Page,
    size: (u32, u32),
}
impl Screen<'_> {
    fn state(&mut self) -> Result<Value> {
        self.page.evaluate(STATE)
    }
    fn until(
        &mut self,
        what: &str,
        limit: Duration,
        check: impl Fn(&Value) -> bool,
    ) -> Result<Value> {
        let deadline = Instant::now() + limit;
        let label = format!("{what} at {}x{}", self.size.0, self.size.1);
        loop {
            let mut state = self.state()?;
            self.page.healthy(&label)?;
            let error = state["error"].as_str().unwrap_or_default();
            ensure!(error.is_empty(), "{label}: {error}");
            if state["ready"] == true && check(&state) {
                return Ok(state);
            }
            if let Some(state) = state.as_object_mut() {
                state.remove("projects");
            }
            ensure!(Instant::now() < deadline, "{label} timed out: {state}");
            self.page.wait(Duration::from_millis(80))?;
        }
    }
    /// The page fits the window and every control is visible and complete.
    fn layout(&mut self) -> Result<Value> {
        let layout = self.page.evaluate(LAYOUT)?;
        let (width, height) = self.size;
        assert_eq!(layout["overflow"], 0, "horizontal overflow");
        assert_eq!(layout["width"], width, "window width");
        assert_eq!(layout["height"], height, "window height");
        for (name, control) in layout["controls"].as_object().ok_or("no controls")? {
            let at = |key: &str| number(&control[key]);
            assert_eq!(control["hidden"], false, "{name}");
            assert!(at("width") > 0.0 && at("height") > 0.0, "{name}: {control}");
            assert!(at("left") >= -0.5 && at("top") >= -0.5, "{name}: {control}");
            assert!(at("right") <= f64::from(width) + 0.5, "{name}: {control}");
            assert!(at("bottom") <= f64::from(height) + 0.5, "{name}: {control}");
        }
        Ok(layout)
    }
    fn click(&mut self, control: &str) -> Result {
        let script = format!("document.querySelector({}).click()", json!(control));
        self.page.evaluate(&script).map(drop)
    }
    /// Type into the search field.
    fn find(&mut self, text: &str) -> Result {
        let text = json!(text);
        let script = format!(
            r##"(() => {{
              const search = document.querySelector("#find");
              if (!(search instanceof HTMLInputElement)) throw Error("Missing #find");
              search.focus();
              search.value = {text};
              search.dispatchEvent(new InputEvent("input", {{ bubbles: true, data: {text}, inputType: "insertText" }}));
            }})()"##
        );
        self.page.evaluate(&script).map(drop)
    }
    /// Leave the search field with Escape, which shows all cards again.
    fn clear(&mut self, cards: u64) -> Result {
        self.page.evaluate(
            r##"(() => {
              const search = document.querySelector("#find");
              if (!(search instanceof HTMLInputElement)) throw Error("Missing #find");
              search.focus();
              search.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true, cancelable: true }));
            })()"##,
        )?;
        self.until("filter cleared", SECONDS(20), |state| {
            state["filter"].as_str().unwrap_or_default().is_empty()
                && count(state, "visible") == cards
        })?;
        Ok(())
    }
    fn touch(&mut self, kind: &str, points: &[(f64, f64, u32)]) -> Result {
        let points: Vec<_> = points
            .iter()
            .map(|(x, y, id)| json!({"x":x,"y":y,"id":id}))
            .collect();
        let params = json!({"type":kind,"touchPoints":points});
        self.page.call("Input.dispatchTouchEvent", params).map(drop)
    }
    fn press(&mut self, key: &str, code: &str) -> Result {
        let text = if key.len() == 1 { key } else { "" };
        for params in [
            json!({"type":"keyDown","key":key,"code":code,"text":text}),
            json!({"type":"keyUp","key":key,"code":code}),
        ] {
            self.page.call("Input.dispatchKeyEvent", params)?;
        }
        Ok(())
    }

    /// Switch the theme and the size of the drawn screens, and back.
    fn controls(&mut self, opened: &Value) -> Result {
        let cards = count(opened, "cards");
        let theme = string(&opened["theme"]);
        let (other, label) = match theme {
            "light" => ("dark", "Light"),
            "dark" => ("light", "Dark"),
            _ => return Err(format!("unknown theme {theme}").into()),
        };
        self.click("#theme")?;
        self.until("theme", SECONDS(20), |state| {
            state["theme"] == other && count(state, "cards") == cards && count(state, "visible") > 0
        })?;
        let shown = self
            .page
            .evaluate("document.documentElement.dataset.theme")?;
        assert_eq!(shown, other);
        assert_eq!(self.layout()?["controls"]["#theme"]["text"], label);
        self.click("#theme")?;
        self.until("theme restored", SECONDS(20), |state| {
            state["theme"] == theme
        })?;

        let from = drawn(opened);
        assert!(
            from.iter().all(|side| side.is_finite()),
            "{}",
            opened["viewport"]
        );
        let to = if from[0] == 390.0 {
            [1440.0, 920.0]
        } else {
            [390.0, 844.0]
        };
        self.click("#viewport")?;
        self.until("viewport", SECONDS(20), |state| {
            drawn(state) == to && count(state, "cards") == cards
        })?;
        let text = &self.layout()?["controls"]["#viewport"]["text"];
        assert_eq!(*text, format!("{}×{}", to[0], to[1]));
        self.click("#viewport")?;
        self.until("viewport restored", SECONDS(20), |state| {
            drawn(state) == from
        })?;
        Ok(())
    }

    /// Search for nothing, then for the name of a screen. Returns how many cards match it.
    fn search(&mut self, cards: u64, name: &str) -> Result<u64> {
        self.find(MISS)?;
        self.until("filter miss", SECONDS(20), |state| {
            state["filter"] == MISS && state["visible"] == 0 && state["cards"] == cards
        })?;
        assert_eq!(self.layout()?["controls"]["#find"]["value"], MISS);
        self.clear(cards)?;
        self.find(name)?;
        let hit = self.until("filter hit", SECONDS(20), |state| {
            state["filter"] == name
                && (1..=cards).contains(&count(state, "visible"))
                && state["cards"] == cards
        })?;
        self.clear(cards)?;
        Ok(count(&hit, "visible"))
    }

    /// Spread and close two fingers around a point, then move one finger.
    fn fingers(&mut self, x: f64, y: f64, before: &Value) -> Result {
        let (zoom, pan) = (number(&before["zoom"]), pair(&before["pan"]));
        let scale = |state: &Value| number(&state["zoom"]) / zoom;
        let spread = 77.0 / 47.0;
        let two = |radius: f64| [(x - radius, y, 1), (x + radius, y, 2)];
        self.touch("touchStart", &two(47.0))?;
        self.touch("touchMove", &two(77.0))?;
        let after = self.until("pinch out", SECONDS(5), |state| {
            (scale(state) - spread).abs() < 0.01
        })?;
        for ((anchor, from), to) in [x, y].into_iter().zip(pan).zip(pair(&after["pan"])) {
            let expected = anchor + (from - anchor) * spread;
            assert!(
                (to - expected).abs() < 2.0,
                "pinch moved {expected} to {to}"
            );
        }
        self.touch("touchMove", &two(47.0))?;
        // The fingers leave one after the other. Neither may tap or move the map.
        self.touch("touchEnd", &[(x - 47.0, y, 1)])?;
        self.touch("touchMove", &[(x + 85.0, y, 2)])?;
        self.touch("touchEnd", &[])?;
        self.until("pinch in", SECONDS(5), |state| {
            (scale(state) - 1.0).abs() < 0.01
        })?;
        self.touch("touchStart", &two(47.0))?;
        self.touch("touchCancel", &[])?;
        self.page.wait(Duration::from_millis(150))?;
        let last = self.state()?;
        assert_eq!(last["selected"], before["selected"], "a pinch tapped");
        assert!((scale(&last) - 1.0).abs() < 0.01, "{}", last["zoom"]);
        let [left, top] = pair(&last["pan"]);
        let drift = (left - pan[0]).hypot(top - pan[1]);
        assert!(drift < 2.0, "the release moved the map by {drift}");

        for (kind, down) in [
            ("touchStart", 0.0),
            ("touchMove", 25.0),
            ("touchMove", 60.0),
        ] {
            self.touch(kind, &[(x, y + down, 3)])?;
        }
        self.until("one-finger pan", SECONDS(5), |state| {
            pair(&state["pan"])[1] > top + 10.0
        })?;
        self.touch("touchCancel", &[])
    }

    fn wheel(&mut self, x: f64, y: f64, before: &Value) -> Result {
        let zoom = number(&before["zoom"]);
        for (what, delta) in [("wheel zoom", -80), ("wheel restore", 80)] {
            self.page.call(
                "Input.dispatchMouseEvent",
                json!({"type":"mouseWheel","x":x,"y":y,"deltaX":0,"deltaY":delta}),
            )?;
            self.until(what, SECONDS(5), |state| {
                let now = number(&state["zoom"]);
                if delta < 0 {
                    now > zoom
                } else {
                    (now / zoom - 1.0).abs() < 0.01
                }
            })?;
        }
        Ok(())
    }

    fn keys(&mut self) -> Result {
        self.page
            .evaluate(r#"document.querySelector("textarea").focus()"#)?;
        self.press("ArrowRight", "ArrowRight")?;
        self.until("arrow selects a screen", SECONDS(5), |state| {
            let route = state["selection"]["route"].as_str();
            route.is_some_and(|route| !route.is_empty())
        })?;
        self.press("3", "Digit3")?;
        self.until("comments tab", SECONDS(5), |state| {
            state["tab"] == "comments"
        })?;
        Ok(())
    }
}

/// Open the map at a screen size and use everything on it. `name` finds one of its screens.
fn operate(url: &str, size: (u32, u32), name: &str) -> Result<Value> {
    let (width, height) = size;
    let phone = width < 600;
    let mut page = Page::sized(size, if phone { 2 } else { 1 })?;
    page.watch(url, size)?;
    if phone {
        let touch = json!({"enabled":true,"maxTouchPoints":5});
        page.call("Emulation.setTouchEmulationEnabled", touch)?;
    }
    page.navigate(url)?;
    let mut screen = Screen {
        page: &mut page,
        size,
    };
    let opened = screen.until("map", SECONDS(90), |state| {
        state["renderer"] == "gpui" && count(state, "cards") > 0 && count(state, "visible") > 0
    })?;
    // Input lands where it is aimed only if the viewer measures the window like the page.
    assert_eq!([&opened["width"], &opened["height"]], [width, height]);
    let deadline = Instant::now() + SECONDS(20);
    while screen
        .page
        .evaluate(r##"document.querySelector("#tools")?.hidden !== false"##)?
        != false
    {
        screen.page.healthy("controls")?;
        ensure!(Instant::now() < deadline, "the controls stayed hidden");
        screen.page.wait(Duration::from_millis(80))?;
    }
    screen.layout()?;
    let canvas = r#"Boolean(document.querySelector("canvas")?.width && document.querySelector("canvas")?.height)"#;
    assert_eq!(screen.page.evaluate(canvas)?, true, "no canvas");
    let loaded = screen.page.wasm();
    assert!(
        loaded
            .iter()
            .any(|(status, kind)| *status == 200 && kind.contains("wasm")),
        "no WebAssembly: {loaded:?}"
    );

    screen.controls(&opened)?;
    let cards = count(&opened, "cards");
    let matched = screen.search(cards, name)?;
    let x = f64::from(width / 2) - 5.0;
    let y = (f64::from(height) * 0.45).round() + 1.0;
    let before = screen.state()?;
    let [left, top] = pair(&before["pan"]);
    let usable = number(&before["zoom"]) > 0.0 && left.is_finite() && top.is_finite();
    assert!(usable, "zoom {} and pan {}", before["zoom"], before["pan"]);
    if phone {
        screen.fingers(x, y, &before)?;
        screen.layout()?;
    } else {
        screen.wheel(x, y, &before)?;
        screen.layout()?;
        screen.keys()?;
    }
    page.healthy(url)?;
    Ok(
        json!({"width":width,"height":height,"cards":cards,"visible":opened["visible"],"matched":matched}),
    )
}

/// The text that finds the first screen of a captured graph.
fn name(graph: &Value) -> Result<&str> {
    let nodes = graph["nodes"].as_array().into_iter().flatten();
    let screen = nodes.into_iter().find(|node| node["kind"] == "screen");
    let names = screen
        .into_iter()
        .flat_map(|node| [&node["name"], &node["label"]]);
    let paths = array(&graph["cells"]).iter().map(|cell| &cell["path"]);
    names
        .chain(paths)
        .filter_map(Value::as_str)
        .map(str::trim)
        .find(|name| !name.is_empty())
        .ok_or_else(|| "the graph names no screen".into())
}

pub(super) fn check(url: &str, graph: &Value) -> Result<Vec<Value>> {
    let name = name(graph)?;
    VIEWPORTS
        .iter()
        .map(|(width, height, _)| operate(url, (*width, *height), name))
        .collect()
}
