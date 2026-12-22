//! Checks one node and what it draws.

use super::check::Check;
use super::program::binding_names;
use super::scope::{NodeScope, Scope};
use crate::source_model::tree::{Match, Node};
use crate::source_model::type_ref::TypeRef;
use crate::source_model::value::StyleValue;
use std::collections::BTreeSet;

impl<'a> Check<'a> {
    pub(super) fn drawing(&mut self, pointer: &str, drawing: &crate::source_model::Drawing) {
        if let Some(at) = drawing.first_non_finite() {
            self.error(format!("{pointer}{at}"), "a drawing number must be finite");
        }
        if let Some((at, message)) = drawing.first_invalid() {
            self.error(format!("{pointer}{at}"), message);
        }
    }

    fn list_marker(&mut self, pointer: &str, marker: &crate::source_model::ListMarker) {
        match &marker.position {
            crate::source_model::ListMarkerPosition::Inside
            | crate::source_model::ListMarkerPosition::Outside => {}
            crate::source_model::ListMarkerPosition::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/position/reason"), reason);
            }
        }
        match &marker.content {
            crate::source_model::ListMarkerContent::None => {}
            crate::source_model::ListMarkerContent::Text {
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
            crate::source_model::ListMarkerContent::Image { image, .. } => {
                if !matches!(image.as_ref(), StyleValue::Image { .. }) {
                    self.error(
                        format!("{pointer}/content/image"),
                        "must be an image style value",
                    );
                }
                self.style_value(&format!("{pointer}/content/image"), image);
            }
            crate::source_model::ListMarkerContent::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/content/reason"), reason);
            }
        }
        match &marker.font {
            crate::source_model::ListMarkerFont::Resolved(font) => {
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
            crate::source_model::ListMarkerFont::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/font/reason"), reason);
            }
        }
        if let Some(color) = &marker.color {
            self.style_value(&format!("{pointer}/color"), color);
        }
        self.location(&format!("{pointer}/location"), &marker.location);
    }

    pub(super) fn node(&mut self, pointer: &str, node: &'a Node, scope: &Scope<'a>) {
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
                        (
                            "before",
                            crate::source_model::GENERATED_BEFORE_TAG,
                            &boxes.before,
                        ),
                        (
                            "after",
                            crate::source_model::GENERATED_AFTER_TAG,
                            &boxes.after,
                        ),
                        (
                            "firstLetter",
                            crate::source_model::GENERATED_FIRST_LETTER_TAG,
                            &boxes.first_letter,
                        ),
                        (
                            "firstLine",
                            crate::source_model::GENERATED_FIRST_LINE_TAG,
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
                    for (field, message) in
                        super::control::problems(control, &element.children)
                    {
                        self.error(format!("{pointer}/control/{field}"), message);
                    }
                }
                if let Some(particles) = &element.particles {
                    for (field, message) in crate::source_model::particles::problems(particles) {
                        self.error(format!("{pointer}/particles/{field}"), message.to_owned());
                    }
                }
                if let Some(symbol) = &element.symbol {
                    for (field, message) in crate::source_model::symbol::problems(symbol) {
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
                            .filter(|slot| slot.kind == crate::source_model::SlotKind::Prop)
                            .map(|slot| slot.name.as_str())
                            .collect();
                        let accepts_rest = target.slots.iter().any(|slot| {
                            slot.kind == crate::source_model::SlotKind::Prop
                                && slot.name.starts_with("...")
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
                        crate::source_model::BindingPattern::Identifier { name } => {
                            self.non_empty(format!("{parameter_pointer}/name"), name);
                            if !bound.insert(name.as_str()) {
                                self.error(
                                    format!("{parameter_pointer}/name"),
                                    format!("duplicate binding {name:?}"),
                                );
                            }
                            inner.bindings.insert(name.as_str());
                        }
                        crate::source_model::BindingPattern::Rest { name } => {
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
                        crate::source_model::BindingPattern::Default { pattern, .. } => {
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
                        crate::source_model::BindingPattern::Object { properties, .. } => {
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
                        crate::source_model::BindingPattern::Array { items, rest } => {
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

    pub(super) fn children(&mut self, pointer: &str, children: &'a [Node], scope: &Scope<'a>) {
        for (index, child) in children.iter().enumerate() {
            self.node(&format!("{pointer}/{index}"), child, scope);
        }
    }
}
