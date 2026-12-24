//! Replaced elements in a vertical subtree. Their natural size is physical, so in the logical
//! layout an image as wide as it is long down the line has its width and height exchanged,
//! with its ratio, and its declared sizes are exchanged as those of any other box are.

use crate::engine::{atomic_inline::probe::inline_layout_declaration, model_text::literal_expr};
use dui_core::source_model as sm;

use sm::StyleProperty as P;

/// The attributes and facts a natural size is read from, across and down.
const SIDES: [(&str, &str); 2] = [("width", "height"), ("intrinsicWidth", "intrinsicHeight")];

/// The size of an element without content that says otherwise (CSS Images 3 §4.3.1).
const DEFAULT_SIZE: (f64, f64) = (300.0, 150.0);
/// The controls of a sound, as wide and high as Chrome draws them.
const SOUND: (f64, f64) = (300.0, 54.0);

/// How an element gets its natural size.
enum Natural {
    /// From its attributes and facts, and otherwise from its contents.
    Known,
    /// From its attributes, each with a default (HTML `canvas`).
    Defaulted,
    /// One size for every element of the kind, without a ratio.
    Fixed(f64, f64),
}

fn natural(element: &sm::Element) -> Option<Natural> {
    match element.tag.to_ascii_lowercase().as_str() {
        "img" => Some(Natural::Known),
        "svg" if element.props.contains_key("viewBox") => Some(Natural::Known),
        "svg" | "canvas" => Some(Natural::Defaulted),
        "video" => Some(Natural::Known),
        "iframe" => Some(Natural::Fixed(DEFAULT_SIZE.0, DEFAULT_SIZE.1)),
        "audio" => Some(Natural::Fixed(SOUND.0, SOUND.1)),
        "object" if element.children.is_empty() => {
            Some(Natural::Fixed(DEFAULT_SIZE.0, DEFAULT_SIZE.1))
        }
        _ => None,
    }
}

/// What an element declares for one of its sizes.
enum Declared {
    Auto,
    /// A length that does not depend on the axis it is resolved in.
    Length,
    /// A percentage, a viewport length and any other value.
    Other,
}

fn declared(element: &sm::Element, property: P) -> Declared {
    let Some(declaration) = element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == property)
    else {
        return Declared::Auto;
    };
    match &declaration.value {
        _ if declaration.when.is_some() => Declared::Other,
        sm::StyleValue::Keyword { value } if value == "auto" => Declared::Auto,
        sm::StyleValue::Length {
            unit: sm::LengthUnit::Px | sm::LengthUnit::Em | sm::LengthUnit::Rem,
            ..
        } => Declared::Length,
        _ => Declared::Other,
    }
}

/// Whether both sizes are lengths, so that no natural size is needed.
fn sized(element: &sm::Element) -> bool {
    [P::Width, P::Height]
        .into_iter()
        .all(|property| matches!(declared(element, property), Declared::Length))
}

/// Whether part of the image is shown, which is measured along the axes of the picture.
fn cropped(element: &sm::Element) -> bool {
    element.style.iter().any(|declaration| {
        declaration.property == P::ImageCrop
            && !matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "none")
    })
}

/// Whether the size of the element is known in the logical layout.
pub(super) fn turns(element: &sm::Element) -> bool {
    match natural(element) {
        None => false,
        Some(_) if sized(element) => true,
        // Without a ratio, an unresolved percentage would need the natural size again.
        Some(Natural::Fixed(..)) => [P::Width, P::Height]
            .into_iter()
            .all(|property| !matches!(declared(element, property), Declared::Other)),
        Some(Natural::Known | Natural::Defaulted) => !cropped(element),
    }
}

/// Exchanges the natural width and height of a replaced element. Its declarations are still
/// the physical ones.
pub(super) fn transpose(element: &mut sm::Element) {
    if sized(element) {
        return;
    }
    match natural(element) {
        None => {}
        Some(Natural::Known) => exchange(element),
        Some(Natural::Defaulted) => {
            exchange(element);
            let (width, height) = DEFAULT_SIZE;
            for (name, value) in [("width", height), ("height", width)] {
                element
                    .props
                    .entry(name.to_owned())
                    .or_insert_with(|| literal(value.into()));
            }
        }
        Some(Natural::Fixed(width, height)) => {
            for (property, value) in [(P::Width, width), (P::Height, height)] {
                if matches!(declared(element, property), Declared::Auto) {
                    element.style.push(inline_layout_declaration(
                        property,
                        sm::StyleValue::Length {
                            value,
                            unit: sm::LengthUnit::Px,
                        },
                        &element.location,
                    ));
                }
            }
        }
    }
}

fn exchange(element: &mut sm::Element) {
    for (across, down) in SIDES {
        let (width, height) = (element.props.remove(across), element.props.remove(down));
        for (name, value) in [(across, height), (down, width)] {
            if let Some(value) = value {
                element.props.insert(name.to_owned(), value);
            }
        }
    }
    let Some(view_box) = element.props.get("viewBox").and_then(literal_expr) else {
        return;
    };
    let parts: Vec<&str> = view_box
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|part| !part.is_empty())
        .collect();
    if let [x, y, width, height] = parts[..] {
        let turned = format!("{y} {x} {height} {width}");
        element
            .props
            .insert("viewBox".to_owned(), literal(turned.into()));
    }
}

fn literal(value: serde_json::Value) -> sm::Expr {
    sm::Expr::Literal { value }
}
