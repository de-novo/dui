//! Features needed by nodes, expressions and motions.

use super::scan::FeatureScan;
use crate::source_model::list_marker::{ListMarker, ListMarkerContent, ListMarkerFont};
use crate::source_model::motion::{Motion, MotionTrigger, ReducedMotion};
use crate::source_model::reader::ReaderFeature;
use crate::source_model::tree::{Element, Expr, Node, ProgramStatement};

impl FeatureScan {
    pub(in crate::source_model::validate) fn node(&mut self, pointer: &str, node: &Node) {
        match node {
            Node::Fragment(fragment) => {
                if let Some(provides) = &fragment.provides {
                    self.expr(&format!("{pointer}/provides/value"), &provides.value);
                }
                self.nodes(&format!("{pointer}/children"), &fragment.children);
            }
            Node::Element(element) => {
                self.element(pointer, element);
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

    fn element(&mut self, pointer: &str, element: &Element) {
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
        if element
            .drawing
            .as_ref()
            .is_some_and(|drawing| drawing.has_executed())
        {
            self.mark(
                ReaderFeature::ExecutedPicture,
                &format!("{pointer}/drawing"),
            );
        }
        if let Some(control) = &element.control {
            for (part, said) in control.parts.iter().enumerate() {
                for (index, declaration) in said.style.iter().enumerate() {
                    let pointer = format!("{pointer}/control/parts/{part}/style/{index}");
                    self.declaration(&pointer, declaration);
                }
            }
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
        if let Some(document) = &element.embedded_document {
            let pointer = format!("{pointer}/embeddedDocument");
            self.mark(ReaderFeature::EmbeddedDocument, &pointer);
            let mut inside = Self::default();
            inside.model(document);
            for (feature, place) in inside.uses {
                self.mark(feature, &format!("{pointer}{place}"));
            }
        }
        if let Some(marker) = &element.marker {
            self.list_marker(&format!("{pointer}/marker"), marker);
        }
        self.nodes(&format!("{pointer}/children"), &element.children);
        if let Some(shadow_root) = &element.shadow_root {
            self.mark(ReaderFeature::ShadowRoot, &format!("{pointer}/shadowRoot"));
            if let Some(children) = &shadow_root.children {
                self.nodes(&format!("{pointer}/shadowRoot/children"), children);
            }
        }
    }

    fn list_marker(&mut self, pointer: &str, marker: &ListMarker) {
        self.mark(ReaderFeature::ListMarker, pointer);
        if let ListMarkerContent::Image { image, .. } = &marker.content {
            self.style_value(&format!("{pointer}/content/image"), image);
        }
        if let ListMarkerFont::Resolved(font) = &marker.font {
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
        if let Some(color) = &marker.color {
            self.style_value(&format!("{pointer}/color"), color);
        }
    }

    pub(in crate::source_model::validate) fn nodes(&mut self, pointer: &str, nodes: &[Node]) {
        for (index, node) in nodes.iter().enumerate() {
            self.node(&format!("{pointer}/{index}"), node);
        }
    }

    pub(in crate::source_model::validate) fn expr(&mut self, pointer: &str, expr: &Expr) {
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

    fn program(&mut self, pointer: &str, statements: &[ProgramStatement]) {
        for (index, statement) in statements.iter().enumerate() {
            let statement_pointer = format!("{pointer}/{index}");
            match statement {
                ProgramStatement::Declare { value, .. } => {
                    if let Some(value) = value {
                        self.expr(&format!("{statement_pointer}/value"), value);
                    }
                }
                ProgramStatement::Assign { value, .. } => {
                    self.expr(&format!("{statement_pointer}/value"), value)
                }
                ProgramStatement::Evaluate { expression } => {
                    self.expr(&format!("{statement_pointer}/expression"), expression)
                }
                ProgramStatement::If {
                    condition,
                    consequent,
                    alternate,
                } => {
                    self.expr(&format!("{statement_pointer}/condition"), condition);
                    self.program(&format!("{statement_pointer}/consequent"), consequent);
                    self.program(&format!("{statement_pointer}/alternate"), alternate);
                }
                ProgramStatement::ForOf { source, body, .. } => {
                    self.expr(&format!("{statement_pointer}/source"), source);
                    self.program(&format!("{statement_pointer}/body"), body);
                }
                ProgramStatement::For {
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
                ProgramStatement::Continue | ProgramStatement::Break => {}
                ProgramStatement::Return { value } => {
                    if let Some(value) = value {
                        self.expr(&format!("{statement_pointer}/value"), value);
                    }
                }
                ProgramStatement::Push { target, values } => {
                    self.expr(&format!("{statement_pointer}/target"), target);
                    for (value_index, value) in values.iter().enumerate() {
                        self.expr(&format!("{statement_pointer}/values/{value_index}"), value);
                    }
                }
                ProgramStatement::SetAdd { target, value } => {
                    self.expr(&format!("{statement_pointer}/target"), target);
                    self.expr(&format!("{statement_pointer}/value"), value);
                }
                ProgramStatement::MapSet { target, key, value } => {
                    self.expr(&format!("{statement_pointer}/target"), target);
                    self.expr(&format!("{statement_pointer}/key"), key);
                    self.expr(&format!("{statement_pointer}/value"), value);
                }
            }
        }
    }

    pub(in crate::source_model::validate) fn motion(&mut self, pointer: &str, motion: &Motion) {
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
