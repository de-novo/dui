//! Draws platform controls. An app that writes `Switch(checked = true)` shows a complete
//! control that the platform draws. [`expand`] replaces the content of such an element with
//! parts: ordinary boxes, paints, texts and vector shapes. A renderer needs no knowledge of
//! controls. What each platform draws is data in `rules/controls`, with its source.
//! See docs/en/source-model.md, "Platform controls".

mod app_size;
mod condition;
pub(crate) mod copy;
mod draw;
mod drawing;
mod fitted;
mod hands;
mod hsv;
mod moves;
mod numbers;
mod parts;
mod repetition;
mod selected_text;
mod shapes;
mod size_class;
mod style_marks;
pub use style_marks::is_major_tick;
mod table;
mod value;

#[cfg(test)]
mod row_tests;
#[cfg(test)]
mod tests;

use crate::source_model::{ColorScheme, Node, SourceModel, animation::Animation};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
use table::{ColorToken, Glyph, Look, Table, TextStyle};

/// The look tables, by name.
pub struct Looks {
    tables: BTreeMap<String, Table>,
}

impl Looks {
    /// Reads look tables. `extends` must name another table of the set, one that extends
    /// none: a look takes what it lacks from one other look, never through a chain.
    pub fn parse(texts: &[&str]) -> Result<Self, String> {
        let mut tables = BTreeMap::new();
        for text in texts {
            let table: Table = serde_json::from_str(text).map_err(|error| error.to_string())?;
            if table.schema_version != 1 {
                return Err(format!("{}: unknown schema version", table.look));
            }
            if let Some(table) = tables.insert(table.look.clone(), table) {
                return Err(format!("two tables are called {}", table.look));
            }
        }
        let looks = Self { tables };
        for table in looks.tables.values() {
            if let Some(name) = &table.extends {
                match looks.tables.get(name) {
                    None => return Err(format!("{}: extends no known look {name}", table.look)),
                    Some(base) if base.extends.is_some() => {
                        return Err(format!(
                            "{}: extends {name}, which extends another look",
                            table.look
                        ));
                    }
                    Some(_) => {}
                }
            }
            let chain = Chain::new(looks.chain(&table.look));
            let colors = table.colors.values().map(|token| &token.source);
            let texts = table.text.values().map(|style| &style.source);
            let glyphs = table.glyphs.values().map(|glyph| &glyph.source);
            let controls = table.controls.values().map(|control| &control.source);
            for source in colors.chain(texts).chain(glyphs).chain(controls) {
                if chain.source(source).is_none() {
                    return Err(format!("{}: {source} names no page", table.look));
                }
            }
        }
        Ok(looks)
    }

    /// The looks this version ships.
    pub fn built_in() -> Result<&'static Self, String> {
        static LOOKS: OnceLock<Result<Looks, String>> = OnceLock::new();
        LOOKS
            .get_or_init(|| {
                Self::parse(&[
                    include_str!("../../../rules/controls/material3.v1.json"),
                    include_str!("../../../rules/controls/android-views.v1.json"),
                    include_str!("../../../rules/controls/android-material.v1.json"),
                    include_str!("../../../rules/controls/android-material2.v1.json"),
                    include_str!("../../../rules/controls/winui.v1.json"),
                    include_str!("../../../rules/controls/adwaita.v1.json"),
                    include_str!("../../../rules/controls/gtk.v1.json"),
                    include_str!("../../../rules/controls/cupertino.v1.json"),
                    include_str!("../../../rules/controls/qt-quick.v1.json"),
                    include_str!("../../../rules/controls/appkit.v1.json"),
                    include_str!("../../../rules/controls/uikit.v1.json"),
                    include_str!("../../../rules/controls/flutter.v1.json"),
                    include_str!("../../../rules/controls/compose.v1.json"),
                ])
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The kinds a look draws, its own and those of the looks it extends.
    pub fn kinds(&self, look: &str) -> Vec<&str> {
        let mut kinds: Vec<&str> = self
            .chain(look)
            .iter()
            .flat_map(|table| table.controls.keys().map(String::as_str))
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        kinds
    }

    /// The system release whose controls a look describes, when its table states one.
    pub fn system(&self, look: &str) -> Option<&str> {
        self.tables.get(look)?.system.as_deref()
    }

    /// The table of a look, then the one it extends.
    fn chain(&self, look: &str) -> Vec<&Table> {
        let own = self.tables.get(look);
        let base = own
            .and_then(|table| table.extends.as_ref())
            .and_then(|name| self.tables.get(name));
        own.into_iter().chain(base).collect()
    }
}

/// The tables that draw one control: its look, then the look that one extends. Every
/// entry taken from the extended look is noted, as no one measured it for this look.
struct Chain<'a> {
    tables: Vec<&'a Table>,
    borrowed: RefCell<BTreeSet<String>>,
}

impl<'a> Chain<'a> {
    fn new(tables: Vec<&'a Table>) -> Self {
        Self {
            tables,
            borrowed: RefCell::new(BTreeSet::new()),
        }
    }
    fn find<T>(&self, get: impl Fn(&'a Table) -> Option<&'a T>) -> Option<(&'a Table, &'a T)> {
        self.tables
            .iter()
            .find_map(|table| get(table).map(|found| (*table, found)))
    }
    /// [`Self::find`] for an entry that draws: the `what` called `name`.
    fn entry<T>(
        &self,
        what: &str,
        name: &str,
        get: impl Fn(&'a Table) -> Option<&'a T>,
    ) -> Option<(&'a Table, &'a T)> {
        let found = self.find(get);
        if let (Some((table, _)), Some(own)) = (found, self.tables.first())
            && table.look != own.look
        {
            self.borrowed.borrow_mut().insert(format!(
                "The {what} {name} comes from the {} look; it is not measured for {}",
                table.look, own.look
            ));
        }
        found
    }
    /// What the control took from the extended look.
    fn borrowed(&self) -> Vec<String> {
        self.borrowed.borrow().iter().cloned().collect()
    }
    fn control(&self, kind: &str) -> Option<(&'a Table, &'a Look)> {
        self.entry("control", kind, |table| table.controls.get(kind))
    }
    fn color(&self, token: &str) -> Option<&'a ColorToken> {
        self.entry("color", token, |table| table.colors.get(token))
            .map(|(_, c)| c)
    }
    /// Refuses a color of the app's theme that the look has no use for.
    fn know_colors<'n>(&self, mut names: impl Iterator<Item = &'n String>) -> Result<(), String> {
        let look = self.tables.first().map_or("", |table| table.look.as_str());
        match names.find(|name| self.find(|table| table.colors.get(*name)).is_none()) {
            Some(name) => Err(format!("The look {look} has no color {name}")),
            None => Ok(()),
        }
    }
    fn text(&self, name: &str) -> Option<&'a TextStyle> {
        self.entry("text style", name, |table| table.text.get(name))
            .map(|(_, t)| t)
    }
    fn glyph(&self, name: &str) -> Option<&'a Glyph> {
        self.entry("glyph", name, |table| table.glyphs.get(name))
            .map(|(_, g)| g)
    }
    fn source(&self, name: &str) -> Option<&'a String> {
        self.find(|table| table.sources.get(name)).map(|(_, s)| s)
    }
}

/// Draws every control of the model with the built-in looks. `scheme` applies to controls
/// that do not name one. Drawing twice changes nothing. Returns the reason of every
/// placeholder that stands for a control no look describes.
pub fn expand(model: &mut SourceModel, scheme: ColorScheme) -> Result<Vec<String>, String> {
    if !model
        .components
        .iter()
        .any(|component| has_control(&component.root))
    {
        return Ok(Vec::new());
    }
    expand_with(model, Looks::built_in()?, scheme)
}

/// [`expand`] with the caller's looks.
pub fn expand_with(
    model: &mut SourceModel,
    looks: &Looks,
    scheme: ColorScheme,
) -> Result<Vec<String>, String> {
    let mut drawing = Drawing {
        looks,
        scheme,
        undrawn: Vec::new(),
        animations: Vec::new(),
    };
    for component in &mut model.components {
        size_class::spread(&mut component.root, None, looks);
        drawing.expand(&mut component.root, style_marks::Marks::default())?;
    }
    if !drawing.animations.is_empty() {
        model.animations.append(&mut drawing.animations);
        model.animations.sort_by(|a, b| a.id.cmp(&b.id));
    }
    Ok(drawing.undrawn)
}

fn has_control(node: &Node) -> bool {
    matches!(node, Node::Element(element) if element.control.is_some())
        || node.children().into_iter().any(has_control)
}

/// What is known and found while the controls of a model are drawn.
struct Drawing<'a> {
    looks: &'a Looks,
    scheme: ColorScheme,
    undrawn: Vec<String>,
    animations: Vec<Animation>,
}

impl Drawing<'_> {
    fn expand(&mut self, node: &mut Node, parent: style_marks::Marks) -> Result<(), String> {
        let mut marks = parent;
        if let Node::Element(element) = node {
            marks = parent.on(element);
            marks.take(element, self.looks);
            hands::hand_down(element, self.looks)?;
        }
        // The app's content first: a control may hold other controls.
        for child in node.children_mut() {
            self.expand(child, marks)?;
        }
        if let Node::Element(element) = node
            && element
                .control
                .as_ref()
                .is_some_and(|control| control.open.is_none())
        {
            let missing = draw::control(element, self.looks, self.scheme, &mut self.animations)?;
            self.undrawn.extend(missing);
        }
        Ok(())
    }
}
