// Scratch-checkout module included in the measured viewer, enabled by DUI_STATIC_SHARDS.
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub(super) struct Shards {
    text: BTreeMap<String, String>,
    ownership: BTreeMap<String, Vec<(String, String)>>,
    worker: Option<(Child, ChildStdin, BufReader<ChildStdout>)>,
}
impl Drop for Shards {
    fn drop(&mut self) {
        if let Some((child, _, _)) = &mut self.worker {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
impl Shards {
    pub(super) fn new(project: &Path, model: &SourceModel) -> Self {
        let mut ownership: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for screen in &model.screens {
            if let Some(comp) = model.components.iter().find(|c| c.id == screen.component) {
                ownership
                    .entry(comp.location.file.clone())
                    .or_default()
                    .push((comp.id.clone(), screen.id.clone()));
            }
        }
        let text = ownership
            .keys()
            .filter_map(|k| {
                fs::read_to_string(project.join(k))
                    .ok()
                    .map(|s| (k.clone(), s))
            })
            .collect();
        Self {
            text,
            ownership,
            worker: None,
        }
    }
    pub(super) fn run(
        &mut self,
        project: &Path,
        entries: &[PathBuf],
        changed: &[String],
        prev: &SourceModel,
        state: Option<&Value>,
    ) -> Option<(SourceModel, dui_lang_typescript::LoadStats)> {
        let [file] = changed else {
            return None;
        };
        let owned = self.ownership.get(file)?;
        let source = fs::read_to_string(project.join(file)).ok()?;
        let before = self.text.get(file)?;
        // Only literal character-data changes with identical markup. Anything else
        // takes the full path and rebuilds ownership from its fresh model.
        let tags = |s: &str| {
            s.split('>')
                .filter_map(|part| part.split_once('<').map(|(_, tag)| tag.to_owned()))
                .collect::<Vec<_>>()
        };
        if tags(before) != tags(&source) {
            return None;
        }
        let model = if state.is_none()
            && let Some(entry) = html_entry(entries)
        {
            dui_lang_html::route_shard(project, entry, file, prev).ok()?
        } else if let Some(state) = state {
            let [(component, screen)] = owned.as_slice() else {
                return None;
            };
            if !file.starts_with("src/pages/") || file.contains('[') {
                return None;
            }
            let prior = prev.components.iter().find(|c| &c.id == component)?;
            let Node::Fragment(root) = &prior.root else {
                return None;
            };
            let html = &root.location.file;
            if self.worker.is_none() {
                let mut child = Command::new("node")
                    .arg(std::env::var_os("DUI_STATIC_WORKER")?)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .spawn()
                    .ok()?;
                let input = child.stdin.take()?;
                let output = BufReader::new(child.stdout.take()?);
                self.worker = Some((child, input, output));
            }
            let (_, input, output) = self.worker.as_mut()?;
            let request = json!({"project":project,"file":file,"htmlFile":html,"component":component,"route":screen.strip_prefix("route:")?,"baseline":state["files"].get(file)?});
            writeln!(input, "{}", request).ok()?;
            input.flush().ok()?;
            let mut line = String::new();
            output.read_line(&mut line).ok()?;
            let data: Value = serde_json::from_str(&line).ok()?;
            let mut model = prev.clone();
            let target = model.components.iter_mut().find(|c| &c.id == component)?;
            let Node::Fragment(fragment) = &mut target.root else {
                return None;
            };
            fragment.children = serde_json::from_value(data.get("children")?.clone()).ok()?;
            model.files.iter_mut().find(|f| &f.path == file)?.sha256 =
                data.get("hash")?.as_str()?.to_owned();
            let links = data.get("links")?.as_array()?;
            for edge in model.edges.iter_mut().filter(|e| &e.location.file == html) {
                let link = links
                    .iter()
                    .find(|l| l["node"].as_str() == Some(&edge.from))?;
                edge.location = serde_json::from_value(link["loc"].clone()).ok()?;
            }
            model
        } else {
            return None;
        };
        self.text.insert(file.clone(), source);
        let stats = dui_lang_typescript::LoadStats {
            parsed: vec![file.clone()],
            reused: prev
                .files
                .iter()
                .filter(|f| &f.path != file)
                .map(|f| f.path.clone())
                .collect(),
        };
        eprintln!(
            "{}",
            json!({"kind":"route-shards","file":file,"routes":owned.iter().map(|(_,s)|s).collect::<Vec<_>>(),"totalRoutes":model.screens.len()})
        );
        Some((model, stats))
    }
}
