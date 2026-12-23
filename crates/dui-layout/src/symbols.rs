//! Layout of the pictures of icon sets.
//!
//! A symbol is one picture without content. It is `fontSize` tall and as wide as its
//! drawing, unless the element has a size of its own, and it sits in a line like an image.
//! Icon fonts draw in a square of the font size: Flutter lays an `Icon` out as exactly that
//! square, and Material Icons and Segoe Fluent Icons advance by one em.

use crate::TextMeasurer;
use dui_core::source_model as sm;

/// What a symbol inherits that changes its shape.
#[derive(Clone)]
struct Form {
    weight: f64,
    variant: String,
    scale: String,
}

pub(crate) fn present(node: &sm::Node) -> bool {
    matches!(node, sm::Node::Element(element) if element.symbol.is_some())
        || node.children().into_iter().any(present)
}

/// Gives every symbol of the tree the layout of an image.
pub(crate) fn prepare(root: &mut sm::Node, measurer: &mut dyn TextMeasurer) {
    let form = Form {
        weight: 400.0,
        variant: "none".to_owned(),
        scale: "auto".to_owned(),
    };
    prepare_in(root, &form, measurer);
}

fn prepare_in(node: &mut sm::Node, inherited: &Form, measurer: &mut dyn TextMeasurer) {
    let form = match node {
        sm::Node::Element(element) => {
            let form = inherited.within(&element.style);
            image(element, &form, measurer);
            form
        }
        sm::Node::Layer(layer) => inherited.within(&layer.style),
        sm::Node::Fragment(_)
        | sm::Node::Instance(_)
        | sm::Node::Text(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::Outlet(_)
        | sm::Node::RenderFunction(_)
        | sm::Node::Invoke(_)
        | sm::Node::CreateElement(_)
        | sm::Node::Placeholder(_) => inherited.clone(),
    };
    for child in node.children_mut() {
        prepare_in(child, &form, measurer);
    }
}

impl Form {
    fn within(&self, style: &[sm::StyleDeclaration]) -> Self {
        let mut form = self.clone();
        for declaration in style.iter().filter(|declared| declared.when.is_none()) {
            if declaration.property == sm::StyleProperty::FontWeight
                && let sm::StyleValue::Number { value } = &declaration.value
            {
                form.weight = *value;
            }
            if let sm::StyleValue::Keyword { value } = &declaration.value
                && value != "inherit"
            {
                if declaration.property == sm::StyleProperty::SymbolVariant {
                    form.variant.clone_from(value);
                }
                if declaration.property == sm::StyleProperty::SymbolScale {
                    form.scale.clone_from(value);
                }
            }
        }
        form
    }
}

/// How much larger than its medium form a picture is at a `symbolScale`. AppKit gives its
/// own symbols from 0.79 to 0.81 of it when small and from 1.27 to 1.30 when large.
pub fn outline_scale(scale: &str) -> f64 {
    match scale {
        "small" => 0.8,
        "large" => 1.28,
        _ => 1.0,
    }
}

fn image(element: &mut sm::Element, form: &Form, measurer: &mut dyn TextMeasurer) {
    let Some(symbol) = &element.symbol else {
        return;
    };
    let (width, height) = match &symbol.drawing {
        Some(drawing) if drawing.width > 0.0 && drawing.height > 0.0 => {
            let scale = outline_scale(&form.scale);
            (drawing.width / drawing.height * scale, scale)
        }
        Some(_) | None => {
            let side = outline_scale(&form.scale);
            measurer
                .symbol_extent(symbol, form.weight, &form.variant, &form.scale)
                .unwrap_or((side, side))
        }
    };
    let from = sm::StyleSource {
        syntax: sm::StyleSyntax::UserAgent,
        text: "symbol".to_owned(),
        location: element.location.clone(),
    };
    let em = |property, value| sm::StyleDeclaration {
        property,
        value: sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Em,
        },
        important: None,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: from.clone(),
    };
    // The element's own declarations follow and win.
    element.style.splice(
        0..0,
        [
            em(sm::StyleProperty::Width, width),
            em(sm::StyleProperty::Height, height),
        ],
    );
    element.tag = "img".to_owned();
    element.children.clear();
}
