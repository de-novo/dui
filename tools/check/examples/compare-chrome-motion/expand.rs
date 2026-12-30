//! Map the fixture projects and expand each selected state with the shipped CLI.
use super::{Frame, Page, Result, Run};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn class_box(node: &mut Value) -> Option<&mut Value> {
    if node["props"]["class"]["value"] == "a" {
        return Some(node);
    }
    node.get_mut("children")?
        .as_array_mut()?
        .iter_mut()
        .find_map(class_box)
}

fn states(component: &mut Value, after: &str) -> Result<Value> {
    let slot = format!(
        "{}/class",
        component["id"].as_str().ok_or("missing component id")?
    );
    let node = class_box(&mut component["root"]).ok_or("no .a box")?;
    node["props"]["class"] = json!({"kind":"slot","slot":slot});
    let location = node["location"].clone();
    component["slots"] = json!([{"id":slot,"name":"class","kind":"prop","type":{"kind":"string"},"origin":"syntax","location":location}]);
    Ok(
        json!({"defaultState":"before","states":{"before":{"slots":{(slot.clone()):"a"}},"after":{"slots":{(slot):after}}}}),
    )
}

fn answer(cmd: &mut Command) -> Result<Value> {
    let output = cmd.output()?;
    if !output.status.success() {
        return Err(format!(
            "{}{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        )
        .trim()
        .to_owned()
        .into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

impl Run {
    fn cli(&self, dir: &Path, project: &Path, command: &str) -> Command {
        let mut cmd = Command::new(&self.dui);
        cmd.current_dir(project)
            .env("HOME", dir.join("home"))
            .arg(command);
        cmd
    }

    fn expand_command(&self, dir: &Path, project: &Path, source: &Path) -> Command {
        let mut cmd = self.cli(dir, project, "expand");
        cmd.arg(source).args([
            "--width",
            &self.width.to_string(),
            "--height",
            &self.height.to_string(),
            "--omit-expansion-report",
        ]);
        cmd
    }

    pub(super) fn expand(&self, dir: &Path, pages: &[Page]) -> Result<Vec<Frame>> {
        let mut frames = vec![];
        for page in pages {
            let start = frames.len();
            let models = dir.join("models").join(&page.name);
            fs::create_dir_all(&models)?;
            for time in &page.times {
                frames.push(Frame {
                    name: format!("{}@{time}", page.name),
                    model: models.join(format!("{time}.json")),
                    page: page.name.clone(),
                    time: *time,
                    notes: vec![],
                });
            }
            if let Err(error) = self.motion_page(dir, page, &mut frames[start..]) {
                for frame in &mut frames[start..] {
                    frame.notes.push(error.to_string())
                }
            }
        }
        Ok(frames)
    }

    fn motion_page(&self, dir: &Path, page: &Page, frames: &mut [Frame]) -> Result {
        let project = dir.join("pages").join(&page.name);
        let map = answer(self.cli(dir, &project, "map").args(["--html-dir", "page"]))?;
        let source = Path::new(map["output"].as_str().ok_or("missing archive")?)
            .join(map["sourceModel"].as_str().ok_or("missing source model")?);
        let mut model: Value = serde_json::from_slice(&fs::read(&source)?)?;
        let component = &mut model["components"][0];
        let mut cmd = self.expand_command(dir, &project, &source);
        cmd.arg("--component")
            .arg(component["id"].as_str().ok_or("missing component")?);
        if let Some(after) = &page.becomes {
            let inputs = project.join("inputs.json");
            fs::write(&inputs, states(component, after)?.to_string())?;
            fs::write(&source, model.to_string())?;
            cmd.arg("--inputs")
                .arg(inputs)
                .args(["--state", "after", "--from-state", "before"]);
        } else if !page.script.is_empty() {
            // Expand the built page independently of when Chrome writes its own input.
            cmd.args([
                "--execute",
                "--execute-root",
                "page",
                "--execute-html",
                "page/index.html",
            ]);
        }
        let first = frames.first().ok_or("missing times")?;
        let expand = |times: &[u64], extra: &[String]| -> Result<Value> {
            let mut call = Command::new(cmd.get_program());
            call.current_dir(&project)
                .env("HOME", dir.join("home"))
                .args(cmd.get_args());
            let target = if times.len() == 1 {
                first.model.as_path()
            } else {
                first.model.parent().ok_or("missing model folder")?
            };
            answer(
                call.arg("--out")
                    .arg(target)
                    .arg("--at-time")
                    .arg(
                        times
                            .iter()
                            .map(u64::to_string)
                            .collect::<Vec<_>>()
                            .join(","),
                    )
                    .args(extra),
            )
        };
        let mut extra = vec![];
        if let Some(progress) = page.progress {
            let reply = expand(&page.times[..1], &[])?;
            for note in reply["frame"]["open"].as_array().into_iter().flatten() {
                if note["reason"]
                    .as_str()
                    .is_some_and(|s| s.contains("scroll timeline"))
                {
                    extra.extend([
                        "--progress".into(),
                        format!(
                            "{}={progress}",
                            note["animation"].as_str().ok_or("missing animation")?
                        ),
                    ]);
                }
            }
        }
        let reply = expand(&page.times, &extra)?;
        for one in reply["frames"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(&reply))
        {
            let frame = &one["frame"];
            let target = frames
                .iter_mut()
                .find(|f| Some(f.time as f64) == frame["timeMs"].as_f64())
                .ok_or("unexpected frame time")?;
            for kind in ["open", "waiting"] {
                for note in frame[kind].as_array().into_iter().flatten() {
                    let property = note["property"]
                        .as_str()
                        .or_else(|| note["animation"].as_str())
                        .unwrap_or_default();
                    let reason = note["reason"].as_str().unwrap_or("waiting");
                    target.notes.push(format!("{property}: {reason}"));
                }
            }
        }
        Ok(())
    }
}
