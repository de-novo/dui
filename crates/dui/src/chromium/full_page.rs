//! Owns capturing all of a screen in one image.

use super::{Result, connection::Browser};
use serde_json::{Value, json};

pub(super) const VIEWPORT_HEIGHT: u32 = 800;
const MAX_FULL_PAGE_HEIGHT: u32 = 12_000;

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
    /// changes the layout, the render tree is read again with `read_screen`, so it and the image
    /// see the same document.
    pub(super) fn open_full_page(
        &mut self,
        session: &str,
        width: u32,
        read_screen: &str,
        observation: &mut Value,
    ) -> Result<FullPage> {
        let revealed = self
            .evaluate_async(
                session,
                &format!(
                    "globalThis.__duiRuntime.revealForFullPageCapture({MAX_FULL_PAGE_HEIGHT})"
                ),
            )
            .unwrap_or_default();
        let viewport = revealed["vpH"]
            .as_u64()
            .unwrap_or(VIEWPORT_HEIGHT.into())
            .max(1) as u32;
        let height = revealed["captureH"]
            .as_u64()
            .unwrap_or(viewport.into())
            .clamp(viewport.into(), MAX_FULL_PAGE_HEIGHT.into()) as u32;
        let page = FullPage {
            height,
            is_tall: height > viewport,
            expanded_shell: revealed["expandedShell"] == true,
        };
        if revealed["infiniteScrollDetected"] == true {
            observation["infiniteScrollDetected"] = json!(true);
        }
        if revealed["truncated"] == true {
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
            && let Ok(mut refreshed) = self.evaluate_async(session, read_screen)
            && let Some(tree) = refreshed
                .get_mut("renderTree")
                .filter(|tree| tree.is_array())
        {
            observation["renderTree"] = tree.take();
        }
        Ok(page)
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
