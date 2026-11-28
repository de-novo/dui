struct TextSplice<'a> {
    file: &'a str,
    start: u64,
    end: u64,
    line: u64,
    byte_delta: i64,
    column_delta: i64,
    old: String,
    new: String,
    replacements: usize,
}

impl TextSplice<'_> {
    fn update(&mut self, v: &mut Value, enclosed: bool) {
        match v {
            Value::Object(map) => {
                let mut here = enclosed;
                if let Some(location) = map.get("location") {
                    here = location["file"] == self.file
                        && location["start"].as_u64().is_some_and(|s| s <= self.start)
                        && location["end"].as_u64().is_some_and(|s| s >= self.end);
                }
                if here
                    && map.get("kind") == Some(&json!("literal"))
                    && map.get("value").and_then(Value::as_str) == Some(self.old.as_str())
                {
                    map.insert("value".into(), Value::String(self.new.clone()));
                    self.replacements += 1;
                }
                if map.get("file").and_then(Value::as_str) == Some(self.file)
                    && map.contains_key("column")
                    && map.contains_key("start")
                    && map.contains_key("end")
                {
                    let later = map["start"].as_u64().is_some_and(|s| s >= self.end);
                    for key in ["start", "end"] {
                        if let Some(n) = map[key].as_u64()
                            && n >= self.end
                        {
                            map.insert(key.into(), json!((n as i64) + self.byte_delta));
                        }
                    }
                    if later
                        && map["line"].as_u64() == Some(self.line)
                        && let Some(n) = map["column"].as_i64()
                    {
                        map.insert("column".into(), json!(n + self.column_delta));
                    }
                } else {
                    for child in map.values_mut() {
                        self.update(child, here)
                    }
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    self.update(child, enclosed)
                }
            }
            _ => {}
        }
    }
}

impl RouteExperiment {
    fn literal(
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
        use sha2::{Digest, Sha256};
        let [file] = changed else {
            return Err("multiple paths".into());
        };
        let old = self.originals.get(file).ok_or("unindexed file")?;
        let new_text = fs::read_to_string(project.join(file)).map_err(|e| e.to_string())?;
        let (start, end, a, b) = dui_lang_typescript::route_literal_span(old, &new_text)
            .ok_or("outside JSX literal scope")?;
        let screens = self
            .by_file
            .get(file)
            .ok_or("no screen owns source")?
            .clone();
        let mut change = TextSplice {
            file,
            start: start as u64,
            end: end as u64,
            line: 1 + old[..start].bytes().filter(|b| *b == b'\n').count() as u64,
            byte_delta: b.len() as i64 - a.len() as i64,
            column_delta: b.chars().count() as i64 - a.chars().count() as i64,
            old: a,
            new: b,
            replacements: 0,
        };
        let mut new = whole.clone();
        let mut dirty = Vec::new();
        for c in &mut new.components {
            if &c.location.file != file {
                continue;
            }
            let mut payload = serde_json::to_value(&*c).map_err(|e| e.to_string())?;
            change.update(&mut payload, false);
            let replacement = serde_json::from_value(payload).map_err(|e| e.to_string())?;
            if *c != replacement {
                dirty.push(c.id.clone());
                *c = replacement
            }
        }
        if change.replacements != 1 {
            return Err(format!(
                "literal ownership ambiguous: {}",
                change.replacements
            ));
        }
        macro_rules! relocate {
            ($entity:expr) => {
                let mut value = serde_json::to_value(&*$entity).map_err(|e| e.to_string())?;
                change.update(&mut value, false);
                *$entity = serde_json::from_value(value).map_err(|e| e.to_string())?;
            };
        }
        for e in &mut new.screens {
            if &e.location.file == file {
                relocate!(e);
            }
        }
        for e in &mut new.edges {
            if &e.location.file == file {
                relocate!(e);
            }
        }
        for e in &mut new.item_schemas {
            if &e.location.file == file {
                relocate!(e);
            }
        }
        for e in &mut new.tokens {
            if e.location.as_ref().is_some_and(|l| &l.file == file) {
                relocate!(e);
            }
        }
        for e in &mut new.diagnostics {
            if e.location.as_ref().is_some_and(|l| &l.file == file) {
                relocate!(e);
            }
        }
        let fact = new
            .files
            .iter_mut()
            .find(|f| &f.path == file)
            .ok_or("missing file digest")?;
        fact.sha256 = format!("{:x}", Sha256::digest(new_text.as_bytes()));
        dui_core::source_model::validate(&new).map_err(|e| format!("{e:?}"))?;
        self.originals.insert(file.clone(), new_text);
        Ok((
            new,
            dui_lang_typescript::LoadStats {
                parsed: vec![file.clone()],
                reused: whole
                    .files
                    .iter()
                    .filter(|f| &f.path != file)
                    .map(|f| f.path.clone())
                    .collect(),
            },
            screens,
            dirty,
        ))
    }
}
