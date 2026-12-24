//! The parts of a model that every painter and the layout read in one settled form.
//!
//! An element with a semantic role behaves as the HTML element of that role, whatever its
//! source calls it: a container is a block, text and links stand in a line, a text field shows
//! its value and a scroll area scrolls. A style condition on the state of the component holds
//! or not for the declared initial state, unless expansion chose another state before.
//!
//! A few styles decide the shape of a subtree or of a drawing before any style is computed, so
//! their readers see declarations only ([`READ_AS_DECLARED`]). A token there becomes its value,
//! and `inherit` becomes what the parent declares.

use super::component::Component;
use super::length::LengthUnit;
use super::model::SourceModel;
use super::property::StyleProperty;
use super::role::ElementRole;
use super::simple::SimpleInitial;
use super::slot::Slot;
use super::tree::{Condition, Element, Expr, Node, StyleDeclaration};
use super::value::StyleValue;
use serde_json::Value;
use std::collections::BTreeMap;

/// Styles that are read from the declarations of an element, not from its computed style.
const READ_AS_DECLARED: [StyleProperty; 31] = [
    StyleProperty::WritingMode,
    StyleProperty::VerticalGlyphOrientation,
    StyleProperty::CombinedUprightText,
    StyleProperty::SubtreeFit,
    StyleProperty::AlignmentBaseline,
    StyleProperty::PathData,
    StyleProperty::VectorViewBox,
    StyleProperty::ContentLanguage,
    StyleProperty::InitialLetterSize,
    StyleProperty::InitialLetterSink,
    StyleProperty::SpacePriority,
    StyleProperty::SymbolVariant,
    StyleProperty::SymbolScale,
    StyleProperty::FontWeight,
    StyleProperty::Display,
    StyleProperty::Position,
    StyleProperty::Float,
    StyleProperty::BoxSizing,
    StyleProperty::Appearance,
    StyleProperty::ImageCrop,
    StyleProperty::Width,
    StyleProperty::Height,
    StyleProperty::ShapeX,
    StyleProperty::ShapeY,
    StyleProperty::ShapeCenterX,
    StyleProperty::ShapeCenterY,
    StyleProperty::ShapeRadius,
    StyleProperty::ShapeRadiusX,
    StyleProperty::ShapeRadiusY,
    StyleProperty::AspectRatio,
    StyleProperty::BlendMode,
];

/// Expressions deeper than this stay open.
const DEPTH: usize = 32;

/// The HTML element that looks and behaves as the role says. `None` for a role without one of
/// its own: an image is known by its source, and a route outlet shows only its content.
pub fn role_tag(role: ElementRole) -> Option<&'static str> {
    match role {
        ElementRole::Container | ElementRole::Scroll => Some("div"),
        ElementRole::Text => Some("span"),
        ElementRole::Button => Some("button"),
        ElementRole::TextField => Some("input"),
        ElementRole::List => Some("ul"),
        ElementRole::ListItem => Some("li"),
        ElementRole::Link => Some("a"),
        ElementRole::Image | ElementRole::RouteOutlet => None,
    }
}

/// Whether [`settled`] changes anything in the model.
pub fn settles(model: &SourceModel) -> bool {
    let open = |component: &Component| any(&component.root, &States::of(component));
    model.components.iter().any(open)
}

/// The model with its roles and state conditions settled, or `None` when nothing changes.
pub fn settled(model: &SourceModel) -> Option<SourceModel> {
    if !settles(model) {
        return None;
    }
    let mut shown = model.clone();
    for component in &mut shown.components {
        let states = States::of(component);
        change(&mut component.root, &states, &Declared::new());
    }
    Some(shown)
}

/// The initial values of the slots of a component.
struct States(BTreeMap<String, Expr>);

impl States {
    fn of(component: &Component) -> Self {
        let initial = |slot: &Slot| Some((slot.id.clone(), slot.initial.clone()?));
        Self(component.slots.iter().filter_map(initial).collect())
    }

    /// Whether a condition on the state holds. `None` when it depends on something else.
    fn holds(&self, declaration: &StyleDeclaration) -> Option<bool> {
        let condition = declaration.when.as_ref()?;
        let value = self.value(condition.expr.as_ref()?, 0)?;
        Some(match &condition.equals {
            Some(equals) => same(&value, equals),
            None => truthy(&value),
        })
    }

    fn value(&self, expr: &Expr, depth: usize) -> Option<Value> {
        if depth > DEPTH {
            return None;
        }
        let next = |expr: &Expr| self.value(expr, depth + 1);
        // Expressions that need more than the state are left open.
        if let Expr::Literal { value } = expr {
            return Some(value.clone());
        }
        if let Expr::Slot { slot, path } = expr {
            let mut value = next(self.0.get(slot)?)?;
            for field in path {
                value = value.get(field)?.clone();
            }
            return Some(value);
        }
        if let Expr::Conditional {
            condition,
            consequent,
            alternate,
        } = expr
        {
            let arm = if truthy(&next(condition)?) {
                consequent
            } else {
                alternate
            };
            return next(arm);
        }
        if let Expr::Unary { operator, value } = expr {
            let value = next(value)?;
            return match operator.as_str() {
                "!" => Some(Value::Bool(!truthy(&value))),
                "-" => value.as_f64().map(|number| Value::from(-number)),
                "+" => value.as_f64().map(Value::from),
                _ => None,
            };
        }
        if let Expr::Binary {
            operator,
            left,
            right,
        } = expr
        {
            let left = next(left)?;
            return match operator.as_str() {
                "&&" if !truthy(&left) => Some(left),
                "||" if truthy(&left) => Some(left),
                "??" if !left.is_null() => Some(left),
                "&&" | "||" | "??" => next(right),
                operator => compared(operator, &left, &next(right)?).map(Value::Bool),
            };
        }
        None
    }
}

fn compared(operator: &str, left: &Value, right: &Value) -> Option<bool> {
    let numbers = left.as_f64().zip(right.as_f64());
    match operator {
        "===" => Some(same(left, right)),
        "!==" => Some(!same(left, right)),
        "<" => numbers.map(|(left, right)| left < right),
        "<=" => numbers.map(|(left, right)| left <= right),
        ">" => numbers.map(|(left, right)| left > right),
        ">=" => numbers.map(|(left, right)| left >= right),
        _ => None,
    }
}

/// `1` and `1.0` are the same number.
fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => left.as_f64() == right.as_f64(),
        _ => left == right,
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn another_tag(element: &Element) -> Option<&'static str> {
    element
        .role
        .and_then(role_tag)
        .filter(|tag| *tag != element.tag)
}

/// The axes on which a scroll area says nothing about its overflow.
fn silent_axes(element: &Element) -> Vec<StyleProperty> {
    if element.role != Some(ElementRole::Scroll) || element.style.is_empty() {
        return Vec::new();
    }
    [StyleProperty::OverflowX, StyleProperty::OverflowY]
        .into_iter()
        .filter(|axis| element.style.iter().all(|own| own.property != *axis))
        .collect()
}

/// Adds a declaration with the source of the first one.
fn add(element: &mut Element, property: StyleProperty, word: &str) {
    let Some(sample) = element.style.first().cloned() else {
        return;
    };
    element.style.push(StyleDeclaration {
        property,
        value: StyleValue::Keyword {
            value: word.to_owned(),
        },
        when: None,
        ..sample
    });
}

/// The values an element declares for [`READ_AS_DECLARED`], without a condition.
type Declared = BTreeMap<StyleProperty, StyleValue>;

/// The value behind the tokens, or `None` when a token has no value.
fn behind(value: &StyleValue) -> Option<&StyleValue> {
    let mut value = value;
    while let StyleValue::Token { resolved, .. } = value {
        value = resolved.as_deref()?;
    }
    Some(value)
}

fn is_inherit(value: &StyleValue) -> bool {
    matches!(value, StyleValue::Keyword { value } if value == "inherit")
}

/// Whether the declaration only points at its value.
fn points(own: &StyleDeclaration) -> bool {
    READ_AS_DECLARED.contains(&own.property)
        && (is_inherit(&own.value)
            || matches!(own.value, StyleValue::Token { .. }) && behind(&own.value).is_some())
}

/// Whether the value means the same on a child. A length in a unit of the font does not, and
/// a relative weight would count twice.
fn same_on_child(property: StyleProperty, value: &StyleValue) -> bool {
    if property == StyleProperty::FontWeight {
        return matches!(value, StyleValue::Number { .. });
    }
    matches!(
        value,
        StyleValue::Keyword { .. }
            | StyleValue::Number { .. }
            | StyleValue::Length {
                unit: LengthUnit::Px | LengthUnit::Rem | LengthUnit::Percent,
                ..
            }
    )
}

/// What `inherit` takes: the value the parent declares, or else the initial value. An
/// inherited style keeps the keyword, because the value can come from further up.
fn from_parent(property: StyleProperty, parent: &Declared) -> Option<StyleValue> {
    let Some(row) = property.simple() else {
        let value = parent.get(&property)?;
        return same_on_child(property, value).then(|| value.clone());
    };
    if let Some(value) = parent.get(&property) {
        return Some(value.clone());
    }
    match row.initial {
        SimpleInitial::Keyword(word) if !row.inherited => Some(StyleValue::Keyword {
            value: word.to_owned(),
        }),
        SimpleInitial::Keyword(_)
        | SimpleInitial::Color(_)
        | SimpleInitial::Number(_)
        | SimpleInitial::Px(_)
        | SimpleInitial::Percent(_) => None,
    }
}

/// Puts the values in the place of tokens and `inherit`, and returns what the element
/// declares for its children.
fn follow(style: &mut [StyleDeclaration], parent: &Declared) -> Declared {
    let mut declared = Declared::new();
    for own in style {
        if points(own) {
            if let Some(value) = behind(&own.value).cloned() {
                own.value = value;
            }
            if is_inherit(&own.value)
                && let Some(value) = from_parent(own.property, parent)
            {
                own.value = value;
            }
        }
        if READ_AS_DECLARED.contains(&own.property) && own.when.is_none() {
            declared.insert(own.property, own.value.clone());
        }
    }
    declared
}

fn any(node: &Node, states: &States) -> bool {
    let own = matches!(node, Node::Element(element) if another_tag(element).is_some()
        || !silent_axes(element).is_empty()
        || element.style.iter().any(|own| points(own) || states.holds(own).is_some()));
    own || node
        .children()
        .into_iter()
        .chain(generated(node))
        .any(|child| any(child, states))
}

/// The boxes an element generates outside its child list, such as `::first-letter`. Their
/// styles take `inherit` from the element, as those of a child do.
fn generated(node: &Node) -> impl Iterator<Item = &Node> {
    let boxes = if let Node::Element(element) = node {
        element.generated_boxes.as_deref()
    } else {
        None
    };
    boxes.into_iter().flat_map(|boxes| {
        [
            &boxes.before,
            &boxes.after,
            &boxes.first_letter,
            &boxes.first_line,
        ]
        .into_iter()
        .flatten()
    })
}

fn change(node: &mut Node, states: &States, parent: &Declared) {
    let mut declared = None;
    if let Node::Element(element) = node {
        if let Some(tag) = another_tag(element) {
            // A link of the web has a color of its own. One that is a link only by its role
            // keeps the color of the text around it.
            if element.role == Some(ElementRole::Link)
                && element
                    .style
                    .iter()
                    .all(|own| own.property != StyleProperty::Color)
            {
                add(element, StyleProperty::Color, "inherit");
            }
            element.tag = tag.to_owned();
        }
        element.style.retain(|own| states.holds(own) != Some(false));
        for own in &mut element.style {
            if states.holds(own) == Some(true)
                && let Some(condition) = &mut own.when
            {
                condition.expr = None;
                condition.equals = None;
                if *condition == Condition::default() {
                    own.when = None;
                }
            }
        }
        for property in silent_axes(element) {
            add(element, property, "auto");
        }
        declared = Some(follow(&mut element.style, parent));
    }
    let declared = declared.as_ref().unwrap_or(parent);
    for child in node.children_mut() {
        change(child, states, declared);
    }
    if let Node::Element(element) = node
        && let Some(boxes) = element.generated_boxes.as_deref_mut()
    {
        let own = [
            &mut boxes.before,
            &mut boxes.after,
            &mut boxes.first_letter,
            &mut boxes.first_line,
        ];
        for child in own.into_iter().flatten() {
            change(child, states, declared);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(slots: Value, target: Value) -> SourceModel {
        let location = json!({"file":"a.tsx","line":1,"column":1,"start":0,"end":1});
        let mut target = target;
        target["kind"] = "element".into();
        target["id"] = "target".into();
        target["location"] = location.clone();
        for own in target["style"].as_array_mut().expect("style") {
            own["from"] = json!({"syntax":"inline","text":"","location":location});
        }
        let mut slots = slots;
        for slot in slots.as_array_mut().expect("slots") {
            slot["kind"] = "local".into();
            slot["type"] = json!({"kind":"boolean"});
            slot["origin"] = "syntax".into();
            slot["location"] = location.clone();
        }
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name":"test","version":"1"},
            "files": [{"path":"a.tsx","language":"typescript","sha256":"0".repeat(64)}],
            "components": [{
                "id":"a.tsx#A","name":"A","location":location,"slots":slots,"root":target,
            }],
        }))
        .expect("model")
    }

    fn target(model: &SourceModel) -> &Element {
        let Node::Element(element) = &model.components[0].root else {
            panic!("an element");
        };
        element
    }

    #[test]
    fn a_role_decides_which_element_it_is() {
        let with = |tag: &str, role: &str| {
            let model = model(json!([]), json!({"tag": tag, "role": role, "style": []}));
            settled(&model).map(|model| target(&model).tag.clone())
        };
        assert_eq!(with("span", "container").as_deref(), Some("div"));
        assert_eq!(with("div", "text").as_deref(), Some("span"));
        assert_eq!(with("div", "link").as_deref(), Some("a"));
        assert_eq!(with("div", "textField").as_deref(), Some("input"));
        assert_eq!(with("div", "container"), None);
        assert_eq!(with("div", "image"), None);
    }

    #[test]
    fn a_scroll_area_scrolls_unless_it_says_otherwise() {
        let overflow = |style: Value| {
            let model = model(
                json!([]),
                json!({"tag":"div","role":"scroll","style":style}),
            );
            let shown = settled(&model).unwrap_or(model);
            target(&shown)
                .style
                .iter()
                .filter(|own| {
                    [StyleProperty::OverflowX, StyleProperty::OverflowY].contains(&own.property)
                })
                .count()
        };
        let color = json!({"property":"color","value":{"kind":"color","value":"#111111"}});
        assert_eq!(overflow(json!([color])), 2);
        let hidden = json!({"property":"overflowX","value":{"kind":"keyword","value":"hidden"}});
        let shown = json!({"property":"overflowY","value":{"kind":"keyword","value":"visible"}});
        assert_eq!(overflow(json!([hidden, shown])), 2);
    }

    #[test]
    fn styles_read_as_declared_have_their_value() {
        let word = |value: &str| json!({"kind":"keyword","value":value});
        let token = json!({"kind":"token","token":"t#a","resolved":word("vertical-rl")});
        let own = |property: &str, value: Value| json!([{"property":property,"value":value}]);
        let of = |parent: Value, value: Value, property: &str| {
            let model = model(json!([]), json!({"tag":"div","style":own(property, value)}));
            let mut outer = model.clone();
            let mut root = target(&outer).clone();
            root.style = target(&self::tests::model(
                json!([]),
                json!({"tag":"div","style":parent}),
            ))
            .style
            .clone();
            root.children = vec![model.components[0].root.clone()];
            outer.components[0].root = Node::Element(root);
            let shown = settled(&outer).unwrap_or(outer);
            let Node::Element(child) = &target(&shown).children[0] else {
                panic!("an element");
            };
            child.style[0].value.clone()
        };
        let keyword = |value: &str| StyleValue::Keyword {
            value: value.to_owned(),
        };
        assert_eq!(of(json!([]), token, "writingMode"), keyword("vertical-rl"));
        let fit = own("subtreeFit", word("cover"));
        assert_eq!(of(fit, word("inherit"), "subtreeFit"), keyword("cover"));
        assert_eq!(
            of(json!([]), word("inherit"), "subtreeFit"),
            keyword("normal")
        );
        // The writing mode can come from further up than the parent.
        assert_eq!(
            of(json!([]), word("inherit"), "writingMode"),
            keyword("inherit")
        );
        let number = |value: f64| json!({"kind":"number","value":value});
        let three = json!({"kind":"token","token":"t#b","resolved":number(3.0)});
        assert_eq!(
            of(json!([]), three.clone(), "initialLetterSize"),
            StyleValue::Number { value: 3.0 }
        );
        let paragraph = own("initialLetterSize", three);
        assert_eq!(
            of(paragraph, word("inherit"), "initialLetterSize"),
            StyleValue::Number { value: 3.0 }
        );
        let fixed = own("position", word("fixed"));
        assert_eq!(of(fixed, word("inherit"), "position"), keyword("fixed"));
        let length = |unit: &str| own("width", json!({"kind":"length","value":2.0,"unit":unit}));
        assert_eq!(
            of(length("px"), word("inherit"), "width"),
            StyleValue::Length {
                value: 2.0,
                unit: LengthUnit::Px,
            }
        );
        // `2em` of the parent is not `2em` of a child with another font size.
        assert_eq!(
            of(length("em"), word("inherit"), "width"),
            keyword("inherit")
        );
    }

    #[test]
    fn a_condition_on_the_state_reads_the_initial_state() {
        let slot = |initial: Value| json!([{"id":"a#on","name":"on","initial":initial}]);
        let style = |expr: Value, equals: Value| {
            json!([{
                "property":"color",
                "value":{"kind":"color","value":"#0000ff"},
                "when":{"expr":expr,"equals":equals},
            }])
        };
        let on = json!({"kind":"slot","slot":"a#on"});
        let holds = |slots: Value, expr: &Value, equals: Value| {
            let model = model(
                slots,
                json!({"tag":"div","style":style(expr.clone(), equals)}),
            );
            settled(&model).map(|shown| {
                let style = &target(&shown).style;
                style.first().is_some_and(|own| own.when.is_none())
            })
        };
        let literal = |value: Value| json!({"kind":"literal","value":value});
        assert_eq!(
            holds(slot(literal(true.into())), &on, true.into()),
            Some(true)
        );
        assert_eq!(
            holds(slot(literal(false.into())), &on, true.into()),
            Some(false)
        );
        let not = json!({"kind":"unary","operator":"!","value":on});
        assert_eq!(
            holds(slot(literal(false.into())), &not, true.into()),
            Some(true)
        );
        let equal = json!({"kind":"binary","operator":"===","left":on,"right":literal(2.into())});
        assert_eq!(
            holds(slot(literal(json!(2.0))), &equal, true.into()),
            Some(true)
        );
        // A state that nothing tells stays open.
        assert_eq!(
            holds(json!([{"id":"a#on","name":"on"}]), &on, true.into()),
            None
        );
    }

    #[test]
    fn a_generated_box_follows_tokens_and_the_element_it_belongs_to() {
        let size = |value: Value| {
            let location = json!({"file":"a.tsx","line":1,"column":1,"start":0,"end":1});
            let from = json!({"syntax":"inline","text":"","location":location});
            let model = model(
                json!([]),
                json!({
                    "tag":"p",
                    "style":[{"property":"initialLetterSize","value":{"kind":"number","value":3}}],
                    "generatedBoxes":{"firstLetter":{
                        "kind":"element","id":"letter","tag":"dui:first-letter",
                        "location":location,
                        "style":[{"property":"initialLetterSize","value":value,"from":from}],
                    }},
                }),
            );
            let shown = settled(&model).expect("settled");
            let boxes = target(&shown).generated_boxes.as_deref().expect("boxes");
            let Some(Node::Element(letter)) = &boxes.first_letter else {
                panic!("a letter");
            };
            letter.style[0].value.clone()
        };
        let three = StyleValue::Number { value: 3.0 };
        assert_eq!(size(json!({"kind":"keyword","value":"inherit"})), three);
        assert_eq!(
            size(json!({"kind":"token","token":"t","resolved":{"kind":"number","value":3}})),
            three
        );
    }
}
