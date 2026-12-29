//! A Chrome page that can draw the GPUI viewer.
use super::{Duration, Instant, Result, Value, chrome, json};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

pub(super) const VIEWPORTS: [(u32, u32, &str); 2] =
    [(1440, 920, "desktop-1440"), (390, 844, "mobile-390")];

const OPENED: &str = r##"({
  state: JSON.parse(document.documentElement?.dataset.duiGpui || "{}"),
  controls: (document.querySelector("#tools")?.getBoundingClientRect().height ?? 0) > 0
    && Boolean(document.querySelector("canvas")?.width),
  overflow: (document.documentElement?.scrollWidth ?? 0) - innerWidth,
})"##;

/// What a page failed to load, logged as an error or threw, and the images it loaded.
#[derive(Default)]
struct Watch {
    /// The viewer's server. An app's own files from elsewhere may be missing.
    origin: String,
    urls: BTreeMap<String, String>,
    /// When a filmed page changed, in seconds, and its JPEG.
    film: Vec<(f64, String)>,
    problems: Vec<String>,
    images: Vec<String>,
    /// The status and type of each WebAssembly file.
    wasm: Vec<(u64, String)>,
    /// How many documents finished loading.
    loads: usize,
}
impl Watch {
    fn own(&self, url: &str) -> bool {
        url.is_empty() || url.starts_with(&self.origin)
    }
    fn see(&mut self, event: &chrome::Event) {
        let params = &event.params;
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let id = text(&params["requestId"]);
        match event.method.as_str() {
            "Page.screencastFrame" => {
                let at = params["metadata"]["timestamp"].as_f64().unwrap_or_default();
                self.film.push((at, text(&params["data"])));
            }
            "Network.requestWillBeSent" => {
                self.urls.insert(id, text(&params["request"]["url"]));
            }
            "Network.responseReceived" => {
                let reply = &params["response"];
                let url = text(&reply["url"]);
                if reply["status"].as_u64() >= Some(400) && self.own(&url) {
                    self.problems
                        .push(format!("HTTP {} {url}", reply["status"]));
                }
                let kind = text(&reply["mimeType"]).to_ascii_lowercase();
                if url.ends_with(".wasm") || kind.contains("wasm") {
                    self.wasm
                        .push((reply["status"].as_u64().unwrap_or(0), kind));
                }
                if reply["mimeType"] == "image/png" || params["type"] == "Image" {
                    self.images.push(url);
                }
            }
            "Network.loadingFailed" if params["canceled"] != true => {
                let url = self.urls.get(&id).map_or("", String::as_str);
                if self.own(url) {
                    self.problems.push(format!("{} {url}", params["errorText"]));
                }
            }
            "Runtime.consoleAPICalled" if params["type"] == "error" => {
                self.problems.push(format!("console {}", params["args"]));
            }
            "Log.entryAdded" if params["entry"]["level"] == "error" => {
                self.problems.push(format!("log {}", params["entry"]));
            }
            "Runtime.exceptionThrown" => {
                self.problems
                    .push(format!("page {}", params["exceptionDetails"]));
            }
            "Page.loadEventFired" => self.loads += 1,
            _ => {}
        }
    }
}

/// A map in the GPUI viewer: the state it reports, the images its page loaded and how it looks.
pub(super) struct Map {
    pub state: Value,
    pub images: Vec<String>,
    pub picture: Vec<u8>,
}

/// A phone draws two pixels for each one of the page.
fn ratio(width: u32) -> u32 {
    if width < 600 { 2 } else { 1 }
}
/// Whether the viewer shows this many cards, or any.
fn shows(state: &Value, cards: Option<usize>) -> bool {
    let count = state["cards"].as_u64().unwrap_or(0);
    let expected = cards.map_or(count > 0, |cards| count == cards as u64);
    expected && (count == 0 || state["visible"].as_u64() > Some(0))
}

pub(super) struct Page(chrome::Page<'static>, Rc<RefCell<Watch>>);
impl Page {
    /// GPUI paints with WebGPU or WebGL2, so the page needs a graphics backend.
    pub(super) fn open() -> Result<Self> {
        let (width, height, _) = VIEWPORTS[0];
        Self::sized((width, height), 1)
    }
    /// GPUI divides the physical size of its canvas by the device pixel ratio. The debugging
    /// protocol alone can change that ratio without resizing the canvas.
    pub(super) fn sized((width, height): (u32, u32), scale: u32) -> Result<Self> {
        let size = format!("--window-size={width},{height}");
        let scale = format!("--force-device-scale-factor={scale}");
        let mut options = vec![size.as_str(), &scale, "--hide-scrollbars"];
        if cfg!(target_os = "linux") {
            options.extend(["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]);
        }
        let program = chrome::find()?;
        if cfg!(target_os = "macos")
            && program
                .file_name()
                .is_some_and(|name| name == "chrome-headless-shell")
        {
            // The headless shell otherwise starts without a usable graphics backend.
            options.extend([
                "--use-angle=metal",
                "--ignore-gpu-blocklist",
                "--enable-gpu",
            ]);
        }
        let watch = Rc::<RefCell<Watch>>::default();
        let seen = Rc::clone(&watch);
        let handler = move |event: &chrome::Event| {
            seen.borrow_mut().see(event);
            // Chrome sends the next picture after this answer.
            Ok((event.method == "Page.screencastFrame").then(|| {
                let session = json!({"sessionId":event.params["sessionId"]});
                ("Page.screencastFrameAck", session)
            }))
        };
        let page = chrome::Page::launch(&options, Box::new(handler), true)?;
        Ok(Self(page, watch))
    }
    /// Open a map in a Chrome of its own and wait until it shows its cards: `cards` of them, or
    /// any number.
    pub(super) fn map(url: &str, size: (u32, u32), cards: Option<usize>) -> Result<Map> {
        Self::map_until(url, size, |state| shows(state, cards))
    }
    /// The page of an open map and the state it reports.
    pub(super) fn show(url: &str, size: (u32, u32), cards: Option<usize>) -> Result<(Self, Value)> {
        let (page, state, _) = Self::show_until(url, size, |state| shows(state, cards))?;
        Ok((page, state))
    }
    /// Record what the viewer of this address fails to load, logs or throws, at a screen size.
    pub(super) fn watch(&mut self, url: &str, (width, height): (u32, u32)) -> Result {
        let phone = width < 600;
        let ratio = ratio(width);
        self.1.borrow_mut().origin = url::Url::parse(url)?.origin().ascii_serialization();
        for (method, params) in [
            ("Network.enable", json!({})),
            ("Network.setCacheDisabled", json!({"cacheDisabled":true})),
            ("Runtime.enable", json!({})),
            ("Log.enable", json!({})),
            (
                "Emulation.setDeviceMetricsOverride",
                json!({"width":width,"height":height,"deviceScaleFactor":ratio,"mobile":phone}),
            ),
        ] {
            self.0.call(method, params)?;
        }
        Ok(())
    }
    /// Open a map in a Chrome of its own and wait until it reports an accepted state.
    pub(super) fn map_until(
        url: &str,
        size: (u32, u32),
        accept: impl Fn(&Value) -> bool,
    ) -> Result<Map> {
        let (page, state, picture) = Self::show_until(url, size, accept)?;
        let images = std::mem::take(&mut page.1.borrow_mut().images);
        Ok(Map {
            state,
            images,
            picture,
        })
    }
    fn show_until(
        url: &str,
        (width, height): (u32, u32),
        accept: impl Fn(&Value) -> bool,
    ) -> Result<(Self, Value, Vec<u8>)> {
        let label = format!("{url} at {width}x{height}");
        let (wide, high, _) = VIEWPORTS[0];
        let mut page = Self::sized((wide, high), ratio(width))?;
        page.watch(url, (width, height))?;
        page.navigate(url)?;
        let deadline = Instant::now() + Duration::from_secs(90);
        let state = loop {
            page.wait(Duration::from_millis(80))?;
            let mut seen = page.evaluate(OPENED)?;
            page.healthy(&label)?;
            let state = &seen["state"];
            let error = state["error"].as_str().unwrap_or_default();
            ensure!(error.is_empty(), "{label}: {error}");
            if state["ready"] == true && seen["controls"] == true && accept(state) {
                assert_eq!(state["renderer"], "gpui", "{label}");
                assert_eq!(state["width"], f64::from(width), "{label}");
                assert!(seen["overflow"].as_i64() <= Some(0), "{label}: {seen}");
                break seen["state"].take();
            }
            if let Some(state) = seen["state"].as_object_mut() {
                state.remove("projects");
            }
            ensure!(Instant::now() < deadline, "{label} timed out: {seen}");
        };
        page.wait(Duration::from_millis(300))?;
        let picture = page.screenshot()?;
        let blank = state["cards"] != 0 && !has_ink(&picture)?;
        ensure!(!blank, "{label}: blank canvas");
        page.healthy(&label)?;
        Ok((page, state, picture))
    }
    /// The state that the viewer reports, once it stays the same.
    pub(super) fn settled(&mut self) -> Result<Value> {
        let deadline = Instant::now() + Duration::from_secs(60);
        let mut last = Value::Null;
        loop {
            self.wait(Duration::from_millis(400))?;
            let mut seen = self.evaluate(OPENED)?;
            assert!(seen["overflow"].as_i64() <= Some(0), "{seen}");
            if seen["state"]["ready"] == true && seen == last {
                return Ok(seen["state"].take());
            }
            ensure!(
                Instant::now() < deadline,
                "the viewer kept changing: {seen}"
            );
            last = seen;
        }
    }
    pub(super) fn send(&mut self, method: &str, params: Value) -> Result {
        self.call(method, params).map(drop)
    }
    /// Start to film the page, or stop and take the pictures.
    pub(super) fn film(&mut self, on: bool) -> Result<Vec<(f64, String)>> {
        if on {
            self.send(
                "Page.startScreencast",
                json!({"format":"jpeg","quality":90}),
            )?;
        } else {
            self.send("Page.stopScreencast", json!({}))?;
        }
        Ok(std::mem::take(&mut self.1.borrow_mut().film))
    }
    pub(super) fn healthy(&self, label: &str) -> Result {
        let problems = &self.1.borrow().problems;
        ensure!(problems.is_empty(), "{label}: {problems:?}");
        Ok(())
    }
    pub(super) fn resize(&mut self, width: u32, height: u32) -> Result {
        self.0.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":width,"height":height,"deviceScaleFactor":1,"mobile":width < 600}),
        )?;
        Ok(())
    }
    pub(super) fn navigate(&mut self, url: &str) -> Result {
        let reply = self.0.call("Page.navigate", json!({"url":url}))?;
        ensure!(reply.get("errorText").is_none(), "{url}: {reply}");
        Ok(())
    }
    /// Open a document and wait for its scripts and fonts.
    pub(super) fn visit(&mut self, url: &str) -> Result {
        self.navigate(url)?;
        self.0.evaluate(
            r#"new Promise((done) => document.readyState === "complete" ? done() : addEventListener("load", done, { once: true }))
              .then(() => document.fonts.ready).then(() => null)"#,
        )?;
        Ok(())
    }
    pub(super) fn evaluate(&mut self, expression: &str) -> Result<Value> {
        self.0.evaluate(expression)
    }
    pub(super) fn screenshot(&mut self) -> Result<Vec<u8>> {
        self.0.screenshot()
    }
    /// Send a command that has no method of its own here.
    pub(super) fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.0.call(method, params)
    }
    /// The status and type of each WebAssembly file that the page loaded.
    pub(super) fn wasm(&self) -> Vec<(u64, String)> {
        self.1.borrow().wasm.clone()
    }
    /// Do something that opens a document and wait until it has loaded.
    pub(super) fn loaded(&mut self, action: impl FnOnce(&mut Self) -> Result) -> Result {
        let before = self.1.borrow().loads;
        action(self)?;
        let deadline = Instant::now() + Duration::from_secs(15);
        while self.1.borrow().loads == before {
            ensure!(Instant::now() < deadline, "no document finished loading");
            self.wait(Duration::from_millis(10))?;
        }
        Ok(())
    }
    /// Pause and answer the page's events.
    pub(super) fn wait(&mut self, time: Duration) -> Result {
        self.0.wait(time)
    }
}

/// Whether two pixels differ. A transparent pixel has no color.
pub(super) fn has_ink(png: &[u8]) -> Result<bool> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
    let info = reader.next_frame(&mut bytes)?;
    bytes.truncate(info.buffer_size());
    let alpha = info.color_type.samples() % 2 == 0;
    let mut pixels = bytes
        .chunks_exact(info.color_type.samples())
        .map(|pixel| (!alpha || pixel.last() != Some(&0)).then_some(pixel));
    let first = pixels.next();
    Ok(pixels.any(|pixel| Some(pixel) != first))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_differences_are_ink() {
        let png = |pixels: [[u8; 4]; 2]| {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(png::ColorType::Rgba);
            let mut writer = encoder.write_header().expect("header");
            writer.write_image_data(&pixels.concat()).expect("pixels");
            writer.finish().expect("end");
            bytes
        };
        let ink = |pixels| has_ink(&png(pixels)).expect("image");
        assert!(ink([[1, 2, 3, 255], [1, 2, 4, 255]]));
        assert!(ink([[1, 2, 3, 255], [1, 2, 3, 0]]));
        assert!(!ink([[1, 2, 3, 0], [9, 9, 9, 0]]));
        assert!(!ink([[1, 2, 3, 255], [1, 2, 3, 255]]));
    }

    #[test]
    fn an_uncaught_exception_is_a_problem() {
        let mut watch = Watch::default();
        let mut see = |method: &str, params| {
            watch.see(&chrome::Event {
                method: method.into(),
                params,
            });
            watch.problems.len()
        };
        assert_eq!(see("Runtime.consoleAPICalled", json!({"type":"log"})), 0);
        let details = json!({"exceptionDetails":{"text":"Uncaught","lineNumber":3}});
        assert_eq!(see("Runtime.exceptionThrown", details), 1);
        assert!(watch.problems[0].contains("Uncaught"));
    }
}
