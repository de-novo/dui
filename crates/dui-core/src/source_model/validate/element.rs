//! Checks an element and the evidence it carries.

use super::check::Check;
use super::scope::Scope;
use super::validate;
use crate::source_model::drawing::Drawing;
use crate::source_model::list_marker::{
    ListMarker, ListMarkerContent, ListMarkerFont, ListMarkerPosition,
};
use crate::source_model::role::ElementRoleProvenance;
use crate::source_model::tree::{Element, GeneratedBoxes, GeneratedText, Node};
use crate::source_model::value::StyleValue;

impl<'a> Check<'a> {
    pub(super) fn drawing(&mut self, pointer: &str, drawing: &Drawing) {
        if let Some(at) = drawing.first_non_finite() {
            self.error(format!("{pointer}{at}"), "a drawing number must be finite");
        }
        if let Some((at, message)) = drawing.first_invalid() {
            self.error(format!("{pointer}{at}"), message);
        }
    }

    fn list_marker(&mut self, pointer: &str, marker: &ListMarker) {
        match &marker.position {
            ListMarkerPosition::Inside | ListMarkerPosition::Outside => {}
            ListMarkerPosition::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/position/reason"), reason);
            }
        }
        match &marker.content {
            ListMarkerContent::None => {}
            ListMarkerContent::Text {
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
            ListMarkerContent::Image { image, .. } => {
                if !matches!(image.as_ref(), StyleValue::Image { .. }) {
                    self.error(
                        format!("{pointer}/content/image"),
                        "must be an image style value",
                    );
                }
                self.style_value(&format!("{pointer}/content/image"), image);
            }
            ListMarkerContent::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/content/reason"), reason);
            }
        }
        match &marker.font {
            ListMarkerFont::Resolved(font) => {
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
            ListMarkerFont::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/font/reason"), reason);
            }
        }
        if let Some(color) = &marker.color {
            self.style_value(&format!("{pointer}/color"), color);
        }
        self.location(&format!("{pointer}/location"), &marker.location);
    }

    pub(super) fn element(&mut self, pointer: &str, element: &'a Element, scope: &Scope<'a>) {
        self.non_empty(format!("{pointer}/tag"), &element.tag);
        if let Some(provenance) = &element.role_provenance {
            self.role_provenance(pointer, element.role.is_some(), provenance);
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
        self.unresolved_style(pointer, element);
        if let Some(generated) = &element.generated_text {
            self.generated_text(&format!("{pointer}/generatedText"), generated);
        }
        if let Some(boxes) = &element.generated_boxes {
            self.generated_boxes(&format!("{pointer}/generatedBoxes"), boxes, scope);
        }
        if let Some(marker) = &element.marker {
            self.list_marker(&format!("{pointer}/marker"), marker);
        }
        if let Some(drawing) = &element.drawing {
            self.drawing(&format!("{pointer}/drawing"), drawing);
            let child = |id: &str| element.children.iter().any(|child| child.id() == id);
            if drawing.elements().into_iter().any(|id| !child(id)) {
                self.error(
                    format!("{pointer}/drawing"),
                    "an element a drawing paints is a direct child",
                );
            }
        }
        if let Some(control) = &element.control {
            for (field, message) in super::control::problems(control, &element.children) {
                self.error(format!("{pointer}/control/{field}"), message);
            }
            for (part, said) in control.parts.iter().enumerate() {
                for (index, declaration) in said.style.iter().enumerate() {
                    let pointer = format!("{pointer}/control/parts/{part}/style/{index}");
                    self.declaration(&pointer, declaration, scope);
                }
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
        self.embedded_document(pointer, element);
        self.omitted_ancestors(pointer, element);
        self.unmodeled_style(pointer, element);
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

    /// The document inside a frame has identifiers and files of its own.
    fn embedded_document(&mut self, pointer: &str, element: &Element) {
        let Some(document) = &element.embedded_document else {
            return;
        };
        for error in validate(document).err().into_iter().flatten() {
            self.error(
                format!("{pointer}/embeddedDocument{}", error.pointer),
                error.message,
            );
        }
    }

    fn role_provenance(
        &mut self,
        pointer: &str,
        has_role: bool,
        provenance: &ElementRoleProvenance,
    ) {
        if !has_role {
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

    fn generated_text(&mut self, pointer: &str, generated: &GeneratedText) {
        if generated.before.is_none() && generated.after.is_none() {
            self.error(pointer, "missing generated text");
        }
        for (side, text) in [("before", &generated.before), ("after", &generated.after)] {
            if let Some(text) = text {
                let path = format!("{pointer}/{side}");
                if text.text.is_empty() || text.text.len() > 512 || text.text.contains('\0') {
                    self.error(format!("{path}/text"), "invalid generated text");
                }
                self.location(&format!("{path}/location"), &text.location);
            }
        }
    }

    fn generated_boxes(&mut self, pointer: &str, boxes: &'a GeneratedBoxes, scope: &Scope<'a>) {
        if boxes.before.is_none()
            && boxes.after.is_none()
            && boxes.first_letter.is_none()
            && boxes.first_line.is_none()
        {
            self.error(pointer, "missing generated box");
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
            let path = format!("{pointer}/{side}");
            if !matches!(node, Node::Element(generated) if generated.tag == tag) {
                self.error(&path, format!("a generated box must be a {tag} element"));
            }
            self.node(&path, node, scope);
        }
    }

    fn unresolved_style(&mut self, pointer: &str, element: &Element) {
        for (index, style) in element.unresolved_style.iter().enumerate() {
            let style_pointer = format!("{pointer}/unresolvedStyle/{index}");
            if let Some(css_property) = &style.css_property {
                self.non_empty(format!("{style_pointer}/cssProperty"), css_property);
            }
            self.non_empty(format!("{style_pointer}/text"), &style.text);
            self.non_empty(format!("{style_pointer}/reason"), &style.reason);
            self.location(&format!("{style_pointer}/location"), &style.location);
        }
    }

    fn omitted_ancestors(&mut self, pointer: &str, element: &Element) {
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
    }

    fn unmodeled_style(&mut self, pointer: &str, element: &Element) {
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
    }
}
