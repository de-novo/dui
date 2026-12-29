//! Select and order project files separately from the live program handles.
use super::{binding::*, resolutions, source::Source};
use dui_ports::{CompilerDiagnostic, CompilerFileFacts};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

fn extension(path: &str, jsx: bool) -> bool {
    let Some((_, suffix)) = path.rsplit_once('.') else {
        return false;
    };
    let suffix = suffix.to_ascii_lowercase();
    let ext = suffix.strip_prefix(['c', 'm']).unwrap_or(&suffix);
    if jsx {
        matches!(ext, "jsx" | "tsx")
    } else {
        matches!(ext, "ts" | "tsx")
    }
}
impl Api<'_> {
    pub fn program(&self) -> Result<Vec<CompilerFileFacts>, String> {
        let mut files = BTreeMap::new();
        let mut encountered = Vec::new();
        for entry in list(&self.get("names", 0)) {
            let path = name(entry);
            if !extension(path, false) || resolutions::external(path) {
                continue;
            }
            let Ok(file) = self.try_call("file", 0, json!({"path":path,"arg":false})) else {
                continue;
            };
            let path = file["fileName"].as_str().unwrap_or(path);
            if file.is_null()
                || file["isDeclarationFile"] == true
                || !extension(path, false)
                || resolutions::external(path)
            {
                continue;
            }
            let metadata = self
                .try_call("metadata", 0, json!({"path":path}))
                .unwrap_or_default();
            if metadata["isDefaultLibrary"] == true
                || metadata["isFromExternalLibrary"] == true
                || !self
                    .try_call("external", id(&file["ref"]), Value::Null)
                    .is_ok_and(|v| v != true)
            {
                continue;
            }
            let Ok(relative) = Path::new(path).strip_prefix(&self.root) else {
                continue;
            };
            let rel = relative.to_string_lossy().replace('\\', "/");
            if rel.is_empty() || rel.starts_with("..") || files.contains_key(&rel) {
                continue;
            }
            let facts = self.file_facts(path, &rel, &file, None)?;
            encountered.push(rel.clone());
            files.insert(rel, facts);
        }
        let order = self.call("collate", 0, json!({"args":encountered}));
        Ok(list(&order)
            .iter()
            .filter_map(|path| files.remove(name(path)))
            .collect())
    }
    pub fn inspect(
        &self,
        path: &str,
        file: &str,
        errors: Option<&[(u32, u32)]>,
    ) -> Result<CompilerFileFacts, String> {
        let mut handle = self.call("file", 0, json!({"path":path,"arg":"configured"}));
        if handle.is_null() {
            handle = self.call("file", 0, json!({"path":path,"arg":"default"}));
        }
        if handle.is_null() {
            return Ok(CompilerFileFacts::default());
        }
        self.file_facts(path, file, &handle, errors)
    }
    fn file_facts(
        &self,
        path: &str,
        file: &str,
        handle: &Value,
        errors: Option<&[(u32, u32)]>,
    ) -> Result<CompilerFileFacts, String> {
        let mut facts = CompilerFileFacts {
            in_program: true,
            ..Default::default()
        };
        let s = Source::read(self, file)?;
        if let Some(errors) = errors {
            let diagnostics = self.call("diagnostics", 0, json!({"path":path}));
            facts.syntax_ok = list(&diagnostics).is_empty();
            for d in list(&diagnostics) {
                let start = s.clamp(d["pos"].as_i64().unwrap_or_default());
                let end = s.clamp(d["end"].as_i64().unwrap_or_default());
                let p = self.call("position", 0, json!({"arg":start}));
                facts.syntax_errors.push(CompilerDiagnostic {
                    line: id(&p["line"]) as u32 + 1,
                    column: id(&p["character"]) as u32 + 1,
                    start: s.positions.bytes[start] as u32,
                    end: s.positions.bytes[end] as u32,
                    message: d["text"]
                        .as_str()
                        .unwrap_or("TypeScript syntax error")
                        .into(),
                });
            }
            if facts.syntax_ok {
                facts.type_only_regions =
                    s.type_regions(handle["isDeclarationFile"] == true, errors);
            }
            facts.resolutions = self.imports(handle, &s);
            facts.default_export = self.default_export(id(&handle["ref"]));
            s.browser(self, &mut facts);
            if extension(name(&handle["fileName"]), true) {
                facts.jsx_symbols = s.jsx(self, &handle["paths"]);
            }
        } else {
            facts.file = Some(file.into());
            s.browser(self, &mut facts);
            facts.resolutions = self.imports(handle, &s);
        }
        Ok(facts)
    }
}
