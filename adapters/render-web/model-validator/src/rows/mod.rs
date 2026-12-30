//! The tables of the newer style properties: one row for each property with a CSS counterpart
//! of its own. A row holds the values its cells test, a scene in which the value visibly
//! matters, and the browser-native CSS that draws it, written from the specification.
mod boxes;
mod depth_motion;
mod edges;
mod effects;
mod images;
mod layout;
mod lines;
mod platform;
mod scrolling;
mod strokes;
mod strut;
mod text;
mod typesetting;
mod vector;

use crate::{
    Result,
    css::{Values, kebab, pixels, scalar, word},
    scene::{SceneNode, StyleInput},
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};

/// What the reference CSS of a value may depend on.
pub struct Case<'a> {
    pub value: &'a Value,
    /// The winning values of the element.
    pub values: &'a Values,
    pub tag: &'a str,
}

impl Case<'_> {
    pub fn own(&self, property: &str) -> Option<&Value> {
        self.values.get(property)
    }

    /// The CSS text of one of the element's scalar values.
    pub fn text(&self, property: &str) -> Option<String> {
        scalar(self.own(property))
    }

    pub fn word(&self, property: &str) -> Option<&str> {
        word(self.own(property))
    }

    pub fn px(&self, property: &str) -> Option<f64> {
        pixels(self.own(property))
    }
}

type Css = Box<dyn Fn(&Case) -> Vec<String> + Send + Sync>;
type ChildCss = Box<dyn Fn(&Case, &Values) -> Vec<String> + Send + Sync>;
type Html = Box<dyn Fn(&Case) -> String + Send + Sync>;
type TextHtml = Box<dyn Fn(&str, &Case) -> String + Send + Sync>;
type Attributes = Box<dyn Fn(&Value) -> Vec<(String, String)> + Send + Sync>;
type Amount = Box<dyn Fn(&str) -> Option<f64> + Send + Sync>;
type Contrast = Box<dyn Fn(f64) -> f64 + Send + Sync>;

/// How one model property is proved on the web.
pub struct Row {
    /// The value of the token cell and of the parent in the inherit cell.
    pub value: Value,
    /// The value the target holds before the cell's own; the baseline paints it.
    pub contrast: Value,
    pub scene: SceneNode,
    /// A scene of the percentage cell, where only a percentage needs a different basis and a
    /// measured contrast: the least number of pixels that must differ.
    pub percent_scene: Option<(SceneNode, i32)>,
    pub css: Css,
    pub mapping: String,
    /// The amounts of the number cell and its contrast, where the shared ones do not fit.
    pub numbers: Option<(f64, f64)>,
    /// The amount of the length cell of a unit, where the shared example does not fit.
    pub length_amount: Option<Amount>,
    /// The amount of the contrast of a length cell, where the shared `+ 13` does not fit.
    pub length_contrast: Option<Contrast>,
    /// The contrast of a keyword cell, where neither `value` nor `contrast` differs from it.
    pub word_contrasts: Vec<(&'static str, Value)>,
    /// Markup attributes the reference draws a winning value with, where CSS has none.
    pub attributes: Option<Attributes>,
    /// CSS of each child, from the case of the element and the child's winning values.
    pub child_css: Option<ChildCss>,
    /// Markup the reference appends as the element's last child for a winning value.
    pub append_html: Option<Html>,
    /// The element's own text, already escaped, as the reference writes it when the element
    /// declares the property: for constructions on the glyphs rather than on the box.
    pub text_html: Option<TextHtml>,
    /// The reference writes the row's CSS only on an element with text of its own.
    pub own_text_only: bool,
    /// The adapter loads an image's asset only against a base URL; a data URL resolves to
    /// itself.
    pub loads_images: bool,
    /// The reference and the baseline are captured in turn at the target's place on the page,
    /// for scenes whose drawing Chrome rasterizes by page position (boxes turned in 3D).
    pub stages_in_turn: bool,
}

fn same_meaning(name: &str) -> String {
    format!("adapter writes the model value as the CSS {name} of the same meaning")
}

/// A row that writes no CSS yet.
pub fn row(value: impl StyleInput, contrast: impl StyleInput, scene: SceneNode) -> Row {
    Row {
        value: value.value(),
        contrast: contrast.value(),
        scene,
        percent_scene: None,
        css: Box::new(|_| Vec::new()),
        mapping: same_meaning("construction"),
        numbers: None,
        length_amount: None,
        length_contrast: None,
        word_contrasts: Vec::new(),
        attributes: None,
        child_css: None,
        append_html: None,
        text_html: None,
        own_text_only: false,
        loads_images: false,
        stages_in_turn: false,
    }
}

impl Row {
    /// The value is one CSS property of the same meaning.
    pub fn css(self, name: &str) -> Self {
        self.css_words(name, &[])
    }

    /// One CSS property; `words` respells model keywords that CSS writes in another way.
    pub fn css_words(self, name: &str, words: &'static [(&str, &str)]) -> Self {
        let css = name.to_owned();
        let own = move |case: &Case| {
            let text = word(Some(case.value))
                .and_then(|own| words.iter().find(|(model, _)| *model == own))
                .map(|(_, css)| (*css).to_owned())
                .or_else(|| scalar(Some(case.value)));
            text.map(|text| format!("{css}: {text}"))
                .into_iter()
                .collect()
        };
        self.draw(own).named(name)
    }

    pub fn draw(mut self, css: impl Fn(&Case) -> Vec<String> + Send + Sync + 'static) -> Self {
        self.css = Box::new(css);
        self
    }

    /// What of CSS has the meaning of the value.
    pub fn named(self, name: &str) -> Self {
        let mapping = same_meaning(name);
        self.mapping(&mapping)
    }

    pub fn mapping(mut self, mapping: &str) -> Self {
        mapping.clone_into(&mut self.mapping);
        self
    }

    pub fn numbers(mut self, test: f64, contrast: f64) -> Self {
        self.numbers = Some((test, contrast));
        self
    }

    pub fn amounts(mut self, amount: impl Fn(&str) -> Option<f64> + Send + Sync + 'static) -> Self {
        self.length_amount = Some(Box::new(amount));
        self
    }

    /// The contrast of a length cell is `factor` times as long.
    pub fn times(mut self, factor: f64) -> Self {
        self.length_contrast = Some(Box::new(move |amount| amount * factor));
        self
    }

    /// The contrast of a length cell is `part` times shorter.
    pub fn over(mut self, part: f64) -> Self {
        self.length_contrast = Some(Box::new(move |amount| amount / part));
        self
    }

    /// Small lengths, for a property whose effect saturates early: a divider inset longer than
    /// its segment, an elevation past the last level, a clip margin past the overflow. Their
    /// contrast is twice as long.
    pub fn small_lengths(self) -> Self {
        self.amounts(|unit| Some(small_length(unit))).times(2.0)
    }

    pub fn unless(mut self, word: &'static str, contrast: impl StyleInput) -> Self {
        self.word_contrasts.push((word, contrast.value()));
        self
    }

    pub fn on_percent(mut self, scene: SceneNode, least: i32) -> Self {
        self.percent_scene = Some((scene, least));
        self
    }

    pub fn attributes(
        mut self,
        attributes: impl Fn(&Value) -> Vec<(String, String)> + Send + Sync + 'static,
    ) -> Self {
        self.attributes = Some(Box::new(attributes));
        self
    }

    pub fn children(
        mut self,
        css: impl Fn(&Case, &Values) -> Vec<String> + Send + Sync + 'static,
    ) -> Self {
        self.child_css = Some(Box::new(css));
        self
    }

    pub fn append(mut self, html: impl Fn(&Case) -> String + Send + Sync + 'static) -> Self {
        self.append_html = Some(Box::new(html));
        self
    }

    /// A row drawn on the element's text.
    pub fn on_text(mut self, html: impl Fn(&str, &Case) -> String + Send + Sync + 'static) -> Self {
        self.text_html = Some(Box::new(html));
        self.own_text()
    }

    pub fn own_text(mut self) -> Self {
        self.own_text_only = true;
        self
    }

    pub fn loads_images(mut self) -> Self {
        self.loads_images = true;
        self
    }

    pub fn in_turn(mut self) -> Self {
        self.stages_in_turn = true;
        self
    }
}

/// Whether a unit is of the viewport or of a container.
pub fn is_screen_unit(unit: &str) -> bool {
    let rest = unit.strip_prefix(['s', 'l', 'd']).unwrap_or(unit);
    rest.starts_with('v') || unit.starts_with("cq")
}

/// Lengths of about 4 to 9 CSS pixels in every unit, in both views.
pub fn small_length(unit: &str) -> f64 {
    match unit {
        "percent" => 30.0,
        "em" | "rem" | "lh" | "rlh" => 0.3,
        "pt" | "sp" => 4.5,
        "px" | "dp" => 6.0,
        _ if is_screen_unit(unit) => 0.5,
        _ => 0.6,
    }
}

/// `TopLeft` as `top-left`.
pub fn side(name: &str) -> String {
    kebab(name).trim_start_matches('-').to_owned()
}

/// The rows of one table.
pub type Table = Vec<(String, Row)>;

/// Names the rows of a table.
#[macro_export]
macro_rules! table {
    ($($property:ident: $row:expr),* $(,)?) => {
        vec![$((stringify!($property).to_owned(), $row)),*]
    };
}

fn build() -> Result<BTreeMap<String, Row>> {
    let tables = [
        text::rows(),
        vector::rows(),
        effects::rows(),
        boxes::rows(),
        layout::rows()?,
        depth_motion::rows()?,
        scrolling::rows(),
        typesetting::rows()?,
        lines::rows()?,
        strut::rows()?,
        strokes::rows(),
        edges::rows(),
        platform::rows()?,
    ];
    let mut out = BTreeMap::new();
    for (property, row) in tables.into_iter().flatten() {
        if out.contains_key(&property) {
            return Err(format!("two table rows for {property}").into());
        }
        out.insert(property, row);
    }
    Ok(out)
}

/// The row of a property, if it has one.
pub fn find(property: &str) -> Result<Option<&'static Row>> {
    static ROWS: OnceLock<std::result::Result<BTreeMap<String, Row>, String>> = OnceLock::new();
    let rows = ROWS.get_or_init(|| build().map_err(|error| error.to_string()));
    Ok(rows.as_ref().map_err(Clone::clone)?.get(property))
}
