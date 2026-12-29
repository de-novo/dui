use super::*;

pub(super) struct Job<'a> {
    pub(super) runner: &'a Runner<'a>,
    pub(super) case: &'a Case,
    pub(super) size: [u32; 2],
    pub(super) app: &'a Path,
    pub(super) source: &'a Path,
    pub(super) root: &'a Path,
}

fn target(controls: &[Value], label: &str) -> Result<String> {
    let suffix = format!("-trigger-{label}");
    let matches = controls
        .iter()
        .filter(|c| c["kind"] == "button")
        .filter_map(|c| c["targetId"].as_str())
        .filter(|id| id.ends_with(&suffix))
        .collect::<Vec<_>>();
    let [found] = matches.as_slice() else {
        return Err(format!("expected one observed tab for {label}").into());
    };
    Ok(found.to_string())
}

fn inputs(case: &Case, controls: &[Value]) -> Result<Value> {
    let mut value = if case.tabs() {
        json!({"states":{"default":{"execution":{"replay":{"id":"dashboard-tabs"}}}}})
    } else {
        read("fixtures/state-replay/inputs.json")?
    };
    let state = &mut value["states"]["default"];
    if case.session == "guest" {
        state
            .as_object_mut()
            .ok_or("missing default state")?
            .remove("provenance");
        state["execution"]
            .as_object_mut()
            .ok_or("missing execution")?
            .remove("sessionStorage");
    }
    let replay = &mut state["execution"]["replay"];
    let mut steps = Vec::new();
    for action in &case.actions {
        let (kind, label) = action.split_once(' ').ok_or("missing action target")?;
        let id = if case.tabs() {
            target(controls, label)?
        } else {
            label.to_owned()
        };
        if kind == "input" {
            let edit = &replay["steps"][1];
            if edit["kind"] != kind || edit["targetId"] != id || edit["sampleId"] != "term" {
                return Err("compiled search input changed".into());
            }
            steps.push(edit.clone());
        } else {
            steps.push(json!({"kind":kind,"targetId":id}));
        }
    }
    replay["steps"] = json!(steps);
    Ok(value)
}

impl Job<'_> {
    fn expand(&self, source: &Path, input: bool) -> Command {
        let [w, h] = self.size;
        let mut cmd = self.runner.cli("expand");
        cmd.arg(source).args([
            "--component",
            COMPONENT,
            "--width",
            &w.to_string(),
            "--height",
            &h.to_string(),
            "--execute",
        ]);
        if self.case.tabs() {
            cmd.arg("--execute-root")
                .arg(self.app)
                .arg("--execute-html")
                .arg(self.app.join("index.html"));
        }
        if input {
            cmd.arg("--inputs").arg(self.root.join("plan.json"));
        }
        cmd
    }

    fn explore(&self, name: &str, input: bool) -> Result<Value> {
        let graph = self.root.join(format!("{name}.json"));
        let raw = output(
            self.expand(self.source, input)
                .args(["--explore", "--explore-runs", "1", "--out"])
                .arg(&graph),
        )?;
        fs::write(self.root.join(format!("{name}-run.json")), raw)?;
        read(graph)
    }

    fn replay(&self, file: &Path, revision: &str, at: usize) -> Command {
        let mut cmd = self.expand(self.source, true);
        cmd.arg("--replay").arg(file).args([
            "--replay-id",
            "r0",
            "--replay-revision",
            revision,
            "--replay-visit",
            &at.to_string(),
        ]);
        cmd
    }

    fn reject(&self, mut cmd: Command, name: &str) -> Result {
        let model = self.root.join("model.json");
        let previous = digest(&model)?;
        let result = cmd.arg("--out").arg(&model).output()?;
        let answer: Value = serde_json::from_slice(&result.stdout)?;
        if result.status.success()
            || answer["visitResult"]["status"] != "failed"
            || previous != digest(&model)?
        {
            return Err(format!("{name} selection did not preserve the previous model").into());
        }
        write(self.root.join(format!("{name}.json")), &answer)
    }

    fn layout(&self, model: &Path, name: &str) -> Result {
        let [w, h] = self.size;
        output(
            self.runner
                .cli("layout-boxes")
                .arg(model)
                .args([
                    "--component",
                    COMPONENT,
                    "--width",
                    &w.to_string(),
                    "--height",
                    &h.to_string(),
                    "--tree-out",
                ])
                .arg(self.root.join(format!("{name}-tree.json")))
                .arg("--out")
                .arg(self.root.join(format!("{name}-boxes.json"))),
        )?;
        Ok(())
    }

    pub(super) fn record(&self, map_ms: u128) -> Result<PathBuf> {
        let empty = vec![];
        let observed = if self.case.tabs() {
            let graph = self.explore("discovery", false)?;
            list(
                &graph["replays"][0]["trace"]["pages"][0]["controls"],
                "initial controls",
            )?
            .to_owned()
        } else {
            empty
        };
        let plan = inputs(self.case, &observed)?;
        write(self.root.join("plan.json"), &plan)?;
        let start = Instant::now();
        let mut graph = self.explore("graph", true)?;
        let search_ms = start.elapsed().as_millis();
        let path = self.root.join("graph.json");
        let revision = graph["revision"]
            .as_str()
            .ok_or("missing revision")?
            .to_owned();
        let model = self.root.join("model.json");
        let started = Instant::now();
        let restored = output(
            self.expand(self.source, true)
                .arg("--replay")
                .arg(&path)
                .args(["--replay-id", "r0", "--out"])
                .arg(&model),
        )?;
        let restore_ms = started.elapsed().as_millis();
        fs::write(self.root.join("restored.json"), restored)?;
        self.layout(&model, "replay")?;

        let start = Instant::now();
        let clean = self.root.join("clean.json");
        let cold = Runner {
            binary: self.runner.binary,
            home: self.root.join("cold"),
            cache: self.runner.cache.clone(),
        };
        fs::create_dir(&cold.home)?;
        let fresh = cold.map(self.app)?;
        let summary = output(
            self.expand(&fresh, true)
                .env("HOME", &cold.home)
                .arg("--out")
                .arg(&clean),
        )?;
        let cold_ms = start.elapsed().as_millis();
        fs::write(self.root.join("clean-run.json"), summary)?;
        self.layout(&clean, "clean")?;

        // The terminal model already includes the whole path. Restore every
        // earlier visit separately, even when consecutive screens look alike.
        for index in 0..self.case.transitions() {
            let summary = output(
                self.replay(&path, &revision, index)
                    .arg("--out")
                    .arg(self.root.join(format!("visit-{index}.json"))),
            )?;
            fs::write(self.root.join(format!("selection-{index}.json")), summary)?;
        }
        let visit = self.case.selected_visit();
        let wrong = if revision.starts_with('f') { "0" } else { "f" }.repeat(64);
        self.reject(self.replay(&path, &wrong, visit), "stale")?;
        graph["transitions"][0]["action"] = json!("click absent");
        let edited = self.root.join("invalid-edge.json");
        write(&edited, &graph)?;
        self.reject(self.replay(&edited, &revision, visit), "edited")?;

        write(
            self.root.join("run.json"),
            &json!({
                "mapMs":map_ms, "searchMs":search_ms, "restoreMs":restore_ms,
                "coldMs":cold_ms, "retainedGraphBytes":fs::metadata(&path)?.len(),
                "sourceSha256":digest(self.source)?, "revision":revision, "graphSha256":digest(&path)?,
                "planSha256":digest(self.root.join("plan.json"))?, "modelSha256":digest(&model)?,
            }),
        )?;
        eprintln!("recorded {}", self.case.key(self.size));
        Ok(fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_unique_observed_tab_can_be_selected() {
        let tab = json!({"kind":"button","targetId":"r1-trigger-analytics"});
        assert!(target(&[], "analytics").is_err());
        assert_eq!(
            target(std::slice::from_ref(&tab), "analytics").expect("matched"),
            "r1-trigger-analytics"
        );
        assert!(target(&[tab.clone(), tab], "analytics").is_err());
    }
}
