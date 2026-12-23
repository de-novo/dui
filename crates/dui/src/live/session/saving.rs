//! Archives the edited state of a live session as a run of its own.
use super::{Backend, Reply, STANDARD, Session, Value, WebBackend, field, fs, invalid, io, json};
use crate::analysis;
use base64::Engine;
use sha2::{Digest, Sha256};

/// What one backend shows at the edited revision.
struct Capture {
    image: Vec<u8>,
    observation: Value,
    width: Value,
    height: Option<Value>,
    /// Why the capture does not prove the edit.
    reason: Option<String>,
    assertion: Value,
    runtime: Option<&'static str>,
    facts: Option<Value>,
}

/// The reason the edit itself gave for not being verified.
fn unverified_edit(edit: &Value) -> Option<String> {
    (edit["status"] != "verified")
        .then(|| edit["reason"].as_str().unwrap_or("unverified-edit").into())
}

impl WebBackend {
    fn screenshot(&self) -> Result<Vec<u8>, (u8, Value)> {
        let image = self
            .bench
            .browser
            .borrow_mut()
            .call(
                Some(&self.page),
                "Page.captureScreenshot",
                json!({"format":"png"}),
            )
            .map_err(io)?;
        STANDARD.decode(field(&image, "data")?).map_err(io)
    }
}

impl Session {
    pub(super) fn save(&mut self) -> Reply {
        let edit = self
            .edits
            .last()
            .cloned()
            .ok_or_else(|| invalid("no-edited-revision"))?;
        if edit["revision"] != self.revision {
            return Err(invalid("no-state-assertion-for-revision"));
        }
        let capture = match &self.backend {
            Backend::Gpui { .. } => self.capture_gpui(&edit)?,
            Backend::Web(_) => self.capture_web(&edit)?,
        };
        self.archive(&capture)
    }

    fn capture_gpui(&mut self, edit: &Value) -> Result<Capture, (u8, Value)> {
        let Backend::Gpui { process } = &mut self.backend else {
            return Err(io("not-a-gpui-session"));
        };
        let target = self
            .profile
            .path()
            .join(format!("save-{}.png", self.revision));
        let frame = process.call(&json!({
            "op": "frame",
            "imagePath": target.display().to_string(),
        }))?;
        Ok(Capture {
            image: fs::read(&target).map_err(io)?,
            observation: json!({
                "model": frame["model"],
                "controls": frame["controls"],
                "elements": frame["elements"],
                "pixelWidth": frame["pixelWidth"],
                "pixelHeight": frame["pixelHeight"],
            }),
            width: self.cell["width"].clone(),
            height: None,
            reason: unverified_edit(edit),
            assertion: json!({
                "expectedValue": edit["expectedValue"],
                "observedValue": edit["observedValue"],
                "slot": edit["slot"],
                "instance": edit["instance"],
                "evidence": edit["evidence"],
            }),
            runtime: Some("gpui-kit"),
            facts: None,
        })
    }

    fn capture_web(&mut self, edit: &Value) -> Result<Capture, (u8, Value)> {
        let selector = edit["evidence"].get("selector").filter(|v| v.is_string());
        let visible_text = selector.map_or_else(String::new, |selector| {
            format!("visibleText:globalThis.__duiRuntime.visibleText({selector}),")
        });
        let sample = format!(
            "globalThis.__duiLivePage==={} ? ({{instances:globalThis.__duiProbe.instances,{visible_text}path:location.pathname+location.search+location.hash,width:innerWidth,height:innerHeight}}) : null",
            json!(self.id)
        );
        let before = self.eval_web(&sample)?;
        let Backend::Web(web) = &self.backend else {
            return Err(io("not-a-web-session"));
        };
        let image = web.screenshot()?;
        let viewport_width = web.viewport_width;
        let facts = json!({"facts":web.facts,"compiler":self.environment["compiler"],"versions":self.environment["versions"]});
        let observation = self.eval_web(&sample)?;
        if !observation.is_object() {
            return Err(io("live-page-expired"));
        }
        let slot = field(edit, "slot")?;
        let instance = field(edit, "instance")?;
        let value = observation["instances"][slot][instance].get("value");
        let expected_text = &edit["evidence"]["expectedText"];
        let reason = if before != observation {
            Some("changed-during-capture".into())
        } else if observation["path"] != self.path || observation["width"] != viewport_width {
            Some("cell-mismatch".into())
        } else if let Some(reason) = unverified_edit(edit) {
            Some(reason)
        } else if value != edit.get("expectedValue") {
            Some("value-mismatch".into())
        } else if selector.is_some() && observation["visibleText"] != *expected_text {
            Some("semantic-mismatch".into())
        } else {
            None
        };
        let assertion = match selector {
            Some(selector) => json!({
                "selector": selector,
                "expectedText": expected_text,
                "visibleText": observation["visibleText"],
                "expectedValue": edit["expectedValue"],
                "observedValue": value,
                "slot": slot,
                "instance": instance,
            }),
            None => json!({
                "expectedValue": edit["expectedValue"],
                "observedValue": value,
                "slot": slot,
                "instance": instance,
                "evidence": edit["evidence"],
            }),
        };
        Ok(Capture {
            image,
            width: observation["width"].clone(),
            height: Some(observation["height"].clone()),
            observation,
            reason,
            assertion,
            runtime: None,
            facts: Some(facts),
        })
    }

    fn archive(&self, capture: &Capture) -> Reply {
        let digest = format!("{:x}", Sha256::digest(&capture.image));
        let filename = format!("{digest}.png");
        let state = format!(
            "live-{:x}",
            Sha256::digest(
                json!([
                    self.source_run,
                    self.cell,
                    self.revision,
                    capture.observation
                ])
                .to_string()
            )
        );
        let mut cell = json!({
            "path": self.path,
            "scenario": "live",
            "state": state,
            "width": capture.width,
        });
        if let Some(height) = &capture.height {
            cell["height"] = height.clone();
        }
        cell["planIndex"] = 0.into();
        cell["status"] = if capture.reason.is_some() {
            "unverified"
        } else {
            "verified"
        }
        .into();
        cell["reason"] = json!(capture.reason);
        cell["image"] = json!(filename);
        cell["imageSha256"] = json!(digest);
        cell["observation"] = capture.observation.clone();
        cell["assertion"] = capture.assertion.clone();
        let mut report = json!({});
        if let Some(runtime) = capture.runtime {
            report["runtime"] = runtime.into();
        }
        report["path"] = self.path.clone();
        report["live"] = json!({
            "sourceRun": self.source_run,
            "sourceCell": self.cell,
            "revision": self.revision,
            "edits": self.edits,
            "environment": self.environment,
        });
        report["coverage"] = crate::coverage::base(std::slice::from_ref(&cell));
        report["cells"] = json!([cell]);
        let published = crate::archive::publish(self.provenance["live"].clone(), |dir| {
            fs::create_dir(dir).map_err(io)?;
            fs::write(dir.join(&filename), &capture.image).map_err(io)?;
            if let Some(facts) = &capture.facts {
                analysis::store(&dir.join("facts.json"), facts)?;
            }
            analysis::store(&dir.join("report.json"), &report)?;
            let graph = crate::graph_view::with_cells(json!({"nodes":[],"edges":[]}), &report)?;
            analysis::store(&dir.join("graph.json"), &graph)?;
            Ok(report)
        })?;
        Ok(json!({
            "project": published["snapshot"]["projectId"],
            "run": published["snapshot"]["id"],
            "output": published["output"],
            "cell": { "state": state, "width": capture.width },
            "revision": self.revision,
            "status": cell["status"],
            "reason": capture.reason,
            "image": cell["image"],
            "imageSha256": digest,
        }))
    }
}
