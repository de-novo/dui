//! The scenes the cells draw: a small element tree with the declarations of each element.
use crate::{Result, adapter_root};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Map, Number, Value, json};
use sha2::{Digest, Sha256};
use std::fs;

#[derive(Clone, Debug)]
pub struct Decl {
    pub property: String,
    pub value: Value,
    pub when: Option<Value>,
    pub source: Option<String>,
}

/// A test font of the cells (`scripts/generate-cell-fonts.py` writes them), so that text has
/// the same glyphs on every machine whatever fonts are installed.
#[derive(Clone, Debug)]
pub struct CellFont {
    pub family: String,
    pub path: String,
    pub sha256: String,
    pub bytes: usize,
    pub base64: String,
}

#[derive(Clone, Debug, Default)]
pub struct SceneNode {
    pub id: String,
    pub tag: String,
    pub role: Option<String>,
    pub text: Option<String>,
    pub props: Map<String, Value>,
    pub style: Vec<Decl>,
    pub children: Vec<SceneNode>,
    /// `before`, `after`, `firstLetter` or `firstLine` boxes, as extraction writes them.
    pub generated_boxes: Vec<(&'static str, SceneNode)>,
    /// The element whose style the cell sets.
    pub target: bool,
    /// Another element that takes the cell's declarations.
    pub cell_target: bool,
    /// Declarations only the baseline draws, for a value Chrome draws as every other: the
    /// baseline shows what an effect would look like, so that the cell still proves its scene
    /// shows the effect.
    pub baseline_style: Vec<Decl>,
    /// On the root: the test fonts the scene draws with.
    pub fonts: Vec<CellFont>,
}

/// A number as JavaScript writes it in JSON: a whole one without a fraction.
pub fn number_value(value: f64) -> Value {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value is whole and small"
    )]
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Value::from(value as i64)
    } else {
        Number::from_f64(value).map_or(Value::Null, Value::Number)
    }
}

pub fn length(value: impl Into<f64>, unit: &str) -> Value {
    json!({ "kind": "length", "value": number_value(value.into()), "unit": unit })
}

pub fn number(value: impl Into<f64>) -> Value {
    json!({ "kind": "number", "value": number_value(value.into()) })
}

pub fn color(value: &str) -> Value {
    json!({ "kind": "color", "value": value })
}

pub fn keyword(value: &str) -> Value {
    json!({ "kind": "keyword", "value": value })
}

/// A length without a kind, as the parts of a structured value write it.
pub fn bare(value: impl Into<f64>, unit: &str) -> Value {
    json!({ "value": number_value(value.into()), "unit": unit })
}

pub fn px(value: impl Into<f64>) -> Value {
    bare(value, "px")
}

/// `12px`, `50%`, `#0080ff`, or else a keyword.
pub fn text_value(input: &str) -> Value {
    let hex = input.strip_prefix('#').unwrap_or_default();
    let is_hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    if [6, 8].contains(&hex.len()) && hex.chars().all(is_hex) {
        return color(input);
    }
    let unit = input
        .find(|c: char| !(c.is_ascii_digit() || "-.".contains(c)))
        .unwrap_or(input.len());
    let (amount, unit) = input.split_at(unit);
    let named = unit == "%" || (!unit.is_empty() && unit.chars().all(|c| c.is_ascii_lowercase()));
    match amount.parse::<f64>() {
        Ok(amount) if named => length(amount, if unit == "%" { "percent" } else { unit }),
        _ => keyword(input),
    }
}

/// What a scene may write as the value of a declaration.
pub trait StyleInput {
    fn value(self) -> Value;
}
impl StyleInput for &str {
    fn value(self) -> Value {
        text_value(self)
    }
}
impl StyleInput for String {
    fn value(self) -> Value {
        text_value(&self)
    }
}
impl StyleInput for i32 {
    fn value(self) -> Value {
        number(self)
    }
}
impl StyleInput for f64 {
    fn value(self) -> Value {
        number(self)
    }
}
impl StyleInput for Value {
    fn value(self) -> Value {
        self
    }
}

pub fn decl(property: &str, value: impl StyleInput) -> Decl {
    Decl {
        property: property.to_owned(),
        value: value.value(),
        when: None,
        source: None,
    }
}

/// Declarations in order: `style! { width: "10px", opacity: 0.5 }`.
#[macro_export]
macro_rules! style {
    ($($property:ident: $value:expr),* $(,)?) => {
        vec![$($crate::scene::decl(stringify!($property), $value)),*]
    };
}

pub fn el(tag: &str, style: Vec<Decl>) -> SceneNode {
    SceneNode {
        tag: tag.to_owned(),
        style,
        ..SceneNode::default()
    }
}

pub fn div(style: Vec<Decl>) -> SceneNode {
    el("div", style)
}

impl SceneNode {
    pub fn id(mut self, id: &str) -> Self {
        id.clone_into(&mut self.id);
        self
    }

    pub fn text(mut self, text: &str) -> Self {
        self.text = Some(text.to_owned());
        self
    }

    pub fn with(mut self, children: impl IntoIterator<Item = SceneNode>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn prop(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.props.insert(name.to_owned(), value.into());
        self
    }

    /// Declarations after those the element has.
    pub fn and(mut self, style: impl IntoIterator<Item = Decl>) -> Self {
        self.style.extend(style);
        self
    }

    pub fn target(mut self) -> Self {
        self.target = true;
        self
    }

    pub fn font(mut self, file: &str, family: &str) -> Result<Self> {
        self.fonts.push(cell_font(file, family)?);
        Ok(self)
    }

    /// The nodes a cell's target may be: the element, its children, then its generated boxes.
    pub fn find(&self, wanted: &dyn Fn(&SceneNode) -> bool) -> Option<&SceneNode> {
        if wanted(self) {
            return Some(self);
        }
        let boxes = self.generated_boxes.iter().map(|(_, node)| node);
        self.children
            .iter()
            .chain(boxes)
            .find_map(|child| child.find(wanted))
    }

    pub fn find_mut(&mut self, wanted: &dyn Fn(&SceneNode) -> bool) -> Option<&mut SceneNode> {
        if wanted(self) {
            return Some(self);
        }
        let boxes = self.generated_boxes.iter_mut().map(|(_, node)| node);
        self.children
            .iter_mut()
            .chain(boxes)
            .find_map(|child| child.find_mut(wanted))
    }

    pub fn target_mut(&mut self) -> Result<&mut SceneNode> {
        self.find_mut(&|node| node.target)
            .ok_or_else(|| "the scene has no target".into())
    }

    /// Changes every element that takes the cell's declarations.
    pub fn each_target(&mut self, change: &mut dyn FnMut(&mut SceneNode)) {
        if self.target || self.cell_target {
            change(self);
        }
        for child in &mut self.children {
            child.each_target(change);
        }
        for (_, node) in &mut self.generated_boxes {
            node.each_target(change);
        }
    }

    /// The last value the element declares for a property.
    pub fn declared(&self, property: &str) -> Option<&Value> {
        let mut own = self.style.iter().rev();
        own.find(|entry| entry.property == property)
            .map(|entry| &entry.value)
    }
}

/// The font `file` of `fixtures/cell-fonts` under the model family `family`.
pub fn cell_font(file: &str, family: &str) -> Result<CellFont> {
    let path = format!("fixtures/cell-fonts/{file}");
    let bytes = fs::read(adapter_root().join(&path)).map_err(|error| format!("{path}: {error}"))?;
    Ok(CellFont {
        family: family.to_owned(),
        path,
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        bytes: bytes.len(),
        base64: STANDARD.encode(bytes),
    })
}
