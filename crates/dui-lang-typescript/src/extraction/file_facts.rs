//! Owns the facts one source file adds to the model before any component is rendered.

use crate::{
    component_body::component_functions_with_defaults,
    declared_types::fields,
    dependencies::Dependencies,
    parse_cache::{ComponentSignature, FileFacts, ParseCache},
    phase_log::log_extract_phase,
    registry_package::RegistryPackages,
    session_reads,
    slots::slots,
    style,
    symbols::Files,
    syntax::{File, field, unwrap_expr},
};
use dui_core::source_model as m;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Instant,
};
use tree_sitter::Node as Ast;

/// Component slots by component id.
#[derive(Default)]
pub(super) struct Signatures {
    /// Slots named as callers see them.
    pub(super) public: BTreeMap<String, Vec<m::Slot>>,
    /// Slots named as the body sees them, for components that rename a prop.
    pub(super) lexical: BTreeMap<String, Vec<m::Slot>>,
}

/// Reads the facts of every file, reusing those whose dependencies did not change.
pub(super) struct FileFactsReader<'a> {
    pub(super) files: &'a Files,
    pub(super) dependencies: &'a Dependencies,
    pub(super) registry: &'a RegistryPackages,
    pub(super) build_time_sheets: &'a BTreeSet<String>,
    pub(super) default_candidates: &'a BTreeMap<String, Vec<String>>,
}

impl FileFactsReader<'_> {
    pub(super) fn add_to(&self, model: &mut m::SourceModel, cache: &mut ParseCache) -> Signatures {
        let start = Instant::now();
        model.files.extend(json_module_files(self.files));
        let mut signatures = Signatures::default();
        for file in self.files.values() {
            model.files.push(source_file(file));
            let facts = self.cached_facts(file, cache);
            model
                .diagnostics
                .extend(facts.sample_diagnostics.iter().cloned());
            model.tokens.extend(facts.tokens.iter().cloned());
            model
                .item_schemas
                .extend(facts.item_schemas.iter().cloned());
            model
                .session_reads
                .extend(facts.session_reads.iter().cloned());
            model
                .session_writes
                .extend(facts.session_writes.iter().cloned());
            model.fetch_reads.extend(facts.fetch_reads.iter().cloned());
            for signature in &facts.signatures {
                if !signature.public_names.is_empty() {
                    signatures
                        .lexical
                        .insert(signature.id.clone(), signature.bindings.clone());
                }
                signatures
                    .public
                    .insert(signature.id.clone(), public_slots(signature));
            }
        }
        log_extract_phase("model_files_tokens_schemas_signatures", start);
        signatures
    }

    fn cached_facts(&self, file: &File, cache: &mut ParseCache) -> Arc<FileFacts> {
        let build_time = self.build_time_sheets.contains(&file.path);
        let key = format!(
            "{}{}{}",
            self.dependencies.hash(&file.path),
            self.registry.fingerprint(&file.path),
            if build_time { ":build-time-css" } else { "" }
        );
        if let Some((cached_key, facts)) = cache.facts.get(&file.path)
            && *cached_key == key
        {
            return facts.clone();
        }
        let facts = Arc::new(if file.path.ends_with(".css") {
            stylesheet_facts(file, build_time)
        } else {
            self.script_facts(file)
        });
        cache.facts.insert(file.path.clone(), (key, facts.clone()));
        facts
    }

    fn script_facts(&self, file: &File) -> FileFacts {
        let mut sample_diagnostics = Vec::new();
        let signatures = if is_component_file(file) {
            component_functions_with_defaults(file, self.default_candidates)
                .into_iter()
                .map(|(name, function)| {
                    self.signature(file, &name, function, &mut sample_diagnostics)
                })
                .collect()
        } else {
            Vec::new()
        };
        FileFacts {
            tokens: Vec::new(),
            item_schemas: item_schemas(self.files, file),
            signatures,
            sample_diagnostics,
            session_reads: file
                .compiler_session_reads
                .clone()
                .unwrap_or_else(|| session_reads::extract(file)),
            session_writes: file.compiler_session_writes.clone(),
            fetch_reads: file.compiler_fetch_reads.clone(),
        }
    }

    fn signature(
        &self,
        file: &File,
        name: &str,
        function: Ast<'_>,
        diagnostics: &mut Vec<m::Diagnostic>,
    ) -> ComponentSignature {
        let id = format!("{}#{name}", file.path);
        let mut public_names = BTreeMap::new();
        let bindings = slots(
            self.files,
            file,
            function,
            &id,
            diagnostics,
            &mut public_names,
        );
        if !public_names.is_empty() {
            let mut keys = BTreeSet::new();
            let repeated = bindings
                .iter()
                .filter(|slot| slot.kind == m::SlotKind::Prop)
                .find(|slot| !keys.insert(public_names.get(&slot.name).unwrap_or(&slot.name)));
            if let Some(slot) = repeated {
                diagnostics.push(m::Diagnostic {
                    code: "repeated-destructured-prop".into(),
                    message: "The same public property has multiple lexical bindings; its prop signature remains unresolved.".into(),
                    location: Some(slot.location.clone()),
                });
                public_names.clear();
            }
        }
        ComponentSignature {
            id,
            bindings,
            public_names,
        }
    }
}

pub(super) fn is_component_file(file: &File) -> bool {
    file.path.ends_with(".tsx") || file.path.ends_with(".jsx")
}

/// The JSON files known only as values of a static import. One that is also loaded as a file, as
/// `import()` and re-exports do, gets its entry there.
fn json_module_files(files: &Files) -> Vec<m::SourceFile> {
    let modules: BTreeMap<_, _> = files
        .values()
        .flat_map(|file| file.json_modules.values())
        .filter(|module| !files.contains_key(&module.path))
        .map(|module| (&module.path, &module.sha256))
        .collect();
    modules
        .into_iter()
        .map(|(path, sha256)| m::SourceFile {
            path: path.clone(),
            language: m::Language::Json,
            sha256: sha256.clone(),
            imports: Vec::new(),
        })
        .collect()
}

fn source_file(file: &File) -> m::SourceFile {
    let imports: BTreeSet<String> = file
        .imports
        .iter()
        .chain(file.json_modules.values().map(|module| &module.path))
        .cloned()
        .collect();
    m::SourceFile {
        path: file.path.clone(),
        language: if file.path.ends_with(".css") {
            m::Language::Css
        } else if file.path.ends_with(".json") {
            m::Language::Json
        } else {
            m::Language::Typescript
        },
        sha256: file.sha256.clone(),
        imports: imports.into_iter().collect(),
    }
}

fn stylesheet_facts(file: &File, build_time: bool) -> FileFacts {
    FileFacts {
        tokens: if build_time {
            Vec::new()
        } else {
            style::theme(file)
        },
        item_schemas: Vec::new(),
        signatures: Vec::new(),
        sample_diagnostics: Vec::new(),
        session_reads: Vec::new(),
        session_writes: Vec::new(),
        fetch_reads: Vec::new(),
    }
}

/// Schemas of the interfaces and object types a file declares; repeated declarations merge.
fn item_schemas(files: &Files, file: &File) -> Vec<m::ItemSchema> {
    let mut schemas: Vec<m::ItemSchema> = Vec::new();
    for declaration in file.declarations() {
        let body = match declaration.kind() {
            "interface_declaration" => field(declaration, "body"),
            "type_alias_declaration" => field(declaration, "value")
                .map(unwrap_expr)
                .filter(|value| value.kind() == "object_type"),
            _ => None,
        };
        let (Some(name), Some(body)) = (file.name(declaration, "name"), body) else {
            continue;
        };
        let id = format!("{}#{name}", file.path);
        let parsed_fields = fields(files, file, body);
        if let Some(existing) = schemas.iter_mut().find(|schema| schema.id == id) {
            for field in parsed_fields {
                if !existing.fields.iter().any(|old| old.name == field.name) {
                    existing.fields.push(field);
                }
            }
        } else {
            schemas.push(m::ItemSchema {
                id,
                name: name.into(),
                fields: parsed_fields,
                origin: m::Origin::Syntax,
                location: file.loc(declaration),
            });
        }
    }
    schemas
}

fn public_slots(signature: &ComponentSignature) -> Vec<m::Slot> {
    let mut public = signature.bindings.clone();
    if signature.public_names.is_empty() {
        return public;
    }
    let mut used = BTreeSet::new();
    for slot in public
        .iter_mut()
        .filter(|slot| slot.kind == m::SlotKind::Prop)
    {
        if let Some(key) = signature.public_names.get(&slot.name) {
            slot.name.clone_from(key);
        }
        used.insert(slot.name.clone());
    }
    // A component may rename a prop to declare a local with the public name.
    // Keep the lexical slot id intact and disambiguate only its display name.
    for slot in public
        .iter_mut()
        .filter(|slot| slot.kind != m::SlotKind::Prop)
    {
        while !used.insert(slot.name.clone()) {
            slot.name.insert_str(0, "local:");
        }
    }
    public
}
