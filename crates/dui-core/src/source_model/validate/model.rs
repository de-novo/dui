//! Checks the lists of a model and the references between them.

use super::check::Check;
use super::text::{is_relative_path, is_sha256};
use crate::source_model::SCHEMA_VERSION;
use crate::source_model::execution::RemoteResource;
use crate::source_model::font_face::FontSource;
use crate::source_model::property::StyleProperty;
use crate::source_model::type_ref::TypeRef;
use crate::source_model::value::StyleValue;
use std::collections::BTreeSet;

impl<'a> Check<'a> {
    pub(super) fn run(&mut self) {
        let model = self.model;
        if model.schema_version != SCHEMA_VERSION {
            self.error(
                "/schemaVersion",
                format!("unsupported schema version {}", model.schema_version),
            );
            return;
        }
        self.non_empty("/extractor/name", &model.extractor.name);
        self.non_empty("/extractor/version", &model.extractor.version);
        if let Some(environment) = &model.environment
            && let Some(scrollbar) = &environment.scrollbar
        {
            for (field, value) in [
                ("autoThickness", scrollbar.auto_thickness),
                ("thinThickness", scrollbar.thin_thickness),
            ] {
                if let Some(value) = value
                    && !(value.is_finite() && value > 0.0)
                {
                    self.error(
                        format!("/environment/scrollbar/{field}"),
                        "must be a positive finite number",
                    );
                }
            }
        }

        self.sorted("/files", &model.files, |file| &file.path);
        self.sorted("/screens", &model.screens, |screen| &screen.id);
        self.sorted("/components", &model.components, |component| &component.id);
        self.sorted("/itemSchemas", &model.item_schemas, |schema| &schema.id);
        self.sorted("/tokens", &model.tokens, |token| &token.id);
        self.sorted("/edges", &model.edges, |edge| &edge.id);
        self.sorted("/redirectEdges", &model.redirect_edges, |edge| &edge.id);
        self.sorted("/motion", &model.motion, |motion| &motion.id);
        self.sorted("/animations", &model.animations, |animation| &animation.id);
        /// An HTTP(S) origin is `scheme://host[:port]` and nothing more: no userinfo,
        /// path, query or fragment. Checked by hand because the core carries no URL
        /// parser and an origin's shape is fixed.
        fn valid_origin(value: &str) -> bool {
            let Some(authority) = value
                .strip_prefix("https://")
                .or_else(|| value.strip_prefix("http://"))
            else {
                return false;
            };
            if authority.is_empty()
                || authority.bytes().any(|byte| {
                    matches!(byte, b'/' | b'?' | b'#' | b'@') || byte.is_ascii_whitespace()
                })
            {
                return false;
            }
            let port = if authority.starts_with('[') {
                match authority.split_once(']') {
                    Some((inside, tail)) if inside.len() > 1 => match tail.strip_prefix(':') {
                        Some(port) => Some(port),
                        None if tail.is_empty() => None,
                        None => return false,
                    },
                    _ => return false,
                }
            } else {
                match authority.split_once(':') {
                    Some((host, port)) if !host.is_empty() => Some(port),
                    Some(_) => return false,
                    None => None,
                }
            };
            port.is_none_or(|port| {
                !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit())
            })
        }

        fn remote_resources(
            validator: &mut Check<'_>,
            resources: &[RemoteResource],
            pointer_prefix: &str,
        ) {
            for (index, pair) in resources.windows(2).enumerate() {
                if let [left, right] = pair {
                    let ordering = left
                        .url
                        .cmp(&right.url)
                        .then_with(|| left.kind.cmp(&right.kind));
                    if ordering != std::cmp::Ordering::Less {
                        let message = if left.url == right.url && left.kind == right.kind {
                            format!(
                                "duplicate remote resource {:?} kind {:?}",
                                left.url, left.kind
                            )
                        } else {
                            "must be sorted by url and kind".to_owned()
                        };
                        validator.error(format!("{pointer_prefix}/{index}"), message);
                    }
                }
            }
            for (index, resource) in resources.iter().enumerate() {
                let pointer = format!("{pointer_prefix}/{index}");
                if !(resource.url.starts_with("https://") || resource.url.starts_with("http://")) {
                    validator.error(format!("{pointer}/url"), "must be an HTTP(S) URL");
                }
                validator.non_empty(format!("{pointer}/finalUrl"), &resource.final_url);
                validator.non_empty(format!("{pointer}/fetchedAt"), &resource.fetched_at);
                if let Some(origin) = resource.request_origin.as_ref()
                    && !valid_origin(origin)
                {
                    validator.error(
                        format!("{pointer}/requestOrigin"),
                        "must be an HTTP(S) origin: scheme, host and optional port only",
                    );
                }
                if !is_sha256(&resource.sha256) {
                    validator.error(format!("{pointer}/sha256"), "must be lowercase hex SHA-256");
                }
                if resource.asset != format!("remote-{}", resource.sha256) {
                    validator.error(format!("{pointer}/asset"), "must be remote-<sha256>");
                }
            }
        }
        if let Some(document) = model.executed_document.as_ref() {
            remote_resources(
                self,
                &document.remote_resources,
                "/executedDocument/remoteResources",
            );
            if let Some(time) = document.time.as_ref() {
                let pointer = "/executedDocument/time";
                if time.max_states == 0 || time.horizon_ms == 0 {
                    self.error(pointer, "time-state bounds must be positive");
                }
                if time.offered.len() as u64 > time.max_states {
                    self.error(
                        format!("{pointer}/offered"),
                        "must not exceed the declared state-count bound",
                    );
                }
                let validate_state = |validator: &mut Self,
                                      state: &crate::source_model::ExecutionTimeState,
                                      at: String| {
                    validator.non_empty(at.clone(), &state.id);
                    if !matches!(state.kind.as_str(), "settle" | "time") {
                        validator.error(at.clone(), "kind must be settle or time");
                    }
                    if !state.provenance.starts_with("time:") {
                        validator.error(at, "provenance must start with time:");
                    }
                };
                if let Some(selection) = time.selection.as_ref() {
                    validate_state(self, selection, format!("{pointer}/selection"));
                }
                let mut previous = None;
                for (index, state) in time.offered.iter().enumerate() {
                    validate_state(self, state, format!("{pointer}/offered/{index}"));
                    if let Some(previous) = previous
                        && state.time_ms < previous
                    {
                        self.error(
                            format!("{pointer}/offered/{index}/timeMs"),
                            "offered states must be ordered by virtual time",
                        );
                    }
                    previous = Some(state.time_ms);
                }
            }
            if let Some(determinism) = document.determinism.as_ref() {
                let pointer = "/executedDocument/determinism";
                if determinism.schema_version == 0 {
                    self.error(
                        format!("{pointer}/schemaVersion"),
                        "determinism schema version must be positive",
                    );
                }
                self.non_empty(format!("{pointer}/locale"), &determinism.locale);
                self.non_empty(format!("{pointer}/timezone"), &determinism.timezone);
            }
        }

        for (index, file) in model.files.iter().enumerate() {
            let pointer = format!("/files/{index}");
            if !is_relative_path(&file.path) {
                self.error(format!("{pointer}/path"), "must be a project-relative path");
            }
            if !is_sha256(&file.sha256) {
                self.error(format!("{pointer}/sha256"), "must be lowercase hex SHA-256");
            }
            self.sorted(&format!("{pointer}/imports"), &file.imports, |path| path);
            for (at, import) in file.imports.iter().enumerate() {
                if import == &file.path || !self.files.contains(import.as_str()) {
                    self.error(
                        format!("{pointer}/imports/{at}"),
                        format!("{import:?} is not another file of the model"),
                    );
                }
            }
        }

        for (index, schema) in model.item_schemas.iter().enumerate() {
            let pointer = format!("/itemSchemas/{index}");
            self.non_empty(format!("{pointer}/id"), &schema.id);
            self.non_empty(format!("{pointer}/name"), &schema.name);
            self.location(&format!("{pointer}/location"), &schema.location);
            let mut names = BTreeSet::new();
            for (at, field) in schema.fields.iter().enumerate() {
                let field_pointer = format!("{pointer}/fields/{at}");
                self.non_empty(format!("{field_pointer}/name"), &field.name);
                if !names.insert(field.name.as_str()) {
                    self.error(
                        format!("{field_pointer}/name"),
                        format!("duplicate field {:?}", field.name),
                    );
                }
                self.type_ref(&format!("{field_pointer}/type"), &field.ty);
            }
        }

        for (index, token) in model.tokens.iter().enumerate() {
            let pointer = format!("/tokens/{index}");
            self.non_empty(format!("{pointer}/id"), &token.id);
            self.non_empty(format!("{pointer}/name"), &token.name);
            match (&token.location, &token.package) {
                (Some(location), _) => self.location(&format!("{pointer}/location"), location),
                (None, Some(package)) => self.non_empty(format!("{pointer}/package"), package),
                (None, None) => self.error(pointer.clone(), "needs a location or a package"),
            }
            self.token_value(&format!("{pointer}/value"), &token.value);
            for (mode, value) in &token.modes {
                self.non_empty(format!("{pointer}/modes"), mode);
                self.token_value(&format!("{pointer}/modes/{mode}"), value);
            }
            if self.alias_loops(&token.id) {
                self.error(format!("{pointer}/value"), "token aliases form a cycle");
            }
        }

        for (index, component) in model.components.iter().enumerate() {
            self.component(&format!("/components/{index}"), component);
        }

        self.document_ancestry();

        for (index, motion) in model.motion.iter().enumerate() {
            self.motion(&format!("/motion/{index}"), motion);
        }
        for (index, animation) in model.animations.iter().enumerate() {
            self.animation(&format!("/animations/{index}"), animation);
        }

        if let Some(document) = &model.document_style {
            if document.page_styles.is_none()
                && document.root.is_none()
                && document.body.is_none()
                && document.root_font_size.is_none()
                && document.color_scheme.is_none()
                && document.external_stylesheets.is_empty()
                && document.font_faces.is_empty()
                && document.stylesheet_containers.is_empty()
                && document.display_classes.is_empty()
                && document.mount_ancestors.is_empty()
                && document.style_evidence.is_empty()
            {
                self.error(
                    "/documentStyle",
                    "must describe the root, body or document resources",
                );
            }
            for (component, classes) in &document.display_classes {
                let pointer = format!("/documentStyle/displayClasses/{component}");
                if component != "*" && model.component(component).is_none() {
                    self.error(&pointer, "missing component");
                }
                for class in classes {
                    if class.class_name.is_empty()
                        || class.class_name.contains(char::is_whitespace)
                        || class.declaration.property != StyleProperty::Display
                    {
                        self.error(&pointer, "expected a class name and display declaration");
                    }
                    self.document_declaration(&pointer, &class.declaration);
                }
            }
            for (name, part) in [("root", &document.root), ("body", &document.body)] {
                if let Some(part) = part {
                    for (index, declaration) in part.style.iter().enumerate() {
                        self.document_declaration(
                            &format!("/documentStyle/{name}/style/{index}"),
                            declaration,
                        );
                    }
                }
            }
            for (index, element) in document.mount_ancestors.iter().enumerate() {
                let pointer = format!("/documentStyle/mountAncestors/{index}");
                self.non_empty(format!("{pointer}/tag"), &element.tag);
                self.location(&format!("{pointer}/location"), &element.location);
                let mut sorted = element.classes.clone();
                sorted.sort();
                if sorted != element.classes
                    || element
                        .classes
                        .iter()
                        .any(|class| class.is_empty() || class.contains(char::is_whitespace))
                {
                    self.error(
                        format!("{pointer}/classes"),
                        "expected sorted non-empty class names",
                    );
                }
                for name in element.attributes.keys() {
                    if name.is_empty() || name.contains(char::is_whitespace) {
                        self.error(
                            format!("{pointer}/attributes"),
                            "expected non-empty attribute names",
                        );
                    }
                }
            }
            let mut evidence_screens = BTreeSet::new();
            for (index, evidence) in document.style_evidence.iter().enumerate() {
                let evidence_pointer = format!("/documentStyle/styleEvidence/{index}");
                self.non_empty(format!("{evidence_pointer}/screen"), &evidence.screen);
                if !self.screens.contains(evidence.screen.as_str()) {
                    self.error(
                        format!("{evidence_pointer}/screen"),
                        format!("unknown screen {:?}", evidence.screen),
                    );
                }
                if !evidence_screens.insert(evidence.screen.as_str()) {
                    self.error(
                        evidence_pointer.clone(),
                        "must not repeat evidence for the same screen",
                    );
                }
                let mut observed = BTreeSet::new();
                for (kind_index, kind) in evidence.observed.iter().enumerate() {
                    if !observed.insert(kind) {
                        self.error(
                            format!("{evidence_pointer}/observed/{kind_index}"),
                            "must not repeat an evidence kind",
                        );
                    }
                }
                for (sheet_index, sheet) in evidence.unreadable_stylesheets.iter().enumerate() {
                    let sheet_pointer =
                        format!("{evidence_pointer}/unreadableStylesheets/{sheet_index}");
                    self.non_empty(format!("{sheet_pointer}/href"), &sheet.href);
                    self.non_empty(format!("{sheet_pointer}/reason"), &sheet.reason);
                }
                for (sheet_index, sheet) in evidence.readable_stylesheets.iter().enumerate() {
                    let sheet_pointer =
                        format!("{evidence_pointer}/readableStylesheets/{sheet_index}");
                    if sheet.href.is_none() && sheet.file.is_none() && sheet.cascade_file.is_none()
                    {
                        self.error(
                            sheet_pointer.clone(),
                            "needs an href, file, or cascade file identity",
                        );
                    }
                    if let Some(href) = &sheet.href {
                        self.non_empty(format!("{sheet_pointer}/href"), href);
                    }
                    for (field, file) in
                        [("file", &sheet.file), ("cascadeFile", &sheet.cascade_file)]
                    {
                        if let Some(file) = file {
                            self.non_empty(format!("{sheet_pointer}/{field}"), file);
                            if !is_relative_path(file) {
                                self.error(
                                    format!("{sheet_pointer}/{field}"),
                                    "must be a project-relative path",
                                );
                            }
                        }
                    }
                    match (sheet.source_start, sheet.source_end) {
                        (Some(start), Some(end)) if end > start => {}
                        (None, None) => {}
                        _ => self.error(
                            format!("{sheet_pointer}/sourceEnd"),
                            "source start/end must both be present and non-empty",
                        ),
                    }
                }
            }
            for (index, url) in document.external_stylesheets.iter().enumerate() {
                if !(url.starts_with("https://")
                    || url.starts_with("http://")
                    || url.starts_with("//"))
                {
                    self.error(
                        format!("/documentStyle/externalStylesheets/{index}"),
                        "must be an external HTTP URL",
                    );
                }
            }
            remote_resources(
                self,
                &document.remote_resources,
                "/documentStyle/remoteResources",
            );
            self.sorted("/documentStyle/fontFaces", &document.font_faces, |face| {
                &face.id
            });
            self.sorted(
                "/documentStyle/stylesheetContainers",
                &document.stylesheet_containers,
                |proof| proof.stylesheet.as_str(),
            );
            for (index, proof) in document.stylesheet_containers.iter().enumerate() {
                let pointer = format!("/documentStyle/stylesheetContainers/{index}");
                if !is_relative_path(&proof.stylesheet) {
                    self.error(
                        format!("{pointer}/stylesheet"),
                        "must be a project-relative path",
                    );
                }
                if !is_relative_path(&proof.artifact) {
                    self.error(
                        format!("{pointer}/artifact"),
                        "must be a project-relative path",
                    );
                }
                if !is_sha256(&proof.stylesheet_sha256) {
                    self.error(
                        format!("{pointer}/stylesheetSha256"),
                        "must be lowercase hex SHA-256",
                    );
                }
                if !is_sha256(&proof.artifact_sha256) {
                    self.error(
                        format!("{pointer}/artifactSha256"),
                        "must be lowercase hex SHA-256",
                    );
                }
            }
            let mut faces = vec![("/documentStyle/fontFaces".to_owned(), &document.font_faces)];
            if let Some(pages) = &document.page_styles {
                let path = "/documentStyle/pageStyles";
                if model.built_css_cascade.is_some()
                    || !document.font_faces.is_empty()
                    || !document.external_stylesheets.is_empty()
                    || pages.groups.is_empty()
                {
                    self.error(
                        path,
                        "page styles require separate document groups without shared styles",
                    );
                }
                let mut bytes = 0usize;
                let mut owners = BTreeSet::new();
                let files: std::collections::BTreeMap<_, _> = model
                    .files
                    .iter()
                    .map(|file| (file.path.as_str(), &file.language))
                    .collect();
                for source in &pages.sources {
                    bytes = bytes.saturating_add(source.css.len());
                    let language = files.get(source.file.as_str());
                    if !matches!(
                        language,
                        Some(
                            crate::source_model::Language::Css
                                | crate::source_model::Language::Html
                        )
                    ) {
                        self.error(path, "expected an archived CSS or HTML source");
                    } else if let Some(offset) = source.offset
                        && (!matches!(language, Some(crate::source_model::Language::Html))
                            || offset.line == 0
                            || offset.column == 0
                            || u32::try_from(source.css.len())
                                .ok()
                                .and_then(|len| offset.byte.checked_add(len))
                                .is_none())
                    {
                        self.error(path, "invalid inline page stylesheet offset");
                    }
                }
                if bytes > crate::source_model::PageStyles::MAX_BYTES {
                    self.error(path, "page styles exceed the archive limit");
                }
                for (index, group) in pages.groups.iter().enumerate() {
                    if group.documents.is_empty()
                        || group.documents.iter().any(|file| {
                            !matches!(
                                files.get(file.as_str()),
                                Some(crate::source_model::Language::Html)
                            ) || !owners.insert(file.as_str())
                        })
                    {
                        self.error(
                            path,
                            "expected unique HTML owners for every page style group",
                        );
                    }
                    let mut group_bytes = 0usize;
                    let mut bad_order =
                        group.order.len() > crate::source_model::PageStyles::MAX_SHEETS;
                    for id in &group.order {
                        match pages.sources.get(*id) {
                            Some(source) => {
                                group_bytes = group_bytes.saturating_add(source.css.len());
                                if matches!(
                                    files.get(source.file.as_str()),
                                    Some(crate::source_model::Language::Html)
                                ) && group.documents.as_slice()
                                    != std::slice::from_ref(&source.file)
                                {
                                    bad_order = true;
                                }
                            }
                            None => bad_order = true,
                        }
                    }
                    if bad_order {
                        self.error(path, "invalid page stylesheet reference or inline owner");
                    }
                    if group_bytes > crate::source_model::PageStyles::MAX_BYTES {
                        self.error(path, "ordered page styles exceed the archive limit");
                    }
                    let pointer = format!("{path}/groups/{index}/fontFaces");
                    self.sorted(&pointer, &group.font_faces, |face| &face.id);
                    faces.push((pointer, &group.font_faces));
                }
            }
            for (pointer, face) in faces.into_iter().flat_map(|(base, group)| {
                group
                    .iter()
                    .enumerate()
                    .map(move |(i, face)| (format!("{base}/{i}"), face))
            }) {
                self.non_empty(format!("{pointer}/id"), &face.id);
                self.non_empty(format!("{pointer}/family"), &face.family);
                self.location(&format!("{pointer}/location"), &face.location);
                if let Some(unicode_range) = &face.unicode_range {
                    self.non_empty(format!("{pointer}/unicodeRange"), unicode_range);
                }
                if let Some(stylesheet) = &face.stylesheet {
                    self.non_empty(format!("{pointer}/stylesheet"), stylesheet);
                }
                if let Some(sha256) = &face.stylesheet_sha256
                    && !is_sha256(sha256)
                {
                    self.error(
                        format!("{pointer}/stylesheetSha256"),
                        "must be lowercase hex SHA-256",
                    );
                }
                if face.stylesheet.as_ref().is_some_and(|sheet| {
                    sheet.starts_with("https://")
                        || sheet.starts_with("http://")
                        || sheet.starts_with("//")
                }) && face.stylesheet_sha256.is_none()
                {
                    self.error(
                        format!("{pointer}/stylesheetSha256"),
                        "remote stylesheet provenance must include its content hash",
                    );
                }
                if let Some(evidence) = &face.screen_evidence
                    && let Some(reason) = &evidence.reason
                    && reason.trim().is_empty()
                {
                    self.error(
                        format!("{pointer}/screenEvidence/reason"),
                        "must not be empty",
                    );
                }
                if face.sources.is_empty() {
                    self.error(format!("{pointer}/sources"), "must not be empty");
                }
                for (at, source) in face.sources.iter().enumerate() {
                    let source_pointer = format!("{pointer}/sources/{at}");
                    match source {
                        FontSource::Asset {
                            path,
                            asset,
                            sha256,
                            bytes,
                            format,
                            license,
                        } => {
                            if !is_relative_path(path) {
                                self.error(
                                    format!("{source_pointer}/path"),
                                    "must be a project-relative path",
                                );
                            }
                            if !is_sha256(sha256) {
                                self.error(
                                    format!("{source_pointer}/sha256"),
                                    "must be lowercase hex SHA-256",
                                );
                            }
                            let extension = path.rsplit_once('.').map(|(_, ext)| ext);
                            let expected = extension.map(|ext| format!("asset-{sha256}.{ext}"));
                            if !matches!(extension, Some("woff2" | "woff" | "ttf" | "otf"))
                                || expected.as_deref() != Some(asset.as_str())
                            {
                                self.error(
                                    format!("{source_pointer}/asset"),
                                    "must be asset-<sha256>.<woff2|woff|ttf|otf> for its source path",
                                );
                            }
                            if *bytes == 0 || *bytes > 4 * 1024 * 1024 {
                                self.error(
                                    format!("{source_pointer}/bytes"),
                                    "must be within the bounded local font size",
                                );
                            }
                            if let Some(format) = format {
                                self.non_empty(format!("{source_pointer}/format"), format);
                            }
                            if let Some(license) = license {
                                self.non_empty(format!("{source_pointer}/license"), license);
                            }
                        }
                        FontSource::External {
                            url,
                            format,
                            asset,
                            sha256,
                            bytes,
                            retrieved_url,
                            license,
                        } => {
                            if !(url.starts_with("https://")
                                || url.starts_with("http://")
                                || url.starts_with("//"))
                            {
                                self.error(
                                    format!("{source_pointer}/url"),
                                    "must be an external HTTP URL",
                                );
                            }
                            if let Some(format) = format {
                                self.non_empty(format!("{source_pointer}/format"), format);
                            }
                            if let Some(license) = license {
                                self.non_empty(format!("{source_pointer}/license"), license);
                            }
                            let materialized = asset.is_some()
                                || sha256.is_some()
                                || bytes.is_some()
                                || retrieved_url.is_some();
                            if materialized {
                                let (Some(asset), Some(sha256), Some(bytes), Some(retrieved_url)) =
                                    (asset, sha256, bytes, retrieved_url)
                                else {
                                    self.error(
                                        source_pointer.clone(),
                                        "materialized remote font fields must be complete",
                                    );
                                    continue;
                                };
                                if !is_sha256(sha256) {
                                    self.error(
                                        format!("{source_pointer}/sha256"),
                                        "must be lowercase hex SHA-256",
                                    );
                                }
                                let extension = asset.rsplit_once('.').map(|(_, ext)| ext);
                                if !matches!(extension, Some("woff2" | "woff" | "ttf" | "otf"))
                                    || *asset
                                        != format!("asset-{sha256}.{}", extension.unwrap_or(""))
                                {
                                    self.error(
                                        format!("{source_pointer}/asset"),
                                        "must be asset-<sha256>.<woff2|woff|ttf|otf>",
                                    );
                                }
                                if *bytes == 0 || *bytes > 4 * 1024 * 1024 {
                                    self.error(
                                        format!("{source_pointer}/bytes"),
                                        "must be within the bounded font size",
                                    );
                                }
                                if !retrieved_url.starts_with("https://") {
                                    self.error(
                                        format!("{source_pointer}/retrievedUrl"),
                                        "must be the final public HTTPS URL",
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        for (index, screen) in model.screens.iter().enumerate() {
            let pointer = format!("/screens/{index}");
            self.non_empty(format!("{pointer}/id"), &screen.id);
            self.non_empty(format!("{pointer}/name"), &screen.name);
            if let Some(route) = &screen.route
                && !route.starts_with('/')
            {
                self.error(format!("{pointer}/route"), "must start with /");
            }
            if let Some(template) = &screen.route_template
                && (screen.route.is_some() || !template.starts_with('/'))
            {
                self.error(
                    format!("{pointer}/routeTemplate"),
                    "must start with / and have no concrete route",
                );
            }
            if !self.components.contains_key(screen.component.as_str()) {
                self.error(
                    format!("{pointer}/component"),
                    format!("unknown component {:?}", screen.component),
                );
            }
            for (chain_index, component) in screen.layout_chain.iter().enumerate() {
                if !self.components.contains_key(component.as_str()) {
                    self.error(
                        format!("{pointer}/layoutChain/{chain_index}"),
                        format!("unknown component {:?}", component),
                    );
                }
            }
            self.location(&format!("{pointer}/location"), &screen.location);
        }

        if let Some(cascade) = &model.built_css_cascade {
            self.built_css_cascade(cascade);
        }

        for (index, edge) in model.edges.iter().enumerate() {
            self.edge(&format!("/edges/{index}"), edge);
        }

        for (index, edge) in model.redirect_edges.iter().enumerate() {
            self.redirect_edge(&format!("/redirectEdges/{index}"), edge);
        }

        for (index, diagnostic) in model.diagnostics.iter().enumerate() {
            let pointer = format!("/diagnostics/{index}");
            self.non_empty(format!("{pointer}/code"), &diagnostic.code);
            self.non_empty(format!("{pointer}/message"), &diagnostic.message);
            if let Some(location) = &diagnostic.location {
                self.location(&format!("{pointer}/location"), location);
            }
        }
    }

    pub(super) fn type_ref(&mut self, pointer: &str, ty: &TypeRef) {
        match ty {
            TypeRef::Enum { values } => {
                if values.is_empty() {
                    self.error(format!("{pointer}/values"), "must list at least one value");
                }
                for (index, value) in values.iter().enumerate() {
                    if values.iter().take(index).any(|earlier| earlier == value) {
                        self.error(format!("{pointer}/values/{index}"), "duplicate value");
                    }
                }
            }
            TypeRef::Array { item } => self.type_ref(&format!("{pointer}/item"), item),
            TypeRef::Object { schema } => {
                if !self.schemas.contains(schema.as_str()) {
                    self.error(
                        format!("{pointer}/schema"),
                        format!("unknown item schema {schema:?}"),
                    );
                }
            }
            TypeRef::Boolean
            | TypeRef::String
            | TypeRef::Number
            | TypeRef::Node
            | TypeRef::Function
            | TypeRef::Unknown { .. } => {}
        }
    }

    fn alias_loops(&self, start: &str) -> bool {
        let mut current = start;
        for _ in 0..=self.tokens.len() {
            match self.tokens.get(current) {
                Some(StyleValue::Token { token, .. }) => current = token,
                Some(_) | None => return false,
            }
        }
        true
    }

    fn token_value(&mut self, pointer: &str, value: &StyleValue) {
        self.style_value(pointer, value);
        if let StyleValue::Token { token, .. } = value
            && !self.tokens.contains_key(token.as_str())
        {
            self.error(
                format!("{pointer}/token"),
                format!("unknown token {token:?}"),
            );
        }
    }
}
