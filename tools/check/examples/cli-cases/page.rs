//! A Chrome page that can draw the GPUI viewer.
use super::{Duration, Result, Value, chrome, json};

pub(super) const VIEWPORTS: [(u32, u32, &str); 2] =
    [(1440, 920, "desktop-1440"), (390, 844, "mobile-390")];

pub(super) struct Page(chrome::Page<'static>);
impl Page {
    /// GPUI paints with WebGPU or WebGL2, so the page needs a graphics backend.
    pub(super) fn open() -> Result<Self> {
        let (width, height, _) = VIEWPORTS[0];
        let size = format!("--window-size={width},{height}");
        let mut options = vec![
            size.as_str(),
            "--force-device-scale-factor=1",
            "--hide-scrollbars",
        ];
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
        let page = chrome::Page::launch(&options, Box::new(|_| Ok(None)), true)?;
        Ok(Self(page))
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
