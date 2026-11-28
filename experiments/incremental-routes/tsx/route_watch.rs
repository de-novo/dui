// Included inside the scratch viewer hot_reload module. Production sources are untouched.
#[derive(Default)]
struct RouteExperiment {
    originals: BTreeMap<String, String>,
    // Local roots have their own single-module extraction context. Use the delta between
    // two local models to preserve facts inferred only by the whole-project context.
    locals: BTreeMap<String, SourceModel>,
    local_cache: ParseCache,
    by_file: BTreeMap<String, Vec<String>>,
}

fn lexical_text_only(old: &str, new: &str) -> bool {
    let prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    if prefix == old.len()
        || prefix == new.len()
        || !old.is_char_boundary(prefix)
        || !new.is_char_boundary(prefix)
    {
        return false;
    }
    let tail = old.as_bytes()[prefix..]
        .iter()
        .rev()
        .zip(new.as_bytes()[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let end_old = old.len() - tail;
    let end_new = new.len() - tail;
    let (Some(a), Some(b)) = (old.get(prefix..end_old), new.get(prefix..end_new)) else {
        return false;
    };
    if a.chars()
        .chain(b.chars())
        .any(|c| !(c.is_alphanumeric() || " -.,:!?".contains(c)))
    {
        return false;
    }
    let before = &old[..prefix];
    let after = &old[end_old..];
    // Test workload: a JSX text run or the literal title attribute. Exclude names,
    // expressions, strings containing JS escapes, and edits to router/style props.
    let left = before
        .rfind(|ch| "<>{}\"\n".contains(ch))
        .map(|i| (&before[i..i + 1], &before[..i]));
    let right = after
        .find(|ch| "<>{}\"\n".contains(ch))
        .map(|i| &after[i..i + 1]);
    matches!((left, right), (Some((">", _)), Some("<")))
        || matches!((left,right),(Some(("\"",p)),Some("\"")) if p.ends_with("title="))
}

// Apply differences from the isolated before/after model only where the corresponding
// whole-project value has matching provenance. A contextual conflict requires full extraction.
fn route_delta(base: &Value, update: &Value, whole: &mut Value) -> bool {
    if base == update {
        return true;
    }
    if base == whole {
        *whole = update.clone();
        return true;
    }
    match (base, update, whole) {
        (Value::Object(a), Value::Object(b), Value::Object(w)) if a.keys().eq(b.keys()) => {
            a.iter().all(|(k, av)| {
                av == &b[k] || w.get_mut(k).is_some_and(|wv| route_delta(av, &b[k], wv))
            })
        }
        (Value::Array(a), Value::Array(b), Value::Array(w))
            if a.len() == b.len() && a.len() == w.len() =>
        {
            a.iter()
                .zip(b)
                .zip(w)
                .all(|((av, bv), wv)| route_delta(av, bv, wv))
        }
        _ => false,
    }
}

impl RouteExperiment {
    fn init(&mut self, project: &Path, model: &SourceModel) {
        self.originals.clear();
        self.by_file.clear();
        self.locals.clear();
        self.local_cache = ParseCache::default();
        for f in &model.files {
            if f.path.ends_with(".tsx")
                && let Ok(text) = fs::read_to_string(project.join(&f.path))
            {
                self.originals.insert(f.path.clone(), text);
            }
        }
        let mut dependencies: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        fn inspect(v: &Value, ids: &mut BTreeSet<String>) {
            match v {
                Value::Object(map) => {
                    if v["kind"] == "instance"
                        && let Some(id) = v["component"].as_str()
                    {
                        ids.insert(id.to_owned());
                    }
                    for item in map.values() {
                        inspect(item, ids)
                    }
                }
                Value::Array(items) => {
                    for item in items {
                        inspect(item, ids)
                    }
                }
                _ => {}
            }
        }
        for c in &model.components {
            let mut deps = BTreeSet::new();
            if let Ok(root) = serde_json::to_value(&c.root) {
                inspect(&root, &mut deps)
            }
            dependencies.insert(c.id.clone(), deps);
        }
        let owners: BTreeMap<_, _> = model
            .components
            .iter()
            .map(|c| (&c.id, &c.location.file))
            .collect();
        for s in &model.screens {
            let mut todo = vec![s.component.clone()];
            let mut seen = BTreeSet::new();
            let mut files = BTreeSet::new();
            while let Some(id) = todo.pop() {
                if !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(path) = owners.get(&id) {
                    files.insert((*path).clone());
                }
                if let Some(next) = dependencies.get(&id) {
                    todo.extend(next.iter().cloned())
                }
            }
            for f in files {
                self.by_file.entry(f).or_default().push(s.id.clone());
            }
        }
    }

    fn old_local(
        &self,
        project: &Path,
        file: &str,
        text: &str,
        whole: &SourceModel,
    ) -> Result<SourceModel, String> {
        // Bootstrap unseen dirty modules lazily. Copy model inputs plus root resolution
        // config into a disposable old-source view. No working source file is reverted.
        let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
        for rel in whole.files.iter().map(|f| f.path.as_str()).chain([
            "tsconfig.json",
            "tsconfig.app.json",
            "jsconfig.json",
            "package.json",
        ]) {
            let src = project.join(rel);
            let target = tmp.path().join(rel);
            if !src.is_file() {
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?
            }
            if rel == file {
                fs::write(&target, text).map_err(|e| e.to_string())?
            } else {
                fs::copy(src, target).map_err(|e| e.to_string())?;
            }
        }
        dui_lang_typescript::extract(tmp.path(), Path::new(file))
    }

    fn update(
        &mut self,
        project: &Path,
        changed: &[String],
        whole: &SourceModel,
    ) -> Result<
        (
            SourceModel,
            dui_lang_typescript::LoadStats,
            Vec<String>,
            Vec<String>,
        ),
        String,
    > {
        let [file] = changed else {
            return Err("multiple changed paths".into());
        };
        let old = self.originals.get(file).ok_or("new or non-TSX file")?;
        let text = fs::read_to_string(project.join(file)).map_err(|e| e.to_string())?;
        if !lexical_text_only(old, &text) {
            return Err("outside bounded JSX text edit".into());
        }
        let screens = self
            .by_file
            .get(file)
            .ok_or("no source-proven screen ownership")?
            .clone();
        let before = match self.locals.remove(file) {
            Some(m) => m,
            None => self.old_local(project, file, old, whole)?,
        };
        let (local, stats) =
            extract_incremental_watched(project, Path::new(file), &mut self.local_cache, false)?;
        let mut new = whole.clone();
        let updated_file = local
            .files
            .iter()
            .find(|f| &f.path == file)
            .ok_or("missing local source file")?;
        let w = new
            .files
            .iter_mut()
            .find(|f| &f.path == file)
            .ok_or("missing whole source file")?;
        if updated_file.imports != w.imports {
            return Err("import topology changed".into());
        }
        *w = updated_file.clone();
        let mut dirty = Vec::new();
        for c in new
            .components
            .iter_mut()
            .filter(|c| &c.location.file == file)
        {
            let a = before
                .component(&c.id)
                .ok_or("local before component absent")?;
            let b = local
                .component(&c.id)
                .ok_or("local after component absent")?;
            if a == b {
                continue;
            }
            let mut merge = serde_json::to_value(&*c).map_err(|e| e.to_string())?;
            if !route_delta(
                &serde_json::to_value(a).map_err(|e| e.to_string())?,
                &serde_json::to_value(b).map_err(|e| e.to_string())?,
                &mut merge,
            ) {
                return Err(format!("context conflict in {}", c.id));
            }
            *c = serde_json::from_value(merge).map_err(|e| e.to_string())?;
            dirty.push(c.id.clone());
        }
        if dirty.is_empty() {
            return Err("no component facts changed".into());
        }
        // Apply local source-location changes to other owner entities, preserving
        // whole-project route discovery. Fall back for cross-context disagreements.
        macro_rules! merge_entities {
            ($field:ident) => {
                for c in &mut new.$field {
                    if let Some(a) = before.$field.iter().find(|x| x.id == c.id)
                        && let Some(b) = local.$field.iter().find(|x| x.id == c.id)
                        && a != b
                    {
                        let mut v = serde_json::to_value(&*c).map_err(|e| e.to_string())?;
                        if !route_delta(
                            &serde_json::to_value(a).map_err(|e| e.to_string())?,
                            &serde_json::to_value(b).map_err(|e| e.to_string())?,
                            &mut v,
                        ) {
                            return Err(concat!("context conflict ", stringify!($field)).into());
                        }
                        *c = serde_json::from_value(v).map_err(|e| e.to_string())?;
                    }
                }
            };
        }
        merge_entities!(screens);
        merge_entities!(edges);
        merge_entities!(tokens);
        merge_entities!(item_schemas);
        dui_core::source_model::validate(&new)
            .map_err(|e| format!("invalid repaired model: {e:?}"))?;
        self.originals.insert(file.clone(), text);
        self.locals.insert(file.clone(), local);
        Ok((new, stats, screens, dirty))
    }
}
