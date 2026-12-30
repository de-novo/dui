//! Map the fixture projects and expand each selected state with the shipped CLI.
use super::{Frame, Page, Result, Run};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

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
        let project = dir.join("project");
        let inputs = dir.join("inputs.json");
        fs::write(&inputs,json!({"defaultState":"chrome","states":{"chrome":{"environment":{"language":"en-US","fontMinimums":{"hardPx":0,"logicalPx":6}}}}}).to_string())?;
        let map = answer(self.cli(dir, &project, "map").args(["--html-dir", "pages"]))?;
        let archive = Path::new(map["output"].as_str().ok_or("missing archive")?);
        let source = archive.join("source-model.json");
        for entry in fs::read_dir(archive)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with("asset-") {
                fs::copy(entry.path(), dir.join("models").join(entry.file_name()))?;
            }
        }
        for page in pages {
            let name = &page.name;
            let model = dir.join(format!("models/{name}.json"));
            let mut cmd = self.expand_command(dir, &project, &source);
            cmd.args(["--screen", &format!("route:/pages/{name}.html"), "--inputs"])
                .arg(&inputs)
                .arg("--out")
                .arg(&model);
            if let Some(time) = page.time {
                cmd.arg("--at-time").arg(time.to_string());
            }
            if let Err(error) = answer(&mut cmd) {
                eprintln!("{name}: {error}");
            }
            frames.push(Frame {
                name: name.clone(),
                model,
            });
        }
        Ok(frames)
    }
}
