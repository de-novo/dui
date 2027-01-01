//! Owns capturing all of a screen in one image.

use super::{
    Result,
    connection::Browser,
    reveal::{Plan, Sweep},
    settling::ScreenReader,
};
use serde_json::{Value, json};

pub(super) const VIEWPORT_HEIGHT: u32 = 800;
pub(super) const MAX_FULL_PAGE_HEIGHT: u32 = 12_000;

/// How a page was opened up to show all of its content.
pub(super) struct FullPage {
    height: u32,
    /// Taller than the viewport, so the image reaches beyond it.
    is_tall: bool,
    /// The app scrolls inside a fixed shell, so the viewport itself was made taller.
    expanded_shell: bool,
}

impl Browser {
    /// A blinking caret would make identical screens differ.
    pub(super) fn hide_caret(&mut self, session: &str, hidden: bool) -> Result<()> {
        self.run_script(
            session,
            &format!("globalThis.__duiRuntime.hideCaret({hidden})"),
        )
    }

    pub(super) fn set_viewport(&mut self, session: &str, width: u32, height: u32) -> Result<()> {
        self.call(
            Some(session),
            "Emulation.setDeviceMetricsOverride",
            json!({"width": width, "height": height, "deviceScaleFactor": 1, "mobile": false}),
        )?;
        Ok(())
    }

    /// Reveals content below the fold and notes in the observation what limited it. When that
    /// changes the layout, the render tree is read again with `reader`, so it and the image
    /// see the same document.
    pub(super) fn open_full_page(
        &mut self,
        session: &str,
        width: u32,
        reader: &ScreenReader,
        observation: &mut Value,
    ) -> Result<FullPage> {
        // A page that cannot be read is captured as its window shows it.
        let plan = self.reveal(session).unwrap_or_default();
        let height = plan.height;
        let page = FullPage {
            height,
            is_tall: height > plan.viewport,
            expanded_shell: plan.expands_shell,
        };
        if plan.is_endless {
            observation["infiniteScrollDetected"] = json!(true);
        }
        if plan.is_cut {
            observation["truncatedHeight"] = json!(true);
        }
        if page.expanded_shell {
            let _ = self.set_viewport(session, width, height);
            let _ = self.evaluate_async(
                session,
                "new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))",
            );
        }
        if page.is_tall {
            self.set_capture_gutter(session, true)?;
        }
        if (page.expanded_shell || page.is_tall)
            && let Ok(mut refreshed) = reader.read(self, session, false)
            && let Some(tree) = refreshed
                .get_mut("renderTree")
                .filter(|tree| tree.is_array())
        {
            observation["renderTree"] = tree.take();
        }
        Ok(page)
    }

    /// Scrolls through the page once, so that lazy content loads, and returns to where it was.
    fn reveal(&mut self, session: &str) -> Result<Plan> {
        const RUNTIME: &str = "globalThis.__duiRuntime";
        let start = self.evaluate(session, &format!("{RUNTIME}.startReveal()"))?;
        let mut sweep = Sweep::new(&start);
        let stops = sweep.stops();
        for stop in &stops {
            let reading = self.evaluate_async(session, &format!("{RUNTIME}.visitDepth({stop})"))?;
            if sweep.grows_endlessly(&reading) {
                break;
            }
        }
        if !stops.is_empty() {
            let top = start["scrollY"].as_f64().unwrap_or_default();
            self.evaluate_async(session, &format!("{RUNTIME}.returnTo({top})"))?;
        }
        let mut end = self.evaluate_async(session, &format!("{RUNTIME}.finishReveal()"))?;
        // The style of every container is only worth reading when the document itself is short.
        if sweep.fits(&end) {
            end["scrollers"] = self.evaluate(session, &format!("{RUNTIME}.scrollers()"))?;
        }
        Ok(sweep.plan(&end))
    }

    pub(super) fn full_page_screenshot(
        &mut self,
        session: &str,
        width: u32,
        page: &FullPage,
    ) -> Result<Value> {
        let params = if page.is_tall {
            beyond_viewport(width, page.height)
        } else {
            json!({"format": "png"})
        };
        self.call(Some(session), "Page.captureScreenshot", params)
    }

    /// Puts the page back as it was before `open_full_page`.
    pub(super) fn close_full_page(
        &mut self,
        session: &str,
        width: u32,
        page: &FullPage,
    ) -> Result<()> {
        if page.is_tall {
            self.set_capture_gutter(session, false)?;
        }
        if page.expanded_shell {
            let _ = self.set_viewport(session, width, VIEWPORT_HEIGHT);
        }
        Ok(())
    }

    fn set_capture_gutter(&mut self, session: &str, reserved: bool) -> Result<()> {
        self.run_script(
            session,
            &format!("globalThis.__duiRuntime.setCaptureGutter({reserved})"),
        )
    }
}

/// Screenshot parameters for the page's first `height` pixels, visible or not.
pub(super) fn beyond_viewport(width: u32, height: u32) -> Value {
    json!({
        "format": "png",
        "captureBeyondViewport": true,
        "clip": {"x": 0, "y": 0, "width": width, "height": height, "scale": 1}
    })
}
