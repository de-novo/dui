//! Drive the reference browser independently of the model and painter.
use super::comparison::Tab;
use super::{Page, Result, Run};
use serde_json::json;
use std::{fs, path::Path};
impl Tab<'_> {
    fn stop_at(&mut self, ms: u64) -> Result {
        self.screenshot()?;
        self.events("");
        if !self.animations.is_empty() {
            return self.marquee(ms as f64);
        }
        // Restart indeterminate progress under virtual time, advancing one paint interval per frame.
        self.send("Emulation.setVirtualTimePolicy", json!({"policy":"pause"}))?;
        self.evaluate("{ document.body.innerHTML = document.body.innerHTML }")?;
        self.screenshot()?;
        for elapsed in (0..ms).step_by(125) {
            self.send(
                "Emulation.setVirtualTimePolicy",
                json!({"policy":"advance","budget":(ms-elapsed).min(125)}),
            )?;
            self.wait("Emulation.virtualTimeBudgetExpired")?;
            self.screenshot()?;
        }
        Ok(())
    }

    fn marquee(&mut self, mut left: f64) -> Result {
        // Chrome starts a separate animation for each round of a marquee.
        for round in 0.. {
            let animation = &self.animations[round];
            let ids = json!([animation["id"]]);
            let duration = animation["source"]["duration"]
                .as_f64()
                .ok_or("missing duration")?;
            let pause = json!({"animations":ids,"paused":true});
            self.send("Animation.setPaused", pause.clone())?;
            self.screenshot()?;
            if left > duration {
                self.send(
                    "Animation.seekAnimations",
                    json!({"animations":ids,"currentTime":duration}),
                )?;
                self.send(
                    "Animation.setPaused",
                    json!({"animations":ids,"paused":false}),
                )?;
                for _ in 0..10 {
                    self.events("");
                    if self.animations.len() > round + 1 {
                        break;
                    }
                    self.screenshot()?;
                }
                self.events("");
                if self.animations.len() > round + 1 {
                    left -= duration;
                    continue;
                }
            }
            self.send(
                "Animation.seekAnimations",
                json!({"animations":ids,"currentTime":left}),
            )?;
            self.send("Animation.setPaused", pause)?;
            return Ok(());
        }
        unreachable!()
    }
}

impl Run {
    pub(super) fn capture(&self, dir: &Path, pages: &[Page]) -> Result {
        self.with_tabs(pages, |tab, page| {
            let file = page.file(dir);
            if page.time.is_some() {
                tab.send("Animation.enable", json!({}))?;
            }
            tab.navigate(&file)?;
            let name = &page.name;
            tab.evaluate(r#"for (const box of document.querySelectorAll("[data-dui-control-indeterminate]")) box.indeterminate = true"#)?;
            if let Some(ms) = page.time {
                tab.stop_at(ms)?;
            }
            fs::write(dir.join(format!("chrome/{name}.png")), tab.screenshot()?)?;
            Ok(())
        })
    }
}
