//! Checks the lists of a model and the references between them.

use super::check::Check;
use super::text::{is_relative_path, is_sha256};
use crate::action_replay::{MAX_STEPS, label};
use crate::source_model::SCHEMA_VERSION;
use crate::source_model::edge::normalize_route;
use crate::source_model::item_schema::ItemSchema;
use crate::source_model::model::Diagnostic;
use crate::source_model::screen::{Screen, ScreenDeparture};
use crate::source_model::source::SourceFile;
use crate::source_model::token::Token;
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
        self.scrollbar_environment();

        for (pointer, message) in crate::source_model::text_selection::problems(model) {
            self.error(pointer, message);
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
        if let Some(document) = model.executed_document.as_ref() {
            self.executed_document(document);
        }

        for (index, file) in model.files.iter().enumerate() {
            self.source_file(&format!("/files/{index}"), file);
        }

        for (index, schema) in model.item_schemas.iter().enumerate() {
            self.item_schema(&format!("/itemSchemas/{index}"), schema);
        }

        for (index, token) in model.tokens.iter().enumerate() {
            self.token(&format!("/tokens/{index}"), token);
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
            self.document_style(document);
        }

        for (index, screen) in model.screens.iter().enumerate() {
            self.screen(&format!("/screens/{index}"), screen);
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
            self.diagnostic(&format!("/diagnostics/{index}"), diagnostic);
        }
    }

    fn scrollbar_environment(&mut self) {
        if let Some(environment) = &self.model.environment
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
    }

    fn source_file(&mut self, pointer: &str, file: &SourceFile) {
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

    fn item_schema(&mut self, pointer: &str, schema: &ItemSchema) {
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

    fn token(&mut self, pointer: &str, token: &Token) {
        self.non_empty(format!("{pointer}/id"), &token.id);
        self.non_empty(format!("{pointer}/name"), &token.name);
        match (&token.location, &token.package) {
            (Some(location), _) => self.location(&format!("{pointer}/location"), location),
            (None, Some(package)) => self.non_empty(format!("{pointer}/package"), package),
            (None, None) => self.error(pointer, "needs a location or a package"),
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

    fn departures(&mut self, pointer: &str, screen: &Screen) {
        let replay = (self.model.executed_document.as_ref()).and_then(|page| page.replay.as_ref());
        if !screen.departures.is_empty() && replay.is_some_and(|one| one.departure.is_some()) {
            self.error(pointer, "the replay of the executed document says the same");
        }
        for (index, pair) in screen.departures.windows(2).enumerate() {
            if let [left, right] = pair
                && left.key() >= right.key()
            {
                self.error(
                    format!("{pointer}/{}", index + 1),
                    "must sort after the one before by state, replay and step",
                );
            }
        }
        for (index, one) in screen.departures.iter().enumerate() {
            self.departure(&format!("{pointer}/{index}"), screen, one);
        }
    }

    fn departure(&mut self, pointer: &str, screen: &Screen, one: &ScreenDeparture) {
        self.non_empty(format!("{pointer}/state"), one.state.trim());
        if !label(&one.replay) {
            self.error(format!("{pointer}/replay"), "must be the ID of a replay");
        }
        if one.departure.step >= MAX_STEPS {
            self.error(format!("{pointer}/step"), "no replay has so many steps");
        }
        if let Err(reason) = one.departure.validate_addresses() {
            self.error(pointer, reason);
        }
        if one.element.is_some() == one.element_reason.is_some() {
            self.error(pointer, "must have either an element or an elementReason");
        }
        if let Some(element) = &one.element
            && self
                .nodes
                .get(element.as_str())
                .is_none_or(|node| node.component.id != screen.component)
        {
            self.error(
                format!("{pointer}/element"),
                format!("{element:?} is no node of the screen's component"),
            );
        }
    }

    fn screen(&mut self, pointer: &str, screen: &Screen) {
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
        if let Some(end) = &screen.ends_at
            && (!end.starts_with('/')
                || screen.route.as_deref().map(normalize_route) == Some(normalize_route(end)))
        {
            self.error(
                format!("{pointer}/endsAt"),
                "must start with / and be another route than the screen's own",
            );
        }
        if let Some(shown) = &screen.shown_state
            && (shown.name.is_empty() || shown.reason.is_empty())
        {
            self.error(
                format!("{pointer}/shownState"),
                "must have a name and a reason",
            );
        }
        self.departures(&format!("{pointer}/departures"), screen);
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

    fn diagnostic(&mut self, pointer: &str, diagnostic: &Diagnostic) {
        self.non_empty(format!("{pointer}/code"), &diagnostic.code);
        self.non_empty(format!("{pointer}/message"), &diagnostic.message);
        if let Some(location) = &diagnostic.location {
            self.location(&format!("{pointer}/location"), location);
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
