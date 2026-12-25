//! The style that an app gives a part of a control, such as the thumb of a slider. An app and the
//! model name a part by what it is on the screen. `rules/control-parts.v1.json` says which parts of
//! the looks that is, so that no look and no renderer needs to know about it.
//!
//! What counts, from the weakest: the look, the colors of the app's theme, the app's style for the
//! control as a whole, and the app's style for the part.

use super::{
    draw::{Scene, Slots},
    table::{Part, Values},
    value::{Style, color, property, rounded},
};
use crate::source_model::{
    Control, ControlPart, Node, StyleDeclaration, StyleProperty as P, StyleValue as V,
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PartNames {
    pub schema_version: u32,
    /// What the file is for, for its readers.
    #[serde(rename = "description")]
    _description: String,
    /// Every name with what it stands for on the screen.
    pub parts: BTreeMap<String, String>,
    /// Kind of control to the name of a part to its places in the looks.
    pub kinds: BTreeMap<String, BTreeMap<String, Vec<Place>>>,
    /// A style of a whole control that fills one of its parts, such as `controlThumbColor`, for
    /// the looks that do not read it themselves.
    pub fills: BTreeMap<String, String>,
    #[serde(default)]
    keep_look_fill: Vec<KeptFill>,
}

/// A look that keeps its own fill despite a tint on the whole control.
/// An explicit style of the part still applies.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptFill {
    look: String,
    kind: String,
    property: String,
}

/// One place where a look draws the part.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(from = "Written")]
pub(super) struct Place {
    /// The name of the part in the look.
    pub name: String,
    /// The looks that this holds for. None means every look.
    pub looks: Vec<String>,
    pub conditions: Vec<String>,
    /// The slots of the control that this holds for, of the controls that the app puts into it.
    /// None means everywhere.
    pub slots: Vec<String>,
    /// The property that takes a value in the place of another one: the fill of a mark that is a
    /// ring is the color of its line.
    pub takes: BTreeMap<P, String>,
    /// The properties that reach this place, such as the size of the text that a box beside it is as
    /// high as. None means every one.
    pub only: Vec<P>,
    /// The part of the control in this place, which is a control itself, or of each control in it.
    pub gives: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Name(String),
    Rule(Rule),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    name: String,
    #[serde(default)]
    looks: Vec<String>,
    #[serde(default, rename = "if")]
    conditions: Vec<String>,
    #[serde(default, rename = "in")]
    slots: Vec<String>,
    #[serde(default)]
    takes: BTreeMap<P, String>,
    #[serde(default)]
    only: Vec<P>,
    gives: Option<String>,
}

impl From<Written> for Place {
    fn from(written: Written) -> Self {
        match written {
            Written::Name(name) => Self {
                name,
                ..Self::default()
            },
            Written::Rule(rule) => Self {
                name: rule.name,
                looks: rule.looks,
                conditions: rule.conditions,
                slots: rule.slots,
                takes: rule.takes,
                only: rule.only,
                gives: rule.gives,
            },
        }
    }
}

impl Place {
    fn is_for(&self, property: P) -> bool {
        self.only.is_empty() || self.only.contains(&property)
    }

    /// The properties that show this one here, when it is not the property itself. A look sets each
    /// side of a border, so the color of a border has to do the same to come after it.
    fn drawn_by(&self, property: P) -> Result<Option<Vec<P>>, String> {
        if let Some(short) = self.takes.get(&property) {
            return sides(short).map(Some);
        }
        if property != P::BorderColor {
            return Ok(None);
        }
        let line = self.takes.get(&P::Background);
        let line = line.filter(|short| short.starts_with("border"));
        sides(line.map_or("borderColor", String::as_str)).map(Some)
    }
}

/// The place of a part in the controls that the app puts into this one, not in the look.
const INSIDE: &str = "content:";

impl PartNames {
    pub fn built_in() -> Result<&'static Self, String> {
        static NAMES: OnceLock<Result<PartNames, String>> = OnceLock::new();
        let read = || Self::parse(include_str!("../../../../rules/control-parts.v1.json"));
        NAMES.get_or_init(read).as_ref().map_err(Clone::clone)
    }

    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let names: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if names.schema_version != 1 {
            return Err("control-parts: unknown schema version".to_owned());
        }
        for kept in &names.keep_look_fill {
            let invalid = || format!("control-parts: unknown keepLookFill target {kept:?}");
            let part = names.fills.get(&kept.property).ok_or_else(invalid)?;
            let control = super::Looks::built_in()?
                .tables
                .get(&kept.look)
                .and_then(|table| table.controls.get(&kept.kind))
                .ok_or_else(invalid)?;
            let mut found = false;
            for place in names.places(&kept.look, &kept.kind, part) {
                named(&control.root, &place.name, &mut |_| found = true);
            }
            if !found {
                return Err(invalid());
            }
        }
        Ok(names)
    }

    /// The places of a part in one kind of control of a look.
    pub fn places(&self, look: &str, kind: &str, part: &str) -> impl Iterator<Item = &Place> {
        let places = self.kinds.get(kind).and_then(|parts| parts.get(part));
        let look = look.to_owned();
        let is_here = move |place: &&Place| place.looks.is_empty() || place.looks.contains(&look);
        places.into_iter().flatten().filter(is_here)
    }
}

/// The parts that the app says something of, the weakest first: what it says of the whole
/// control, then of its parts.
fn said(
    control: &Control,
    author: &[StyleDeclaration],
    look: &str,
    root: &Part,
) -> Result<Vec<ControlPart>, String> {
    let names = PartNames::built_in()?;
    let mut said = Vec::new();
    for (whole, part) in &names.fills {
        if names
            .keep_look_fill
            .iter()
            .any(|kept| kept.look == look && kept.kind == control.kind && kept.property == *whole)
        {
            continue;
        }
        let whole = property(whole)?;
        let own = author.iter().filter(|one| one.property == whole);
        let fills: Vec<_> = own
            .filter(|one| matches!(one.value, V::Color { .. }))
            .map(|one| StyleDeclaration {
                property: P::Background,
                ..one.clone()
            })
            .collect();
        if !fills.is_empty() && !reads(root, whole)? {
            said.push(ControlPart {
                part: part.clone(),
                state: Default::default(),
                style: fills,
            });
        }
    }
    said.extend(control.parts.iter().cloned());
    Ok(said)
}

/// Whether a part, or one in it, follows this style of the control as `author` in a value.
fn reads(part: &Part, whole: P) -> Result<bool, String> {
    let named = |values: &Values| -> Result<bool, String> {
        for value in values.values() {
            if let Some(name) = value.get("author").and_then(|name| name.as_str())
                && property(name)? == whole
            {
                return Ok(true);
            }
        }
        Ok(false)
    };
    if named(&part.style)? {
        return Ok(true);
    }
    for when in &part.when {
        if named(&when.style)? {
            return Ok(true);
        }
    }
    for inner in &part.parts {
        if reads(inner, whole)? {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Scene<'_> {
    /// Notes what the app says of the parts of the control in the states that it has now.
    pub(super) fn hear(&mut self) -> Result<(), String> {
        self.said = said(self.control, self.author, &self.table.look, &self.look.root)?;
        self.said
            .retain(|one| one.state.is_subset(&self.control.state));
        Ok(())
    }

    /// What the app says of the parts of this control that no part of the look can show.
    pub(super) fn unshown_parts(&self) -> Result<Vec<String>, String> {
        let names = PartNames::built_in()?;
        let (look, kind) = (&self.table.look, &self.control.kind);
        let mut open = Vec::new();
        for ControlPart { part, style, .. } in &self.said {
            let mut found = Vec::new();
            let mut handed = false;
            for place in names.places(look, kind, part) {
                handed |= place.name.starts_with(INSIDE);
                named(&self.look.root, &place.name, &mut |one| {
                    handed |= place.gives.is_some();
                    found.push((place, one));
                });
            }
            if handed {
                continue;
            }
            if !names.parts.contains_key(part) {
                open.push(format!("{part} is not a name of a part of a control"));
                continue;
            }
            if found.is_empty() {
                open.push(format!(
                    "The look does not show the {part} of a {kind} as a part of its own"
                ));
                continue;
            }
            for declaration in style {
                let property = declaration.property;
                if !found.iter().any(|(place, one)| {
                    place.is_for(property)
                        && (place.takes.contains_key(&property) || takes(one, property))
                }) {
                    open.push(format!(
                        "The look has no way to give the {part} of a {kind} another {}",
                        name_of(property)
                    ));
                }
            }
        }
        Ok(open)
    }

    /// The app's declarations for one part of the look, which follow those of the look in `style`.
    pub(super) fn app_style(
        &self,
        part: &Part,
        style: &Style,
        slots: &Slots,
    ) -> Result<Vec<StyleDeclaration>, String> {
        let mut found = Vec::new();
        let Some(name) = &part.name else {
            return Ok(found);
        };
        let names = PartNames::built_in()?;
        for said in &self.said {
            for place in names.places(&self.table.look, &self.control.kind, &said.part) {
                if place.name != *name
                    || place.gives.is_some()
                    || !self.holds(&place.conditions, slots)?
                {
                    continue;
                }
                let style_here = said.style.iter().filter(|one| place.is_for(one.property));
                for declaration in style_here {
                    if let Some(drawn) = place.drawn_by(declaration.property)? {
                        for property in drawn {
                            found.push(StyleDeclaration {
                                property,
                                ..declaration.clone()
                            });
                        }
                    } else if part.tint_fill && declaration.property == P::Background {
                        found.push(self.tint_fill(declaration, style)?);
                    } else if declaration.property == P::Background && is_ink(part, style) {
                        found.push(StyleDeclaration {
                            property: P::Color,
                            ..declaration.clone()
                        });
                    } else if takes(part, declaration.property) {
                        // The marks of a look are drawn in the color of its text.
                        if declaration.property == P::ContentTintColor {
                            found.push(StyleDeclaration {
                                property: P::Color,
                                ..declaration.clone()
                            });
                        }
                        found.push(declaration.clone());
                    }
                }
            }
        }
        Ok(self.with_its_lines(on_the_edge(found, style), style))
    }

    /// Apply the drawable's alpha to the tint alone. The active fill may be a child
    /// of the track and must stay opaque. Preserve any alpha in the source color.
    fn tint_fill(
        &self,
        declaration: &StyleDeclaration,
        style: &Style,
    ) -> Result<StyleDeclaration, String> {
        let mut tinted = declaration.clone();
        if let (V::Color { value, .. }, Some(V::Color { value: base, .. })) =
            (&declaration.value, style.get(&P::Background))
            && let Some(alpha) = base.get(7..).filter(|alpha| !alpha.is_empty())
        {
            let alpha = u8::from_str_radix(alpha, 16).map_err(|error| error.to_string())?;
            let share = f64::from(alpha) / 255.0;
            tinted.value = V::Color {
                value: color(&format!("{value}/{share}"), self)?,
                css: None,
            };
        }
        Ok(tinted)
    }

    /// In a look whose line height is a multiple of the size of the text, a text with another size
    /// has lines that are as much higher or lower.
    pub(super) fn with_its_lines(
        &self,
        mut said: Vec<StyleDeclaration>,
        look: &Style,
    ) -> Vec<StyleDeclaration> {
        let last = |property: P| said.iter().rfind(|one| one.property == property);
        if self.lines_scale()
            && last(P::LineHeight).is_none()
            && let Some(size) = last(P::FontSize)
            && let V::Length { value, unit } = size.value
            && let Some(V::Length { value: usual, .. }) = look.get(&P::FontSize)
            && let Some(V::Length { value: line, .. }) = look.get(&P::LineHeight)
            && *usual > 0.0
        {
            let line = StyleDeclaration {
                property: P::LineHeight,
                value: V::Length {
                    value: rounded(line * value / usual),
                    unit,
                },
                ..size.clone()
            };
            said.push(line);
        }
        said
    }

    /// What the app says of the parts of the control that this part of the look is. The states of
    /// this control decide, so the parts of that one have none.
    pub(super) fn parts_inside(&self, part: &Part) -> Result<Vec<ControlPart>, String> {
        let Some(name) = &part.name else {
            return Ok(Vec::new());
        };
        let mut found = given(&self.table.look, self.control, &self.said, name, None)?;
        found.iter_mut().for_each(|one| one.state.clear());
        Ok(found)
    }
}

/// The parts of the control in the place `name`, and in this slot, from what the app says of the one around it.
fn given(
    look: &str,
    around: &Control,
    said: &[ControlPart],
    name: &str,
    slot: Option<&String>,
) -> Result<Vec<ControlPart>, String> {
    let names = PartNames::built_in()?;
    let mut found = Vec::new();
    for said in said {
        for place in names.places(look, &around.kind, &said.part) {
            if let Some(gives) = &place.gives
                && place.name == name
                && (place.slots.is_empty() || slot.is_some_and(|slot| place.slots.contains(slot)))
            {
                found.push(ControlPart {
                    part: gives.clone(),
                    ..said.clone()
                });
            }
        }
    }
    Ok(found)
}

/// Hands what the app says of the parts of its items, such as the label of a tab in a row of tabs,
/// to the controls that are those items. Its state is that of the item. What the app says of one
/// item itself is stronger. `look` is the one that draws the control, as `root`.
pub(super) fn hand_down(
    control: &Control,
    author: &[StyleDeclaration],
    look: &str,
    root: &Part,
    children: &mut [Node],
) -> Result<(), String> {
    let said = said(control, author, look, root)?;
    if said.is_empty() {
        return Ok(());
    }
    for child in children {
        let Node::Element(child) = child else {
            continue;
        };
        let Some(inner) = &mut child.control else {
            continue;
        };
        let slot = control
            .slots
            .iter()
            .find(|(_, inside)| inside.contains(&child.id));
        let place = format!("{INSIDE}{}", inner.kind);
        let found = given(look, control, &said, &place, slot.map(|(name, _)| name))?;
        inner.parts.splice(0..0, found);
    }
    Ok(())
}

fn named<'a>(part: &'a Part, name: &str, found: &mut dyn FnMut(&'a Part)) {
    if part.name.as_deref() == Some(name) {
        found(part);
    }
    for inner in &part.parts {
        named(inner, name, found);
    }
}

fn name_of(property: P) -> String {
    serde_json::to_value(property)
        .ok()
        .and_then(|name| name.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn sides(short: &str) -> Result<Vec<P>, String> {
    if short == "borderColor" {
        return Ok(BORDER_COLORS.to_vec());
    }
    Ok(vec![property(short)?])
}

const BORDER_COLORS: [P; 4] = [
    P::BorderTopColor,
    P::BorderRightColor,
    P::BorderBottomColor,
    P::BorderLeftColor,
];

/// Whether a part of a look can show this property. A color needs something drawn in ink, and a
/// part that the look puts at a calculated place would stand elsewhere with another size.
fn takes(part: &Part, property: P) -> bool {
    const SIZES: [P; 6] = [
        P::Width,
        P::Height,
        P::MinWidth,
        P::MinHeight,
        P::MaxWidth,
        P::MaxHeight,
    ];
    if matches!(property, P::Color | P::ContentTintColor) {
        return part.drawing.is_none() && has_ink(part);
    }
    if property == P::Background {
        return part.drawing.is_none();
    }
    !SIZES.contains(&property) || !is_placed(part)
}

/// Whether the part is a line or a sign that is drawn in ink, so that its fill is its color.
fn is_ink(part: &Part, look: &Style) -> bool {
    let is_sign = part.glyph.is_some() && !look.contains_key(&P::Background);
    part.arc.is_some() || part.morph.is_some() || is_sign
}

fn has_ink(part: &Part) -> bool {
    part.slot.is_some()
        || part.text.is_some()
        || !part.texts.is_empty()
        || part.glyph.is_some()
        || part.arc.is_some()
        || part.morph.is_some()
        || part.control.is_some()
        || part.parts.iter().any(has_ink)
}

fn is_placed(part: &Part) -> bool {
    let whens = part.when.iter().map(|when| &when.style);
    std::iter::once(&part.style)
        .chain(whens)
        .flat_map(|style| style.keys())
        .any(|name| matches!(name.as_str(), "inset" | "left" | "right" | "top" | "bottom"))
}

/// A look draws the edge of a part as its border, and an app may say it as an outline. The
/// outline then takes the place of the border: with its color alone, or, when it has a width of
/// its own, inside the same box, so that what is in the part stays where it is.
fn on_the_edge(said: Vec<StyleDeclaration>, look: &Style) -> Vec<StyleDeclaration> {
    let Some(edge) = look
        .get(&P::BorderTopWidth)
        .filter(|_| look.contains_key(&P::BorderTopStyle))
    else {
        return said;
    };
    let last = |property: P| said.iter().rfind(|one| one.property == property).cloned();
    let Some(width) = last(P::OutlineWidth) else {
        let border = |one: StyleDeclaration| {
            if one.property == P::OutlineColor {
                let side = |property| StyleDeclaration {
                    property,
                    ..one.clone()
                };
                BORDER_COLORS.map(side).to_vec()
            } else if matches!(one.property, P::OutlineStyle | P::OutlineOffset) {
                Vec::new()
            } else {
                vec![one]
            }
        };
        return said.into_iter().flat_map(border).collect();
    };
    if &width.value == edge {
        let rest = said
            .into_iter()
            .filter(|one| one.property != P::OutlineWidth)
            .collect();
        return on_the_edge(rest, look);
    }
    let as_is = |property: P, value: V| StyleDeclaration {
        property,
        value,
        ..width.clone()
    };
    let mut all: Vec<_> = BORDER_COLORS
        .map(|side| {
            as_is(
                side,
                V::Color {
                    value: "#00000000".to_owned(),
                    css: None,
                },
            )
        })
        .to_vec();
    all.push(as_is(
        P::OutlineStyle,
        V::Keyword {
            value: "solid".to_owned(),
        },
    ));
    if let Some(color) = look.get(&P::BorderTopColor) {
        all.push(as_is(P::OutlineColor, color.clone()));
    }
    if let V::Length { value, unit } = &width.value {
        all.push(as_is(
            P::OutlineOffset,
            V::Length {
                value: -value,
                unit: *unit,
            },
        ));
    }
    all.extend(said);
    all
}
