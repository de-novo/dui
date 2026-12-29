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
            _ => {}
        }
    }
}

/// A map in the GPUI viewer: the state it reports and the images its page loaded.
pub(super) struct Map {
    pub state: Value,
    pub images: Vec<String>,
}

pub(super) struct Page(chrome::Page<'static>, Rc<RefCell<Watch>>);
impl Page {
    /// GPUI paints with WebGPU or WebGL2, so the page needs a graphics backend.
    pub(super) fn open() -> Result<Self> {
        Self::scaled(1)
    }
    /// GPUI measures the canvas in real pixels, so an emulated pixel ratio needs a real one.
    fn scaled(ratio: u8) -> Result<Self> {
        let (width, height, _) = VIEWPORTS[0];
        let size = format!("--window-size={width},{height}");
        let ratio = format!("--force-device-scale-factor={ratio}");
        let mut options = vec![size.as_str(), ratio.as_str(), "--hide-scrollbars"];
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
        let (page, state) = Self::show(url, size, cards)?;
        let images = std::mem::take(&mut page.1.borrow_mut().images);
        Ok(Map { state, images })
    }
    /// The page of an open map and the state it reports.
    pub(super) fn show(
        url: &str,
        (width, height): (u32, u32),
        cards: Option<usize>,
    ) -> Result<(Self, Value)> {
        let label = format!("{url} at {width}x{height}");
        let phone = width < 600;
        let ratio = if phone { 2 } else { 1 };
        let mut page = Self::scaled(ratio)?;
        page.1.borrow_mut().origin = url::Url::parse(url)?.origin().ascii_serialization();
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
            page.0.call(method, params)?;
        }
        page.navigate(url)?;
        let deadline = Instant::now() + Duration::from_secs(90);
        let state = loop {
            page.wait(Duration::from_millis(80))?;
            let mut seen = page.evaluate(OPENED)?;
            page.healthy(&label)?;
            let state = &seen["state"];
            let error = state["error"].as_str().unwrap_or_default();
            ensure!(error.is_empty(), "{label}: {error}");
            let count = state["cards"].as_u64().unwrap_or(0);
            let expected = cards.map_or(count > 0, |cards| count == cards as u64);
            let shown = count == 0 || state["visible"].as_u64() > Some(0);
            if state["ready"] == true && seen["controls"] == true && expected && shown {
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
        let blank = state["cards"] != 0 && !has_ink(&page.screenshot()?)?;
        ensure!(!blank, "{label}: blank canvas");
        page.healthy(&label)?;
        Ok((page, state))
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
        self.0.call(method, params).map(drop)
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
}
