//! Preserve the first compiler answer at the strongest available resolution.
use dui_ports::CompilerModuleResolution as Resolution;
use serde_json::Value;
use std::collections::BTreeMap;

fn classify(row: &Value) -> Option<Resolution> {
    Some(match row.get("status")?.as_str()? {
        "file" => {
            let path = row.get("path")?.as_str()?;
            let is_declaration = row["isDeclaration"].as_bool().unwrap_or_else(|| {
                let path = path.to_ascii_lowercase();
                [".d.ts", ".d.cts", ".d.mts"]
                    .iter()
                    .any(|extension| path.ends_with(extension))
            });
            let is_external_library = row["isExternalLibrary"]
                .as_bool()
                .unwrap_or_else(|| external(path));
            Resolution::File {
                path: path.into(),
                is_declaration,
                is_external_library,
            }
        }
        "ambient" => Resolution::Ambient,
        "unresolved" => Resolution::Unresolved {
            matches_paths: row["matchesPaths"] == true,
        },
        _ => return None,
    })
}

fn priority(value: &Resolution) -> u8 {
    match value {
        Resolution::File { .. } => 3,
        Resolution::Ambient => 2,
        Resolution::Unresolved { .. } => 1,
    }
}

pub(super) fn collect(value: &Value) -> BTreeMap<String, Resolution> {
    let mut results = BTreeMap::new();
    for row in value.as_array().into_iter().flatten() {
        let Some(specifier) = row["specifier"].as_str().filter(|name| !name.is_empty()) else {
            continue;
        };
        let Some(answer) = classify(row) else {
            continue;
        };
        if results
            .get(specifier)
            .is_none_or(|prev| priority(prev) < priority(&answer))
        {
            results.insert(specifier.to_owned(), answer);
        }
    }
    results
}

use super::{binding::*, flow::declaration, source::Source};
use dui_ports::CompilerDefaultExport;
use serde_json::json;

pub(super) fn external(path: &str) -> bool {
    path.contains("/node_modules/") || path.contains("\\node_modules\\")
}

pub(super) fn matches_paths(paths: &Value, spec: &str) -> bool {
    paths.as_object().is_some_and(|paths| {
        paths.keys().any(|pattern| {
            if let Some((prefix, suffix)) = pattern.split_once('*') {
                spec.strip_prefix(prefix)
                    .is_some_and(|rest| rest.ends_with(suffix))
            } else {
                pattern == spec
            }
        })
    })
}

impl Api<'_> {
    fn canonical(&self, source: &Value, path: &str) -> String {
        if let Some(file) = source["fileName"].as_str() {
            return file.to_owned();
        }
        let key = path.to_lowercase();
        list(&self.get("names", 0))
            .iter()
            .rev()
            .filter_map(Value::as_str)
            .find(|v| v.to_lowercase() == key)
            .unwrap_or(path)
            .to_owned()
    }
    pub fn imports(&self, file: &Value, s: &Source) -> BTreeMap<String, Resolution> {
        let imports = list(&file["imports"]);
        if imports.is_empty() {
            return BTreeMap::new();
        }
        let symbols = self.call("symbols", 0, json!({"args":imports}));
        let mut rows = Vec::new();
        for (index, import) in imports.iter().enumerate() {
            let spec = &s[id(import)].text;
            if spec.is_empty() {
                continue;
            }
            let d = declaration(&symbols[index]);
            let row = match name(&d["kind"]) {
                "SourceFile" => {
                    let path = name(&d["path"]);
                    let sf = self.call("sourceFile", 0, json!({"path":path}));
                    let external = if sf.is_null() {
                        Value::Null
                    } else {
                        json!(self.get("external", id(&sf["ref"])) == true)
                    };
                    json!({
                        "specifier":spec,
                        "status": "file",
                        "path": self.canonical(&sf,path),
                        "isDeclaration": sf["isDeclarationFile"],
                        "isExternalLibrary": external
                    })
                }
                "ModuleDeclaration" => json!({"specifier":spec,"status":"ambient"}),
                _ => {
                    json!({"specifier":spec,"status":"unresolved","matchesPaths":matches_paths(&file["paths"],spec)})
                }
            };
            rows.push(row);
        }
        collect(&Value::Array(rows))
    }
    pub fn default_export(&self, source: Id) -> Option<CompilerDefaultExport> {
        self.try_export(source).unwrap_or_else(|err| {
            Some(CompilerDefaultExport::Unresolved {
                reason: format!("compiler default-export resolution failed: {err}"),
            })
        })
    }
    fn try_export(&self, source: Id) -> Result<Option<CompilerDefaultExport>, String> {
        let sym = self.try_call("symbol", source, Value::Null)?;
        if sym.is_null() {
            return Ok(None);
        }
        let exports = self.try_call("exports", id(&sym["ref"]), Value::Null)?;
        let Some(export) = list(&exports).iter().find(|e| e["name"] == "default") else {
            return Ok(Some(CompilerDefaultExport::Missing));
        };
        let target = if self.flag(export, "SymbolFlags", "Alias") {
            self.try_call("alias", id(&export["ref"]), Value::Null)?
        } else {
            export.clone()
        };
        if self.try_call("unknown", id(&target["ref"]), Value::Null)? == true {
            return Ok(Some(CompilerDefaultExport::Unresolved {
                reason: "the default export alias could not be resolved by the compiler".into(),
            }));
        }
        let d = declaration(&target);
        let Some(path) = d["path"].as_str() else {
            return Ok(Some(CompilerDefaultExport::Unresolved {
                reason: "the default export has no value declaration".into(),
            }));
        };
        let node = id(&self.try_call("resolve", id(&d["ref"]), json!({"arg":true}))?);
        let mut label = name(&target["name"]).to_owned();
        if label == "default" && node != 0 {
            let resolved = self.try_call("nodes", 0, json!({"args":[node]}))?;
            if let Some(n) = resolved[0]["name"].as_u64().filter(|v| *v != 0) {
                let named = self.try_call("nodes", 0, json!({"args":[n]}))?;
                if let Some(text) = named[0]["text"].as_str() {
                    label = text.into();
                }
            }
        }
        let sf = self.try_call("sourceFile", 0, json!({"path":path}))?;
        Ok(Some(CompilerDefaultExport::Resolved {
            path: self.canonical(&sf, path).into(),
            name: label,
            kind: name(&d["kind"]).to_owned(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn first_file_wins_over_ambient_and_unresolved_and_metadata_wins_over_suffixes() {
        let rows = collect(&json!([
            {"specifier":"a","status":"unresolved","matchesPaths":false},
            {"specifier":"a","status":"ambient"},
            {"specifier":"a","status":"file","path":"/node_modules/a/x.d.mTs"},
            {"specifier":"a","status":"file","path":"second.ts"},
            {"specifier":"a","status":"ambient"},
            {"specifier":"a","status":"unresolved","matchesPaths":false},
            {"specifier":"b","status":"unresolved","matchesPaths":false},
            {"specifier":"b","status":"ambient"},
            {"specifier":"@app/x","status":"unresolved","matchesPaths":true},
            {"specifier":"c","status":"file","path":r"C:\node_modules\a\x.d.cts"},
            {"specifier":"d","status":"file","path":"/node_modules/a/override.d.ts","isDeclaration":false,"isExternalLibrary":false}
        ]));
        assert_eq!(rows.len(), 5);
        assert_eq!(
            rows["a"],
            Resolution::File {
                path: "/node_modules/a/x.d.mTs".into(),
                is_declaration: true,
                is_external_library: true
            }
        );
        assert_eq!(rows["b"], Resolution::Ambient);
        assert_eq!(
            rows["@app/x"],
            Resolution::Unresolved {
                matches_paths: true
            }
        );
        assert_eq!(
            rows["c"],
            Resolution::File {
                path: r"C:\node_modules\a\x.d.cts".into(),
                is_declaration: true,
                is_external_library: true
            }
        );
        assert_eq!(
            rows["d"],
            Resolution::File {
                path: "/node_modules/a/override.d.ts".into(),
                is_declaration: false,
                is_external_library: false
            }
        );
    }
}
