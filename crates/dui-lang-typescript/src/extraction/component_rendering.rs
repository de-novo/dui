//! Owns turning every component function into a model component, reusing unchanged ones.

use super::{
    file_facts::{Signatures, is_component_file},
    translations::{FileTranslations, Translations},
};
use crate::canvas_camera;
use crate::cascade_sets::cascade_candidate_sets_for;
use crate::catalog_preview::CatalogDependency;
use crate::component_body::{component_functions_with_defaults, component_root};
use crate::dependencies::Dependencies;
use crate::diagnostics::push_unique_diagnostics;
use crate::fingerprints::{SemanticStyleFingerprint, semantic_fingerprint};
use crate::phase_log::{log_extract_phase, log_render_file, timing_enabled};
use crate::registry_package::RegistryPackages;
use crate::render::Context;
use crate::render_scope::RenderScope;
use crate::syntax::{File, ParseCache, RenderedFile, RenderedPart};
use dui_core::source_model as m;
use std::{collections::BTreeMap, time::Instant};
use tree_sitter::Node as Ast;

pub(super) struct ComponentRenderer<'a> {
    pub(super) scope: RenderScope<'a>,
    pub(super) signatures: &'a Signatures,
    pub(super) translations: &'a Translations,
    pub(super) registry: &'a RegistryPackages,
    pub(super) dependencies: &'a Dependencies,
    pub(super) default_candidates: &'a BTreeMap<String, Vec<String>>,
    pub(super) entry: &'a str,
    pub(super) style_inputs: SemanticStyleFingerprint<'a>,
}

#[derive(Default)]
struct RenderCounts {
    reused: u64,
    rendered: u64,
}

/// Lengths of the model lists before a component is rendered into them.
struct ModelMark {
    components: usize,
    screens: usize,
    edges: usize,
    diagnostics: usize,
}

impl ModelMark {
    fn of(model: &m::SourceModel) -> Self {
        Self {
            components: model.components.len(),
            screens: model.screens.len(),
            edges: model.edges.len(),
            diagnostics: model.diagnostics.len(),
        }
    }
}

impl ComponentRenderer<'_> {
    pub(super) fn render_all(&self, model: &mut m::SourceModel, cache: &mut ParseCache) {
        let start = Instant::now();
        let mut total = RenderCounts::default();
        for file in self
            .scope
            .files
            .values()
            .filter(|file| is_component_file(file))
        {
            let file_start = Instant::now();
            let counts = self.render_file(file, model, cache);
            total.reused += counts.reused;
            total.rendered += counts.rendered;
            log_render_file(&file.path, counts.rendered == 0, file_start);
        }
        if timing_enabled() {
            eprintln!(
                "{{\"kind\":\"render-reuse\",\"reused\":{},\"rendered\":{}}}",
                total.reused, total.rendered
            );
        }
        log_extract_phase("component_model_render", start);
    }

    /// Render JSX the entry file mounts without a component around it.
    pub(super) fn render_mounted_jsx(
        &self,
        file: &File,
        node: Ast<'_>,
        id: &str,
        model: &mut m::SourceModel,
    ) -> m::Node {
        let translations = self.translations.for_file(self.scope.files, file);
        let mut cx =
            self.with_file_inputs(self.scope.context(file, node, model), translations, file);
        let root = cx.node(node, format!("{id}@0"));
        let pending = cx.pending_diagnostics.into_inner();
        push_unique_diagnostics(&mut model.diagnostics, pending);
        root
    }

    fn with_file_inputs<'c>(
        &'c self,
        cx: Context<'c>,
        translations: FileTranslations<'c>,
        file: &File,
    ) -> Context<'c> {
        Context {
            catalog_preview: translations.preview,
            message_catalog: translations.messages,
            registry: Some(self.registry),
            use_render_rule: self
                .registry
                .render_rule(&file.path)
                .map(|(rule, _)| rule.to_owned()),
            ..cx
        }
    }

    fn render_file(
        &self,
        file: &File,
        model: &mut m::SourceModel,
        cache: &mut ParseCache,
    ) -> RenderCounts {
        let translations = self.translations.for_file(self.scope.files, file);
        let fingerprint = self.fingerprint(file, translations);
        add_catalog_imports(model, file, translations);
        let previous = cache
            .rendered
            .get(&file.path)
            .filter(|cached| cached.cacheable && cached.fingerprint == fingerprint);
        let mut counts = RenderCounts::default();
        let mut parts = Vec::new();
        let mut saw_screen = false;
        for (name, function) in component_functions_with_defaults(file, self.default_candidates) {
            let id = format!("{}#{name}", file.path);
            if let Some(part) =
                previous.and_then(|cached| reusable_part(cached, &id, translations).cloned())
            {
                add_part(&part, model);
                parts.push(part);
                counts.reused += 1;
                continue;
            }
            if let Some(preview) = translations.preview {
                preview.clear_use();
            }
            let mark = ModelMark::of(model);
            let component = self.render_component(file, name, id, function, translations, model);
            model.components.push(component);
            saw_screen |= model.screens.len() > mark.screens;
            parts.push(rendered_part(model, &mark, translations));
            counts.rendered += 1;
        }
        cache.rendered.insert(
            file.path.clone(),
            RenderedFile {
                fingerprint,
                cacheable: !saw_screen,
                parts,
            },
        );
        counts
    }

    /// Locale catalog bytes are not part of the file fingerprint. A component records the
    /// static keys it rendered and stays cached until one of those values, including
    /// presence, changes. A non-literal key is an opaque unresolved translation and does
    /// not read catalog bytes, so it does not invalidate this component.
    fn fingerprint(&self, file: &File, translations: FileTranslations<'_>) -> String {
        let files = self.scope.files;
        let dependency_hash = match translations.preview {
            Some(preview) => {
                self.dependencies
                    .hash_excluding(files, &file.path, preview.catalog_paths())
            }
            None => self.dependencies.hash(&file.path).to_owned(),
        };
        let mut fingerprint =
            semantic_fingerprint(files, &dependency_hash, self.entry, self.style_inputs);
        if let Some(preview) = translations.preview {
            for (_, hash) in preview
                .files
                .iter()
                .filter(|(path, _)| !preview.catalog_paths().contains(*path))
            {
                fingerprint.push_str(hash);
            }
        }
        if let Some(catalog) = translations.messages {
            fingerprint.push_str("paraglide-message-catalog");
            for hash in catalog.files.values() {
                fingerprint.push_str(hash);
            }
        }
        fingerprint.push_str(&self.registry.fingerprint(&file.path));
        fingerprint
    }

    fn render_component(
        &self,
        file: &File,
        name: String,
        id: String,
        function: Ast<'_>,
        translations: FileTranslations<'_>,
        model: &mut m::SourceModel,
    ) -> m::Component {
        let lexical = self.signatures.lexical.get(&id);
        let public = &self.signatures.public[&id];
        let mut slots = lexical.unwrap_or(public).clone();
        if let Some(preview) = translations.preview
            && !has_preview_locale(&slots)
            && preview.has_consumer(file, function)
        {
            slots.push(preview.slot(file, function, &id));
            preview.diagnostics(file, function, &slots, &mut model.diagnostics);
        }
        let referenced = Context::referenced_factories(file, function, &slots);
        if let Some(catalog) = translations.messages {
            let files = self.scope.files;
            let calls = catalog.component_calls(files, file, function, referenced.direct_calls());
            if catalog.declares(files, file, &calls) && !has_preview_locale(&slots) {
                slots.push(catalog.slot(file, function, &id));
            }
            catalog.diagnostics(
                files,
                file,
                function,
                &calls,
                &slots,
                &mut model.diagnostics,
            );
        }
        let mut cx = self.with_file_inputs(
            self.scope.component_context(file, function, &slots, model),
            translations,
            file,
        );
        let mut root = component_root(&mut cx, function, format!("{id}@0"));
        canvas_camera::apply(&cx, function, &mut root);
        let mut initials = cx.collection_initials(function);
        let mut factories = cx.factory_initials(referenced);
        let pending = cx.pending_diagnostics.into_inner();
        push_unique_diagnostics(&mut model.diagnostics, pending);
        for slot in &mut slots {
            if let Some(initial) = initials.remove(&slot.id) {
                slot.initial = Some(initial);
            }
            if let Some(initial) = factories.remove(&slot.id) {
                slot.initial = Some(initial);
                slot.kind = m::SlotKind::Local;
            }
        }
        if lexical.is_some() {
            for (slot, public) in slots.iter_mut().zip(public) {
                slot.name.clone_from(&public.name);
            }
        }
        m::Component {
            id,
            name,
            location: file.loc(function),
            slots,
            root,
        }
    }
}

fn has_preview_locale(slots: &[m::Slot]) -> bool {
    slots.iter().any(|slot| slot.name == "$previewLocale")
}

fn reusable_part<'a>(
    cached: &'a RenderedFile,
    id: &str,
    translations: FileTranslations<'_>,
) -> Option<&'a RenderedPart> {
    cached
        .parts
        .iter()
        .find(|part| part.components.iter().any(|component| component.id == id))
        .filter(|part| {
            translations
                .preview
                .is_none_or(|preview| preview.dependency_current(&part.catalog))
        })
}

fn add_part(part: &RenderedPart, model: &mut m::SourceModel) {
    if let Some(table) = model.built_css_cascade.as_mut() {
        for set in &part.cascade_candidate_sets {
            if !table
                .candidate_sets
                .iter()
                .any(|existing| existing.id == set.id)
            {
                table.candidate_sets.push(set.clone());
            }
        }
    }
    model.components.extend(part.components.iter().cloned());
    model.edges.extend(part.edges.iter().cloned());
    model.diagnostics.extend(part.diagnostics.iter().cloned());
}

fn rendered_part(
    model: &m::SourceModel,
    mark: &ModelMark,
    translations: FileTranslations<'_>,
) -> RenderedPart {
    let components = &model.components[mark.components..];
    RenderedPart {
        components: components.to_vec(),
        edges: model.edges[mark.edges..].to_vec(),
        diagnostics: model.diagnostics[mark.diagnostics..].to_vec(),
        cascade_candidate_sets: cascade_candidate_sets_for(model, components),
        catalog: translations
            .preview
            .map_or(CatalogDependency::None, |preview| {
                preview.dependency(&preview.snapshot_use())
            }),
    }
}

/// A file that shows catalog text depends on the catalog files.
fn add_catalog_imports(
    model: &mut m::SourceModel,
    file: &File,
    translations: FileTranslations<'_>,
) {
    let FileTranslations { preview, messages } = translations;
    if preview.is_none() && messages.is_none() {
        return;
    }
    let Some(owner) = model.files.iter_mut().find(|item| item.path == file.path) else {
        return;
    };
    let preview_paths = preview.into_iter().flat_map(|preview| preview.files.keys());
    let message_paths = messages
        .into_iter()
        .flat_map(|catalog| catalog.files.keys())
        .filter(|path| path.ends_with(".json"));
    owner.imports.extend(
        preview_paths
            .chain(message_paths)
            .filter(|path| **path != file.path)
            .cloned(),
    );
    owner.imports.sort();
    owner.imports.dedup();
}
