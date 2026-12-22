//! Rules the JSON Schema cannot express: references resolve, identifiers are unique and
//! sorted, item reads stay inside their list, style values fit their property, and token
//! aliases do not loop.

mod animation;

use super::{
    BuiltCssDeclaration, Component, Condition, DocumentAncestryProof, Edge, EdgeTarget, Expr,
    FontSource, GridTrack, Location, Match, Motion, MotionEasing, MotionTrigger, Node,
    ReaderCapabilities, ReaderFeature, RedirectEdge, RedirectTarget, ReducedMotion, RemoteResource,
    SCHEMA_VERSION, ShadowAssignedNodeKind, ShadowRootMode, ShadowRootOmission,
    ShadowRootProjection, ShadowSlotAssignment, ShadowStyleSheetKind, ShadowStyleSheetStatus, Slot,
    SourceModel, StyleDeclaration, StyleProperty, StyleSyntax, StyleValue, TransformOperation,
    TypeRef,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelError {
    /// JSON Pointer to the offending value.
    pub pointer: String,
    pub message: String,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pointer.is_empty() {
            write!(f, "{}", self.message)
        } else {
            write!(f, "{}: {}", self.pointer, self.message)
        }
    }
}

pub fn validate(model: &SourceModel) -> Result<(), Vec<ModelError>> {
    Check::new(model).validated().map(|_| ())
}

/// Validate the entire model and locate a unique node in its declaring component.
/// The validator also visits JSX values and templates embedded in expressions.
/// An invalid model, including one with duplicate IDs, never yields a selection.
pub fn validate_and_find_node<'a>(
    model: &'a SourceModel,
    id: &'a str,
) -> Result<Option<(&'a Component, &'a Node)>, Vec<ModelError>> {
    let mut check = Check::new(model);
    check.requested = Some(id);
    Ok(check.validated()?.selected)
}

/// Where a node sits: its component and the lists around it, innermost last.
#[derive(Clone)]
struct Scope<'a> {
    component: &'a Component,
    slots: BTreeMap<&'a str, &'a Slot>,
    lists: Vec<&'a str>,
    bindings: BTreeSet<&'a str>,
}

/// Node ancestry retained for edge validation. The component's slot map can be rebuilt from
/// the component on demand, so storing it once per node would repeat the largest part of the
/// scope for every element in the model.
struct NodeScope<'a> {
    component: &'a Component,
    lists: Vec<&'a str>,
    bindings: BTreeSet<&'a str>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum StaticNodeKind {
    Element,
    Other,
}

#[derive(Clone, Copy)]
struct StaticNodeInfo<'a> {
    kind: StaticNodeKind,
    parent: Option<&'a str>,
    element: Option<&'a super::Element>,
}

fn retain_static_node<'a>(
    node: &'a Node,
    parent: Option<&'a str>,
    out: &mut BTreeMap<&'a str, StaticNodeInfo<'a>>,
) {
    let (kind, element) = match node {
        Node::Element(element) => (StaticNodeKind::Element, Some(element)),
        Node::Fragment(_)
        | Node::Layer(_)
        | Node::Instance(_)
        | Node::Text(_)
        | Node::Branch(_)
        | Node::List(_)
        | Node::Outlet(_)
        | Node::RenderFunction(_)
        | Node::Invoke(_)
        | Node::CreateElement(_)
        | Node::Placeholder(_) => (StaticNodeKind::Other, None),
    };
    out.insert(
        node.id(),
        StaticNodeInfo {
            kind,
            parent,
            element,
        },
    );
    let id = node.id();
    match node {
        Node::Element(element) => {
            for child in &element.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Fragment(fragment) => {
            for child in &fragment.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Layer(layer) => {
            for child in &layer.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Instance(instance) => {
            for child in &instance.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    retain_static_node(child, Some(id), out);
                }
            }
        }
        Node::List(list) => {
            for child in &list.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::RenderFunction(function) => {
            for child in &function.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::CreateElement(create) => {
            for child in &create.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Text(_) | Node::Outlet(_) | Node::Invoke(_) | Node::Placeholder(_) => {}
    }
}

fn lowercase_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn schema_relative_path(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('/')
        && !value.contains('\\')
        && !value
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
}

fn app_relative_path(value: &str) -> bool {
    value == "." || schema_relative_path(value)
}

fn document_xpath(value: &str) -> bool {
    if !value.starts_with('/') || value.len() == 1 {
        return false;
    }
    value.split('/').skip(1).all(|segment| {
        let Some(open) = segment.find('[') else {
            return false;
        };
        let tag = &segment[..open];
        let index = &segment[open..];
        !tag.is_empty()
            && tag
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
            && index.starts_with('[')
            && index.ends_with(']')
            && index[1..index.len() - 1].len() <= 8
            && !index[1..index.len() - 1].is_empty()
            && index[1..index.len() - 1]
                .bytes()
                .all(|byte| byte.is_ascii_digit())
            && !index[1..index.len() - 1].starts_with('0')
    })
}

fn direct_document_xpath(parent: &str, child: &str) -> bool {
    child.len() > parent.len()
        && child.starts_with(parent)
        && child[parent.len()..].starts_with('/')
        && !child[parent.len() + 1..].contains('/')
}

fn concrete_route_path(route: &str) -> bool {
    route.starts_with('/')
        && !route.contains(['*', '#', '?'])
        && !route.split('/').any(|segment| segment.starts_with(':'))
}

fn intrinsic_document_endpoint(element: &super::Element) -> bool {
    element.module.is_none()
        && element
            .tag
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
        && element
            .tag
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn inert_external_component(element: &super::Element) -> bool {
    element.module.is_some()
        && element.package.is_none()
        && element.role.is_none()
        && element.role_provenance.is_none()
        && element.prop_sources.is_empty()
        && element.props.is_empty()
        && element.class_evidence.is_none()
        && element.style.is_empty()
        && element.unresolved_style.is_empty()
        && element.unmodeled_style.is_empty()
        && element.generated_text.is_none()
        && element.generated_boxes.is_none()
        && element.children.len() == 1
}

fn static_element_chain<'a>(
    infos: &BTreeMap<&'a str, StaticNodeInfo<'a>>,
    root: &str,
    leaf: &'a str,
) -> Option<Vec<&'a str>> {
    let mut chain = vec![leaf];
    let mut current = leaf;
    while current != root {
        let info = infos.get(current)?;
        let parent = info.parent?;
        if infos.get(parent)?.kind != StaticNodeKind::Element {
            return None;
        }
        chain.push(parent);
        current = parent;
    }
    chain.reverse();
    Some(chain)
}

struct Check<'a> {
    model: &'a SourceModel,
    errors: Vec<ModelError>,
    files: BTreeSet<&'a str>,
    screens: BTreeSet<&'a str>,
    components: BTreeMap<&'a str, &'a Component>,
    schemas: BTreeSet<&'a str>,
    tokens: BTreeMap<&'a str, &'a StyleValue>,
    slot_ids: BTreeSet<&'a str>,
    nodes: HashMap<&'a str, NodeScope<'a>>,
    requested: Option<&'a str>,
    selected: Option<(&'a Component, &'a Node)>,
}

impl<'a> Check<'a> {
    fn new(model: &'a SourceModel) -> Self {
        Self {
            model,
            errors: Vec::new(),
            files: model.files.iter().map(|file| file.path.as_str()).collect(),
            screens: model
                .screens
                .iter()
                .map(|screen| screen.id.as_str())
                .collect(),
            components: model
                .components
                .iter()
                .map(|component| (component.id.as_str(), component))
                .collect(),
            schemas: model
                .item_schemas
                .iter()
                .map(|schema| schema.id.as_str())
                .collect(),
            tokens: model
                .tokens
                .iter()
                .map(|token| (token.id.as_str(), &token.value))
                .collect(),
            slot_ids: BTreeSet::new(),
            nodes: HashMap::new(),
            requested: None,
            selected: None,
        }
    }

    fn validated(mut self) -> Result<Self, Vec<ModelError>> {
        self.run();
        if self.errors.is_empty() {
            Ok(self)
        } else {
            Err(self.errors)
        }
    }

    fn error(&mut self, pointer: impl Into<String>, message: impl Into<String>) {
        self.errors.push(ModelError {
            pointer: pointer.into(),
            message: message.into(),
        });
    }

    fn non_empty(&mut self, pointer: impl Into<String>, value: &str) {
        if value.trim().is_empty() {
            self.error(pointer, "must not be empty");
        }
    }

    fn sorted<T>(&mut self, pointer: &str, items: &[T], key: impl Fn(&T) -> &str) {
        for (index, pair) in items.windows(2).enumerate() {
            if let [left, right] = pair
                && key(left) >= key(right)
            {
                let message = if key(left) == key(right) {
                    format!("duplicate identifier {:?}", key(right))
                } else {
                    format!("{:?} must sort after {:?}", key(left), key(right))
                };
                self.error(format!("{pointer}/{}", index + 1), message);
            }
        }
    }

    fn run(&mut self) {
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
                    if !matches!(language, Some(super::Language::Css | super::Language::Html)) {
                        self.error(path, "expected an archived CSS or HTML source");
                    } else if let Some(offset) = source.offset
                        && (!matches!(language, Some(super::Language::Html))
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
                if bytes > super::PageStyles::MAX_BYTES {
                    self.error(path, "page styles exceed the archive limit");
                }
                for (index, group) in pages.groups.iter().enumerate() {
                    if group.documents.is_empty()
                        || group.documents.iter().any(|file| {
                            !matches!(files.get(file.as_str()), Some(super::Language::Html))
                                || !owners.insert(file.as_str())
                        })
                    {
                        self.error(
                            path,
                            "expected unique HTML owners for every page style group",
                        );
                    }
                    let mut group_bytes = 0usize;
                    let mut bad_order = group.order.len() > super::PageStyles::MAX_SHEETS;
                    for id in &group.order {
                        match pages.sources.get(*id) {
                            Some(source) => {
                                group_bytes = group_bytes.saturating_add(source.css.len());
                                if matches!(
                                    files.get(source.file.as_str()),
                                    Some(super::Language::Html)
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
                    if group_bytes > super::PageStyles::MAX_BYTES {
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

    /// The checks every built CSS declaration meets, in a rule or in a keyframe block.
    fn built_declaration(&mut self, pointer: &str, declaration: &BuiltCssDeclaration) {
        self.non_empty(format!("{pointer}/cssProperty"), &declaration.css_property);
        if declaration.longhands.is_empty() {
            self.error(format!("{pointer}/longhands"), "must not be empty");
        }
        for (kind, values) in [
            ("longhands", &declaration.longhands),
            (
                "omittedLonghandResets",
                &declaration.omitted_longhand_resets,
            ),
        ] {
            for (at, longhand) in values.iter().enumerate() {
                let longhand_pointer = format!("{pointer}/{kind}/{at}");
                self.non_empty(
                    format!("{longhand_pointer}/cssProperty"),
                    &longhand.css_property,
                );
                self.style_value(&format!("{longhand_pointer}/value"), &longhand.value);
            }
        }
        self.non_empty(format!("{pointer}/from/text"), &declaration.from.text);
        self.location(
            &format!("{pointer}/from/location"),
            &declaration.from.location,
        );
    }

    fn location(&mut self, pointer: &str, location: &Location) {
        if !self.files.contains(location.file.as_str()) {
            self.error(
                format!("{pointer}/file"),
                format!("{:?} is not a file of the model", location.file),
            );
        }
        if location.line == 0 || location.column == 0 {
            self.error(pointer.to_owned(), "line and column are 1-based");
        }
        if location.start > location.end {
            self.error(pointer.to_owned(), "start must not be after end");
        }
    }

    fn type_ref(&mut self, pointer: &str, ty: &TypeRef) {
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

    fn length_expression(&mut self, pointer: &str, expression: &super::LengthExpressionNode) {
        use super::LengthExpressionNode as Node;
        match expression {
            Node::Dimension { value, .. } | Node::Number { value } => {
                if !value.is_finite() {
                    self.error(format!("{pointer}/value"), "must be a finite number");
                }
            }
            Node::Sum { terms } => {
                if terms.is_empty() {
                    self.error(format!("{pointer}/terms"), "must list at least one term");
                }
                for (index, term) in terms.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/terms/{index}"), term);
                }
            }
            Node::Negate { value } | Node::Invert { value } => {
                self.length_expression(&format!("{pointer}/value"), value);
            }
            Node::Product { factors } => {
                if factors.is_empty() {
                    self.error(
                        format!("{pointer}/factors"),
                        "must list at least one factor",
                    );
                }
                for (index, factor) in factors.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/factors/{index}"), factor);
                }
            }
            Node::Min { values } | Node::Max { values } => {
                if values.is_empty() {
                    self.error(format!("{pointer}/values"), "must list at least one value");
                }
                for (index, value) in values.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/values/{index}"), value);
                }
            }
            Node::Clamp {
                min,
                preferred,
                max,
            } => {
                self.length_expression(&format!("{pointer}/min"), min);
                self.length_expression(&format!("{pointer}/preferred"), preferred);
                self.length_expression(&format!("{pointer}/max"), max);
            }
            Node::Anchor {
                size,
                name,
                side,
                fallback,
            } => {
                if name.as_ref().is_some_and(|name| !name.starts_with("--")) {
                    self.error(format!("{pointer}/name"), "must be a dashed identifier");
                }
                if !super::anchor_side_valid(*size, side) {
                    self.error(format!("{pointer}/side"), format!("unknown side {side:?}"));
                }
                if let Some(fallback) = fallback {
                    self.length_expression(&format!("{pointer}/fallback"), fallback);
                }
            }
        }
    }

    fn style_value(&mut self, pointer: &str, value: &StyleValue) {
        match value {
            StyleValue::Length { value, .. } | StyleValue::Number { value } => {
                if !value.is_finite() {
                    self.error(format!("{pointer}/value"), "must be a finite number");
                }
            }
            StyleValue::Clamp {
                min,
                preferred,
                max,
            } => {
                for (name, length) in [("min", min), ("preferred", preferred), ("max", max)] {
                    if !length.value.is_finite() {
                        self.error(format!("{pointer}/{name}/value"), "must be a finite number");
                    }
                }
            }
            StyleValue::LengthExpression { expression } => {
                self.length_expression(&format!("{pointer}/expression"), expression);
            }
            StyleValue::BorderSpacing {
                horizontal,
                vertical,
            } => {
                self.length_expression(&format!("{pointer}/horizontal"), horizontal);
                self.length_expression(&format!("{pointer}/vertical"), vertical);
                for (axis, expression) in [("horizontal", horizontal), ("vertical", vertical)] {
                    if expression.contains_percentage() {
                        self.error(
                            format!("{pointer}/{axis}"),
                            "border-spacing lengths cannot be percentages",
                        );
                    }
                }
            }
            StyleValue::TextShadows { layers } => {
                if layers.len() > super::MAX_TEXT_SHADOWS {
                    self.error(format!("{pointer}/layers"), "too many text shadows");
                }
                for (index, layer) in layers.iter().enumerate() {
                    let at = format!("{pointer}/layers/{index}");
                    for (key, length) in [("x", &layer.x), ("y", &layer.y), ("blur", &layer.blur)] {
                        if !length.value.is_finite() || length.unit == super::LengthUnit::Percent {
                            self.error(
                                format!("{at}/{key}"),
                                "expected a finite non-percentage length",
                            );
                        }
                    }
                    if layer.blur.value < 0. {
                        self.error(format!("{at}/blur"), "blur cannot be negative");
                    }
                    if layer
                        .color
                        .as_ref()
                        .is_some_and(|color| !is_hex_color(color))
                    {
                        self.error(format!("{at}/color"), "must be #rrggbb or #rrggbbaa");
                    }
                }
            }
            StyleValue::Color { value, css } => {
                if !is_hex_color(value) {
                    self.error(format!("{pointer}/value"), "must be #rrggbb or #rrggbbaa");
                }
                if let Some(css) = css {
                    self.non_empty(format!("{pointer}/css"), css);
                }
            }
            StyleValue::Keyword { value } => self.non_empty(format!("{pointer}/value"), value),
            StyleValue::Tracks { tracks } => {
                if tracks.is_empty() {
                    self.error(format!("{pointer}/tracks"), "must list at least one track");
                }
                for (index, track) in tracks.iter().enumerate() {
                    self.grid_track(&format!("{pointer}/tracks/{index}"), track);
                }
            }
            StyleValue::GridAreas { rows } => {
                if let Err(reason) = super::grid_template_area_rects(rows) {
                    self.error(format!("{pointer}/rows"), reason);
                }
            }
            StyleValue::GridLine { name, index, span } => {
                if !super::is_valid_grid_line_name(name) {
                    self.error(
                        format!("{pointer}/name"),
                        "must be a valid CSS grid <custom-ident>",
                    );
                }
                if let Some(index) = *index {
                    if *span {
                        if index < 1 {
                            self.error(
                                format!("{pointer}/index"),
                                "named grid span count must be a positive integer",
                            );
                        }
                    } else if index == 0 {
                        self.error(
                            format!("{pointer}/index"),
                            "named grid line index must be a non-zero integer",
                        );
                    }
                }
            }
            StyleValue::Transforms { operations } => {
                if operations.is_empty() {
                    self.error(
                        format!("{pointer}/operations"),
                        "must list at least one operation",
                    );
                }
                for (index, operation) in operations.iter().enumerate() {
                    self.transform_operation(&format!("{pointer}/operations/{index}"), operation);
                }
            }
            StyleValue::FillLayers { layers } => {
                for (index, layer) in layers.iter().enumerate() {
                    self.fill_layer(&format!("{pointer}/layers/{index}"), layer);
                }
            }
            StyleValue::Filters { operations } => {
                for (index, operation) in operations.iter().enumerate() {
                    self.filter_operation(&format!("{pointer}/operations/{index}"), operation);
                }
            }
            StyleValue::Image {
                paint,
                intrinsic_width,
                intrinsic_height,
                intrinsic_ratio,
            } => {
                if matches!(paint, super::FillPaint::Solid { .. }) {
                    self.error(format!("{pointer}/paint"), "must be an image paint");
                }
                self.fill_layer(
                    &format!("{pointer}/paint"),
                    &super::FillLayer {
                        paint: paint.clone(),
                        size: None,
                        position: None,
                        repeat: None,
                        clip: None,
                        origin: None,
                        mode: None,
                        composite: None,
                        blend_mode: None,
                    },
                );
                for (name, value) in [
                    ("intrinsicWidth", intrinsic_width),
                    ("intrinsicHeight", intrinsic_height),
                ] {
                    if let Some(value) = value
                        && (!value.is_finite() || *value < 0.0)
                    {
                        self.error(
                            format!("{pointer}/{name}"),
                            "must be a finite non-negative number",
                        );
                    }
                }
                if let Some(ratio) = intrinsic_ratio
                    && (!ratio.is_finite() || *ratio <= 0.0)
                {
                    self.error(
                        format!("{pointer}/intrinsicRatio"),
                        "must be a finite positive number",
                    );
                }
            }
            StyleValue::ScrollbarColor {
                thumb,
                thumb_css,
                track,
                track_css,
            } => {
                for (name, value) in [("thumb", thumb), ("track", track)] {
                    if !is_hex_color(value) {
                        self.error(format!("{pointer}/{name}"), "must be #rrggbb or #rrggbbaa");
                    }
                }
                for (name, value) in [("thumbCss", thumb_css), ("trackCss", track_css)] {
                    if let Some(value) = value {
                        self.non_empty(format!("{pointer}/{name}"), value);
                    }
                }
            }
            StyleValue::ClipShape { clips } => {
                if clips.is_empty() {
                    self.error(
                        format!("{pointer}/clips"),
                        "must list at least one clip shape",
                    );
                }
                for (index, clip) in clips.iter().enumerate() {
                    self.clip_shape_clip(&format!("{pointer}/clips/{index}"), clip);
                }
            }
            StyleValue::FontFeatures { settings } => {
                if settings.is_empty() {
                    self.error(
                        format!("{pointer}/settings"),
                        "must list at least one feature setting",
                    );
                }
                for (index, setting) in settings.iter().enumerate() {
                    let setting_pointer = format!("{pointer}/settings/{index}");
                    if !is_opentype_tag(&setting.tag) {
                        self.error(
                            format!("{setting_pointer}/tag"),
                            "must be exactly four printable ASCII characters",
                        );
                    }
                    if index > 0 && settings[index - 1].tag >= setting.tag {
                        self.error(setting_pointer, "feature tags must be sorted and unique");
                    }
                }
            }
            StyleValue::FontVariationAxes { axes } => {
                if axes.is_empty() {
                    self.error(
                        format!("{pointer}/axes"),
                        "must list at least one variation axis",
                    );
                }
                for (index, axis) in axes.iter().enumerate() {
                    let axis_pointer = format!("{pointer}/axes/{index}");
                    if !is_opentype_tag(&axis.tag) {
                        self.error(
                            format!("{axis_pointer}/tag"),
                            "must be exactly four printable ASCII characters",
                        );
                    }
                    if !axis.value.is_finite() {
                        self.error(format!("{axis_pointer}/value"), "must be a finite number");
                    }
                    if index > 0 && axes[index - 1].tag >= axis.tag {
                        self.error(
                            axis_pointer,
                            "variation axis tags must be sorted and unique",
                        );
                    }
                }
            }
            StyleValue::DashPattern { dashes } => {
                if dashes.is_empty() {
                    self.error(
                        format!("{pointer}/dashes"),
                        "must list at least one dash length",
                    );
                }
                for (index, dash) in dashes.iter().enumerate() {
                    self.clip_length(&format!("{pointer}/dashes/{index}"), dash, true);
                }
            }
            StyleValue::Reflection { offset, mask, .. } => {
                if !offset.value.is_finite() {
                    self.error(format!("{pointer}/offset/value"), "must be a finite number");
                }
                if let Some(mask) = mask {
                    if !matches!(**mask, StyleValue::NineSlice { .. }) {
                        self.error(format!("{pointer}/mask"), "must be a nine-slice value");
                    }
                    self.style_value(&format!("{pointer}/mask"), mask);
                }
            }
            StyleValue::NineSlice {
                source,
                slice,
                width,
                outset,
                ..
            } => {
                if matches!(source, super::FillPaint::Solid { .. }) {
                    self.error(format!("{pointer}/source"), "must be an image paint");
                }
                self.fill_layer(
                    &format!("{pointer}/source"),
                    &super::FillLayer {
                        paint: source.clone(),
                        size: None,
                        position: None,
                        repeat: None,
                        clip: None,
                        origin: None,
                        mode: None,
                        composite: None,
                        blend_mode: None,
                    },
                );
                // CSS Backgrounds 3 §5.2-§5.4: no amount is negative; slices are numbers or
                // percentages, outsets are numbers or absolute lengths, and only a width may
                // be `auto`.
                for (name, edges, percent, auto) in [
                    ("slice", slice, true, false),
                    ("width", width, true, true),
                    ("outset", outset, false, false),
                ] {
                    let at = format!("{pointer}/{name}");
                    self.nine_slice_edges(&at, edges, percent, auto, name == "slice");
                }
            }
            StyleValue::ImageSlice { slice, .. } => {
                self.nine_slice_edges(&format!("{pointer}/slice"), slice, true, false, true);
            }
            StyleValue::Position { x, y } => {
                self.fill_position(
                    &format!("{pointer}/position"),
                    &super::FillPosition {
                        x: x.clone(),
                        y: y.clone(),
                    },
                );
            }
            StyleValue::Token { resolved, .. } => {
                if let Some(resolved) = resolved {
                    if let StyleValue::Token { .. } = resolved.as_ref() {
                        self.error(format!("{pointer}/resolved"), "must be a final value");
                    }
                    self.style_value(&format!("{pointer}/resolved"), resolved);
                }
            }
            StyleValue::Unresolved {
                text,
                reason,
                refinement,
            } => {
                self.non_empty(format!("{pointer}/text"), text);
                self.non_empty(format!("{pointer}/reason"), reason);
                if let Some(refinement) = refinement {
                    if matches!(
                        refinement.as_ref(),
                        StyleValue::Token { .. } | StyleValue::Unresolved { .. }
                    ) {
                        self.error(
                            format!("{pointer}/refinement"),
                            "must be a final typed value",
                        );
                    } else {
                        self.style_value(&format!("{pointer}/refinement"), refinement);
                    }
                }
            }
        }
    }

    fn drawing(&mut self, pointer: &str, drawing: &super::Drawing) {
        if let Some(at) = drawing.first_non_finite() {
            self.error(format!("{pointer}{at}"), "a drawing number must be finite");
        }
        if let Some((at, message)) = drawing.first_invalid() {
            self.error(format!("{pointer}{at}"), message);
        }
    }

    fn list_marker(&mut self, pointer: &str, marker: &super::ListMarker) {
        match &marker.position {
            super::ListMarkerPosition::Inside | super::ListMarkerPosition::Outside => {}
            super::ListMarkerPosition::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/position/reason"), reason);
            }
        }
        match &marker.content {
            super::ListMarkerContent::None => {}
            super::ListMarkerContent::Text {
                text,
                counter_style,
            } => {
                if text.len() > 512 || text.contains('\0') {
                    self.error(format!("{pointer}/content/text"), "invalid marker text");
                }
                if counter_style
                    .as_ref()
                    .is_some_and(|style| style.is_empty() || style.len() > 64)
                {
                    self.error(
                        format!("{pointer}/content/counterStyle"),
                        "invalid counter style name",
                    );
                }
            }
            super::ListMarkerContent::Image { image, .. } => {
                if !matches!(image.as_ref(), StyleValue::Image { .. }) {
                    self.error(
                        format!("{pointer}/content/image"),
                        "must be an image style value",
                    );
                }
                self.style_value(&format!("{pointer}/content/image"), image);
            }
            super::ListMarkerContent::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/content/reason"), reason);
            }
        }
        match &marker.font {
            super::ListMarkerFont::Resolved(font) => {
                for (name, value) in [
                    ("family", &font.family),
                    ("size", &font.size),
                    ("weight", &font.weight),
                    ("style", &font.style),
                    ("letterSpacing", &font.letter_spacing),
                    ("lineHeight", &font.line_height),
                    ("whiteSpace", &font.white_space),
                    ("textTransform", &font.text_transform),
                    ("variantNumeric", &font.variant_numeric),
                ] {
                    self.style_value(&format!("{pointer}/font/{name}"), value);
                }
            }
            super::ListMarkerFont::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/font/reason"), reason);
            }
        }
        if let Some(color) = &marker.color {
            self.style_value(&format!("{pointer}/color"), color);
        }
        self.location(&format!("{pointer}/location"), &marker.location);
    }

    fn filter_operation(&mut self, pointer: &str, operation: &super::FilterOperation) {
        use super::FilterOperation as F;
        match operation {
            F::Brightness { amount }
            | F::Contrast { amount }
            | F::Grayscale { amount }
            | F::Invert { amount }
            | F::Opacity { amount }
            | F::Saturate { amount }
            | F::Sepia { amount } => {
                if !amount.is_finite() || *amount < 0.0 {
                    self.error(
                        format!("{pointer}/amount"),
                        "must be a finite non-negative number",
                    );
                }
                // Filter Effects 1 clamps these amounts to 100% at computed-value time.
                if matches!(
                    operation,
                    F::Grayscale { .. } | F::Invert { .. } | F::Opacity { .. } | F::Sepia { .. }
                ) && *amount > 1.0
                {
                    self.error(format!("{pointer}/amount"), "must be at most 1");
                }
            }
            F::HueRotate { degrees } => {
                if !degrees.is_finite() {
                    self.error(format!("{pointer}/degrees"), "must be a finite number");
                }
            }
            F::Blur { radius } => {
                if !radius.value.is_finite() || radius.value < 0.0 {
                    self.error(
                        format!("{pointer}/radius/value"),
                        "must be a finite non-negative number",
                    );
                }
                if radius.unit == super::LengthUnit::Percent {
                    self.error(format!("{pointer}/radius/unit"), "must not be a percentage");
                }
            }
            F::DropShadow { x, y, blur, color } => {
                for (name, length) in [("x", x), ("y", y), ("blur", blur)] {
                    if !length.value.is_finite() || name == "blur" && length.value < 0.0 {
                        self.error(format!("{pointer}/{name}/value"), "must be a finite number");
                    }
                    if length.unit == super::LengthUnit::Percent {
                        self.error(format!("{pointer}/{name}/unit"), "must not be a percentage");
                    }
                }
                if let Some(color) = color
                    && !is_hex_color(color)
                {
                    self.error(format!("{pointer}/color"), "must be #rrggbb or #rrggbbaa");
                }
            }
        }
    }

    fn fill_layer(&mut self, pointer: &str, layer: &super::FillLayer) {
        use super::{FillImageReference, FillPaint, FillSize};
        let paint_pointer = format!("{pointer}/paint");
        let validate_stops = |check: &mut Self, pointer: String, stops: &[super::FillColorStop]| {
            if stops.len() < 2 {
                check.error(
                    format!("{pointer}/stops"),
                    "must list at least two colour stops",
                );
            }
            for (index, stop) in stops.iter().enumerate() {
                let stop_pointer = format!("{pointer}/stops/{index}");
                if !is_hex_color(&stop.color) {
                    check.error(
                        format!("{stop_pointer}/color"),
                        "must be #rrggbb or #rrggbbaa",
                    );
                }
                for (name, length) in [
                    ("start", &stop.start),
                    ("end", &stop.end),
                    ("hint", &stop.hint),
                ] {
                    if let Some(length) = length
                        && !length.value.is_finite()
                    {
                        check.error(
                            format!("{stop_pointer}/{name}/value"),
                            "must be a finite number",
                        );
                    }
                }
            }
        };
        match &layer.paint {
            FillPaint::Solid { color } => {
                if !is_hex_color(color) {
                    self.error(
                        format!("{paint_pointer}/color"),
                        "must be #rrggbb or #rrggbbaa",
                    );
                }
            }
            FillPaint::LinearGradient { angle, stops, .. } => {
                if !angle.is_finite() {
                    self.error(format!("{paint_pointer}/angle"), "must be a finite number");
                }
                validate_stops(self, paint_pointer, stops);
            }
            FillPaint::RadialGradient {
                radius,
                center,
                stops,
                ..
            } => {
                if let Some(radius) = radius {
                    for (axis, length) in [("x", &radius.x), ("y", &radius.y)] {
                        if !length.value.is_finite() || length.value < 0.0 {
                            self.error(
                                format!("{paint_pointer}/radius/{axis}/value"),
                                "must be a finite non-negative number",
                            );
                        }
                    }
                }
                self.fill_position(&format!("{paint_pointer}/center"), center);
                validate_stops(self, paint_pointer, stops);
            }
            FillPaint::ConicGradient {
                from_angle,
                center,
                stops,
                ..
            } => {
                if !from_angle.is_finite() {
                    self.error(
                        format!("{paint_pointer}/fromAngle"),
                        "must be a finite number",
                    );
                }
                self.fill_position(&format!("{paint_pointer}/center"), center);
                validate_stops(self, paint_pointer, stops);
            }
            FillPaint::Image { reference } => match reference {
                FillImageReference::Project { path } => {
                    if !is_relative_path(path) {
                        self.error(
                            format!("{paint_pointer}/reference/path"),
                            "must be a project-relative path",
                        );
                    }
                }
                FillImageReference::Asset {
                    asset,
                    sha256,
                    bytes,
                } => {
                    if !is_sha256(sha256) {
                        self.error(
                            format!("{paint_pointer}/reference/sha256"),
                            "must be lowercase hex SHA-256",
                        );
                    }
                    let expected = format!("asset-{sha256}");
                    if !asset.starts_with(&expected) || *bytes == 0 || *bytes > 8 * 1024 * 1024 {
                        self.error(
                            format!("{paint_pointer}/reference/asset"),
                            "must be the bounded content-addressed image asset",
                        );
                    }
                }
                FillImageReference::External { url } => {
                    if !(url.starts_with("https://") || url.starts_with("http://")) {
                        self.error(
                            format!("{paint_pointer}/reference/url"),
                            "must be an HTTP URL",
                        );
                    }
                }
            },
        }
        if let Some(size) = &layer.size
            && let FillSize::Explicit { width, height } = size
        {
            if width.is_none() && height.is_none() {
                self.error(
                    format!("{pointer}/size"),
                    "explicit size needs at least one axis",
                );
            }
            for (name, length) in [("width", width), ("height", height)] {
                if let Some(length) = length
                    && (!length.value.is_finite() || length.value < 0.0)
                {
                    self.error(
                        format!("{pointer}/size/{name}/value"),
                        "must be a finite non-negative number",
                    );
                }
            }
        }
        if let Some(position) = &layer.position {
            self.fill_position(&format!("{pointer}/position"), position);
        }
    }

    fn fill_position(&mut self, pointer: &str, position: &super::FillPosition) {
        for (axis, value) in [("x", &position.x), ("y", &position.y)] {
            if !value.alignment.is_finite() {
                self.error(
                    format!("{pointer}/{axis}/alignment"),
                    "must be a finite number",
                );
            }
            if let Some(offset) = &value.offset
                && !offset.value.is_finite()
            {
                self.error(
                    format!("{pointer}/{axis}/offset/value"),
                    "must be a finite number",
                );
            }
        }
    }

    fn grid_track(&mut self, pointer: &str, track: &GridTrack) {
        match track {
            GridTrack::Length(length) => {
                if !length.value.is_finite() {
                    self.error(format!("{pointer}/value"), "must be a finite number");
                }
            }
            GridTrack::Fraction(fraction) => {
                if !fraction.fr.is_finite() {
                    self.error(format!("{pointer}/fr"), "must be a finite number");
                }
            }
            GridTrack::Keyword(_) => {}
            GridTrack::MinMax(minmax) => {
                self.grid_track(&format!("{pointer}/min"), &minmax.min);
                self.grid_track(&format!("{pointer}/max"), &minmax.max);
            }
        }
    }

    fn transform_operation(&mut self, pointer: &str, operation: &TransformOperation) {
        match operation {
            TransformOperation::Translate(translate) => {
                for (axis, length) in [("x", &translate.translate.x), ("y", &translate.translate.y)]
                {
                    if !length.value.is_finite() {
                        self.error(
                            format!("{pointer}/translate/{axis}/value"),
                            "must be a finite number",
                        );
                    }
                }
            }
            TransformOperation::Scale(scale) => {
                for (axis, value) in [("x", scale.scale.x), ("y", scale.scale.y)] {
                    if !value.is_finite() {
                        self.error(format!("{pointer}/scale/{axis}"), "must be a finite number");
                    }
                }
            }
            TransformOperation::Rotate(rotate) => {
                if !rotate.rotate.degrees.is_finite() {
                    self.error(
                        format!("{pointer}/rotate/degrees"),
                        "must be a finite number",
                    );
                }
            }
            TransformOperation::Skew(skew) => {
                self.finite_numbers(
                    &format!("{pointer}/skew"),
                    &[("x", skew.skew.x), ("y", skew.skew.y)],
                );
            }
            TransformOperation::Matrix(matrix) => {
                let m = &matrix.matrix;
                self.finite_numbers(
                    &format!("{pointer}/matrix"),
                    &[
                        ("a", m.a),
                        ("b", m.b),
                        ("c", m.c),
                        ("d", m.d),
                        ("e", m.e),
                        ("f", m.f),
                    ],
                );
            }
            TransformOperation::Rotate3d(rotate) => {
                let r = &rotate.rotate3d;
                self.finite_numbers(
                    &format!("{pointer}/rotate3d"),
                    &[("x", r.x), ("y", r.y), ("z", r.z), ("degrees", r.degrees)],
                );
            }
            TransformOperation::Perspective(perspective) => {
                if let Some(distance) = &perspective.perspective.distance
                    && (!distance.value.is_finite() || distance.value < 0.0)
                {
                    self.error(
                        format!("{pointer}/perspective/distance/value"),
                        "must be a finite nonnegative number",
                    );
                }
            }
            TransformOperation::Matrix3d(matrix) => {
                if matrix.matrix3d.len() != 16 || !matrix.matrix3d.iter().all(|v| v.is_finite()) {
                    self.error(format!("{pointer}/matrix3d"), "must list 16 finite numbers");
                }
            }
            TransformOperation::Offset(_) => {}
        }
        if let TransformOperation::Translate(translate) = operation
            && let Some(z) = &translate.translate.z
            && (!z.value.is_finite() || z.unit == super::LengthUnit::Percent)
        {
            self.error(
                format!("{pointer}/translate/z"),
                "must be a finite length without percentages",
            );
        }
        if let TransformOperation::Scale(scale) = operation
            && scale.scale.z.is_some_and(|z| !z.is_finite())
        {
            self.error(format!("{pointer}/scale/z"), "must be a finite number");
        }
    }

    fn finite_numbers(&mut self, pointer: &str, values: &[(&str, f64)]) {
        for (name, value) in values {
            if !value.is_finite() {
                self.error(format!("{pointer}/{name}"), "must be a finite number");
            }
        }
    }

    /// The four amounts of a nine-slice cut, width or outset (CSS Backgrounds 3 §5.2-§5.4):
    /// no amount is negative, a slice length is a percentage, and only a width may be `auto`.
    fn nine_slice_edges(
        &mut self,
        pointer: &str,
        edges: &super::NineSliceEdges,
        percent: bool,
        auto: bool,
        slice: bool,
    ) {
        for (side, amount) in ["top", "right", "bottom", "left"].iter().zip(edges.iter()) {
            let at = format!("{pointer}/{side}");
            match amount {
                super::NineSliceAmount::Number(value) => {
                    if !value.is_finite() || *value < 0.0 {
                        self.error(at, "must be a finite nonnegative number");
                    }
                }
                super::NineSliceAmount::Length(length) => {
                    self.clip_length(&at, length, true);
                    let is_percent = length.unit == super::LengthUnit::Percent;
                    if slice && !is_percent {
                        self.error(at, "a slice length must be a percentage");
                    } else if is_percent && !percent {
                        self.error(at, "must not be a percentage");
                    }
                }
                super::NineSliceAmount::Keyword(super::NineSliceKeyword::Auto) => {
                    if !auto {
                        self.error(at, "only a width may be auto");
                    }
                }
            }
        }
    }

    fn clip_length(&mut self, pointer: &str, length: &super::Length, nonnegative: bool) {
        if !length.value.is_finite() {
            self.error(format!("{pointer}/value"), "must be a finite number");
        }
        if nonnegative && length.value < 0.0 {
            self.error(format!("{pointer}/value"), "must not be negative");
        }
    }

    fn clip_shape_corners(&mut self, pointer: &str, corners: &super::ClipShapeCorners) {
        for (name, corner) in [
            ("topLeft", &corners.top_left),
            ("topRight", &corners.top_right),
            ("bottomRight", &corners.bottom_right),
            ("bottomLeft", &corners.bottom_left),
        ] {
            for (axis, length) in [("x", &corner.x), ("y", &corner.y)] {
                self.clip_length(&format!("{pointer}/{name}/{axis}"), length, false);
            }
        }
    }

    fn clip_shape_center(&mut self, pointer: &str, center: &super::ClipShapeCenter) {
        for (axis, value) in [("x", &center.x), ("y", &center.y)] {
            if !value.alignment.is_finite() {
                self.error(
                    format!("{pointer}/{axis}/alignment"),
                    "must be a finite number",
                );
            }
            if let Some(offset) = &value.offset {
                self.clip_length(&format!("{pointer}/{axis}/offset"), offset, false);
            }
        }
    }

    fn clip_shape_radius(&mut self, pointer: &str, radius: &super::ClipShapeRadius) {
        if let super::ClipShapeRadius::Length(length) = radius {
            self.clip_length(pointer, length, true);
        }
    }

    fn clip_shape_clip(&mut self, pointer: &str, clip: &super::ClipShapeClip) {
        let shape_pointer = format!("{pointer}/shape");
        match &clip.shape {
            super::ClipShape::Inset(inset) => {
                for (name, length) in [
                    ("top", &inset.inset.top),
                    ("right", &inset.inset.right),
                    ("bottom", &inset.inset.bottom),
                    ("left", &inset.inset.left),
                ] {
                    self.clip_length(&format!("{shape_pointer}/inset/{name}"), length, false);
                }
                if let Some(round) = &inset.inset.round {
                    self.clip_shape_corners(&format!("{shape_pointer}/inset/round"), round);
                }
            }
            super::ClipShape::Xywh(xywh) => {
                for (name, length, nonnegative) in [
                    ("x", &xywh.xywh.x, false),
                    ("y", &xywh.xywh.y, false),
                    ("width", &xywh.xywh.width, true),
                    ("height", &xywh.xywh.height, true),
                ] {
                    self.clip_length(&format!("{shape_pointer}/xywh/{name}"), length, nonnegative);
                }
                if let Some(round) = &xywh.xywh.round {
                    self.clip_shape_corners(&format!("{shape_pointer}/xywh/round"), round);
                }
            }
            super::ClipShape::Rect(rect) => {
                for (name, edge) in [
                    ("top", &rect.rect.top),
                    ("right", &rect.rect.right),
                    ("bottom", &rect.rect.bottom),
                    ("left", &rect.rect.left),
                ] {
                    if let super::ClipShapeRectEdge::Length(length) = edge {
                        self.clip_length(&format!("{shape_pointer}/rect/{name}"), length, false);
                    }
                }
                if let Some(round) = &rect.rect.round {
                    self.clip_shape_corners(&format!("{shape_pointer}/rect/round"), round);
                }
            }
            super::ClipShape::Circle(circle) => {
                if let Some(radius) = &circle.circle.radius {
                    self.clip_shape_radius(&format!("{shape_pointer}/circle/radius"), radius);
                }
                if let Some(center) = &circle.circle.center {
                    self.clip_shape_center(&format!("{shape_pointer}/circle/center"), center);
                }
            }
            super::ClipShape::Ellipse(ellipse) => {
                for (name, radius) in [
                    ("radiusX", &ellipse.ellipse.radius_x),
                    ("radiusY", &ellipse.ellipse.radius_y),
                ] {
                    if let Some(radius) = radius {
                        self.clip_shape_radius(&format!("{shape_pointer}/ellipse/{name}"), radius);
                    }
                }
                if let Some(center) = &ellipse.ellipse.center {
                    self.clip_shape_center(&format!("{shape_pointer}/ellipse/center"), center);
                }
            }
            super::ClipShape::Box(_) => {}
            super::ClipShape::Path(path) => {
                for (index, segment) in path.path.segments.iter().enumerate() {
                    let numbers = super::path_segment_numbers(segment);
                    let named: Vec<(&str, f64)> = numbers.iter().map(|(n, v)| (*n, *v)).collect();
                    self.finite_numbers(&format!("{shape_pointer}/path/segments/{index}"), &named);
                }
                if !matches!(
                    path.path.segments.first(),
                    None | Some(super::PathSegment::Move { .. })
                ) {
                    self.error(
                        format!("{shape_pointer}/path/segments/0"),
                        "must start with a move",
                    );
                }
            }
            super::ClipShape::BoxPath(path) => {
                for (index, segment) in path.box_path.segments.iter().enumerate() {
                    let pointer = format!("{shape_pointer}/boxPath/segments/{index}");
                    for (length, _) in segment.lengths() {
                        self.finite_numbers(&pointer, &[("value", length.value)]);
                    }
                    if let super::BoxPathSegment::Arc { rotation, .. } = segment {
                        self.finite_numbers(&pointer, &[("rotation", *rotation)]);
                    }
                }
                if !matches!(
                    path.box_path.segments.first(),
                    None | Some(super::BoxPathSegment::Move { .. })
                ) {
                    self.error(
                        format!("{shape_pointer}/boxPath/segments/0"),
                        "must start with a move",
                    );
                }
            }
            super::ClipShape::Ray(ray) => {
                self.finite_numbers(&format!("{shape_pointer}/ray"), &[("angle", ray.ray.angle)]);
                if let Some(center) = &ray.ray.center {
                    self.clip_shape_center(&format!("{shape_pointer}/ray/center"), center);
                }
            }
            super::ClipShape::Polygon(polygon) => {
                if polygon.polygon.points.is_empty() {
                    self.error(
                        format!("{shape_pointer}/polygon/points"),
                        "must list at least one vertex",
                    );
                }
                for (index, point) in polygon.polygon.points.iter().enumerate() {
                    for (axis, length) in [("x", &point.x), ("y", &point.y)] {
                        self.clip_length(
                            &format!("{shape_pointer}/polygon/points/{index}/{axis}"),
                            length,
                            false,
                        );
                    }
                }
                if let Some(round) = &polygon.polygon.round {
                    self.clip_length(&format!("{shape_pointer}/polygon/round"), round, false);
                }
            }
        }
    }

    fn built_css_cascade(&mut self, cascade: &super::BuiltCssCascade) {
        if let Some(baseline) = &cascade.support_baseline {
            self.non_empty(
                "/builtCssCascade/supportBaseline/dataVersion",
                &baseline.data_version,
            );
        }
        if cascade.version != 1 {
            self.error(
                "/builtCssCascade/version",
                format!("unsupported built-CSS cascade version {}", cascade.version),
            );
        }
        for (index, keyframes) in cascade.keyframes.iter().enumerate() {
            let pointer = format!("/builtCssCascade/keyframes/{index}");
            self.non_empty(format!("{pointer}/name"), &keyframes.name);
            self.location(&format!("{pointer}/location"), &keyframes.location);
            if let Some(start) = &keyframes.unconditional_start_translation
                && (keyframes.properties_unknown
                    || !keyframes.properties.iter().any(|p| p == "transform")
                    || start.z.is_some()
                    || [&start.x, &start.y].iter().any(|axis| {
                        !matches!(axis.unit, super::LengthUnit::Px | super::LengthUnit::Rem)
                            || !axis.value.is_finite()
                    }))
            {
                self.error(
                    format!("{pointer}/unconditionalStartTranslation"),
                    "a start translation requires known transform writes, finite px or rem axes and no depth",
                );
            }
            if let Some(end) = &keyframes.unconditional_end_translation
                && (keyframes.properties_unknown
                    || !keyframes.properties.iter().any(|p| p == "transform")
                    || end.z.is_some()
                    || [&end.x, &end.y]
                        .iter()
                        .any(|axis| axis.unit != super::LengthUnit::Px || !axis.value.is_finite()))
            {
                self.error(
                    format!("{pointer}/unconditionalEndTranslation"),
                    "an endpoint requires known transform writes, finite px axes and no depth",
                );
            }
            for (at, frame) in keyframes.frames.iter().enumerate() {
                if frame.offsets.is_empty()
                    || frame
                        .offsets
                        .iter()
                        .any(|offset| !(0.0..=1.0).contains(offset))
                {
                    self.error(
                        format!("{pointer}/frames/{at}/offsets"),
                        "keyframe offsets are fractions in [0, 1]",
                    );
                }
                // Settled expansion copies these into element styles, so they meet the
                // same rules as the declarations of a style rule.
                for (index, declaration) in frame.declarations.iter().enumerate() {
                    self.built_declaration(
                        &format!("{pointer}/frames/{at}/declarations/{index}"),
                        declaration,
                    );
                }
            }
            for (at, property) in keyframes.properties.iter().enumerate() {
                let property_pointer = format!("{pointer}/properties/{at}");
                self.non_empty(&property_pointer, property);
                if at > 0 && keyframes.properties[at - 1] >= *property {
                    self.error(
                        &property_pointer,
                        "keyframe properties must be sorted and unique",
                    );
                }
            }
        }
        self.sorted("/builtCssCascade/rules", &cascade.rules, |rule| &rule.id);
        self.sorted(
            "/builtCssCascade/candidateSets",
            &cascade.candidate_sets,
            |set| &set.id,
        );
        let mut layer_names = BTreeSet::new();
        for (index, layer) in cascade.layers.iter().enumerate() {
            let pointer = format!("/builtCssCascade/layers/{index}");
            self.non_empty(format!("{pointer}/name"), &layer.name);
            if !layer_names.insert(layer.name.as_str()) {
                self.error(format!("{pointer}/name"), "duplicate cascade layer");
            }
        }
        let mut all_limits = BTreeSet::new();
        let mut rule_ids = BTreeSet::new();
        for (index, rule) in cascade.rules.iter().enumerate() {
            let pointer = format!("/builtCssCascade/rules/{index}");
            self.non_empty(format!("{pointer}/id"), &rule.id);
            rule_ids.insert(rule.id.as_str());
            self.non_empty(format!("{pointer}/selector"), &rule.selector);
            if rule.selector_ast.compounds.is_empty() && !rule.selector_ast.parse_error {
                self.error(
                    format!("{pointer}/selectorAst/compounds"),
                    "must contain at least one compound",
                );
            }
            if !rule.selector_ast.compounds.is_empty()
                && rule.selector_ast.combinators.len() + 1 != rule.selector_ast.compounds.len()
            {
                self.error(
                    format!("{pointer}/selectorAst/combinators"),
                    "must connect every pair of compounds",
                );
            }
            if let Some(layer) = &rule.layer
                && !layer_names.contains(layer.as_str())
            {
                self.error(
                    format!("{pointer}/layer"),
                    format!("unknown cascade layer {layer:?}"),
                );
            }
            for (at, when) in rule.when.iter().enumerate() {
                let when_pointer = format!("{pointer}/when/{at}");
                self.non_empty(format!("{when_pointer}/query"), &when.query);
                for (name, length) in [("minWidth", &when.min_width), ("maxWidth", &when.max_width)]
                {
                    if let Some(length) = length
                        && (!length.value.is_finite() || length.value < 0.)
                    {
                        self.error(
                            format!("{when_pointer}/{name}/value"),
                            "must be a finite nonnegative number",
                        );
                    }
                }
                for (feature_at, feature) in when.boolean_features.iter().enumerate() {
                    self.non_empty(
                        format!("{when_pointer}/booleanFeatures/{feature_at}"),
                        feature,
                    );
                }
                for (limit_at, limit) in when.unsupported.iter().enumerate() {
                    self.non_empty(format!("{when_pointer}/unsupported/{limit_at}"), limit);
                }
            }
            for (at, limit) in rule.match_limits.iter().enumerate() {
                self.non_empty(format!("{pointer}/matchLimits/{at}"), limit);
                all_limits.insert(limit.as_str());
            }
            if rule.declarations.is_empty() {
                self.error(format!("{pointer}/declarations"), "must not be empty");
            }
            for (at, declaration) in rule.declarations.iter().enumerate() {
                let declaration_pointer = format!("{pointer}/declarations/{at}");
                if declaration.important != rule.important {
                    self.error(
                        format!("{declaration_pointer}/important"),
                        "must match the logical rule importance",
                    );
                }
                self.built_declaration(&declaration_pointer, declaration);
            }
        }
        for (index, registration) in cascade.registered_properties.iter().enumerate() {
            let pointer = format!("/builtCssCascade/registeredProperties/{index}");
            if !registration.name.starts_with("--") || registration.name.len() <= 2 {
                self.error(
                    format!("{pointer}/name"),
                    "must be a non-empty CSS custom property name",
                );
            }
            self.non_empty(format!("{pointer}/syntax"), &registration.syntax);
            self.location(&format!("{pointer}/location"), &registration.location);
            if registration.syntax != "*"
                && registration
                    .initial_value
                    .as_deref()
                    .is_none_or(str::is_empty)
            {
                self.error(
                    format!("{pointer}/initialValue"),
                    "non-universal registrations require an initial value",
                );
            }
        }
        let mut set_contents = BTreeSet::new();
        for (index, set) in cascade.candidate_sets.iter().enumerate() {
            let pointer = format!("/builtCssCascade/candidateSets/{index}");
            self.non_empty(format!("{pointer}/id"), &set.id);
            if set.rule_ids.is_empty() {
                self.error(
                    format!("{pointer}/ruleIds"),
                    "must list at least one candidate rule",
                );
            }
            let content: Vec<&str> = set.rule_ids.iter().map(String::as_str).collect();
            if !set_contents.insert(content) {
                self.error(
                    format!("{pointer}/ruleIds"),
                    "duplicate interned candidate set",
                );
            }
            let mut within = BTreeSet::new();
            for (at, id) in set.rule_ids.iter().enumerate() {
                let id_pointer = format!("{pointer}/ruleIds/{at}");
                self.non_empty(&id_pointer, id);
                if !within.insert(id.as_str()) {
                    self.error(&id_pointer, format!("duplicate candidate rule {id:?}"));
                }
                if !rule_ids.contains(id.as_str()) {
                    self.error(
                        &id_pointer,
                        format!("unknown built-CSS cascade rule {id:?}"),
                    );
                }
            }
        }
        for (index, sheet) in cascade.unknown_sheets.iter().enumerate() {
            let pointer = format!("/builtCssCascade/unknownSheets/{index}");
            self.non_empty(format!("{pointer}/reason"), &sheet.reason);
            if let Some(href) = &sheet.href {
                self.non_empty(format!("{pointer}/href"), href);
            }
            if index > 0 && cascade.unknown_sheets[index - 1].position >= sheet.position {
                self.error(
                    format!("{pointer}/position"),
                    "unknown sheets must be in strictly increasing document order",
                );
            }
        }
        let listed: BTreeSet<_> = cascade
            .match_limits
            .iter()
            .map(|limit| limit.as_str())
            .collect();
        for limit in all_limits {
            if !listed.contains(limit) {
                self.error(
                    "/builtCssCascade/matchLimits",
                    format!("missing rule match limit {limit:?}"),
                );
            }
        }
    }

    fn document_ancestry(&mut self) {
        let model = self.model;
        let files: BTreeMap<&str, &str> = model
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.sha256.as_str()))
            .collect();
        let mut infos_by_component = BTreeMap::new();
        for component in &model.components {
            let mut infos = BTreeMap::new();
            retain_static_node(&component.root, None, &mut infos);
            infos_by_component.insert(component.id.as_str(), infos);
        }
        let mut prior_key: Option<(String, String, String)> = None;
        for (index, proof) in model.document_ancestry.iter().enumerate() {
            let pointer = format!("/documentAncestry/{index}");
            self.document_ancestry_proof(
                &pointer,
                proof,
                &files,
                &infos_by_component,
                &mut prior_key,
            );
        }
    }

    fn document_ancestry_proof(
        &mut self,
        pointer: &str,
        proof: &DocumentAncestryProof,
        files: &BTreeMap<&str, &str>,
        infos_by_component: &BTreeMap<&str, BTreeMap<&str, StaticNodeInfo<'_>>>,
        prior_key: &mut Option<(String, String, String)>,
    ) {
        if !app_relative_path(&proof.app) {
            self.error(
                format!("{pointer}/app"),
                "invalid project-relative app path",
            );
        }
        if !concrete_route_path(&proof.route) {
            self.error(
                format!("{pointer}/route"),
                "route must be a concrete route path starting with `/`",
            );
        }
        self.non_empty(format!("{pointer}/initialState"), &proof.initial_state);
        if !schema_relative_path(&proof.output) {
            self.error(
                format!("{pointer}/output"),
                "invalid project-relative output path",
            );
        }
        if !lowercase_sha256(&proof.document_sha256) {
            self.error(
                format!("{pointer}/documentSha256"),
                "expected a lowercase SHA-256 hex digest",
            );
        }
        if !lowercase_sha256(&proof.build.id_sha256) {
            self.error(
                format!("{pointer}/build/idSha256"),
                "expected a lowercase SHA-256 hex digest",
            );
        }
        if !lowercase_sha256(&proof.build.mapping_sha256) {
            self.error(
                format!("{pointer}/build/mappingSha256"),
                "expected a lowercase SHA-256 hex digest",
            );
        }
        for (input_index, input) in proof.build.inputs.iter().enumerate() {
            let input_pointer = format!("{pointer}/build/inputs/{input_index}");
            if !schema_relative_path(&input.path) {
                self.error(
                    format!("{input_pointer}/path"),
                    "invalid project-relative input path",
                );
            }
            if !lowercase_sha256(&input.sha256) {
                self.error(
                    format!("{input_pointer}/sha256"),
                    "expected a lowercase SHA-256 hex digest",
                );
            }
            match files.get(input.path.as_str()) {
                Some(sha256) if *sha256 == input.sha256 => {}
                Some(_) => self.error(
                    input_pointer,
                    "input digest does not match the source model file bytes",
                ),
                None => self.error(input_pointer, "input is not part of the source model files"),
            }
        }
        for (input_index, pair) in proof.build.inputs.windows(2).enumerate() {
            if let [left, right] = pair
                && left.path >= right.path
            {
                let message = if left.path == right.path {
                    format!("duplicate build input {:?}", right.path)
                } else {
                    format!(
                        "build inputs must sort by path at index {}",
                        input_index + 1
                    )
                };
                self.error(format!("{pointer}/build/inputs"), message);
            }
        }
        for (name, endpoint) in [("parent", &proof.parent), ("child", &proof.child)] {
            self.non_empty(format!("{pointer}/{name}/element"), &endpoint.element);
            if !document_xpath(&endpoint.document) {
                self.error(
                    format!("{pointer}/{name}/document"),
                    "expected an occurrence XPath such as /html[1]/body[1]",
                );
            }
        }
        if proof.document_path.len() != 2
            || proof.document_path[0] != proof.parent.document
            || proof.document_path[1] != proof.child.document
            || !direct_document_xpath(&proof.parent.document, &proof.child.document)
        {
            self.error(
                format!("{pointer}/documentPath"),
                "a direct edge must contain exactly the parent then child document occurrences",
            );
        }
        if proof.source_instance_path.is_empty()
            || proof
                .source_instance_path
                .iter()
                .collect::<BTreeSet<_>>()
                .len()
                != proof.source_instance_path.len()
        {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "must be a non-empty path without repeated elements",
            );
        }
        let key = (
            proof.route.clone(),
            proof.parent.element.clone(),
            proof.child.element.clone(),
        );
        if let Some(prior) = prior_key
            && *prior >= key
        {
            let message = if *prior == key {
                "duplicate document ancestry proof".to_owned()
            } else {
                "document ancestry proofs must sort by route, parent and child".to_owned()
            };
            self.error(pointer, message);
        }
        *prior_key = Some(key);

        let mut selected = None;
        for (component_id, infos) in infos_by_component {
            if infos.contains_key(proof.parent.element.as_str())
                || infos.contains_key(proof.child.element.as_str())
            {
                if selected.is_some() {
                    self.error(
                        format!("{pointer}/sourceInstancePath"),
                        "endpoint elements must not span component definitions",
                    );
                }
                selected = Some((*component_id, infos));
            }
        }
        let Some((component_id, infos)) = selected else {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "endpoint elements do not exist in the source model",
            );
            return;
        };
        if !infos.contains_key(proof.parent.element.as_str())
            || !infos.contains_key(proof.child.element.as_str())
        {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "both endpoints must belong to the same component definition",
            );
            return;
        }
        let Some(component) = self.model.component(component_id) else {
            return;
        };
        let chain = static_element_chain(infos, component.root.id(), &proof.child.element);
        let Some(chain) = chain else {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "the child endpoint has no statically present element-only path from the component root",
            );
            return;
        };
        let expected: Vec<&str> = proof
            .source_instance_path
            .iter()
            .map(String::as_str)
            .collect();
        if chain != expected {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "must equal the complete static element path from the component root to the child endpoint",
            );
            return;
        }
        let Some(parent_index) = chain
            .iter()
            .position(|id| *id == proof.parent.element.as_str())
        else {
            self.error(
                format!("{pointer}/parent/element"),
                "the parent endpoint is outside the child endpoint's static element path",
            );
            return;
        };
        let child_index = chain.len() - 1;
        if parent_index >= child_index {
            self.error(
                format!("{pointer}/parent/element"),
                "the parent endpoint must precede the child endpoint",
            );
            return;
        }
        let mut required_files = BTreeSet::new();
        for (chain_index, id) in chain.iter().enumerate() {
            let Some(info) = infos.get(id) else {
                self.error(
                    format!("{pointer}/sourceInstancePath/{chain_index}"),
                    "path element does not exist in the same component",
                );
                continue;
            };
            let Some(element) = info.element else {
                self.error(
                    format!("{pointer}/sourceInstancePath/{chain_index}"),
                    "every path step must be an element",
                );
                continue;
            };
            required_files.insert(element.location.file.as_str());
            if chain_index == parent_index || chain_index == child_index {
                if !intrinsic_document_endpoint(element) {
                    self.error(
                        format!("{pointer}/sourceInstancePath/{chain_index}"),
                        "document ancestry endpoints must be intrinsic elements",
                    );
                }
            } else if chain_index > parent_index
                && chain_index < child_index
                && !inert_external_component(element)
            {
                self.error(
                    format!("{pointer}/sourceInstancePath/{chain_index}"),
                    "only inert external component boundaries may intervene in a proven direct edge",
                );
            }
        }
        for file in required_files {
            if !proof.build.inputs.iter().any(|input| input.path == file) {
                self.error(
                    format!("{pointer}/build/inputs"),
                    format!(
                        "proof-critical source file {file:?} is not bound into the build inputs"
                    ),
                );
            }
        }
        for id in &chain[parent_index + 1..child_index] {
            if self.model.edges.iter().any(|edge| edge.from == *id)
                || self.model.motion.iter().any(|motion| motion.target == *id)
                || self
                    .model
                    .animations
                    .iter()
                    .any(|animation| animation.target == *id)
            {
                self.error(
                    format!("{pointer}/sourceInstancePath"),
                    format!("boundary {id:?} has edge or motion semantics and cannot be omitted"),
                );
            }
        }
    }

    fn component(&mut self, pointer: &str, component: &'a Component) {
        self.non_empty(format!("{pointer}/id"), &component.id);
        self.non_empty(format!("{pointer}/name"), &component.name);
        self.location(&format!("{pointer}/location"), &component.location);
        let mut scope = Scope {
            component,
            slots: BTreeMap::new(),
            lists: Vec::new(),
            bindings: BTreeSet::new(),
        };
        let mut names = BTreeSet::new();
        for (index, slot) in component.slots.iter().enumerate() {
            let slot_pointer = format!("{pointer}/slots/{index}");
            self.non_empty(format!("{slot_pointer}/id"), &slot.id);
            self.non_empty(format!("{slot_pointer}/name"), &slot.name);
            if !self.slot_ids.insert(slot.id.as_str()) {
                self.error(
                    format!("{slot_pointer}/id"),
                    format!("duplicate identifier {:?}", slot.id),
                );
            }
            if !names.insert(slot.name.as_str()) {
                self.error(
                    format!("{slot_pointer}/name"),
                    format!("duplicate slot name {:?}", slot.name),
                );
            }
            self.type_ref(&format!("{slot_pointer}/type"), &slot.ty);
            self.location(&format!("{slot_pointer}/location"), &slot.location);
            scope.slots.insert(slot.id.as_str(), slot);
        }
        for (index, slot) in component.slots.iter().enumerate() {
            if let Some(initial) = &slot.initial {
                self.expr(&format!("{pointer}/slots/{index}/initial"), initial, &scope);
            }
            if let Some(first_visit) = &slot.first_visit {
                self.expr(
                    &format!("{pointer}/slots/{index}/firstVisit"),
                    first_visit,
                    &scope,
                );
            }
            if let Some(measurement) = &slot.measurement {
                let measurement_pointer = format!("{pointer}/slots/{index}/measurement");
                let mut dependencies = BTreeSet::new();
                for dependency in &measurement.depends_on {
                    if !scope.slots.contains_key(dependency.as_str()) {
                        self.error(
                            format!("{measurement_pointer}/dependsOn"),
                            format!("missing measured dependency slot {dependency:?}"),
                        );
                    }
                    if !dependencies.insert(dependency.as_str()) {
                        self.error(
                            format!("{measurement_pointer}/dependsOn"),
                            format!("duplicate measured dependency slot {dependency:?}"),
                        );
                    }
                }
                if let Some(first_render) = &measurement.first_render {
                    self.expr(
                        &format!("{measurement_pointer}/firstRender"),
                        first_render,
                        &scope,
                    );
                }
            }
        }
        self.node(&format!("{pointer}/root"), &component.root, &scope);
    }

    /// Nodes in one shadow tree, following ordinary parent/child edges inside that tree.
    /// A nested host's own `shadowRoot` is a different tree and is deliberately not entered.
    fn shadow_tree_node<'m>(node: &'m Node, out: &mut Vec<&'m Node>) {
        out.push(node);
        for child in node.children() {
            Self::shadow_tree_node(child, out);
        }
    }

    fn shadow_tree_nodes<'m>(nodes: &'m [Node], out: &mut Vec<&'m Node>) {
        for node in nodes {
            Self::shadow_tree_node(node, out);
        }
    }

    fn shadow_root(
        &mut self,
        pointer: &str,
        shadow_root: &'a super::ShadowRoot,
        light_children: &'a [Node],
        scope: &Scope<'a>,
    ) {
        if shadow_root.version != 1 {
            self.error(
                format!("{pointer}/version"),
                format!(
                    "unsupported shadow root evidence version {}",
                    shadow_root.version
                ),
            );
        }
        if let Some(reason) = &shadow_root.reason {
            self.non_empty(format!("{pointer}/reason"), reason);
            if reason.len() > 512 || reason.contains('\0') {
                self.error(format!("{pointer}/reason"), "invalid omission reason");
            }
        }
        let represented = shadow_root.projection != ShadowRootProjection::Omitted;
        match (
            shadow_root.mode,
            shadow_root.projection,
            shadow_root.omitted_cause,
        ) {
            (
                ShadowRootMode::Closed,
                ShadowRootProjection::Omitted,
                Some(ShadowRootOmission::Closed),
            ) => {}
            (ShadowRootMode::Closed, _, _) => {
                self.error(
                    format!("{pointer}/projection"),
                    "a closed shadow root must be omitted with cause `closed`",
                );
            }
            (
                ShadowRootMode::Open,
                ShadowRootProjection::Omitted,
                Some(ShadowRootOmission::Truncated | ShadowRootOmission::Unsupported),
            ) => {}
            (ShadowRootMode::Open, ShadowRootProjection::Omitted, _) => {
                self.error(
                    format!("{pointer}/omittedCause"),
                    "an omitted open shadow root requires cause `truncated` or `unsupported`",
                );
            }
            (ShadowRootMode::Open, _, Some(_)) => {
                self.error(
                    format!("{pointer}/omittedCause"),
                    "omittedCause is only valid for omitted shadow content",
                );
            }
            (ShadowRootMode::Open, _, None) => {}
        }
        if represented != shadow_root.children.is_some() {
            self.error(
                format!("{pointer}/children"),
                if represented {
                    "represented shadow content requires a children list, even when empty"
                } else {
                    "omitted shadow content must not include children"
                },
            );
        }
        if represented {
            if shadow_root.slots.is_none() || shadow_root.style_sheets.is_none() {
                self.error(
                    pointer,
                    "represented shadow content requires slot and stylesheet lists, even when empty",
                );
            }
        } else if shadow_root.slots.is_some() || shadow_root.style_sheets.is_some() {
            self.error(
                pointer,
                "omitted shadow content must not include slot or stylesheet details",
            );
        }

        let mut tree_nodes = Vec::new();
        if let Some(children) = &shadow_root.children {
            Self::shadow_tree_nodes(children, &mut tree_nodes);
        }
        for node in &tree_nodes {
            if !matches!(node, Node::Element(_) | Node::Text(_)) {
                self.error(
                    format!("{pointer}/children"),
                    "represented shadow trees contain only concrete element and text evidence",
                );
                break;
            }
        }
        let tree_by_id: HashMap<&str, &Node> =
            tree_nodes.iter().map(|node| (node.id(), *node)).collect();
        let light_by_id: HashMap<&str, &Node> = light_children
            .iter()
            .map(|node| (node.id(), node))
            .collect();
        let mut assigned_once = BTreeSet::new();

        if let Some(slots) = &shadow_root.slots {
            let mut slot_ids = BTreeSet::new();
            for (slot_index, slot) in slots.iter().enumerate() {
                let slot_pointer = format!("{pointer}/slots/{slot_index}");
                self.non_empty(format!("{slot_pointer}/slot"), &slot.slot);
                if !slot_ids.insert(slot.slot.as_str()) {
                    self.error(
                        format!("{slot_pointer}/slot"),
                        format!("duplicate slot record {:?}", slot.slot),
                    );
                }
                match tree_by_id.get(slot.slot.as_str()) {
                    Some(Node::Element(element)) if element.tag == "slot" => {}
                    Some(_) => self.error(
                        format!("{slot_pointer}/slot"),
                        "slot record must reference a slot element in this shadow tree",
                    ),
                    None => self.error(
                        format!("{slot_pointer}/slot"),
                        format!("missing slot element {:?}", slot.slot),
                    ),
                }
                for (assigned_index, assigned) in slot.assigned.iter().enumerate() {
                    let assigned_pointer = format!("{slot_pointer}/assigned/{assigned_index}");
                    match (&assigned.kind, &assigned.node) {
                        (ShadowAssignedNodeKind::Element, None) => {
                            self.error(
                                format!("{assigned_pointer}/node"),
                                "an assigned element requires a node reference",
                            );
                        }
                        (_, Some(node_id)) => {
                            self.non_empty(format!("{assigned_pointer}/node"), node_id);
                            if !assigned_once.insert(node_id.as_str()) {
                                self.error(
                                    format!("{assigned_pointer}/node"),
                                    format!("slottable {node_id:?} is assigned more than once"),
                                );
                            }
                            match light_by_id.get(node_id.as_str()) {
                                Some(Node::Element(_))
                                    if assigned.kind == ShadowAssignedNodeKind::Element => {}
                                Some(Node::Text(_))
                                    if assigned.kind == ShadowAssignedNodeKind::Text => {}
                                Some(_) => self.error(
                                    format!("{assigned_pointer}/node"),
                                    "assigned node kind does not match the host's light child",
                                ),
                                None => self.error(
                                    format!("{assigned_pointer}/node"),
                                    format!("missing direct light child {node_id:?}"),
                                ),
                            }
                        }
                        (ShadowAssignedNodeKind::Text, None) => {}
                    }
                }
            }
        }

        if let Some(sheets) = &shadow_root.style_sheets {
            let mut adopted_seen = false;
            for (sheet_index, sheet) in sheets.iter().enumerate() {
                let sheet_pointer = format!("{pointer}/styleSheets/{sheet_index}");
                if sheet.kind == ShadowStyleSheetKind::Adopted {
                    adopted_seen = true;
                    if sheet.owner.is_some() {
                        self.error(
                            format!("{sheet_pointer}/owner"),
                            "an adopted stylesheet has no owner element",
                        );
                    }
                } else {
                    if adopted_seen {
                        self.error(
                            format!("{sheet_pointer}/kind"),
                            "tree-order style sheets must precede adopted sheets",
                        );
                    }
                    if let Some(owner) = &sheet.owner {
                        self.non_empty(format!("{sheet_pointer}/owner"), owner);
                        let expected = if sheet.kind == ShadowStyleSheetKind::Style {
                            "style"
                        } else {
                            "link"
                        };
                        match tree_by_id.get(owner.as_str()) {
                            Some(Node::Element(element)) if element.tag == expected => {}
                            Some(_) => self.error(
                                format!("{sheet_pointer}/owner"),
                                format!("stylesheet owner must be a {expected} element in this shadow tree"),
                            ),
                            None => self.error(
                                format!("{sheet_pointer}/owner"),
                                format!("missing stylesheet owner {owner:?}"),
                            ),
                        }
                    } else {
                        self.error(
                            format!("{sheet_pointer}/owner"),
                            "a style or link sheet requires its owner element",
                        );
                    }
                }
                if sheet.kind != ShadowStyleSheetKind::Link && sheet.href.is_some() {
                    self.error(
                        format!("{sheet_pointer}/href"),
                        "only a link stylesheet may carry href",
                    );
                }
                if let Some(href) = &sheet.href {
                    self.non_empty(format!("{sheet_pointer}/href"), href);
                }
                if let Some(media) = &sheet.media
                    && media.contains('\0')
                {
                    self.error(format!("{sheet_pointer}/media"), "invalid media text");
                }
                match sheet.status {
                    ShadowStyleSheetStatus::Readable => {
                        if sheet.css_text.is_none() {
                            self.error(
                                format!("{sheet_pointer}/cssText"),
                                "a readable stylesheet requires cssText, even when empty",
                            );
                        }
                    }
                    ShadowStyleSheetStatus::Failed | ShadowStyleSheetStatus::Unreadable => {
                        if sheet.css_text.is_some() {
                            self.error(
                                format!("{sheet_pointer}/cssText"),
                                "failed or unreadable stylesheet evidence must not include cssText",
                            );
                        }
                        if sheet.reason.as_deref().is_none_or(str::is_empty) {
                            self.error(
                                format!("{sheet_pointer}/reason"),
                                "failed or unreadable stylesheet evidence requires a reason",
                            );
                        }
                    }
                }
                if let Some(css) = &sheet.css_text
                    && (css.len() > 1_048_576 || css.contains('\0'))
                {
                    self.error(
                        format!("{sheet_pointer}/cssText"),
                        "invalid bounded CSS text",
                    );
                }
                if let Some(reason) = &sheet.reason {
                    self.non_empty(format!("{sheet_pointer}/reason"), reason);
                    if reason.len() > 512 || reason.contains('\0') {
                        self.error(
                            format!("{sheet_pointer}/reason"),
                            "invalid stylesheet reason",
                        );
                    }
                }
            }
        }

        // Projections are extraction-time proofs. Validate their structural invariants that
        // are independent of any renderer: the default-slot projection is exactly one empty
        // default slot with no scoped sheets, and the empty-live-region projection has no
        // distribution or scoped-sheet evidence.
        if shadow_root.projection == ShadowRootProjection::DefaultSlot {
            let slot_elements: Vec<&Node> = tree_nodes
                .iter()
                .copied()
                .filter(|node| matches!(node, Node::Element(element) if element.tag == "slot"))
                .collect();
            let nested_hosts = tree_nodes.iter().any(
                |node| matches!(node, Node::Element(element) if element.shadow_root.is_some()),
            );
            if slot_elements.len() != 1
                || nested_hosts
                || shadow_root
                    .style_sheets
                    .as_ref()
                    .is_some_and(|sheets| !sheets.is_empty())
                || shadow_root.slots.as_ref().is_none_or(|slots| {
                    slots.len() != 1
                        || !slots[0].name.is_empty()
                        || slots[0].slot != slot_elements[0].id()
                })
            {
                self.error(
                    format!("{pointer}/projection"),
                    "default-slot projection requires exactly one empty default slot, no nested hosts and no scoped sheets",
                );
            }
        }
        if shadow_root.projection == ShadowRootProjection::EmptyLiveRegion
            && (shadow_root
                .slots
                .as_ref()
                .is_some_and(|slots| !slots.is_empty())
                || shadow_root
                    .style_sheets
                    .as_ref()
                    .is_some_and(|sheets| !sheets.is_empty()))
        {
            self.error(
                format!("{pointer}/projection"),
                "empty-live-region projection cannot carry slot or scoped-sheet evidence",
            );
        }
        if shadow_root.slot_assignment == ShadowSlotAssignment::Manual
            && shadow_root.projection == ShadowRootProjection::DefaultSlot
        {
            self.error(
                format!("{pointer}/slotAssignment"),
                "the exact default-slot projection is defined for named assignment",
            );
        }

        if let Some(children) = &shadow_root.children {
            self.children(&format!("{pointer}/children"), children, scope);
        }
    }

    fn node(&mut self, pointer: &str, node: &'a Node, scope: &Scope<'a>) {
        let id = node.id();
        if self.requested == Some(id) {
            self.selected = Some((scope.component, node));
        }
        self.non_empty(format!("{pointer}/id"), id);
        let retained = NodeScope {
            component: scope.component,
            lists: scope.lists.clone(),
            bindings: scope.bindings.clone(),
        };
        if self.nodes.insert(id, retained).is_some() {
            self.error(
                format!("{pointer}/id"),
                format!("duplicate identifier {id:?}"),
            );
        }
        self.location(&format!("{pointer}/location"), node.location());
        match node {
            Node::Element(element) => {
                self.non_empty(format!("{pointer}/tag"), &element.tag);
                if let Some(provenance) = &element.role_provenance {
                    if element.role.is_none() {
                        self.error(
                            format!("{pointer}/roleProvenance"),
                            "roleProvenance requires role",
                        );
                    }
                    if let Some(rule) = &provenance.rule {
                        self.non_empty(format!("{pointer}/roleProvenance/rule"), rule);
                    }
                    if let Some(module) = &provenance.module {
                        self.non_empty(format!("{pointer}/roleProvenance/module"), module);
                    }
                    if let Some(symbol) = &provenance.symbol {
                        self.non_empty(format!("{pointer}/roleProvenance/symbol"), symbol);
                    }
                }
                for (index, source) in element.prop_sources.iter().enumerate() {
                    self.expr(&format!("{pointer}/propSources/{index}"), source, scope);
                }
                for (name, value) in &element.props {
                    self.expr(&format!("{pointer}/props/{name}"), value, scope);
                }
                for (index, declaration) in element.style.iter().enumerate() {
                    self.declaration(&format!("{pointer}/style/{index}"), declaration, scope);
                }
                for (index, style) in element.unresolved_style.iter().enumerate() {
                    let style_pointer = format!("{pointer}/unresolvedStyle/{index}");
                    if let Some(css_property) = &style.css_property {
                        self.non_empty(format!("{style_pointer}/cssProperty"), css_property);
                    }
                    self.non_empty(format!("{style_pointer}/text"), &style.text);
                    self.non_empty(format!("{style_pointer}/reason"), &style.reason);
                    self.location(&format!("{style_pointer}/location"), &style.location);
                }
                if let Some(generated) = &element.generated_text {
                    if generated.before.is_none() && generated.after.is_none() {
                        self.error(format!("{pointer}/generatedText"), "missing generated text");
                    }
                    for (side, text) in [("before", &generated.before), ("after", &generated.after)]
                    {
                        if let Some(text) = text {
                            let path = format!("{pointer}/generatedText/{side}");
                            if text.text.is_empty()
                                || text.text.len() > 512
                                || text.text.contains('\0')
                            {
                                self.error(format!("{path}/text"), "invalid generated text");
                            }
                            self.location(&format!("{path}/location"), &text.location);
                        }
                    }
                }
                if let Some(boxes) = &element.generated_boxes {
                    if boxes.before.is_none()
                        && boxes.after.is_none()
                        && boxes.first_letter.is_none()
                        && boxes.first_line.is_none()
                    {
                        self.error(format!("{pointer}/generatedBoxes"), "missing generated box");
                    }
                    for (side, tag, node) in [
                        ("before", super::GENERATED_BEFORE_TAG, &boxes.before),
                        ("after", super::GENERATED_AFTER_TAG, &boxes.after),
                        (
                            "firstLetter",
                            super::GENERATED_FIRST_LETTER_TAG,
                            &boxes.first_letter,
                        ),
                        (
                            "firstLine",
                            super::GENERATED_FIRST_LINE_TAG,
                            &boxes.first_line,
                        ),
                    ] {
                        let Some(node) = node else { continue };
                        let path = format!("{pointer}/generatedBoxes/{side}");
                        if !matches!(node, Node::Element(generated) if generated.tag == tag) {
                            self.error(&path, format!("a generated box must be a {tag} element"));
                        }
                        self.node(&path, node, scope);
                    }
                }
                if let Some(marker) = &element.marker {
                    self.list_marker(&format!("{pointer}/marker"), marker);
                }
                if let Some(drawing) = &element.drawing {
                    self.drawing(&format!("{pointer}/drawing"), drawing);
                }
                if let Some(control) = &element.control {
                    for (field, message) in super::control::problems(control, &element.children) {
                        self.error(format!("{pointer}/control/{field}"), message);
                    }
                }
                if let Some(particles) = &element.particles {
                    for (field, message) in super::particles::problems(particles) {
                        self.error(format!("{pointer}/particles/{field}"), message.to_owned());
                    }
                }
                if let Some(symbol) = &element.symbol {
                    for (field, message) in super::symbol::problems(symbol) {
                        self.error(format!("{pointer}/symbol/{field}"), message.to_owned());
                    }
                }
                for (index, omitted) in element.omitted_component_ancestors.iter().enumerate() {
                    let omitted_pointer = format!("{pointer}/omittedComponentAncestors/{index}");
                    self.non_empty(format!("{omitted_pointer}/id"), &omitted.id);
                    self.non_empty(format!("{omitted_pointer}/tag"), &omitted.tag);
                    if omitted.module.is_none() {
                        self.error(
                            format!("{omitted_pointer}/module"),
                            "omitted ancestors must identify an external component module",
                        );
                    }
                    self.location(&format!("{omitted_pointer}/location"), &omitted.location);
                }
                for (index, style) in element.unmodeled_style.iter().enumerate() {
                    let style_pointer = format!("{pointer}/unmodeledStyle/{index}");
                    if style
                        .substituted_value
                        .as_ref()
                        .is_some_and(|v| v.chars().count() > 512)
                    {
                        self.error(
                            format!("{style_pointer}/substitutedValue"),
                            "substituted value exceeds 512 characters",
                        );
                    }
                    self.non_empty(format!("{style_pointer}/cssProperty"), &style.css_property);
                    self.non_empty(format!("{style_pointer}/text"), &style.text);
                    self.location(&format!("{style_pointer}/location"), &style.location);
                }
                self.children(&format!("{pointer}/children"), &element.children, scope);
                if let Some(shadow_root) = &element.shadow_root {
                    self.shadow_root(
                        &format!("{pointer}/shadowRoot"),
                        shadow_root,
                        &element.children,
                        scope,
                    );
                }
            }
            Node::Layer(layer) => {
                for (index, declaration) in layer.style.iter().enumerate() {
                    self.declaration(&format!("{pointer}/style/{index}"), declaration, scope);
                }
                self.non_empty(format!("{pointer}/from/text"), &layer.from.text);
                self.location(&format!("{pointer}/from/location"), &layer.from.location);
                if layer.children.len() != 1 {
                    self.error(
                        format!("{pointer}/children"),
                        "layer must wrap exactly one child",
                    );
                }
                self.children(&format!("{pointer}/children"), &layer.children, scope);
            }
            Node::Instance(instance) => {
                match self.components.get(instance.component.as_str()) {
                    Some(target) => {
                        let props: BTreeSet<&str> = target
                            .slots
                            .iter()
                            .filter(|slot| slot.kind == super::SlotKind::Prop)
                            .map(|slot| slot.name.as_str())
                            .collect();
                        let accepts_rest = target.slots.iter().any(|slot| {
                            slot.kind == super::SlotKind::Prop && slot.name.starts_with("...")
                        });
                        for name in instance.props.keys() {
                            if name.starts_with("...") {
                                continue;
                            }
                            if !props.contains(name.as_str()) && !accepts_rest {
                                self.error(
                                    format!("{pointer}/props/{name}"),
                                    format!("{:?} has no prop {name:?}", instance.component),
                                );
                            }
                        }
                    }
                    None => self.error(
                        format!("{pointer}/component"),
                        format!("unknown component {:?}", instance.component),
                    ),
                }
                for (index, source) in instance.prop_sources.iter().enumerate() {
                    self.expr(&format!("{pointer}/propSources/{index}"), source, scope);
                }
                for (name, value) in &instance.props {
                    self.expr(&format!("{pointer}/props/{name}"), value, scope);
                }
                self.children(&format!("{pointer}/children"), &instance.children, scope);
            }
            Node::Fragment(f) => {
                if let Some(provided) = &f.provides {
                    self.non_empty(format!("{pointer}/provides/context"), &provided.context);
                    self.expr(&format!("{pointer}/provides/value"), &provided.value, scope);
                }
                self.children(&format!("{pointer}/children"), &f.children, scope);
            }
            Node::Text(text) => {
                if text.parts.is_empty() {
                    self.error(format!("{pointer}/parts"), "must have at least one part");
                }
                for (index, part) in text.parts.iter().enumerate() {
                    self.expr(&format!("{pointer}/parts/{index}"), part, scope);
                }
            }
            Node::Branch(branch) => {
                self.expr(&format!("{pointer}/on"), &branch.on, scope);
                if branch.arms.is_empty() {
                    self.error(format!("{pointer}/arms"), "must have at least one arm");
                }
                let last = branch.arms.len().saturating_sub(1);
                for (index, arm) in branch.arms.iter().enumerate() {
                    let arm_pointer = format!("{pointer}/arms/{index}");
                    if arm.when == Match::Otherwise && index != last {
                        self.error(format!("{arm_pointer}/when"), "otherwise must be last");
                    }
                    self.children(&format!("{arm_pointer}/children"), &arm.children, scope);
                }
            }
            Node::List(list) => {
                self.expr(&format!("{pointer}/source"), &list.source, scope);
                self.non_empty(format!("{pointer}/item"), &list.item);
                self.type_ref(&format!("{pointer}/itemType"), &list.item_type);
                let mut inner = scope.clone();
                inner.lists.push(list.id.as_str());
                if let Some(key) = &list.key {
                    self.expr(&format!("{pointer}/key"), key, &inner);
                }
                if list.children.is_empty() {
                    self.error(format!("{pointer}/children"), "must have an item template");
                }
                self.children(&format!("{pointer}/children"), &list.children, &inner);
            }
            Node::Outlet(outlet) => match scope.slots.get(outlet.slot.as_str()) {
                Some(slot) if slot.ty == TypeRef::Node => {}
                Some(_) => self.error(format!("{pointer}/slot"), "slot type must be node"),
                None => self.error(
                    format!("{pointer}/slot"),
                    format!(
                        "{:?} is not a slot of {:?}",
                        outlet.slot, scope.component.id
                    ),
                ),
            },
            Node::RenderFunction(function) => {
                let mut inner = scope.clone();
                let mut bound = BTreeSet::new();
                for (index, parameter) in function.parameters.iter().enumerate() {
                    let parameter_pointer = format!("{pointer}/parameters/{index}");
                    match parameter {
                        super::BindingPattern::Identifier { name } => {
                            self.non_empty(format!("{parameter_pointer}/name"), name);
                            if !bound.insert(name.as_str()) {
                                self.error(
                                    format!("{parameter_pointer}/name"),
                                    format!("duplicate binding {name:?}"),
                                );
                            }
                            inner.bindings.insert(name.as_str());
                        }
                        super::BindingPattern::Rest { name } => {
                            self.non_empty(format!("{parameter_pointer}/name"), name);
                            if index + 1 != function.parameters.len() {
                                self.error(
                                    format!("{parameter_pointer}/name"),
                                    "rest parameter must be final",
                                );
                            }
                            if !bound.insert(name.as_str()) {
                                self.error(
                                    format!("{parameter_pointer}/name"),
                                    format!("duplicate binding {name:?}"),
                                );
                            }
                            inner.bindings.insert(name.as_str());
                        }
                        super::BindingPattern::Default { pattern, .. } => {
                            for name in binding_names(pattern) {
                                if !bound.insert(name) {
                                    self.error(
                                        parameter_pointer.clone(),
                                        format!("duplicate binding {name:?}"),
                                    );
                                }
                                inner.bindings.insert(name);
                            }
                        }
                        super::BindingPattern::Object { properties, .. } => {
                            if properties.is_empty() {
                                self.error(
                                    format!("{parameter_pointer}/properties"),
                                    "must not be empty",
                                );
                            }
                            for (key, name) in properties {
                                self.non_empty(format!("{parameter_pointer}/properties"), key);
                                self.non_empty(
                                    format!("{parameter_pointer}/properties/{key}"),
                                    name,
                                );
                                if !bound.insert(name.as_str()) {
                                    self.error(
                                        format!("{parameter_pointer}/properties/{key}"),
                                        format!("duplicate binding {name:?}"),
                                    );
                                }
                                inner.bindings.insert(name.as_str());
                            }
                        }
                        super::BindingPattern::Array { items, rest } => {
                            if items.is_empty() && rest.is_none() {
                                self.error(
                                    format!("{parameter_pointer}/items"),
                                    "array pattern must bind at least one name",
                                );
                            }
                            for (item_index, name) in items.iter().enumerate() {
                                self.non_empty(
                                    format!("{parameter_pointer}/items/{item_index}"),
                                    name,
                                );
                                if !bound.insert(name.as_str()) {
                                    self.error(
                                        format!("{parameter_pointer}/items/{item_index}"),
                                        format!("duplicate binding {name:?}"),
                                    );
                                }
                                inner.bindings.insert(name.as_str());
                            }
                            if let Some(rest) = rest {
                                self.non_empty(format!("{parameter_pointer}/rest"), rest);
                                if !bound.insert(rest.as_str()) {
                                    self.error(
                                        format!("{parameter_pointer}/rest"),
                                        format!("duplicate binding {rest:?}"),
                                    );
                                }
                                inner.bindings.insert(rest.as_str());
                            }
                        }
                    }
                }
                if function.children.is_empty() {
                    self.error(format!("{pointer}/children"), "must have a body template");
                }
                self.children(&format!("{pointer}/children"), &function.children, &inner);
            }
            Node::Invoke(invoke) => {
                self.expr(&format!("{pointer}/callee"), &invoke.callee, scope);
                for (index, argument) in invoke.arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
                }
            }
            Node::CreateElement(create) => {
                self.expr(&format!("{pointer}/tag"), &create.tag, scope);
                for (name, value) in &create.props {
                    self.expr(&format!("{pointer}/props/{name}"), value, scope);
                }
                self.children(&format!("{pointer}/children"), &create.children, scope);
            }
            Node::Placeholder(placeholder) => {
                self.non_empty(format!("{pointer}/reason"), &placeholder.reason);
                if let Some(subject) = &placeholder.subject {
                    self.non_empty(format!("{pointer}/subject"), subject);
                }
            }
        }
    }

    fn children(&mut self, pointer: &str, children: &'a [Node], scope: &Scope<'a>) {
        for (index, child) in children.iter().enumerate() {
            self.node(&format!("{pointer}/{index}"), child, scope);
        }
    }

    fn expr(&mut self, pointer: &str, expr: &'a Expr, scope: &Scope<'a>) {
        match expr {
            Expr::Environment { fact, resource } => match fact {
                super::EnvironmentFact::ResourceAvailability => {
                    self.non_empty(
                        format!("{pointer}/resource"),
                        resource.as_deref().unwrap_or(""),
                    );
                }
                super::EnvironmentFact::Language | super::EnvironmentFact::Languages => {
                    if resource.is_some() {
                        self.error(
                            format!("{pointer}/resource"),
                            "is only valid for resourceAvailability",
                        );
                    }
                }
            },
            Expr::ViewportMatches {
                min_width,
                max_width,
            } => {
                if (min_width.is_none() && max_width.is_none())
                    || min_width.iter().chain(max_width).any(|length| {
                        !matches!(
                            length.unit,
                            super::LengthUnit::Px | super::LengthUnit::Em | super::LengthUnit::Rem
                        ) || !length.value.is_finite()
                            || length.value < 0.
                    })
                {
                    self.error(pointer, "expected a finite viewport width bound");
                }
            }
            Expr::ViewportMedia { query } => {
                self.non_empty(format!("{pointer}/query"), query);
            }
            Expr::ViewportWidth | Expr::ViewportHeight | Expr::Literal { .. } => {}
            Expr::StaticAsset { path, sha256 } => {
                self.non_empty(format!("{pointer}/path"), path);
                if path.starts_with('/')
                    || path.contains('\\')
                    || path
                        .split('/')
                        .any(|part| part.is_empty() || part == "." || part == "..")
                {
                    self.error(
                        format!("{pointer}/path"),
                        "expected a project-relative asset path",
                    );
                }
                if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                    self.error(
                        format!("{pointer}/sha256"),
                        "expected a lowercase sha256 hex digest",
                    );
                }
            }
            Expr::Context {
                context,
                path,
                default,
            } => {
                self.non_empty(format!("{pointer}/context"), context);
                self.field_path(pointer, path);
                if let Some(default) = default {
                    self.expr(&format!("{pointer}/default"), default, scope);
                }
            }
            Expr::Record { base, fields } => {
                if let Some(base) = base {
                    self.expr(&format!("{pointer}/base"), base, scope);
                }
                for (key, value) in fields {
                    self.expr(&format!("{pointer}/fields/{key}"), value, scope);
                }
            }
            Expr::Slot { slot, path } => {
                if !scope.slots.contains_key(slot.as_str()) {
                    self.error(
                        format!("{pointer}/slot"),
                        format!("{slot:?} is not a slot of {:?}", scope.component.id),
                    );
                }
                self.field_path(pointer, path);
            }
            Expr::Item { list, path } => {
                if !scope.lists.contains(&list.as_str()) {
                    self.error(
                        format!("{pointer}/list"),
                        format!("{list:?} is not a list around this value"),
                    );
                }
                self.field_path(pointer, path);
            }
            Expr::Binding { name, path } => {
                if !scope.bindings.contains(name.as_str()) {
                    self.error(
                        format!("{pointer}/name"),
                        format!("{name:?} is not a render-function binding around this value"),
                    );
                }
                self.field_path(pointer, path);
            }
            Expr::Array { items } => {
                for (i, item) in items.iter().enumerate() {
                    self.expr(&format!("{pointer}/items/{i}"), item, scope);
                }
            }
            Expr::SelectRows {
                source,
                field,
                equals,
                ..
            } => {
                self.non_empty(format!("{pointer}/field"), field);
                self.expr(&format!("{pointer}/source"), source, scope);
                self.expr(&format!("{pointer}/equals"), equals, scope);
            }
            Expr::MapPairs { source } | Expr::Entries { source } => {
                self.expr(&format!("{pointer}/source"), source, scope)
            }
            Expr::Function { parameters, body } => {
                let mut inner = scope.clone();
                let mut parameter_names = std::collections::BTreeSet::new();
                for (parameter_index, parameter) in parameters.iter().enumerate() {
                    let parameter_pointer = format!("{pointer}/parameters/{parameter_index}");
                    let names: Vec<&str> = match parameter {
                        super::BindingPattern::Identifier { name } => vec![name.as_str()],
                        super::BindingPattern::Rest { name } => vec![name.as_str()],
                        super::BindingPattern::Object {
                            properties, rest, ..
                        } => {
                            for key in properties.keys() {
                                self.non_empty(&parameter_pointer, key);
                            }
                            properties
                                .values()
                                .map(String::as_str)
                                .chain(rest.iter().map(String::as_str))
                                .collect()
                        }
                        super::BindingPattern::Array { items, rest } => items
                            .iter()
                            .map(String::as_str)
                            .chain(rest.iter().map(String::as_str))
                            .collect(),
                        super::BindingPattern::Default { pattern, .. } => binding_names(pattern),
                    };
                    if matches!(parameter, super::BindingPattern::Rest { .. })
                        && parameter_index + 1 != parameters.len()
                    {
                        self.error(&parameter_pointer, "rest parameter must be final");
                    }
                    for name in names {
                        self.non_empty(&parameter_pointer, name);
                        if !parameter_names.insert(name.to_owned()) {
                            self.error(
                                &parameter_pointer,
                                format!("duplicate parameter binding {name:?}"),
                            );
                        }
                        inner.bindings.insert(name);
                    }
                }
                self.expr(&format!("{pointer}/body"), body, &inner);
            }
            Expr::Call { callee, arguments } => {
                self.expr(&format!("{pointer}/callee"), callee, scope);
                for (index, argument) in arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
                }
            }
            Expr::Builtin { name, arguments } => {
                if !matches!(
                    name.as_str(),
                    "encodeURIComponent"
                        | "replace"
                        | "regexTest"
                        | "trim"
                        | "toLowerCase"
                        | "toUpperCase"
                        | "startsWith"
                        | "endsWith"
                        | "slice"
                        | "find"
                        | "findIndex"
                        | "map"
                        | "filter"
                        | "some"
                        | "every"
                        | "flatMap"
                        | "reduce"
                        | "toSorted"
                        | "sort"
                        | "array"
                        | "spread"
                        | "object"
                        | "objectHas"
                        | "objectEntry"
                        | "objectSet"
                        | "react.createElement"
                        | "react.jsx"
                        | "set"
                        | "setAdd"
                        | "setHas"
                        | "map.create"
                        | "url.create"
                        | "get"
                        | "urlSearchParams"
                        | "urlSearchParams.get"
                        | "nan"
                        | "infinity"
                        | "number"
                        | "number.isInteger"
                        | "number.toFixed"
                        | "number.isFinite"
                        | "array.isArray"
                        | "includes"
                        | "indexOf"
                        | "split"
                        | "at"
                        | "join"
                        | "json.stringify"
                        | "reverse"
                        | "match"
                        | "keys"
                        | "size"
                        | "math.round"
                        | "round"
                        | "math.abs"
                        | "math.ceil"
                        | "math.floor"
                        | "math.sqrt"
                        | "math.min"
                        | "math.max"
                        | "math.hypot"
                        | "boolean"
                        | "string"
                ) {
                    self.error(format!("{pointer}/name"), "unsupported pure built-in");
                }
                for (index, argument) in arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
                }
            }
            Expr::Project {
                source,
                parameter,
                body,
            } => {
                self.non_empty(format!("{pointer}/parameter"), parameter);
                self.expr(&format!("{pointer}/source"), source, scope);
                let mut inner = scope.clone();
                inner.bindings.insert(parameter);
                self.expr(&format!("{pointer}/body"), body, &inner);
            }
            Expr::Template { node } => {
                if !matches!(node.as_ref(), Node::RenderFunction(_)) {
                    self.error(format!("{pointer}/node"), "must be a render function");
                }
                self.node(&format!("{pointer}/node"), node, scope);
            }
            Expr::NodeValue { node } => {
                if matches!(node.as_ref(), Node::RenderFunction(_)) {
                    self.error(
                        format!("{pointer}/node"),
                        "a render function is a template, not a node value",
                    );
                }
                self.node(&format!("{pointer}/node"), node, scope);
            }
            Expr::Object { properties } => {
                for (key, value) in properties {
                    self.non_empty(format!("{pointer}/properties"), key);
                    self.expr(&format!("{pointer}/properties/{key}"), value, scope);
                }
            }
            Expr::Index { object, key } | Expr::OptionalIndex { object, key } => {
                self.expr(&format!("{pointer}/object"), object, scope);
                self.expr(&format!("{pointer}/key"), key, scope);
            }
            Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                self.expr(&format!("{pointer}/condition"), condition, scope);
                self.expr(&format!("{pointer}/consequent"), consequent, scope);
                self.expr(&format!("{pointer}/alternate"), alternate, scope);
            }
            Expr::Unary { operator, value } => {
                if !matches!(operator.as_str(), "!" | "-" | "typeof") {
                    self.error(format!("{pointer}/operator"), "unsupported unary operator");
                }
                self.expr(&format!("{pointer}/value"), value, scope);
            }
            Expr::Binary {
                operator,
                left,
                right,
            } => {
                if !matches!(
                    operator.as_str(),
                    "+" | "-"
                        | "*"
                        | "/"
                        | "%"
                        | "&&"
                        | "||"
                        | "??"
                        | "in"
                        | "==="
                        | "!=="
                        | "=="
                        | "!="
                        | ">"
                        | ">="
                        | "<"
                        | "<="
                ) {
                    self.error(format!("{pointer}/operator"), "unsupported binary operator");
                }
                self.expr(&format!("{pointer}/left"), left, scope);
                self.expr(&format!("{pointer}/right"), right, scope);
            }
            Expr::RegistryClass { registry_class } => {
                self.non_empty(format!("{pointer}/rule"), &registry_class.rule);
                self.non_empty(format!("{pointer}/package"), &registry_class.package);
                for (index, argument) in registry_class.arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
                }
                match (&registry_class.helper, &registry_class.config) {
                    (
                        super::RegistryClassHelper::Cva,
                        Some(super::RegistryClassConfig::Cva { .. }),
                    )
                    | (super::RegistryClassHelper::Cva, None)
                    | (
                        super::RegistryClassHelper::TailwindMerge | super::RegistryClassHelper::Cn,
                        Some(super::RegistryClassConfig::TailwindMerge { .. }) | None,
                    )
                    | (super::RegistryClassHelper::Clsx, None) => {}
                    _ => self.error(
                        format!("{pointer}/config"),
                        "does not match the registry class helper",
                    ),
                }
            }
            Expr::Program { statements } => {
                self.program_statements(&format!("{pointer}/statements"), statements, scope);
            }
            Expr::Undefined => {}
            Expr::Opaque { text, reads } => {
                self.non_empty(format!("{pointer}/text"), text);
                for (index, read) in reads.iter().enumerate() {
                    let read_pointer = format!("{pointer}/reads/{index}");
                    match read {
                        Expr::Slot { .. } | Expr::Item { .. } | Expr::Binding { .. } => {
                            self.expr(&read_pointer, read, scope);
                        }
                        Expr::Literal { .. }
                        | Expr::Environment { .. }
                        | Expr::StaticAsset { .. }
                        | Expr::ViewportMatches { .. }
                        | Expr::ViewportMedia { .. }
                        | Expr::ViewportWidth
                        | Expr::ViewportHeight
                        | Expr::Project { .. }
                        | Expr::Entries { .. }
                        | Expr::MapPairs { .. }
                        | Expr::SelectRows { .. }
                        | Expr::Array { .. }
                        | Expr::Template { .. }
                        | Expr::NodeValue { .. }
                        | Expr::Object { .. }
                        | Expr::Index { .. }
                        | Expr::OptionalIndex { .. }
                        | Expr::Opaque { .. }
                        | Expr::Context { .. }
                        | Expr::Record { .. }
                        | Expr::Conditional { .. }
                        | Expr::Unary { .. }
                        | Expr::Binary { .. }
                        | Expr::RegistryClass { .. }
                        | Expr::Function { .. }
                        | Expr::Call { .. }
                        | Expr::Program { .. }
                        | Expr::Builtin { .. }
                        | Expr::Undefined => {
                            self.error(read_pointer, "must be a slot or item read");
                        }
                    }
                }
            }
        }
    }

    fn program_statements(
        &mut self,
        pointer: &str,
        statements: &'a [super::ProgramStatement],
        scope: &Scope<'a>,
    ) {
        let mut inner = scope.clone();
        for (index, statement) in statements.iter().enumerate() {
            let statement_pointer = format!("{pointer}/{index}");
            match statement {
                super::ProgramStatement::Declare {
                    pattern,
                    value,
                    mutable: _,
                } => {
                    if let Some(value) = value {
                        self.expr(&format!("{statement_pointer}/value"), value, &inner);
                    }
                    for name in binding_names(pattern) {
                        self.non_empty(&statement_pointer, name);
                        inner.bindings.insert(name);
                    }
                }
                super::ProgramStatement::Assign { name, value } => {
                    self.non_empty(format!("{statement_pointer}/name"), name);
                    self.expr(&format!("{statement_pointer}/value"), value, &inner);
                }
                super::ProgramStatement::Evaluate { expression } => {
                    self.expr(
                        &format!("{statement_pointer}/expression"),
                        expression,
                        &inner,
                    );
                }
                super::ProgramStatement::If {
                    condition,
                    consequent,
                    alternate,
                } => {
                    self.expr(&format!("{statement_pointer}/condition"), condition, &inner);
                    self.program_statements(
                        &format!("{statement_pointer}/consequent"),
                        consequent,
                        &inner,
                    );
                    self.program_statements(
                        &format!("{statement_pointer}/alternate"),
                        alternate,
                        &inner,
                    );
                }
                super::ProgramStatement::ForOf {
                    pattern,
                    source,
                    body,
                } => {
                    self.expr(&format!("{statement_pointer}/source"), source, &inner);
                    let mut loop_scope = inner.clone();
                    for name in binding_names(pattern) {
                        self.non_empty(&statement_pointer, name);
                        loop_scope.bindings.insert(name);
                    }
                    self.program_statements(
                        &format!("{statement_pointer}/body"),
                        body,
                        &loop_scope,
                    );
                }
                super::ProgramStatement::For {
                    init,
                    condition,
                    update,
                    body,
                } => {
                    let mut loop_scope = inner.clone();
                    self.program_statements(
                        &format!("{statement_pointer}/init"),
                        init,
                        &loop_scope,
                    );
                    // The scoped validator above cannot report back the names introduced by
                    // a classic loop initializer. Re-read the declarative shapes here so the
                    // condition, update, and body resolve the same lexical loop variables.
                    for statement in init {
                        if let super::ProgramStatement::Declare { pattern, .. } = statement {
                            for name in binding_names(pattern) {
                                loop_scope.bindings.insert(name);
                            }
                        }
                    }
                    if let Some(condition) = condition {
                        self.expr(
                            &format!("{statement_pointer}/condition"),
                            condition,
                            &loop_scope,
                        );
                    }
                    self.program_statements(
                        &format!("{statement_pointer}/update"),
                        update,
                        &loop_scope,
                    );
                    self.program_statements(
                        &format!("{statement_pointer}/body"),
                        body,
                        &loop_scope,
                    );
                }
                super::ProgramStatement::Continue | super::ProgramStatement::Break => {}
                super::ProgramStatement::Return { value } => {
                    if let Some(value) = value {
                        self.expr(&format!("{statement_pointer}/value"), value, &inner);
                    }
                }
                super::ProgramStatement::Push { target, values } => {
                    self.expr(&format!("{statement_pointer}/target"), target, &inner);
                    for (value_index, value) in values.iter().enumerate() {
                        self.expr(
                            &format!("{statement_pointer}/values/{value_index}"),
                            value,
                            &inner,
                        );
                    }
                }
                super::ProgramStatement::SetAdd { target, value } => {
                    self.expr(&format!("{statement_pointer}/target"), target, &inner);
                    self.expr(&format!("{statement_pointer}/value"), value, &inner);
                }
                super::ProgramStatement::MapSet { target, key, value } => {
                    self.expr(&format!("{statement_pointer}/target"), target, &inner);
                    self.expr(&format!("{statement_pointer}/key"), key, &inner);
                    self.expr(&format!("{statement_pointer}/value"), value, &inner);
                }
            }
        }
    }

    fn field_path(&mut self, pointer: &str, path: &[String]) {
        for (index, segment) in path.iter().enumerate() {
            self.non_empty(format!("{pointer}/path/{index}"), segment);
        }
    }

    fn declaration(&mut self, pointer: &str, declaration: &'a StyleDeclaration, scope: &Scope<'a>) {
        let value_pointer = format!("{pointer}/value");
        self.style_value(&value_pointer, &declaration.value);
        let checked = match &declaration.value {
            StyleValue::Token { token, resolved } => {
                if !self.tokens.contains_key(token.as_str()) {
                    self.error(
                        format!("{value_pointer}/token"),
                        format!("unknown token {token:?}"),
                    );
                }
                resolved
                    .as_deref()
                    .map(|value| (format!("{value_pointer}/resolved"), value))
            }
            other @ (StyleValue::Length { .. }
            | StyleValue::Clamp { .. }
            | StyleValue::LengthExpression { .. }
            | StyleValue::TextShadows { .. }
            | StyleValue::BorderSpacing { .. }
            | StyleValue::Color { .. }
            | StyleValue::Number { .. }
            | StyleValue::Keyword { .. }
            | StyleValue::Tracks { .. }
            | StyleValue::GridAreas { .. }
            | StyleValue::GridLine { .. }
            | StyleValue::Transforms { .. }
            | StyleValue::FillLayers { .. }
            | StyleValue::Filters { .. }
            | StyleValue::Image { .. }
            | StyleValue::ClipShape { .. }
            | StyleValue::ScrollbarColor { .. }
            | StyleValue::FontFeatures { .. }
            | StyleValue::FontVariationAxes { .. }
            | StyleValue::DashPattern { .. }
            | StyleValue::NineSlice { .. }
            | StyleValue::ImageSlice { .. }
            | StyleValue::Reflection { .. }
            | StyleValue::Position { .. }
            | StyleValue::Unresolved { .. }) => Some((value_pointer.clone(), other)),
        };
        if let Some((pointer, value)) = checked
            && !accepts(declaration.property, value)
        {
            self.error(
                pointer,
                format!("not a value for {:?}", declaration.property),
            );
        }
        if let StyleValue::Unresolved {
            refinement: Some(refinement),
            ..
        } = &declaration.value
            && !accepts_refinement(declaration.property, refinement)
        {
            self.error(
                format!("{value_pointer}/refinement"),
                format!("not a value for {:?}", declaration.property),
            );
        }
        if let Some(condition) = &declaration.when {
            self.condition(&format!("{pointer}/when"), condition, scope);
        }
        if let Some(cascade) = &declaration.cascade {
            let cascade_pointer = format!("{pointer}/cascade");
            self.non_empty(
                format!("{cascade_pointer}/cssProperty"),
                &cascade.css_property,
            );
            self.non_empty(
                format!("{cascade_pointer}/candidateSetId"),
                &cascade.candidate_set_id,
            );
            let candidate_sets = self
                .model
                .built_css_cascade
                .as_ref()
                .map(|table| {
                    table
                        .candidate_sets
                        .iter()
                        .map(|set| set.id.as_str())
                        .collect::<BTreeSet<_>>()
                })
                .unwrap_or_default();
            if !candidate_sets.contains(cascade.candidate_set_id.as_str()) {
                self.error(
                    format!("{cascade_pointer}/candidateSetId"),
                    format!(
                        "unknown built-CSS cascade candidate set {:?}",
                        cascade.candidate_set_id
                    ),
                );
            }
            if !matches!(&declaration.value, StyleValue::Unresolved { reason, .. } if reason == "Cannot prove the winning built CSS cascade")
            {
                self.error(
                    &cascade_pointer,
                    "is only valid on the incomplete winning built-CSS cascade proof",
                );
            }
        }
        self.font_size_evidence(pointer, declaration);
        if declaration.important.is_some() && declaration.from.syntax != StyleSyntax::Inline {
            self.error(
                format!("{pointer}/important"),
                "is only valid on an element-attached inline declaration",
            );
        }
        self.non_empty(format!("{pointer}/from/text"), &declaration.from.text);
        self.location(
            &format!("{pointer}/from/location"),
            &declaration.from.location,
        );
    }

    fn font_size_evidence(&mut self, pointer: &str, declaration: &StyleDeclaration) {
        let Some(evidence) = &declaration.font_size_evidence else {
            return;
        };
        let evidence_pointer = format!("{pointer}/fontSizeEvidence");
        if declaration.property != StyleProperty::FontSize {
            self.error(
                evidence_pointer.clone(),
                "is only valid on a fontSize declaration",
            );
        }
        for (name, value) in [
            ("specifiedPx", evidence.specified_px),
            ("computedPx", evidence.computed_px),
        ] {
            if !value.is_finite() || value < 0.0 {
                self.error(
                    format!("{evidence_pointer}/{name}"),
                    "must be a finite non-negative number",
                );
            }
        }
        if evidence.specified_px == 0.0 && evidence.computed_px != 0.0 {
            self.error(
                format!("{evidence_pointer}/computedPx"),
                "must remain zero when the specified font size is zero",
            );
        }
        if evidence.specified_px != 0.0 && evidence.computed_px < evidence.specified_px {
            self.error(
                format!("{evidence_pointer}/computedPx"),
                "must not be lower than the nonzero specified font size",
            );
        }
    }

    fn document_declaration(&mut self, pointer: &str, declaration: &StyleDeclaration) {
        let value_pointer = format!("{pointer}/value");
        self.style_value(&value_pointer, &declaration.value);
        let checked = match &declaration.value {
            StyleValue::Token { token, resolved } => {
                if !self.tokens.contains_key(token.as_str()) {
                    self.error(
                        format!("{value_pointer}/token"),
                        format!("unknown token {token:?}"),
                    );
                }
                resolved
                    .as_deref()
                    .map(|value| (format!("{value_pointer}/resolved"), value))
            }
            other @ (StyleValue::Length { .. }
            | StyleValue::Clamp { .. }
            | StyleValue::LengthExpression { .. }
            | StyleValue::TextShadows { .. }
            | StyleValue::BorderSpacing { .. }
            | StyleValue::Color { .. }
            | StyleValue::Number { .. }
            | StyleValue::Keyword { .. }
            | StyleValue::Tracks { .. }
            | StyleValue::GridAreas { .. }
            | StyleValue::GridLine { .. }
            | StyleValue::Transforms { .. }
            | StyleValue::FillLayers { .. }
            | StyleValue::Filters { .. }
            | StyleValue::Image { .. }
            | StyleValue::ClipShape { .. }
            | StyleValue::ScrollbarColor { .. }
            | StyleValue::FontFeatures { .. }
            | StyleValue::FontVariationAxes { .. }
            | StyleValue::DashPattern { .. }
            | StyleValue::NineSlice { .. }
            | StyleValue::ImageSlice { .. }
            | StyleValue::Reflection { .. }
            | StyleValue::Position { .. }
            | StyleValue::Unresolved { .. }) => Some((value_pointer.clone(), other)),
        };
        if let Some((pointer, value)) = checked
            && !accepts(declaration.property, value)
        {
            self.error(
                pointer,
                format!("not a value for {:?}", declaration.property),
            );
        }
        if let StyleValue::Unresolved {
            refinement: Some(refinement),
            ..
        } = &declaration.value
            && !accepts_refinement(declaration.property, refinement)
        {
            self.error(
                format!("{value_pointer}/refinement"),
                format!("not a value for {:?}", declaration.property),
            );
        }
        self.font_size_evidence(pointer, declaration);
        if let Some(condition) = &declaration.when {
            if condition.expr.is_some() {
                self.error(
                    format!("{pointer}/when/expr"),
                    "document style conditions cannot read component expressions",
                );
            }
            for (name, length) in [
                ("minWidth", &condition.min_width),
                ("maxWidth", &condition.max_width),
            ] {
                if let Some(length) = length
                    && !length.value.is_finite()
                {
                    self.error(
                        format!("{pointer}/when/{name}/value"),
                        "must be a finite number",
                    );
                }
            }
        }
        if declaration.important.is_some() && declaration.from.syntax != StyleSyntax::Inline {
            self.error(
                format!("{pointer}/important"),
                "is only valid on an element-attached inline declaration",
            );
        }
        self.non_empty(format!("{pointer}/from/text"), &declaration.from.text);
        self.location(
            &format!("{pointer}/from/location"),
            &declaration.from.location,
        );
    }

    fn condition(&mut self, pointer: &str, condition: &'a Condition, scope: &Scope<'a>) {
        if condition.min_width.is_none()
            && condition.max_width.is_none()
            && condition.interaction.is_none()
            && condition.color_scheme.is_none()
            && condition.expr.is_none()
        {
            self.error(pointer.to_owned(), "must set at least one condition");
        }
        for (name, length) in [
            ("minWidth", &condition.min_width),
            ("maxWidth", &condition.max_width),
        ] {
            if let Some(length) = length
                && !length.value.is_finite()
            {
                self.error(format!("{pointer}/{name}/value"), "must be a finite number");
            }
        }
        if condition.equals.is_some() && condition.expr.is_none() {
            self.error(
                format!("{pointer}/equals"),
                "requires expr so the compared value is explicit",
            );
        }
        if let Some(expr) = &condition.expr {
            self.expr(&format!("{pointer}/expr"), expr, scope);
        }
    }

    fn motion_style_value(&mut self, pointer: &str, property: StyleProperty, value: &StyleValue) {
        self.style_value(pointer, value);
        let checked = match value {
            StyleValue::Token { token, resolved } => {
                if !self.tokens.contains_key(token.as_str()) {
                    self.error(
                        format!("{pointer}/token"),
                        format!("unknown token {token:?}"),
                    );
                }
                resolved
                    .as_deref()
                    .map(|resolved| (format!("{pointer}/resolved"), resolved))
            }
            other @ (StyleValue::Length { .. }
            | StyleValue::Clamp { .. }
            | StyleValue::LengthExpression { .. }
            | StyleValue::TextShadows { .. }
            | StyleValue::BorderSpacing { .. }
            | StyleValue::Color { .. }
            | StyleValue::Number { .. }
            | StyleValue::Keyword { .. }
            | StyleValue::Tracks { .. }
            | StyleValue::GridAreas { .. }
            | StyleValue::GridLine { .. }
            | StyleValue::Transforms { .. }
            | StyleValue::FillLayers { .. }
            | StyleValue::Filters { .. }
            | StyleValue::Image { .. }
            | StyleValue::ClipShape { .. }
            | StyleValue::ScrollbarColor { .. }
            | StyleValue::FontFeatures { .. }
            | StyleValue::FontVariationAxes { .. }
            | StyleValue::DashPattern { .. }
            | StyleValue::NineSlice { .. }
            | StyleValue::ImageSlice { .. }
            | StyleValue::Reflection { .. }
            | StyleValue::Position { .. }
            | StyleValue::Unresolved { .. }) => Some((pointer.to_owned(), other)),
        };
        if let Some((pointer, value)) = checked
            && !accepts(property, value)
        {
            self.error(pointer, format!("not a value for {:?}", property));
        }
        if let StyleValue::Unresolved {
            refinement: Some(refinement),
            ..
        } = value
            && !accepts_refinement(property, refinement)
        {
            self.error(
                format!("{pointer}/refinement"),
                format!("not a value for {:?}", property),
            );
        }
    }

    fn motion(&mut self, pointer: &str, motion: &'a Motion) {
        self.non_empty(format!("{pointer}/id"), &motion.id);
        self.location(&format!("{pointer}/location"), &motion.location);
        let scope = self.nodes.get(motion.target.as_str()).map(|node| Scope {
            component: node.component,
            slots: node
                .component
                .slots
                .iter()
                .map(|slot| (slot.id.as_str(), slot))
                .collect(),
            lists: node.lists.clone(),
            bindings: node.bindings.clone(),
        });
        if scope.is_none() {
            self.error(
                format!("{pointer}/target"),
                format!("unknown node {:?}", motion.target),
            );
        }
        self.motion_style_value(&format!("{pointer}/from"), motion.property, &motion.from);
        self.motion_style_value(&format!("{pointer}/to"), motion.property, &motion.to);
        if !motion.duration_ms.is_finite() || motion.duration_ms < 0.0 {
            self.error(
                format!("{pointer}/durationMs"),
                "must be a finite non-negative number",
            );
        }
        if let Some(delay) = motion.delay_ms
            && !delay.is_finite()
        {
            self.error(format!("{pointer}/delayMs"), "must be a finite number");
        }
        if let Some(iterations) = motion.iterations
            && (!iterations.is_finite() || iterations <= 0.0)
        {
            self.error(
                format!("{pointer}/iterations"),
                "must be a finite positive number",
            );
        }
        if let MotionEasing::CubicBezier { points } = &motion.easing {
            for (index, point) in points.iter().enumerate() {
                if !point.is_finite() {
                    self.error(
                        format!("{pointer}/easing/points/{index}"),
                        "must be a finite number",
                    );
                }
            }
        }
        if let Some(reduced) = &motion.reduced_motion {
            match reduced {
                ReducedMotion::None => {}
                ReducedMotion::Replacement { value } => self.motion_style_value(
                    &format!("{pointer}/reducedMotion/value"),
                    motion.property,
                    value,
                ),
            }
        }
        if let MotionTrigger::State { condition } = &motion.trigger
            && let Some(scope) = scope
        {
            self.condition(&format!("{pointer}/trigger/condition"), condition, &scope);
        }
    }

    fn redirect_edge(&mut self, pointer: &str, edge: &'a RedirectEdge) {
        self.location(&format!("{pointer}/location"), &edge.location);
        self.non_empty(format!("{pointer}/evidence"), &edge.evidence);
        if edge.id != format!("redirect:{}", edge.from) {
            self.error(format!("{pointer}/id"), "must be redirect:<from>");
        }
        if !concrete_route_path(&edge.from) {
            self.error(
                format!("{pointer}/from"),
                "must be a concrete route path starting with /",
            );
        }
        let from = super::normalize_route(&edge.from);
        if self.model.screens.iter().any(|screen| {
            screen
                .route
                .as_deref()
                .is_some_and(|route| super::normalize_route(route) == from)
        }) {
            self.error(
                format!("{pointer}/from"),
                format!("redirect route {from:?} is also a screen"),
            );
        }
        match &edge.to {
            RedirectTarget::Route { route } => {
                if !route.starts_with('/') {
                    self.error(format!("{pointer}/to/route"), "must start with /");
                }
            }
            RedirectTarget::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/to/reason"), reason);
            }
        }
    }

    fn edge(&mut self, pointer: &str, edge: &'a Edge) {
        self.non_empty(format!("{pointer}/id"), &edge.id);
        self.location(&format!("{pointer}/location"), &edge.location);
        let scope = self.nodes.get(edge.from.as_str()).map(|node| Scope {
            component: node.component,
            slots: node
                .component
                .slots
                .iter()
                .map(|slot| (slot.id.as_str(), slot))
                .collect(),
            lists: node.lists.clone(),
            bindings: node.bindings.clone(),
        });
        if scope.is_none() {
            self.error(
                format!("{pointer}/from"),
                format!("unknown node {:?}", edge.from),
            );
        }
        match &edge.to {
            EdgeTarget::Screen { screen } => {
                if !self.screens.contains(screen.as_str()) {
                    self.error(
                        format!("{pointer}/to/screen"),
                        format!("unknown screen {screen:?}"),
                    );
                }
            }
            EdgeTarget::Route { route } => {
                if !route.starts_with('/') {
                    self.error(format!("{pointer}/to/route"), "must start with /");
                }
            }
            EdgeTarget::Opaque { expr } => {
                if let Some(scope) = scope {
                    self.expr(&format!("{pointer}/to/expr"), expr, &scope);
                }
            }
        }
    }
}

/// Additive features used by a model, with the first JSON pointer where each appears.
pub fn required_features(model: &SourceModel) -> BTreeSet<ReaderFeature> {
    let mut scan = FeatureScan::default();
    scan.model(model);
    scan.uses.keys().copied().collect()
}

/// Rejects additive v1 features a reader did not declare. This is a negotiation error,
/// separate from schema and semantic validation.
pub fn validate_reader_capabilities(
    model: &SourceModel,
    capabilities: &ReaderCapabilities,
) -> Result<(), Vec<ModelError>> {
    let mut scan = FeatureScan::default();
    scan.model(model);
    let errors: Vec<ModelError> = scan
        .uses
        .iter()
        .filter(|(feature, _)| !capabilities.supports(**feature))
        .map(|(feature, pointer)| ModelError {
            pointer: pointer.clone(),
            message: format!("unsupported additive feature {feature:?} for this reader"),
        })
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// The reader feature of a keyword that joined a property after the first v1 readers.
fn added_keyword(property: StyleProperty, mut value: &StyleValue) -> Option<ReaderFeature> {
    while let StyleValue::Token {
        resolved: Some(nested),
        ..
    }
    | StyleValue::Unresolved {
        refinement: Some(nested),
        ..
    } = value
    {
        value = nested;
    }
    let StyleValue::Keyword { value } = value else {
        return None;
    };
    [
        (
            StyleProperty::JustifyContent,
            "stretch",
            ReaderFeature::JustifyContentStretch,
        ),
        (
            StyleProperty::Wrap,
            "wrap-reverse",
            ReaderFeature::FlexWrapReverse,
        ),
        (
            StyleProperty::Wrap,
            "balance",
            ReaderFeature::FlexWrapBalance,
        ),
        (
            StyleProperty::Wrap,
            "balance-reverse",
            ReaderFeature::FlexWrapBalance,
        ),
    ]
    .into_iter()
    .find(|(owner, keyword, _)| *owner == property && keyword == value)
    .map(|(_, _, feature)| feature)
}

#[derive(Default)]
struct FeatureScan {
    uses: BTreeMap<ReaderFeature, String>,
}

impl FeatureScan {
    fn mark(&mut self, feature: ReaderFeature, pointer: &str) {
        self.uses
            .entry(feature)
            .or_insert_with(|| pointer.to_owned());
    }

    fn property(&mut self, property: StyleProperty, pointer: &str) {
        use StyleProperty as P;
        if property.simple().is_some()
            || matches!(
                property,
                P::OverflowY
                    | P::WritingDirection
                    | P::BoxSizing
                    | P::GridTemplateColumns
                    | P::GridTemplateRows
                    | P::GridTemplateAreas
                    | P::GridAutoFlow
                    | P::GridAutoColumns
                    | P::GridAutoRows
                    | P::GridColumnStart
                    | P::GridColumnEnd
                    | P::GridColumnSpan
                    | P::GridRowStart
                    | P::GridRowEnd
                    | P::GridRowSpan
                    | P::Transform
                    | P::TransformOriginX
                    | P::TransformOriginY
                    | P::Isolation
                    | P::FontOpticalSize
                    | P::LineSpacing
                    | P::ColorScheme
                    | P::JustifyItems
                    | P::JustifySelf
                    | P::AlignSelf
                    | P::BackgroundClip
                    | P::WordBreak
                    | P::AlignContent
                    | P::Float
                    | P::Clear
                    | P::ContainerType
                    | P::MaxLines
                    | P::BlockEllipsis
                    | P::TextIndent
                    | P::TextShadow
                    | P::LineBreakStrategy
                    | P::FieldSizing
                    | P::Zoom
                    | P::ClipShape
                    | P::ScrollbarWidth
                    | P::ScrollbarColor
                    | P::ScrollbarGutter
                    | P::FillPaint
                    | P::FillOpacity
                    | P::StrokePaint
                    | P::StrokeWidth
                    | P::StrokeLineCap
                    | P::StrokeLineJoin
                    | P::StrokeMiterlimit
                    | P::StrokeDashArray
                    | P::StrokeDashOffset
                    | P::StrokeOpacity
                    | P::TableLayout
                    | P::BorderSpacing
                    | P::ReplacedContentFit
                    | P::ReplacedContentPosition
                    | P::OutlineColor
                    | P::OutlineStyle
                    | P::OutlineWidth
                    | P::OutlineOffset
                    | P::BorderImage
                    | P::MaskBorder
                    | P::Reflection
                    | P::OffsetPath
                    | P::WrapShape
                    | P::ImageCrop
                    | P::ImageSlice
                    | P::ForegroundLayers
                    | P::BoxShape
            )
        {
            self.mark(ReaderFeature::StyleProperty(property), pointer);
        }
    }

    fn length(&mut self, pointer: &str, length: &super::Length) {
        if length.unit == super::LengthUnit::Sp {
            self.mark(ReaderFeature::SpLength, pointer);
        }
        if matches!(
            length.unit,
            super::LengthUnit::Ch
                | super::LengthUnit::Ex
                | super::LengthUnit::Cap
                | super::LengthUnit::Ic
                | super::LengthUnit::Lh
                | super::LengthUnit::Rlh
                | super::LengthUnit::Rex
                | super::LengthUnit::Rch
                | super::LengthUnit::Rcap
                | super::LengthUnit::Ric
        ) {
            self.mark(ReaderFeature::FontRelativeLength, pointer);
        }
        if matches!(
            length.unit,
            super::LengthUnit::Cqw
                | super::LengthUnit::Cqh
                | super::LengthUnit::Cqi
                | super::LengthUnit::Cqb
                | super::LengthUnit::Cqmin
                | super::LengthUnit::Cqmax
        ) {
            self.mark(ReaderFeature::ContainerQueryLength, pointer);
        }
    }

    fn model(&mut self, model: &SourceModel) {
        if model.environment.is_some() {
            self.mark(ReaderFeature::ExpansionEnvironment, "/environment");
        }
        if !model.redirect_edges.is_empty() {
            self.mark(ReaderFeature::RedirectEdge, "/redirectEdges");
        }
        if !model.document_ancestry.is_empty() {
            self.mark(ReaderFeature::DocumentAncestry, "/documentAncestry");
        }
        if model
            .document_style
            .as_ref()
            .is_some_and(|d| d.page_styles.is_some())
        {
            self.mark(ReaderFeature::BuiltCssCascade, "/documentStyle/pageStyles");
        }
        if let Some(cascade) = &model.built_css_cascade {
            self.mark(ReaderFeature::BuiltCssCascade, "/builtCssCascade");
            for longhand in cascade
                .rules
                .iter()
                .flat_map(|rule| &rule.declarations)
                .flat_map(|declaration| {
                    declaration
                        .longhands
                        .iter()
                        .chain(&declaration.omitted_longhand_resets)
                })
            {
                let property = match longhand.css_property.as_str() {
                    "justify-content" => StyleProperty::JustifyContent,
                    "flex-wrap" => StyleProperty::Wrap,
                    _ => continue,
                };
                if let Some(feature) = added_keyword(property, &longhand.value) {
                    self.mark(feature, "/builtCssCascade/rules");
                }
            }
        }
        for (index, screen) in model.screens.iter().enumerate() {
            if !screen.layout_chain.is_empty() {
                self.mark(
                    ReaderFeature::ScreenLayoutChain,
                    &format!("/screens/{index}/layoutChain"),
                );
            }
        }
        for (index, component) in model.components.iter().enumerate() {
            let pointer = format!("/components/{index}");
            for (slot_index, slot) in component.slots.iter().enumerate() {
                if let Some(initial) = &slot.initial {
                    self.expr(&format!("{pointer}/slots/{slot_index}/initial"), initial);
                }
                if let Some(first_visit) = &slot.first_visit {
                    self.expr(
                        &format!("{pointer}/slots/{slot_index}/firstVisit"),
                        first_visit,
                    );
                }
            }
            self.node(&format!("{pointer}/root"), &component.root);
        }
        if let Some(document) = &model.document_style {
            for (component, classes) in &document.display_classes {
                for (index, class) in classes.iter().enumerate() {
                    self.declaration(
                        &format!("/documentStyle/displayClasses/{component}/{index}/declaration"),
                        &class.declaration,
                    );
                }
            }
            for (name, part) in [("root", &document.root), ("body", &document.body)] {
                if let Some(part) = part {
                    for (index, declaration) in part.style.iter().enumerate() {
                        self.declaration(
                            &format!("/documentStyle/{name}/style/{index}"),
                            declaration,
                        );
                    }
                }
            }
        }
        for (index, token) in model.tokens.iter().enumerate() {
            self.style_value(&format!("/tokens/{index}/value"), &token.value);
            for (mode, value) in &token.modes {
                self.style_value(&format!("/tokens/{index}/modes/{mode}"), value);
            }
        }
        for (index, edge) in model.edges.iter().enumerate() {
            if let EdgeTarget::Opaque { expr } = &edge.to {
                self.expr(&format!("/edges/{index}/to/expr"), expr);
            }
        }
        for (index, motion) in model.motion.iter().enumerate() {
            self.motion(&format!("/motion/{index}"), motion);
        }
        for (index, animation) in model.animations.iter().enumerate() {
            self.animation(&format!("/animations/{index}"), animation);
        }
    }

    fn property_value(&mut self, property: StyleProperty, pointer: &str, value: &StyleValue) {
        if let Some(feature) = added_keyword(property, value) {
            self.mark(feature, pointer);
        }
        self.style_value(pointer, value);
    }

    fn declaration(&mut self, pointer: &str, declaration: &StyleDeclaration) {
        if declaration.font_size_evidence.is_some() {
            self.mark(
                ReaderFeature::FontSizeEvidence,
                &format!("{pointer}/fontSizeEvidence"),
            );
        }
        if declaration.cascade.is_some() {
            self.mark(
                ReaderFeature::BuiltCssCascade,
                &format!("{pointer}/cascade"),
            );
        }
        self.property(declaration.property, &format!("{pointer}/property"));
        self.property_value(
            declaration.property,
            &format!("{pointer}/value"),
            &declaration.value,
        );
        if let Some(condition) = &declaration.when {
            self.condition(&format!("{pointer}/when"), condition);
        }
    }

    fn length_expression(&mut self, pointer: &str, expression: &super::LengthExpressionNode) {
        use super::LengthExpressionNode as Node;
        match expression {
            Node::Dimension { value, unit } => {
                self.length(
                    pointer,
                    &super::Length {
                        value: *value,
                        unit: *unit,
                    },
                );
            }
            Node::Number { .. } => {}
            Node::Sum { terms } => {
                for (index, term) in terms.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/terms/{index}"), term);
                }
            }
            Node::Negate { value } | Node::Invert { value } => {
                self.length_expression(&format!("{pointer}/value"), value);
            }
            Node::Product { factors } => {
                for (index, factor) in factors.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/factors/{index}"), factor);
                }
            }
            Node::Min { values } | Node::Max { values } => {
                for (index, value) in values.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/values/{index}"), value);
                }
            }
            Node::Clamp {
                min,
                preferred,
                max,
            } => {
                self.length_expression(&format!("{pointer}/min"), min);
                self.length_expression(&format!("{pointer}/preferred"), preferred);
                self.length_expression(&format!("{pointer}/max"), max);
            }
            Node::Anchor { fallback, .. } => {
                self.mark(ReaderFeature::AnchorFunction, pointer);
                if let Some(fallback) = fallback {
                    self.length_expression(&format!("{pointer}/fallback"), fallback);
                }
            }
        }
    }

    fn style_value(&mut self, pointer: &str, value: &StyleValue) {
        match value {
            StyleValue::Length { value, unit } => {
                self.length(
                    pointer,
                    &super::Length {
                        value: *value,
                        unit: *unit,
                    },
                );
            }
            StyleValue::Clamp {
                min,
                preferred,
                max,
            } => {
                self.length(&format!("{pointer}/min"), min);
                self.length(&format!("{pointer}/preferred"), preferred);
                self.length(&format!("{pointer}/max"), max);
            }
            StyleValue::LengthExpression { expression } => {
                self.mark(ReaderFeature::LengthExpressionValue, pointer);
                self.length_expression(&format!("{pointer}/expression"), expression);
            }
            StyleValue::BorderSpacing {
                horizontal,
                vertical,
            } => {
                self.length_expression(&format!("{pointer}/horizontal"), horizontal);
                self.length_expression(&format!("{pointer}/vertical"), vertical);
            }
            StyleValue::TextShadows { layers } => {
                for (index, layer) in layers.iter().enumerate() {
                    for (key, length) in [("x", &layer.x), ("y", &layer.y), ("blur", &layer.blur)] {
                        self.length(&format!("{pointer}/layers/{index}/{key}"), length);
                    }
                }
            }
            StyleValue::Color { .. } | StyleValue::Number { .. } | StyleValue::Keyword { .. } => {}
            StyleValue::Tracks { tracks } => {
                self.mark(ReaderFeature::TracksValue, pointer);
                for (index, track) in tracks.iter().enumerate() {
                    self.grid_track(&format!("{pointer}/tracks/{index}"), track);
                }
            }
            StyleValue::GridAreas { .. } => {
                self.mark(ReaderFeature::GridAreasValue, pointer);
            }
            StyleValue::GridLine { .. } => {
                self.mark(ReaderFeature::GridLineValue, pointer);
            }
            StyleValue::Transforms { operations } => {
                self.mark(ReaderFeature::TransformsValue, pointer);
                for (index, operation) in operations.iter().enumerate() {
                    self.transform_operation(&format!("{pointer}/operations/{index}"), operation);
                }
            }
            StyleValue::FillLayers { .. } => {}
            StyleValue::Filters { .. } => {}
            StyleValue::Image { .. } => {}
            StyleValue::ScrollbarColor { .. } => {}
            StyleValue::ClipShape { clips } => {
                for (index, clip) in clips.iter().enumerate() {
                    self.clip_shape_clip(&format!("{pointer}/clips/{index}"), clip);
                }
            }
            StyleValue::FontFeatures { .. } | StyleValue::FontVariationAxes { .. } => {}
            StyleValue::DashPattern { dashes } => {
                for (index, dash) in dashes.iter().enumerate() {
                    self.length(&format!("{pointer}/dashes/{index}"), dash);
                }
            }
            StyleValue::Reflection { offset, mask, .. } => {
                self.length(&format!("{pointer}/offset"), offset);
                if let Some(mask) = mask {
                    self.style_value(&format!("{pointer}/mask"), mask);
                }
            }
            StyleValue::NineSlice { width, outset, .. } => {
                for (name, edges) in [("width", width), ("outset", outset)] {
                    for (side, amount) in
                        ["top", "right", "bottom", "left"].iter().zip(edges.iter())
                    {
                        if let super::NineSliceAmount::Length(length) = amount {
                            self.length(&format!("{pointer}/{name}/{side}"), length);
                        }
                    }
                }
            }
            // A slice is a number or a percentage, which needs no reader feature.
            StyleValue::ImageSlice { .. } => {}
            StyleValue::Position { x, y } => {
                for (axis, value) in [("x", x), ("y", y)] {
                    if let Some(offset) = &value.offset {
                        self.length(&format!("{pointer}/{axis}/offset"), offset);
                    }
                }
            }
            StyleValue::Token { resolved, .. } => {
                if let Some(resolved) = resolved {
                    self.style_value(&format!("{pointer}/resolved"), resolved);
                }
            }
            StyleValue::Unresolved { refinement, .. } => {
                if let Some(refinement) = refinement {
                    self.style_value(&format!("{pointer}/refinement"), refinement);
                }
            }
        }
    }

    fn clip_shape_clip(&mut self, pointer: &str, clip: &super::ClipShapeClip) {
        let scan_corners = |scan: &mut Self, pointer: &str, corners: &super::ClipShapeCorners| {
            for corner in [
                &corners.top_left,
                &corners.top_right,
                &corners.bottom_right,
                &corners.bottom_left,
            ] {
                scan.length(pointer, &corner.x);
                scan.length(pointer, &corner.y);
            }
        };
        let scan_center = |scan: &mut Self, center: &super::ClipShapeCenter| {
            for axis in [&center.x, &center.y] {
                if let Some(offset) = &axis.offset {
                    scan.length(pointer, offset);
                }
            }
        };
        let scan_radius = |scan: &mut Self, radius: &super::ClipShapeRadius| {
            if let super::ClipShapeRadius::Length(length) = radius {
                scan.length(pointer, length);
            }
        };
        match &clip.shape {
            super::ClipShape::Inset(inset) => {
                for length in [
                    &inset.inset.top,
                    &inset.inset.right,
                    &inset.inset.bottom,
                    &inset.inset.left,
                ] {
                    self.length(pointer, length);
                }
                if let Some(round) = &inset.inset.round {
                    scan_corners(self, pointer, round);
                }
            }
            super::ClipShape::Xywh(xywh) => {
                for length in [
                    &xywh.xywh.x,
                    &xywh.xywh.y,
                    &xywh.xywh.width,
                    &xywh.xywh.height,
                ] {
                    self.length(pointer, length);
                }
                if let Some(round) = &xywh.xywh.round {
                    scan_corners(self, pointer, round);
                }
            }
            super::ClipShape::Rect(rect) => {
                for edge in [
                    &rect.rect.top,
                    &rect.rect.right,
                    &rect.rect.bottom,
                    &rect.rect.left,
                ] {
                    if let super::ClipShapeRectEdge::Length(length) = edge {
                        self.length(pointer, length);
                    }
                }
                if let Some(round) = &rect.rect.round {
                    scan_corners(self, pointer, round);
                }
            }
            super::ClipShape::Circle(circle) => {
                if let Some(radius) = &circle.circle.radius {
                    scan_radius(self, radius);
                }
                if let Some(center) = &circle.circle.center {
                    scan_center(self, center);
                }
            }
            super::ClipShape::Ellipse(ellipse) => {
                for radius in [&ellipse.ellipse.radius_x, &ellipse.ellipse.radius_y]
                    .into_iter()
                    .flatten()
                {
                    scan_radius(self, radius);
                }
                if let Some(center) = &ellipse.ellipse.center {
                    scan_center(self, center);
                }
            }
            super::ClipShape::Box(_) | super::ClipShape::Path(_) | super::ClipShape::BoxPath(_) => {
            }
            super::ClipShape::Ray(ray) => {
                if let Some(center) = &ray.ray.center {
                    scan_center(self, center);
                }
            }
            super::ClipShape::Polygon(polygon) => {
                for point in &polygon.polygon.points {
                    self.length(pointer, &point.x);
                    self.length(pointer, &point.y);
                }
                if let Some(round) = &polygon.polygon.round {
                    self.length(pointer, round);
                }
            }
        }
    }

    fn grid_track(&mut self, pointer: &str, track: &GridTrack) {
        match track {
            GridTrack::Length(length) => self.length(pointer, length),
            GridTrack::Fraction(_) | GridTrack::Keyword(_) => {}
            GridTrack::MinMax(minmax) => {
                self.grid_track(&format!("{pointer}/min"), &minmax.min);
                self.grid_track(&format!("{pointer}/max"), &minmax.max);
            }
        }
    }

    fn transform_operation(&mut self, pointer: &str, operation: &TransformOperation) {
        if let TransformOperation::Translate(translate) = operation {
            self.length(&format!("{pointer}/translate/x"), &translate.translate.x);
            self.length(&format!("{pointer}/translate/y"), &translate.translate.y);
            if let Some(z) = &translate.translate.z {
                self.length(&format!("{pointer}/translate/z"), z);
            }
        }
        if let TransformOperation::Perspective(perspective) = operation
            && let Some(distance) = &perspective.perspective.distance
        {
            self.length(&format!("{pointer}/perspective/distance"), distance);
        }
    }

    fn condition(&mut self, pointer: &str, condition: &Condition) {
        for (name, length) in [
            ("minWidth", &condition.min_width),
            ("maxWidth", &condition.max_width),
        ] {
            if let Some(length) = length {
                self.length(&format!("{pointer}/{name}"), length);
            }
        }
        if let Some(expr) = &condition.expr {
            self.expr(&format!("{pointer}/expr"), expr);
        }
    }

    fn node(&mut self, pointer: &str, node: &Node) {
        match node {
            Node::Fragment(fragment) => {
                if let Some(provides) = &fragment.provides {
                    self.expr(&format!("{pointer}/provides/value"), &provides.value);
                }
                self.nodes(&format!("{pointer}/children"), &fragment.children);
            }
            Node::Element(element) => {
                if element.role.is_some() {
                    self.mark(ReaderFeature::ElementRole, &format!("{pointer}/role"));
                }
                if element.role_provenance.is_some() {
                    self.mark(
                        ReaderFeature::ElementRole,
                        &format!("{pointer}/roleProvenance"),
                    );
                }
                if let Some(index) = element
                    .unmodeled_style
                    .iter()
                    .position(|s| s.substituted_value.is_some())
                {
                    self.mark(
                        ReaderFeature::SubstitutedStyleValue,
                        &format!("{pointer}/unmodeledStyle/{index}/substitutedValue"),
                    );
                }
                if let Some(index) = element
                    .unresolved_style
                    .iter()
                    .position(|s| s.css_property.is_some())
                {
                    self.mark(
                        ReaderFeature::UnresolvedStyleProperty,
                        &format!("{pointer}/unresolvedStyle/{index}/cssProperty"),
                    );
                }
                if !element.prop_sources.is_empty() {
                    self.mark(
                        ReaderFeature::ElementPropSources,
                        &format!("{pointer}/propSources"),
                    );
                }
                if !element.omitted_component_ancestors.is_empty() {
                    self.mark(
                        ReaderFeature::DocumentAncestry,
                        &format!("{pointer}/omittedComponentAncestors"),
                    );
                }
                for (index, source) in element.prop_sources.iter().enumerate() {
                    self.expr(&format!("{pointer}/propSources/{index}"), source);
                }
                for (name, value) in &element.props {
                    self.expr(&format!("{pointer}/props/{name}"), value);
                }
                for (index, declaration) in element.style.iter().enumerate() {
                    self.declaration(&format!("{pointer}/style/{index}"), declaration);
                }
                if let Some(boxes) = &element.generated_boxes {
                    let path = format!("{pointer}/generatedBoxes");
                    self.mark(ReaderFeature::GeneratedBoxes, &path);
                    for (side, node) in [
                        ("before", &boxes.before),
                        ("after", &boxes.after),
                        ("firstLetter", &boxes.first_letter),
                        ("firstLine", &boxes.first_line),
                    ] {
                        if let Some(node) = node {
                            self.node(&format!("{path}/{side}"), node);
                        }
                    }
                }
                if element.drawing.is_some() {
                    self.mark(ReaderFeature::Drawing, &format!("{pointer}/drawing"));
                }
                if element.control.is_some() {
                    self.mark(
                        ReaderFeature::PlatformControl,
                        &format!("{pointer}/control"),
                    );
                }
                if element.symbol.is_some() {
                    self.mark(ReaderFeature::Symbol, &format!("{pointer}/symbol"));
                }
                if element.particles.is_some() {
                    self.mark(ReaderFeature::Particles, &format!("{pointer}/particles"));
                }
                if let Some(marker) = &element.marker {
                    self.mark(ReaderFeature::ListMarker, &format!("{pointer}/marker"));
                    if let super::ListMarkerContent::Image { image, .. } = &marker.content {
                        self.style_value(&format!("{pointer}/marker/content/image"), image);
                    }
                    if let super::ListMarkerFont::Resolved(font) = &marker.font {
                        for (name, value) in [
                            ("family", &font.family),
                            ("size", &font.size),
                            ("weight", &font.weight),
                            ("style", &font.style),
                            ("letterSpacing", &font.letter_spacing),
                            ("lineHeight", &font.line_height),
                            ("whiteSpace", &font.white_space),
                            ("textTransform", &font.text_transform),
                            ("variantNumeric", &font.variant_numeric),
                        ] {
                            self.style_value(&format!("{pointer}/marker/font/{name}"), value);
                        }
                    }
                    if let Some(color) = &marker.color {
                        self.style_value(&format!("{pointer}/marker/color"), color);
                    }
                }
                self.nodes(&format!("{pointer}/children"), &element.children);
                if let Some(shadow_root) = &element.shadow_root {
                    self.mark(ReaderFeature::ShadowRoot, &format!("{pointer}/shadowRoot"));
                    if let Some(children) = &shadow_root.children {
                        self.nodes(&format!("{pointer}/shadowRoot/children"), children);
                    }
                }
            }
            Node::Layer(layer) => {
                self.mark(ReaderFeature::LayerNode, pointer);
                for (index, declaration) in layer.style.iter().enumerate() {
                    self.declaration(&format!("{pointer}/style/{index}"), declaration);
                }
                self.nodes(&format!("{pointer}/children"), &layer.children);
            }
            Node::Instance(instance) => {
                for (index, source) in instance.prop_sources.iter().enumerate() {
                    self.expr(&format!("{pointer}/propSources/{index}"), source);
                }
                for (name, value) in &instance.props {
                    self.expr(&format!("{pointer}/props/{name}"), value);
                }
                self.nodes(&format!("{pointer}/children"), &instance.children);
            }
            Node::Text(text) => {
                for (index, part) in text.parts.iter().enumerate() {
                    self.expr(&format!("{pointer}/parts/{index}"), part);
                }
            }
            Node::Branch(branch) => {
                self.expr(&format!("{pointer}/on"), &branch.on);
                for (index, arm) in branch.arms.iter().enumerate() {
                    self.nodes(&format!("{pointer}/arms/{index}/children"), &arm.children);
                }
            }
            Node::List(list) => {
                self.expr(&format!("{pointer}/source"), &list.source);
                if let Some(key) = &list.key {
                    self.expr(&format!("{pointer}/key"), key);
                }
                self.nodes(&format!("{pointer}/children"), &list.children);
            }
            Node::Outlet(_) => {}
            Node::Placeholder(placeholder) => {
                if placeholder.subject.is_some() {
                    self.mark(
                        ReaderFeature::PlaceholderSubject,
                        &format!("{pointer}/subject"),
                    );
                }
            }
            Node::RenderFunction(function) => {
                self.nodes(&format!("{pointer}/children"), &function.children);
            }
            Node::Invoke(invoke) => {
                self.expr(&format!("{pointer}/callee"), &invoke.callee);
                for (index, argument) in invoke.arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument);
                }
            }
            Node::CreateElement(create) => {
                self.expr(&format!("{pointer}/tag"), &create.tag);
                for (name, value) in &create.props {
                    self.expr(&format!("{pointer}/props/{name}"), value);
                }
                self.nodes(&format!("{pointer}/children"), &create.children);
            }
        }
    }

    fn nodes(&mut self, pointer: &str, nodes: &[Node]) {
        for (index, node) in nodes.iter().enumerate() {
            self.node(&format!("{pointer}/{index}"), node);
        }
    }

    fn expr(&mut self, pointer: &str, expr: &Expr) {
        match expr {
            Expr::ViewportMatches {
                min_width,
                max_width,
            } => {
                for (name, length) in [("minWidth", min_width), ("maxWidth", max_width)] {
                    if let Some(length) = length {
                        self.length(&format!("{pointer}/{name}"), length);
                    }
                }
            }
            Expr::ViewportMedia { .. }
            | Expr::Environment { .. }
            | Expr::ViewportWidth
            | Expr::ViewportHeight
            | Expr::Context { .. }
            | Expr::Literal { .. }
            | Expr::StaticAsset { .. }
            | Expr::Slot { .. }
            | Expr::Item { .. }
            | Expr::Binding { .. }
            | Expr::Undefined => {}
            Expr::Record { base, fields } => {
                if let Some(base) = base {
                    self.expr(&format!("{pointer}/base"), base);
                }
                for (key, value) in fields {
                    self.expr(&format!("{pointer}/fields/{key}"), value);
                }
            }
            Expr::Array { items } => {
                for (index, item) in items.iter().enumerate() {
                    self.expr(&format!("{pointer}/items/{index}"), item);
                }
            }
            Expr::Project { source, body, .. } => {
                self.expr(&format!("{pointer}/source"), source);
                self.expr(&format!("{pointer}/body"), body);
            }
            Expr::SelectRows { source, equals, .. } => {
                self.expr(&format!("{pointer}/source"), source);
                self.expr(&format!("{pointer}/equals"), equals);
            }
            Expr::MapPairs { source } | Expr::Entries { source } => {
                self.expr(&format!("{pointer}/source"), source)
            }
            Expr::Function { body, .. } => {
                self.expr(&format!("{pointer}/body"), body);
            }
            Expr::Call { callee, arguments } => {
                self.expr(&format!("{pointer}/callee"), callee);
                for (index, argument) in arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument);
                }
            }
            Expr::Program { statements } => {
                self.program(&format!("{pointer}/statements"), statements);
            }
            Expr::Builtin { arguments, .. } => {
                for (index, argument) in arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument);
                }
            }
            Expr::Template { node } | Expr::NodeValue { node } => {
                self.node(&format!("{pointer}/node"), node);
            }
            Expr::Object { properties } => {
                for (key, value) in properties {
                    self.expr(&format!("{pointer}/properties/{key}"), value);
                }
            }
            Expr::Index { object, key } | Expr::OptionalIndex { object, key } => {
                self.expr(&format!("{pointer}/object"), object);
                self.expr(&format!("{pointer}/key"), key);
            }
            Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                self.expr(&format!("{pointer}/condition"), condition);
                self.expr(&format!("{pointer}/consequent"), consequent);
                self.expr(&format!("{pointer}/alternate"), alternate);
            }
            Expr::Unary { value, .. } => self.expr(&format!("{pointer}/value"), value),
            Expr::Binary { left, right, .. } => {
                self.expr(&format!("{pointer}/left"), left);
                self.expr(&format!("{pointer}/right"), right);
            }
            Expr::RegistryClass { registry_class } => {
                for (index, argument) in registry_class.arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument);
                }
            }
            Expr::Opaque { reads, .. } => {
                for (index, read) in reads.iter().enumerate() {
                    self.expr(&format!("{pointer}/reads/{index}"), read);
                }
            }
        }
    }

    fn program(&mut self, pointer: &str, statements: &[super::ProgramStatement]) {
        for (index, statement) in statements.iter().enumerate() {
            let statement_pointer = format!("{pointer}/{index}");
            match statement {
                super::ProgramStatement::Declare { value, .. } => {
                    if let Some(value) = value {
                        self.expr(&format!("{statement_pointer}/value"), value);
                    }
                }
                super::ProgramStatement::Assign { value, .. } => {
                    self.expr(&format!("{statement_pointer}/value"), value)
                }
                super::ProgramStatement::Evaluate { expression } => {
                    self.expr(&format!("{statement_pointer}/expression"), expression)
                }
                super::ProgramStatement::If {
                    condition,
                    consequent,
                    alternate,
                } => {
                    self.expr(&format!("{statement_pointer}/condition"), condition);
                    self.program(&format!("{statement_pointer}/consequent"), consequent);
                    self.program(&format!("{statement_pointer}/alternate"), alternate);
                }
                super::ProgramStatement::ForOf { source, body, .. } => {
                    self.expr(&format!("{statement_pointer}/source"), source);
                    self.program(&format!("{statement_pointer}/body"), body);
                }
                super::ProgramStatement::For {
                    init,
                    condition,
                    update,
                    body,
                } => {
                    self.program(&format!("{statement_pointer}/init"), init);
                    if let Some(condition) = condition {
                        self.expr(&format!("{statement_pointer}/condition"), condition);
                    }
                    self.program(&format!("{statement_pointer}/update"), update);
                    self.program(&format!("{statement_pointer}/body"), body);
                }
                super::ProgramStatement::Continue | super::ProgramStatement::Break => {}
                super::ProgramStatement::Return { value } => {
                    if let Some(value) = value {
                        self.expr(&format!("{statement_pointer}/value"), value);
                    }
                }
                super::ProgramStatement::Push { target, values } => {
                    self.expr(&format!("{statement_pointer}/target"), target);
                    for (value_index, value) in values.iter().enumerate() {
                        self.expr(&format!("{statement_pointer}/values/{value_index}"), value);
                    }
                }
                super::ProgramStatement::SetAdd { target, value } => {
                    self.expr(&format!("{statement_pointer}/target"), target);
                    self.expr(&format!("{statement_pointer}/value"), value);
                }
                super::ProgramStatement::MapSet { target, key, value } => {
                    self.expr(&format!("{statement_pointer}/target"), target);
                    self.expr(&format!("{statement_pointer}/key"), key);
                    self.expr(&format!("{statement_pointer}/value"), value);
                }
            }
        }
    }

    fn motion(&mut self, pointer: &str, motion: &Motion) {
        self.mark(ReaderFeature::Motion, pointer);
        self.property(motion.property, &format!("{pointer}/property"));
        self.property_value(motion.property, &format!("{pointer}/from"), &motion.from);
        self.property_value(motion.property, &format!("{pointer}/to"), &motion.to);
        if let Some(ReducedMotion::Replacement { value }) = &motion.reduced_motion {
            self.property_value(
                motion.property,
                &format!("{pointer}/reducedMotion/value"),
                value,
            );
        }
        if let MotionTrigger::State { condition } = &motion.trigger {
            self.condition(&format!("{pointer}/trigger/condition"), condition);
        }
    }
}

/// Which values a property takes. Unresolved values are accepted everywhere.
pub(crate) fn accepts(property: StyleProperty, value: &StyleValue) -> bool {
    use StyleProperty as P;
    // CSS Sizing 3 §4.1: `max-content` and `min-content` are the intrinsic
    // size constraints; like `fit` (fit-content) they size the box from its
    // content rather than the containing block.
    const SIZE: &[&str] = &["auto", "fill", "fit", "max-content", "min-content"];
    // CSS Box Sizing: `none` is the initial value of the maximum sizes and means no limit.
    const MAX_SIZE: &[&str] = &["auto", "fill", "fit", "max-content", "min-content", "none"];
    if let Some(style) = property.simple() {
        return style.accepts(value);
    }
    match property {
        P::GridTemplateColumns | P::GridTemplateRows | P::GridAutoColumns | P::GridAutoRows => {
            return matches!(
                value,
                StyleValue::Tracks { .. } | StyleValue::Unresolved { .. }
            );
        }
        P::GridTemplateAreas => {
            return match value {
                StyleValue::GridAreas { rows } => super::grid_template_area_rects(rows).is_ok(),
                StyleValue::Keyword { value } => matches!(value.as_str(), "none" | "inherit"),
                StyleValue::Unresolved { .. } => true,
                StyleValue::Length { .. }
                | StyleValue::Clamp { .. }
                | StyleValue::LengthExpression { .. }
                | StyleValue::TextShadows { .. }
                | StyleValue::BorderSpacing { .. }
                | StyleValue::Color { .. }
                | StyleValue::Number { .. }
                | StyleValue::Tracks { .. }
                | StyleValue::GridLine { .. }
                | StyleValue::Transforms { .. }
                | StyleValue::FillLayers { .. }
                | StyleValue::Filters { .. }
                | StyleValue::Image { .. }
                | StyleValue::ClipShape { .. }
                | StyleValue::ScrollbarColor { .. }
                | StyleValue::FontFeatures { .. }
                | StyleValue::FontVariationAxes { .. }
                | StyleValue::DashPattern { .. }
                | StyleValue::NineSlice { .. }
                | StyleValue::ImageSlice { .. }
                | StyleValue::Reflection { .. }
                | StyleValue::Position { .. }
                | StyleValue::Token { .. } => false,
            };
        }
        P::Transform => {
            return matches!(
                value,
                StyleValue::Transforms { .. } | StyleValue::Unresolved { .. }
            );
        }
        P::FillLayers => {
            return match value {
                StyleValue::FillLayers { layers } => layers.iter().all(|layer| {
                    layer.mode.is_none()
                        && layer.composite.is_none()
                        && layer.clip != Some(super::FillBox::NoClip)
                        && layer.origin != Some(super::FillBox::NoClip)
                }),
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        // CSS Borders 4 §border-shape: one or two basic shapes, each with an optional box.
        P::BoxShape => {
            return match value {
                StyleValue::ClipShape { clips } => {
                    (1..=2).contains(&clips.len())
                        && clips.iter().all(|clip| match clip.shape {
                            super::ClipShape::Inset(_)
                            | super::ClipShape::Xywh(_)
                            | super::ClipShape::Rect(_)
                            | super::ClipShape::Circle(_)
                            | super::ClipShape::Ellipse(_)
                            | super::ClipShape::Polygon(_)
                            | super::ClipShape::Path(_) => true,
                            super::ClipShape::Box(_)
                            | super::ClipShape::BoxPath(_)
                            | super::ClipShape::Ray(_) => false,
                        })
                }
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::ForegroundLayers => {
            return match value {
                StyleValue::FillLayers { layers } => layers.iter().all(|layer| {
                    layer.mode.is_none()
                        && layer.composite.is_none()
                        && layer.clip != Some(super::FillBox::NoClip)
                        && layer.origin != Some(super::FillBox::NoClip)
                }),
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::MaskLayers => {
            return match value {
                StyleValue::FillLayers { layers } => layers.iter().all(|layer| {
                    layer.blend_mode.is_none() && layer.origin != Some(super::FillBox::NoClip)
                }),
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::Filter => {
            return matches!(
                value,
                StyleValue::Filters { .. } | StyleValue::Unresolved { .. }
            );
        }
        P::ListStyleImage => {
            return match value {
                StyleValue::Image { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                _ => false,
            };
        }
        P::ClipShape => {
            return match value {
                // A ray is a path, not an area, so it clips nothing.
                StyleValue::ClipShape { clips } => clips
                    .iter()
                    .all(|clip| !matches!(clip.shape, super::ClipShape::Ray(_))),
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::OffsetPath => {
            return match value {
                StyleValue::ClipShape { clips } => {
                    clips.len() == 1 && !matches!(clips[0].shape, super::ClipShape::BoxPath(_))
                }
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        // CSS Shapes 1 §6.1: a float area is an area, so a ray, which is a path, is no
        // float shape; nor are the SVG boxes, which a float does not have.
        P::WrapShape => {
            return match value {
                StyleValue::ClipShape { clips } => {
                    clips.len() == 1
                        && clips.iter().all(|clip| {
                            !matches!(
                                clip.shape,
                                super::ClipShape::Ray(_) | super::ClipShape::BoxPath(_)
                            ) && wrap_shape_box(clip.reference_box)
                                && match &clip.shape {
                                    super::ClipShape::Box(shaped) => {
                                        wrap_shape_box(Some(shaped.shaped_box))
                                    }
                                    super::ClipShape::Inset(_)
                                    | super::ClipShape::Xywh(_)
                                    | super::ClipShape::Rect(_)
                                    | super::ClipShape::Circle(_)
                                    | super::ClipShape::Ellipse(_)
                                    | super::ClipShape::Polygon(_)
                                    | super::ClipShape::Path(_)
                                    | super::ClipShape::BoxPath(_)
                                    | super::ClipShape::Ray(_) => true,
                                }
                        })
                }
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        // CSS Images 5 §object-view-box: a <basic-shape-rect> with no box.
        P::ImageCrop => {
            return match value {
                StyleValue::ClipShape { clips } => {
                    clips.len() == 1
                        && clips.iter().all(|clip| {
                            clip.reference_box.is_none()
                                && match clip.shape {
                                    super::ClipShape::Inset(_)
                                    | super::ClipShape::Xywh(_)
                                    | super::ClipShape::Rect(_) => true,
                                    super::ClipShape::Box(_)
                                    | super::ClipShape::Circle(_)
                                    | super::ClipShape::Ellipse(_)
                                    | super::ClipShape::Polygon(_)
                                    | super::ClipShape::Path(_)
                                    | super::ClipShape::BoxPath(_)
                                    | super::ClipShape::Ray(_) => false,
                                }
                        })
                }
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::ImageSlice => {
            return matches!(
                value,
                StyleValue::ImageSlice { .. } | StyleValue::Unresolved { .. }
            ) || matches!(value, StyleValue::Keyword { value } if value == "none" || value == "inherit");
        }
        P::ScrollbarColor => {
            return match value {
                StyleValue::ScrollbarColor { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "auto" || value == "inherit",
                _ => false,
            };
        }
        P::FontFeatures => {
            return match value {
                StyleValue::FontFeatures { .. } | StyleValue::Unresolved { .. } => true,
                // Both union properties are inherited (CSS Fonts 4 marks every input
                // inherited), so the renderer resolves an `inherit` request against
                // the parent chain like any other inherited property.
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::FontVariationAxes => {
            return match value {
                StyleValue::FontVariationAxes { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::BorderImage | P::MaskBorder => {
            return match value {
                StyleValue::NineSlice { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                _ => false,
            };
        }
        P::Reflection => {
            return match value {
                StyleValue::Reflection { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                _ => false,
            };
        }
        P::StrokeDashArray => {
            return match value {
                StyleValue::DashPattern { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "none" || value == "inherit",
                _ => false,
            };
        }
        P::TextShadow => {
            return match value {
                StyleValue::TextShadows { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::BorderSpacing => {
            return match value {
                StyleValue::BorderSpacing { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::ReplacedContentPosition => {
            return match value {
                StyleValue::Position { .. } | StyleValue::Unresolved { .. } => true,
                StyleValue::Keyword { value } => value == "inherit",
                _ => false,
            };
        }
        P::BackgroundClip => {
            return match value {
                StyleValue::Keyword { value } => matches!(
                    value.as_str(),
                    "border-box" | "padding-box" | "content-box" | "text" | "inherit"
                ),
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::TextDecorationLine => {
            return match value {
                StyleValue::Keyword { value } => {
                    value == "inherit"
                        || value == "none"
                        || canonical_ordered_keywords(
                            value,
                            &["underline", "overline", "line-through"],
                        )
                }
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::TextUnderlinePosition => {
            return match value {
                StyleValue::Keyword { value } => {
                    value == "inherit" || underline_position_keywords(value)
                }
                StyleValue::Unresolved { .. } => true,
                _ => false,
            };
        }
        P::GridColumnStart | P::GridRowStart => {
            return match value {
                StyleValue::Number { value } => {
                    value.is_finite() && value.fract() == 0.0 && *value >= 1.0
                }
                StyleValue::Keyword { value } => {
                    value == "auto" || value == "inherit" || grid_span_keyword(value)
                }
                StyleValue::GridLine { name, index, span } => {
                    super::is_valid_grid_line_name(name)
                        && match (*span, *index) {
                            (true, Some(n)) => n >= 1,
                            (false, Some(n)) => n != 0,
                            (_, None) => true,
                        }
                }
                StyleValue::Unresolved { .. } => true,
                StyleValue::Length { .. }
                | StyleValue::Clamp { .. }
                | StyleValue::LengthExpression { .. }
                | StyleValue::TextShadows { .. }
                | StyleValue::BorderSpacing { .. }
                | StyleValue::Color { .. }
                | StyleValue::Tracks { .. }
                | StyleValue::GridAreas { .. }
                | StyleValue::Transforms { .. }
                | StyleValue::FillLayers { .. }
                | StyleValue::Filters { .. }
                | StyleValue::Image { .. }
                | StyleValue::ClipShape { .. }
                | StyleValue::ScrollbarColor { .. }
                | StyleValue::FontFeatures { .. }
                | StyleValue::FontVariationAxes { .. }
                | StyleValue::DashPattern { .. }
                | StyleValue::NineSlice { .. }
                | StyleValue::ImageSlice { .. }
                | StyleValue::Reflection { .. }
                | StyleValue::Position { .. }
                | StyleValue::Token { .. } => false,
            };
        }
        P::GridColumnEnd | P::GridRowEnd => {
            return match value {
                StyleValue::Number { value } => {
                    value.is_finite() && value.fract() == 0.0 && *value != 0.0
                }
                StyleValue::Keyword { value } => {
                    value == "auto" || value == "inherit" || grid_span_keyword(value)
                }
                StyleValue::GridLine { name, index, span } => {
                    super::is_valid_grid_line_name(name)
                        && match (*span, *index) {
                            (true, Some(n)) => n >= 1,
                            (false, Some(n)) => n != 0,
                            (_, None) => true,
                        }
                }
                StyleValue::Unresolved { .. } => true,
                StyleValue::Length { .. }
                | StyleValue::Clamp { .. }
                | StyleValue::LengthExpression { .. }
                | StyleValue::TextShadows { .. }
                | StyleValue::BorderSpacing { .. }
                | StyleValue::Color { .. }
                | StyleValue::Tracks { .. }
                | StyleValue::GridAreas { .. }
                | StyleValue::Transforms { .. }
                | StyleValue::FillLayers { .. }
                | StyleValue::Filters { .. }
                | StyleValue::Image { .. }
                | StyleValue::ClipShape { .. }
                | StyleValue::ScrollbarColor { .. }
                | StyleValue::FontFeatures { .. }
                | StyleValue::FontVariationAxes { .. }
                | StyleValue::DashPattern { .. }
                | StyleValue::NineSlice { .. }
                | StyleValue::ImageSlice { .. }
                | StyleValue::Reflection { .. }
                | StyleValue::Position { .. }
                | StyleValue::Token { .. } => false,
            };
        }
        P::GridColumnSpan | P::GridRowSpan => {
            return match value {
                StyleValue::Number { value } => {
                    value.is_finite() && value.fract() == 0.0 && *value >= 1.0
                }
                StyleValue::Keyword { value } => value == "inherit",
                StyleValue::Unresolved { .. } => true,
                StyleValue::Length { .. }
                | StyleValue::Clamp { .. }
                | StyleValue::LengthExpression { .. }
                | StyleValue::TextShadows { .. }
                | StyleValue::BorderSpacing { .. }
                | StyleValue::Color { .. }
                | StyleValue::Tracks { .. }
                | StyleValue::GridAreas { .. }
                | StyleValue::GridLine { .. }
                | StyleValue::Transforms { .. }
                | StyleValue::FillLayers { .. }
                | StyleValue::Filters { .. }
                | StyleValue::Image { .. }
                | StyleValue::ClipShape { .. }
                | StyleValue::ScrollbarColor { .. }
                | StyleValue::FontFeatures { .. }
                | StyleValue::FontVariationAxes { .. }
                | StyleValue::DashPattern { .. }
                | StyleValue::NineSlice { .. }
                | StyleValue::ImageSlice { .. }
                | StyleValue::Reflection { .. }
                | StyleValue::Position { .. }
                | StyleValue::Token { .. } => false,
            };
        }
        _ => {}
    }
    let (length, number, color, keywords): (bool, bool, bool, Option<&[&str]>) = match property {
        P::Display => (
            false,
            false,
            false,
            Some(&[
                "grid",
                "flex",
                "inline-flex",
                "block",
                "inline",
                "inline-block",
                "inline-grid",
                "flow-root",
                "contents",
                "table",
                "inline-table",
                "table-cell",
                "table-row",
                "table-row-group",
                "table-header-group",
                "table-footer-group",
                "table-column",
                "table-column-group",
                "table-caption",
                "list-item",
                "none",
            ]),
        ),
        P::OverflowX | P::OverflowY => (
            false,
            false,
            false,
            Some(&["auto", "scroll", "hidden", "clip", "visible"]),
        ),
        P::Appearance => (
            false,
            false,
            false,
            Some(&["none", "auto", "textfield", "menulist", "button"]),
        ),
        P::Visibility => (
            false,
            false,
            false,
            Some(&["visible", "hidden", "collapse"]),
        ),
        P::TabSize => (true, true, false, Some(&[])),
        P::TextIndent => (true, false, false, Some(&[])),
        P::LineBreakStrategy => (false, false, false, Some(&["greedy", "balance", "pretty"])),
        P::ScrollbarWidth => (false, false, false, Some(&["auto", "thin", "none"])),
        P::ScrollbarGutter => (
            false,
            false,
            false,
            Some(&["auto", "stable", "stable both-edges"]),
        ),
        P::FieldSizing => (false, false, false, Some(&["fixed", "content"])),
        P::Zoom => (false, true, false, Some(&[])),
        P::ReplacedContentFit => (
            false,
            false,
            false,
            Some(&["fill", "contain", "cover", "none", "scale-down"]),
        ),
        // CSS Lists 3: counter-style names are open-ended custom idents, so the keyword
        // set cannot be closed; `none` is the layout-relevant absence of a marker.
        P::ListStyleType => (false, false, false, None),
        P::ListStylePosition => (false, false, false, Some(&["inside", "outside"])),
        P::ListStyleImage => unreachable!("image values return before the scalar table"),
        P::GridColumnMinimum => (true, false, false, Some(&["single"])),
        P::ColumnCount => (false, true, false, Some(&["auto"])),
        P::ColumnWidth => (true, false, false, Some(&["auto"])),
        P::ColumnFill => (
            false,
            false,
            false,
            Some(&["auto", "balance", "balance-all"]),
        ),
        P::ColumnSpan => (false, false, false, Some(&["none", "all"])),
        P::BreakInside => (
            false,
            false,
            false,
            Some(&[
                "auto",
                "avoid",
                "avoid-page",
                "avoid-column",
                "avoid-region",
            ]),
        ),
        P::Position => (
            false,
            false,
            false,
            Some(&["static", "relative", "absolute", "fixed", "sticky"]),
        ),
        P::Top | P::Right | P::Bottom | P::Left => (true, false, false, Some(&["auto"])),
        P::ZIndex => (false, true, false, Some(&["auto"])),
        P::DotColor | P::ShadowColor => (false, false, true, Some(&[])),
        P::BoxShadow => (false, false, false, None),
        P::DotRadius
        | P::TileWidth
        | P::TileHeight
        | P::ShadowX
        | P::ShadowY
        | P::ShadowBlur
        | P::ShadowSpread
        | P::BorderTopLeftRadius
        | P::BorderTopRightRadius
        | P::BorderBottomRightRadius
        | P::BorderBottomLeftRadius => (true, false, false, Some(&[])),
        P::Direction => (
            false,
            false,
            false,
            Some(&["row", "column", "row-reverse", "column-reverse", "overlay"]),
        ),
        P::AlignItems => (
            false,
            false,
            false,
            Some(&["start", "center", "end", "stretch", "baseline"]),
        ),
        P::JustifyContent => (
            false,
            false,
            false,
            Some(&[
                "start",
                "center",
                "end",
                "stretch",
                "spaceBetween",
                "spaceAround",
                "spaceEvenly",
            ]),
        ),
        P::JustifyItems => (
            false,
            false,
            false,
            Some(&["start", "center", "end", "stretch", "baseline"]),
        ),
        P::JustifySelf | P::AlignSelf => (
            false,
            false,
            false,
            Some(&[
                "auto",
                "start",
                "center",
                "end",
                "stretch",
                "baseline",
                "anchorCenter",
            ]),
        ),
        P::AlignContent => (
            false,
            false,
            false,
            Some(&[
                "start",
                "center",
                "end",
                "stretch",
                "baseline",
                "spaceBetween",
                "spaceAround",
                "spaceEvenly",
            ]),
        ),
        P::Wrap => (
            false,
            false,
            false,
            Some(&[
                "wrap",
                "nowrap",
                "wrap-reverse",
                "balance",
                "balance-reverse",
            ]),
        ),
        P::Shrink | P::Order | P::Grow | P::Opacity | P::FontWeight => {
            (false, true, false, Some(&[]))
        }
        P::FlexBasis => (
            true,
            false,
            false,
            Some(&[
                "auto",
                "min-content",
                "max-content",
                "content",
                "fit-content",
            ]),
        ),
        P::RowGap
        | P::ColumnGap
        | P::Gap
        | P::PaddingTop
        | P::PaddingBottom
        | P::PaddingStart
        | P::PaddingEnd
        | P::BorderRadius
        | P::BorderWidth
        | P::TransformOriginX
        | P::TransformOriginY
        | P::LineSpacing => (true, false, false, Some(&[])),
        P::LetterSpacing | P::WordSpacing => (true, false, false, Some(&["normal"])),
        P::MarginTop | P::MarginBottom | P::MarginStart | P::MarginEnd => {
            (true, false, false, Some(&["auto"]))
        }
        P::Width | P::Height | P::MinWidth | P::MinHeight => (true, false, false, Some(SIZE)),
        P::MaxWidth | P::MaxHeight => (true, false, false, Some(MAX_SIZE)),
        P::AspectRatio => (false, true, false, Some(&["auto"])),
        P::Color | P::Background | P::BorderColor => (false, false, true, Some(&[])),
        P::FontFamily => (false, false, false, None),
        P::FontSize => (
            true,
            false,
            false,
            Some(&[
                "xx-small",
                "x-small",
                "small",
                "medium",
                "large",
                "x-large",
                "xx-large",
                "xxx-large",
                "smaller",
                "larger",
            ]),
        ),
        P::FontStyle => (false, false, false, Some(&["normal", "italic"])),
        P::LineHeight => (true, true, false, Some(&["normal"])),
        P::TextDecorationLine => {
            unreachable!("text decoration lines return before the scalar table")
        }
        P::TextDecorationColor => (false, false, true, Some(&[])),
        P::TextDecorationStyle => (
            false,
            false,
            false,
            Some(&["solid", "double", "dotted", "dashed", "wavy"]),
        ),
        P::TextDecorationThickness => (true, false, false, Some(&[])),
        P::TextUnderlineOffset => (true, false, false, Some(&["auto"])),
        P::TextUnderlinePosition => {
            unreachable!("underline positions return before the scalar table")
        }
        P::TextDecorationSkipInk => (false, false, false, Some(&["auto", "none", "all"])),
        P::BorderCollapse => (false, false, false, Some(&["collapse", "separate"])),
        P::CaptionSide => (false, false, false, Some(&["top", "bottom"])),
        P::TableLayout => (false, false, false, Some(&["auto", "fixed"])),
        P::WordBreak => (
            false,
            false,
            false,
            Some(&["normal", "break-all", "keep-all", "break-word"]),
        ),
        P::OverflowWrap => (
            false,
            false,
            false,
            Some(&["normal", "break-word", "anywhere"]),
        ),
        P::VerticalAlign => (
            true,
            false,
            false,
            Some(&[
                "baseline",
                "top",
                "middle",
                "bottom",
                "text-top",
                "text-bottom",
                "sub",
                "super",
                "baseline-middle",
            ]),
        ),
        P::TextTransform => (
            false,
            false,
            false,
            Some(&["none", "uppercase", "lowercase", "capitalize"]),
        ),
        P::WhiteSpace => (
            false,
            false,
            false,
            Some(&[
                "normal",
                "pre",
                "nowrap",
                "pre-wrap",
                "pre-line",
                "break-spaces",
            ]),
        ),
        P::BorderStyle
        | P::BorderTopStyle
        | P::BorderRightStyle
        | P::BorderBottomStyle
        | P::BorderLeftStyle => (
            false,
            false,
            false,
            Some(&[
                "none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge",
                "inset", "outset",
            ]),
        ),
        P::BorderTopWidth
        | P::BorderRightWidth
        | P::BorderBottomWidth
        | P::BorderLeftWidth
        | P::BackdropBlur => (true, false, false, Some(&[])),
        P::BorderTopColor | P::BorderRightColor | P::BorderBottomColor | P::BorderLeftColor => {
            (false, false, true, Some(&[]))
        }
        P::OutlineColor => (false, false, true, Some(&[])),
        P::OutlineStyle => (
            false,
            false,
            false,
            Some(&[
                "auto", "none", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset",
                "outset",
            ]),
        ),
        P::OutlineWidth => (true, false, false, Some(&[])),
        P::OutlineOffset => (true, false, false, Some(&[])),
        P::TextAlign => (
            false,
            false,
            false,
            Some(&[
                "start",
                "center",
                "end",
                "justify",
                "left",
                "right",
                "-webkit-left",
                "-webkit-center",
                "-webkit-right",
            ]),
        ),
        P::Float => (
            false,
            false,
            false,
            Some(&["left", "right", "none", "inline-start", "inline-end"]),
        ),
        P::Clear => (
            false,
            false,
            false,
            Some(&[
                "left",
                "right",
                "both",
                "none",
                "inline-start",
                "inline-end",
            ]),
        ),
        P::WritingDirection => (false, false, false, Some(&["ltr", "rtl"])),
        P::ColorScheme => (false, false, false, Some(&["normal", "light", "dark"])),
        P::BoxSizing => (false, false, false, Some(&["content-box", "border-box"])),
        P::Isolation => (false, false, false, Some(&["auto", "isolate"])),
        P::FontOpticalSize => (true, false, false, Some(&["auto"])),
        P::GridAutoFlow => (false, false, false, Some(&["row", "column"])),
        P::ContainerType => (
            false,
            false,
            false,
            Some(&["normal", "size", "inline-size"]),
        ),
        // CSS Overflow 4 §max-lines: only positive integers; `none` is the absence of a limit.
        P::MaxLines => (false, true, false, Some(&["none"])),
        // CSS Overflow 4 §block-ellipsis. A custom string is not modeled yet.
        P::BlockEllipsis => (false, false, false, Some(&["ellipsis", "no-ellipsis"])),
        // SVG 2 §13.2 <paint>: a solid color, the `none` absence of paint, or the
        // `currentcolor` keyword the expansion resolves against the element's own color.
        // Paint servers and context paints never enter the scalar model as keywords.
        P::FillPaint | P::StrokePaint => (false, false, true, Some(&["none", "currentcolor"])),
        P::FillOpacity | P::StrokeOpacity => (false, true, false, Some(&[])),
        // SVG 2 §13.5.3: lengths only; unitless numbers convert to absolute user-unit
        // lengths at computed-value time, so no number form remains in the model.
        P::StrokeWidth | P::StrokeDashOffset => (true, false, false, Some(&[])),
        P::StrokeLineCap => (false, false, false, Some(&["butt", "round", "square"])),
        P::StrokeLineJoin => (false, false, false, Some(&["miter", "round", "bevel"])),
        P::StrokeMiterlimit => (false, true, false, Some(&[])),
        // CSS Overflow 3 §text-overflow. Strings and two-edge lists are valid input
        // but need glyph coverage or an edge-pair representation, so they stay unresolved.
        P::InlineTruncation => (false, false, false, Some(&["clip", "ellipsis"])),
        P::GridAutoRows
        | P::GridAutoColumns
        | P::GridTemplateColumns
        | P::GridTemplateRows
        | P::GridTemplateAreas
        | P::GridColumnStart
        | P::GridColumnEnd
        | P::GridColumnSpan
        | P::GridRowStart
        | P::GridRowEnd
        | P::GridRowSpan
        | P::Transform
        | P::FillLayers
        | P::MaskLayers
        | P::Filter
        | P::OffsetPath
        | P::WrapShape
        | P::ImageCrop
        | P::ImageSlice
        | P::ForegroundLayers
        | P::BoxShape
        | P::ClipShape
        | P::ScrollbarColor
        | P::FontFeatures
        | P::FontVariationAxes
        | P::BorderSpacing
        | P::TextShadow
        | P::ReplacedContentPosition
        | P::BackgroundClip
        | P::StrokeDashArray
        | P::BorderImage
        | P::MaskBorder
        | P::Reflection
        | simple_style_properties!() => {
            unreachable!(
                "grid, transform, fill, clip, font-map, position and background-clip values return before the scalar table"
            )
        }
    };
    match value {
        StyleValue::Length { value, unit } => {
            length
                && (!matches!(property, P::ColumnWidth) || *unit != super::LengthUnit::Percent)
                && (!matches!(property, P::TabSize)
                    || (value.is_finite() && *value >= 0.0 && *unit != super::LengthUnit::Percent))
                && (!matches!(property, P::OutlineWidth)
                    || (value.is_finite() && *value >= 0.0 && *unit != super::LengthUnit::Percent))
                && (!matches!(property, P::OutlineOffset) || *unit != super::LengthUnit::Percent)
                && (!matches!(property, P::StrokeWidth) || (value.is_finite() && *value >= 0.0))
        }
        StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            length
                && (!matches!(property, P::ColumnWidth)
                    || (min.unit != super::LengthUnit::Percent
                        && preferred.unit != super::LengthUnit::Percent
                        && max.unit != super::LengthUnit::Percent))
                && (!matches!(property, P::TabSize)
                    || (min.value >= 0.0
                        && preferred.value >= 0.0
                        && max.value >= 0.0
                        && min.unit != super::LengthUnit::Percent
                        && preferred.unit != super::LengthUnit::Percent
                        && max.unit != super::LengthUnit::Percent))
                && (!matches!(property, P::OutlineWidth)
                    || (min.value >= 0.0
                        && preferred.value >= 0.0
                        && max.value >= 0.0
                        && min.unit != super::LengthUnit::Percent
                        && preferred.unit != super::LengthUnit::Percent
                        && max.unit != super::LengthUnit::Percent))
                && (!matches!(property, P::OutlineOffset)
                    || (min.unit != super::LengthUnit::Percent
                        && preferred.unit != super::LengthUnit::Percent
                        && max.unit != super::LengthUnit::Percent))
        }
        StyleValue::LengthExpression { expression } => {
            length
                && (!matches!(property, P::ColumnWidth | P::TabSize)
                    || !expression.contains_percentage())
        }
        StyleValue::BorderSpacing { .. } | StyleValue::TextShadows { .. } => false,
        StyleValue::Number { value } => {
            number
                && (!matches!(property, P::Order | P::ZIndex) || value.fract() == 0.0)
                && (!matches!(property, P::AspectRatio) || (value.is_finite() && *value > 0.0))
                && (!matches!(property, P::TabSize) || (value.is_finite() && *value >= 0.0))
                && (!matches!(property, P::Zoom) || (value.is_finite() && *value >= 0.0))
                && (!matches!(property, P::ColumnCount | P::MaxLines)
                    || (value.is_finite() && *value >= 1.0 && value.fract() == 0.0))
                && (!matches!(property, P::FillOpacity | P::StrokeOpacity)
                    || (value.is_finite() && *value >= 0.0 && *value <= 1.0))
                && (!matches!(property, P::StrokeMiterlimit)
                    || (value.is_finite() && *value >= 0.0))
        }
        StyleValue::Color { .. } => color,
        StyleValue::Keyword { value } => {
            value == "inherit" || keywords.is_none_or(|allowed| allowed.contains(&value.as_str()))
        }
        StyleValue::Unresolved { .. } => true,
        StyleValue::Tracks { .. }
        | StyleValue::GridAreas { .. }
        | StyleValue::GridLine { .. }
        | StyleValue::Transforms { .. }
        | StyleValue::FillLayers { .. }
        | StyleValue::Filters { .. }
        | StyleValue::Image { .. }
        | StyleValue::ClipShape { .. }
        | StyleValue::ScrollbarColor { .. }
        | StyleValue::FontFeatures { .. }
        | StyleValue::FontVariationAxes { .. }
        | StyleValue::DashPattern { .. }
        | StyleValue::NineSlice { .. }
        | StyleValue::ImageSlice { .. }
        | StyleValue::Reflection { .. }
        | StyleValue::Position { .. }
        | StyleValue::Token { .. } => false,
    }
}

fn accepts_refinement(property: StyleProperty, value: &StyleValue) -> bool {
    if accepts(property, value) {
        return true;
    }
    property == StyleProperty::TextDecorationThickness
        && matches!(
            value,
            StyleValue::Keyword { value } if value == "auto" || value == "from-font"
        )
}

fn underline_position_keywords(value: &str) -> bool {
    let tokens = value.split_ascii_whitespace().collect::<Vec<_>>();
    match tokens.as_slice() {
        ["auto"] | ["from-font"] | ["under"] | ["left"] | ["right"] => true,
        [base, side] => matches!(*base, "from-font" | "under") && matches!(*side, "left" | "right"),
        _ => false,
    }
}

fn canonical_ordered_keywords(value: &str, order: &[&str]) -> bool {
    let tokens = value.split_ascii_whitespace().collect::<Vec<_>>();
    if tokens.is_empty() || tokens.len() > order.len() {
        return false;
    }
    let mut position = 0usize;
    for token in tokens {
        let Some(found) = order.iter().position(|candidate| *candidate == token) else {
            return false;
        };
        if found < position {
            return false;
        }
        position = found + 1;
    }
    true
}

fn grid_span_keyword(value: &str) -> bool {
    value
        .strip_prefix("span ")
        .and_then(|span| span.parse::<i32>().ok())
        .is_some_and(|span| span >= 1)
}

fn is_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_hex_color(value: &str) -> bool {
    value.strip_prefix('#').is_some_and(|hex| {
        (hex.len() == 6 || hex.len() == 8)
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })
}

fn is_opentype_tag(value: &str) -> bool {
    value.len() == 4 && value.bytes().all(|byte| matches!(byte, 0x20..=0x7e))
}

fn binding_names(pattern: &super::BindingPattern) -> Vec<&str> {
    match pattern {
        super::BindingPattern::Identifier { name } => vec![name.as_str()],
        super::BindingPattern::Rest { name } => vec![name.as_str()],
        super::BindingPattern::Object {
            properties, rest, ..
        } => properties
            .values()
            .map(String::as_str)
            .chain(rest.iter().map(String::as_str))
            .collect(),
        super::BindingPattern::Array { items, rest } => items
            .iter()
            .map(String::as_str)
            .chain(rest.iter().map(String::as_str))
            .collect(),
        super::BindingPattern::Default { pattern, .. } => binding_names(pattern),
    }
}

/// `<shape-box>` of CSS Shapes 1 §6.1: the four CSS boxes. Absent is the margin box.
fn wrap_shape_box(reference: Option<super::ClipShapeReferenceBox>) -> bool {
    use super::ClipShapeReferenceBox as B;
    match reference {
        None | Some(B::MarginBox | B::BorderBox | B::PaddingBox | B::ContentBox) => true,
        Some(B::FillBox | B::StrokeBox | B::ViewBox) => false,
    }
}

#[cfg(test)]
mod acceptance_tests {
    use super::*;

    #[test]
    fn zoom_accepts_only_nonnegative_finite_numbers_or_inherit() {
        for value in [0.0, 0.5, 1.0, 2.0] {
            assert!(accepts(StyleProperty::Zoom, &StyleValue::Number { value }));
        }
        assert!(!accepts(
            StyleProperty::Zoom,
            &StyleValue::Number { value: -0.5 }
        ));
        assert!(accepts(
            StyleProperty::Zoom,
            &StyleValue::Keyword {
                value: "inherit".to_owned()
            }
        ));
    }

    #[test]
    fn word_spacing_takes_a_length_or_a_part_of_the_font_size() {
        // CSS Text 4 §8.1: a percentage counts from the used font size.
        use super::super::LengthUnit;
        let accepts_unit = |unit| {
            accepts(
                StyleProperty::WordSpacing,
                &StyleValue::Length { value: -1., unit },
            )
        };
        assert!(accepts_unit(LengthUnit::Px));
        assert!(accepts_unit(LengthUnit::Percent));
    }

    #[test]
    fn outline_values_follow_their_css_ui_value_types() {
        use super::super::LengthUnit;
        let length = |value, unit| StyleValue::Length { value, unit };
        let keyword = |value: &str| StyleValue::Keyword {
            value: value.to_owned(),
        };
        assert!(accepts(
            StyleProperty::OutlineColor,
            &StyleValue::Color {
                value: "#112233".into(),
                css: None,
            }
        ));
        for style in [
            "none", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset",
        ] {
            assert!(accepts(StyleProperty::OutlineStyle, &keyword(style)));
        }
        for width in ["thin", "medium", "thick"] {
            assert!(!accepts(StyleProperty::OutlineWidth, &keyword(width)));
        }
        assert!(accepts(
            StyleProperty::OutlineWidth,
            &length(2.0, LengthUnit::Px)
        ));
        assert!(accepts(
            StyleProperty::OutlineOffset,
            &length(-2.0, LengthUnit::Px)
        ));
        assert!(accepts(StyleProperty::OutlineStyle, &keyword("inherit")));
        assert!(accepts(StyleProperty::OutlineStyle, &keyword("auto")));
        assert!(!accepts(StyleProperty::OutlineColor, &keyword("auto")));
        assert!(!accepts(StyleProperty::OutlineColor, &keyword("invert")));
        assert!(!accepts(
            StyleProperty::OutlineWidth,
            &length(-1.0, LengthUnit::Px)
        ));
        assert!(!accepts(
            StyleProperty::OutlineWidth,
            &length(10.0, LengthUnit::Percent)
        ));
        assert!(!accepts(
            StyleProperty::OutlineOffset,
            &length(10.0, LengthUnit::Percent)
        ));
    }
}
