//! Drive the reference browser independently of the model and painter.
use super::{Page, Result, Run};
use serde_json::json;
use std::{fs, path::Path};
impl Run {
    pub(super) fn capture(&self, dir: &Path, pages: &[Page]) -> Result {
        self.with_tabs(pages, |tab, page| {
            let file = dir.join("pages").join(&page.name).join("chrome.html");
            let change=page.becomes.as_ref().map(|after|format!(r#"{{const box=document.querySelector(".a");getComputedStyle(box).opacity;box.className={};}}"#,json!(after))).unwrap_or_default();
            fs::write(
                &file,
                page.source().replacen(
                    "</body>",
                    &format!("<script>{change}{STOP}</script></body>"),
                    1,
                ),
            )?;
            tab.navigate(&file)?;
            let name = &page.name;
            for time in &page.times {
                tab.evaluate(&format!(
                    "window.moveTo({time},{})",
                    page.progress.unwrap_or_default()
                ))?;
                fs::write(
                    dir.join(format!("chrome/{name}@{time}.png")),
                    tab.screenshot()?,
                )?;
            }
            Ok(())
        })
    }
}

// Pause before first paint, including independent SVG clocks.
const STOP: &str = r#"window.stopped = document.getAnimations();
for (const animation of window.stopped) animation.pause();
// SMIL is not in getAnimations(): each outermost SVG holds the clock of its own animations.
window.clocks = [...document.querySelectorAll("svg")].filter((svg) => !svg.parentElement.closest("svg"));
for (const svg of window.clocks) svg.pauseAnimations();
const startOfRange = ({ rangeStart }) => Number.parseFloat(rangeStart?.offset ?? rangeStart) || 0;
window.moveTo = (time, progress) => {
  for (const animation of window.stopped) {
    animation.currentTime = animation.timeline instanceof ScrollTimeline
      ? CSS.percent(progress * 100 - startOfRange(animation))
      : time;
  }
  for (const svg of window.clocks) svg.setCurrentTime(time / 1000);
  document.documentElement.getBoundingClientRect();
};
window.moveTo(1, 0);
document.getAnimations().forEach((animation) => getComputedStyle(animation.effect.target).opacity);"#;
