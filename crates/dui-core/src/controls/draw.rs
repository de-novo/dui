//! Builds the parts of one control from its look table.

use super::{
    Chain, Looks, app_size,
    copy::copies,
    drawing::{drawing, whole},
    fitted::fill,
    hands::{Item, given_style},
    repetition::Repetition,
    shapes,
    table::{Arc, Look, Morph, Part, Repeat, Table, Use},
    value::{Context, Style, amount, apply, color, property},
};
use crate::source_model::animation::Animation;
use crate::source_model::{
    ColorScheme, Control, ControlPart, ControlState, Element, Expr, LengthUnit, Location, Node,
    Placeholder, StyleDeclaration, StyleProperty as P, StyleSource, StyleSyntax, StyleValue as V,
    Text,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Controls inside controls, such as the buttons of a dialog.
const MAX_DEPTH: usize = 6;
/// Repeated parts of one control. A month has 42 days.
const MAX_REPEAT: usize = 200;

/// What a control has in its own box: its style, that of the text selected in it, and its parts.
type Drawn = (Style, Vec<StyleDeclaration>, Vec<Node>);

/// Draws one control. Returns why it stays a placeholder when it does.
pub(super) fn control(
    element: &mut Element,
    looks: &Looks,
    scheme: ColorScheme,
    animations: &mut Vec<Animation>,
) -> Result<Option<String>, String> {
    let Some(control) = element.control.as_deref().cloned() else {
        return Ok(None);
    };
    let mut missing = None;
    let scheme = control.scheme.unwrap_or(scheme);
    let chain = Chain::new(looks.chain(&control.look));
    let content = std::mem::take(&mut element.children);
    let mut slots = Slots::fill(&control, content.clone());
    let mut open = Vec::new();
    let moving = animations.len();
    match chain.control(&control.kind) {
        Some((table, look)) => {
            chain.know_colors(control.colors.keys())?;
            let mut scene = Scene {
                chain: &chain,
                table,
                look,
                control: &control,
                scheme,
                author: &element.style,
                said: Vec::new(),
                location: &element.location,
                open: &mut open,
                animations,
                depth: 0,
                item: None,
                items: Vec::new(),
                each: None,
            };
            match scene.root(&element.id, &mut slots) {
                Ok((style, mut selected, mut children)) => {
                    let mut own = scene.app_style(&look.root, &style, &slots)?;
                    let mut author = scene.with_its_lines(element.style.clone(), &style);
                    children.extend(scene.put_away(&element.id, &mut slots));
                    // The app's own declarations follow and win, and a side the app fixes
                    // drops the look's minimum of it.
                    let mut style = scene.declarations(style, &look.root);
                    style.append(&mut selected);
                    app_size::yield_minimums(&mut style, &author);
                    style.append(&mut author);
                    style.append(&mut own);
                    element.style = style;
                    element.children = children;
                }
                // A number the look needs and the app does not state, such as the days
                // of a month.
                Err(reason) => {
                    animations.truncate(moving);
                    open = vec![reason.clone()];
                    missing = Some(reason.clone());
                    slots = Slots::new(BTreeMap::new());
                    element
                        .children
                        .push(undrawn(element, &control.kind, reason));
                    element.children.extend(content);
                }
            }
        }
        None => {
            let reason = format!(
                "The look {} has no published description of a {}",
                control.look, control.kind
            );
            open.push(reason.clone());
            missing = Some(reason.clone());
            element
                .children
                .push(undrawn(element, &control.kind, reason));
        }
    }
    // Content without a place in the picture is still shown.
    for (slot, nodes) in slots.rest() {
        if chain.control(&control.kind).is_some() {
            open.push(format!("The place of {slot} is not published"));
        }
        element.children.extend(nodes);
    }
    open.extend(chain.borrowed());
    open.sort();
    open.dedup();
    if let Some(control) = &mut element.control {
        control.open = Some(open);
    }
    Ok(missing)
}

fn undrawn(element: &Element, kind: &str, reason: String) -> Node {
    Node::Placeholder(Placeholder {
        id: format!("{}/undrawn", element.id),
        reason,
        subject: Some(kind.to_owned()),
        location: element.location.clone(),
    })
}

/// The app's content, taken out as the parts that hold it are built.
pub(super) struct Slots {
    nodes: BTreeMap<String, Vec<Node>>,
    /// How many nodes each slot had at the start, for the conditions.
    pub(super) present: BTreeMap<String, usize>,
    /// The slots whose nodes several places show.
    copied: BTreeSet<String>,
}

impl Slots {
    fn new(nodes: BTreeMap<String, Vec<Node>>) -> Self {
        let present = nodes
            .iter()
            .filter(|(_, nodes)| !nodes.is_empty())
            .map(|(name, nodes)| (name.clone(), nodes.len()))
            .collect();
        Self {
            nodes,
            present,
            copied: BTreeSet::new(),
        }
    }

    fn fill(control: &Control, children: Vec<Node>) -> Self {
        let named: BTreeMap<&str, (&str, usize)> = control
            .slots
            .iter()
            .flat_map(|(slot, ids)| {
                ids.iter()
                    .enumerate()
                    .map(move |(order, id)| (id.as_str(), (slot.as_str(), order)))
            })
            .collect();
        let mut nodes: BTreeMap<String, Vec<(usize, Node)>> = BTreeMap::new();
        for child in children {
            let (slot, order) = named.get(child.id()).copied().unwrap_or(("content", 0));
            nodes
                .entry(slot.to_owned())
                .or_default()
                .push((order, child));
        }
        Self::new(
            nodes
                .into_iter()
                .map(|(slot, mut nodes)| {
                    nodes.sort_by_key(|(order, _)| *order);
                    (slot, nodes.into_iter().map(|(_, node)| node).collect())
                })
                .collect(),
        )
    }

    fn take(&mut self, slot: &str) -> Vec<Node> {
        self.nodes.remove(slot).unwrap_or_default()
    }

    /// The nodes of a slot for one more place, under ids of their own. The slot counts as placed.
    fn copy(&mut self, slot: &str, place: &str) -> Vec<Node> {
        self.copied.insert(slot.to_owned());
        copies(self.nodes.get(slot).map_or(&[], Vec::as_slice), place)
    }

    /// The slots with nodes left that a part of the look would draw in another state.
    fn named_by(&self, root: &Part) -> Vec<String> {
        let left = self.nodes.iter().filter(|(slot, nodes)| {
            !nodes.is_empty() && !self.copied.contains(*slot) && root.holds_slot(slot)
        });
        left.map(|(slot, _)| slot.clone()).collect()
    }

    fn rest(self) -> impl Iterator<Item = (String, Vec<Node>)> {
        self.nodes
            .into_iter()
            .filter(move |(slot, nodes)| !nodes.is_empty() && !self.copied.contains(slot))
    }
}

/// One control while its parts are built.
pub(super) struct Scene<'a> {
    chain: &'a Chain<'a>,
    pub(super) table: &'a Table,
    pub(super) look: &'a Look,
    pub(super) control: &'a Control,
    pub(super) scheme: ColorScheme,
    pub(super) author: &'a [StyleDeclaration],
    /// What the app says of the parts of the control in its states of now.
    pub(super) said: Vec<ControlPart>,
    location: &'a Location,
    open: &'a mut Vec<String>,
    animations: &'a mut Vec<Animation>,
    depth: usize,
    /// The repetition a part belongs to.
    pub(super) item: Option<Repetition>,
    /// The nodes of the repeated slot.
    pub(super) items: Vec<Item>,
    /// Where the number that the repetition stands for lies in the range of the control.
    pub(super) each: Option<f64>,
}

impl Context for Scene<'_> {
    fn color(&self, token: &str) -> Result<String, String> {
        let found = self
            .chain
            .color(token)
            .ok_or_else(|| format!("unknown color {token}"))?;
        if let Some(name) = &found.author
            && let Some(V::Color { value, .. }) = self.author(property(name)?)
        {
            return color(&value, self);
        }
        let themed = self.control.colors.get(token);
        if let Some(value) = themed.and_then(|themed| themed.of(self.scheme)) {
            return color(value, self);
        }
        let value = match self.scheme {
            ColorScheme::Light => &found.light,
            ColorScheme::Dark => found.dark.as_ref().unwrap_or(&found.light),
        };
        if value.starts_with(&format!("${token}")) {
            return Err(format!("{token} names itself"));
        }
        color(value, self)
    }

    fn number(&self, name: &str) -> Result<f64, String> {
        self.computed(name)?
            .ok_or_else(|| format!("{} has no number {name}", self.control.kind))
    }

    fn author(&self, property: P) -> Option<V> {
        given_style(self.author, property)
    }

    fn author_of_item(&self, property: P) -> Option<V> {
        let index = self.item?.index;
        self.items.get(index)?.author(property)
    }

    fn text_unit(&self) -> LengthUnit {
        match self.table.text_unit.as_deref() {
            Some("sp") => LengthUnit::Sp,
            Some(_) | None => LengthUnit::Dp,
        }
    }
}

impl Scene<'_> {
    /// Whether the line height of a text is a multiple of its size in the look of the control, also
    /// where another look draws it.
    pub(super) fn lines_scale(&self) -> bool {
        let look = self.chain.tables.first();
        look.is_some_and(|look| look.line_height_scales)
    }

    /// The control's own box and what is inside it.
    fn root(&mut self, id: &str, slots: &mut Slots) -> Result<Drawn, String> {
        for open in &self.look.open {
            if self.holds(&open.conditions, slots)? {
                self.open.push(open.what.clone());
            }
        }
        self.hear()?;
        let unshown = self.unshown_parts()?;
        self.open.extend(unshown);
        let look = self.look;
        for (field, name) in [
            ("variant", &self.control.variant),
            ("size", &self.control.size),
        ] {
            if let Some(name) = name
                && !look.knows(field, name)
            {
                self.open
                    .push(format!("The look does not describe the {field} {name}"));
            }
        }
        let mut style = Style::new();
        for table in self.chain.tables.iter().rev() {
            apply(&mut style, &table.base, self)?;
        }
        // A control is as large as its look says. The app's sizes follow in its own style.
        style.insert(P::Width, keyword("fit"));
        self.style(&look.root, &mut style, slots)?;
        let children = self.content(&look.root, id, slots)?;
        let selected =
            self.selected_text(&look.root, |conditions| self.holds(conditions, slots))?;
        Ok((style, selected, children))
    }

    fn style(&self, part: &Part, style: &mut Style, slots: &Slots) -> Result<(), String> {
        for (name, value) in [
            (P::Display, keyword("flex")),
            (P::Position, keyword("relative")),
            (P::BoxSizing, keyword("border-box")),
            (P::Shrink, V::Number { value: 0.0 }),
        ] {
            style.entry(name).or_insert(value);
        }
        let text_style = |style: &mut Style, name: &str| {
            let text = self
                .chain
                .text(name)
                .ok_or_else(|| format!("unknown text style {name}"))?;
            apply(style, &text.style, self)
        };
        if let Some(name) = &part.text_style {
            text_style(style, name)?;
        }
        apply(style, &part.style, self)?;
        for when in &part.when {
            if self.holds(&when.conditions, slots)? {
                if let Some(name) = &when.text_style {
                    text_style(style, name)?;
                }
                apply(style, &when.style, self)?;
            }
        }
        Ok(())
    }

    /// The nodes a part holds.
    fn content(&mut self, part: &Part, id: &str, slots: &mut Slots) -> Result<Vec<Node>, String> {
        let mut children = Vec::new();
        let place = self.item.map_or(0, |item| item.index + 1).to_string();
        if let Some(slot) = &part.slot {
            // `decoration-{n}`: a slot for each repetition.
            let slot = slot.replace("{n}", &place);
            children = if part.copies {
                slots.copy(&slot, id)
            } else {
                slots.take(&slot)
            };
            if part.stretch {
                children.iter_mut().for_each(app_size::widen);
            }
            if part.natural_symbols {
                let natural =
                    self.declarations([(P::Shrink, V::Number { value: 0.0 })].into(), part);
                for child in &mut children {
                    if let Node::Element(element) = child
                        && element.symbol.is_some()
                    {
                        element.style.splice(..0, natural.iter().cloned());
                    }
                }
            }
            if part.fits {
                let most = self.declarations(app_size::within(), part);
                children
                    .iter_mut()
                    .for_each(|node| app_size::fit(node, &most));
            }
            if let Some(room) = part.fills {
                for picture in &mut children {
                    let size = fill(picture, room).unwrap_or_default();
                    if let Node::Element(element) = picture {
                        element.style.extend(self.declarations(size, part));
                    }
                }
            }
        }
        let text = match self.item {
            Some(item) if !part.texts.is_empty() => part.texts.get(item.index),
            Some(_) | None => part.text.as_ref(),
        };
        if children.is_empty()
            && let Some(text) = text
        {
            let mut text = text.replace("{n}", &place);
            if text.contains("{accent}") {
                let Some(V::Color { value, .. }) = self.author(P::AccentColor) else {
                    return Ok(children);
                };
                text = text.replace("{accent}", &color(&value, self)?);
            }
            if text.contains("{opacity}") {
                let share = self.computed("opacity")?.unwrap_or(1.0);
                text = text.replace("{opacity}", &(share * 100.0).round().to_string());
            }
            children.push(self.text(&format!("{id}/text"), text));
        }
        if let Some(name) = &part.glyph {
            children.push(self.glyph(name, &format!("{id}/glyph"))?);
        }
        if let Some(arc) = &part.arc {
            children.extend(self.arc(arc, &format!("{id}/arc"))?);
        }
        if let Some(morph) = &part.morph {
            children.push(self.morph(morph, &format!("{id}/morph"))?);
        }
        if let Some(value) = &part.drawing {
            let style = self.declarations(whole(), part);
            let mut canvas = self.bare(&format!("{id}/drawing"), "canvas", style, Vec::new());
            canvas.drawing = Some(Box::new(drawing(value, self)?));
            children.push(Node::Element(canvas));
        }
        let mut parts = Vec::with_capacity(part.parts.len());
        for (position, child) in part.parts.iter().enumerate() {
            let name = child.name.as_deref().unwrap_or("part");
            let id = format!("{id}/{position}-{name}");
            let place = match &child.place {
                Some(place) => amount(place, self)?,
                None => 0.0,
            };
            parts.push((place, self.part(child, &id, slots)?));
        }
        parts.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        children.extend(parts.into_iter().flat_map(|(_, nodes)| nodes));
        Ok(children)
    }

    fn part(&mut self, part: &Part, id: &str, slots: &mut Slots) -> Result<Vec<Node>, String> {
        let Some(repeat) = &part.repeat else {
            return Ok(self.one(part, id, slots)?.into_iter().collect());
        };
        let outer = self.item;
        let mut nodes = Vec::new();
        match repeat {
            Repeat::Named(name) if name.starts_with("slot:") => {
                let slot = name.trim_start_matches("slot:");
                let items = slots.take(slot);
                // What this part leaves out stays for another part of the look.
                let mut left = Vec::new();
                let count = items.len();
                let known = items.iter().map(Item::of).collect();
                let outer = std::mem::replace(&mut self.items, known);
                for (index, item) in items.into_iter().enumerate() {
                    self.item = Some(Repetition { index, count });
                    let before = slots.nodes.insert("item".to_owned(), vec![item]);
                    nodes.extend(self.one(part, &format!("{id}.{index}"), slots)?);
                    left.extend(slots.take("item"));
                    slots.nodes.remove("item");
                    slots
                        .nodes
                        .extend(before.map(|nodes| ("item".to_owned(), nodes)));
                }
                self.items = outer;
                slots.nodes.insert(slot.to_owned(), left);
            }
            Repeat::Named(name) if name.starts_with("each:") => {
                let family = name.trim_start_matches("each:");
                let names: Vec<String> = (1..=MAX_REPEAT)
                    .map(|at| format!("{family}-{at}"))
                    .take_while(|name| self.control.numbers.contains_key(name))
                    .collect();
                let (count, before) = (names.len(), self.each);
                for (index, name) in names.iter().enumerate() {
                    self.item = Some(Repetition { index, count });
                    self.each = self.fraction(name);
                    if let Some(count) = slots.present.get(name).copied() {
                        let text = slots.take(name);
                        slots.nodes.insert("each".to_owned(), text);
                        slots.present.insert("each".to_owned(), count);
                    }
                    nodes.extend(self.one(part, &format!("{id}.{index}"), slots)?);
                    slots.nodes.remove("each");
                    slots.present.remove("each");
                }
                self.each = before;
            }
            Repeat::Named(_) | Repeat::Times(_) => {
                let count = match repeat {
                    Repeat::Times(count) => *count,
                    Repeat::Named(name) => {
                        self.number(name)?.clamp(0.0, MAX_REPEAT as f64) as usize
                    }
                };
                for index in 0..count.min(MAX_REPEAT) {
                    self.item = Some(Repetition { index, count });
                    nodes.extend(self.one(part, &format!("{id}.{index}"), slots)?);
                }
            }
        }
        self.item = outer;
        Ok(nodes)
    }

    fn one(&mut self, part: &Part, id: &str, slots: &mut Slots) -> Result<Option<Node>, String> {
        if !self.holds(&part.only, slots)? {
            return Ok(None);
        }
        let (mut style, mut selected) = (Style::new(), Vec::new());
        let children = match &part.control {
            Some(inner) => {
                let parts = self.parts_inside(part)?;
                let (inner_style, inner_selected, children) =
                    self.inner(inner, parts, id, slots)?;
                (style, selected) = (inner_style, inner_selected);
                children
            }
            None => self.content(part, id, slots)?,
        };
        // A slot the app left empty leaves no box.
        if children.is_empty() && part.slot.is_some() {
            return Ok(None);
        }
        self.style(part, &mut style, slots)?;
        let mut own = self.app_style(part, &style, slots)?;
        let mut style = self.declarations(style, part);
        app_size::tight_sides(&mut own);
        app_size::yield_minimums(&mut style, &own);
        style.append(&mut own);
        style.append(&mut selected);
        style.extend(self.selected_text(part, |conditions| self.holds(conditions, slots))?);
        for (at, moves) in part.moves.iter().enumerate() {
            if self.holds(&moves.only, slots)? {
                let id = (format!("{id}/moves-{at}"), id);
                let animation = moves.animation(id, self.location, self)?;
                self.animations.push(animation);
            }
        }
        Ok(Some(self.element(id, "div", style, children)))
    }

    /// The content of slots that the look shows in other states only, such as the hint of a field
    /// whose label stands in its place. It stays in the model without a picture.
    fn put_away(&self, id: &str, slots: &mut Slots) -> Vec<Node> {
        let hidden = slots.named_by(&self.look.root);
        hidden
            .into_iter()
            .map(|slot| {
                let none = V::Keyword {
                    value: "none".to_owned(),
                };
                let style = self.declarations([(P::Display, none)].into(), &self.look.root);
                let nodes = slots.take(&slot);
                self.element(&format!("{id}/hidden-{slot}"), "div", style, nodes)
            })
            .collect()
    }

    /// Another control of the look, drawn as a part of this one.
    fn inner(
        &mut self,
        inner: &Use,
        parts: Vec<ControlPart>,
        id: &str,
        slots: &mut Slots,
    ) -> Result<Drawn, String> {
        if self.depth >= MAX_DEPTH {
            return Err(format!("{} contains itself", inner.kind));
        }
        let (table, look) = self
            .chain
            .control(&inner.kind)
            .ok_or_else(|| format!("unknown control {}", inner.kind))?;
        let mut state = BTreeSet::new();
        for name in &inner.state {
            state.insert(ControlState::named(name).ok_or_else(|| format!("unknown state {name}"))?);
        }
        for name in &inner.inherit {
            if self.condition(name, slots)? {
                state.insert(
                    ControlState::named(name).ok_or_else(|| format!("unknown state {name}"))?,
                );
            }
        }
        let shared = inner.shared.iter().filter_map(|name| {
            let number = self.number(name).ok()?;
            Some(Ok((name.clone(), number)))
        });
        let given = inner
            .numbers
            .iter()
            .map(|(name, value)| Ok((name.clone(), amount(value, self)?)));
        let numbers: Result<BTreeMap<_, _>, String> = shared.chain(given).collect();
        let mut nodes: BTreeMap<String, Vec<Node>> = inner
            .slots
            .iter()
            .map(|(name, outer)| (name.clone(), slots.take(outer)))
            .collect();
        for (name, text) in &inner.texts {
            let nodes = nodes.entry(name.clone()).or_default();
            if nodes.is_empty() {
                nodes.push(self.text(&format!("{id}/{name}"), text.clone()));
            }
        }
        let control = Control {
            kind: inner.kind.clone(),
            look: self.control.look.clone(),
            variant: inner.variant.clone(),
            size: inner.size.clone(),
            state,
            numbers: numbers?,
            colors: self.control.colors.clone(),
            parts,
            ..Control::default()
        };
        Scene {
            chain: self.chain,
            table,
            look,
            control: &control,
            scheme: self.scheme,
            author: &[],
            said: Vec::new(),
            location: self.location,
            open: self.open,
            animations: self.animations,
            depth: self.depth + 1,
            item: None,
            items: Vec::new(),
            each: None,
        }
        .root(id, &mut Slots::new(nodes))
    }

    fn glyph(&self, name: &str, id: &str) -> Result<Node, String> {
        let glyph = self
            .chain
            .glyph(name)
            .ok_or_else(|| format!("unknown glyph {name}"))?;
        let mut node = self.drawing(
            id,
            &glyph.view_box,
            glyph.d.clone(),
            glyph.stroke,
            "round",
            "100%",
        );
        if glyph.stretch {
            self.stretched(&mut node);
        }
        Ok(node)
    }

    /// The drawing fills its box along each axis apart, and its stroke keeps its width.
    fn stretched(&self, drawing: &mut Node) {
        let Node::Element(svg) = drawing else {
            return;
        };
        svg.props
            .insert("preserveAspectRatio".to_owned(), literal("none"));
        for child in &mut svg.children {
            if let Node::Element(path) = child {
                let fixed = Style::from([(P::StrokeScaling, keyword("fixed"))]);
                path.style
                    .extend(self.declarations(fixed, &Part::default()));
            }
        }
    }

    /// Nothing is left of an arc whose end a value moved past its start.
    fn arc(&self, arc: &Arc, id: &str) -> Result<Option<Node>, String> {
        let (from, to) = (amount(&arc.from, self)?, amount(&arc.to, self)?);
        if to < from {
            return Ok(None);
        }
        let view_box = format!("0 0 {0} {0}", arc.size);
        let d = shapes::arc(arc, from, to);
        let ends = match (arc.square, arc.round) {
            (true, _) => "square",
            (false, true) => "round",
            (false, false) => "butt",
        };
        Ok(Some(self.drawing(
            id,
            &view_box,
            d,
            Some(arc.stroke),
            ends,
            "100%",
        )))
    }

    /// The shape at one moment of the change from a glyph into another.
    fn morph(&self, morph: &Morph, id: &str) -> Result<Node, String> {
        let find = |name: &str| {
            self.chain
                .glyph(name)
                .ok_or_else(|| format!("unknown glyph {name}"))
        };
        let (from, to) = (find(&morph.from)?, find(&morph.to)?);
        let d = shapes::between(&from.d, &to.d, amount(&morph.at, self)?)?;
        Ok(self.drawing(id, &from.view_box, d, from.stroke, "round", "100%"))
    }

    fn drawing(
        &self,
        id: &str,
        view_box: &str,
        d: String,
        stroke: Option<f64>,
        cap: &str,
        size: &str,
    ) -> Node {
        let mut paint = Style::new();
        let ink = keyword("currentcolor");
        if let Some(width) = stroke {
            paint.insert(P::FillPaint, keyword("none"));
            paint.insert(P::StrokePaint, ink);
            paint.insert(
                P::StrokeWidth,
                V::Length {
                    value: width,
                    unit: LengthUnit::Px,
                },
            );
            let join = if cap == "round" { "round" } else { "miter" };
            paint.insert(P::StrokeLineCap, keyword(cap));
            paint.insert(P::StrokeLineJoin, keyword(join));
        } else {
            paint.insert(P::FillPaint, ink);
        }
        let source = Part::default();
        let mut path = self.bare(
            &format!("{id}/shape"),
            "path",
            self.declarations(paint, &source),
            Vec::new(),
        );
        path.props.insert("d".to_owned(), literal(&d));
        let mut svg = self.bare(
            id,
            "svg",
            self.declarations(whole(), &source),
            vec![Node::Element(path)],
        );
        svg.props = BTreeMap::from([
            ("viewBox".to_owned(), literal(view_box)),
            ("width".to_owned(), literal(size)),
            ("height".to_owned(), literal(size)),
        ]);
        Node::Element(svg)
    }

    fn text(&self, id: &str, text: String) -> Node {
        Node::Text(Text {
            id: id.to_owned(),
            parts: vec![literal(&text)],
            location: self.location.clone(),
        })
    }

    /// Style with the page each value comes from.
    pub(super) fn declarations(&self, style: Style, part: &Part) -> Vec<StyleDeclaration> {
        let source = part.source.as_ref().unwrap_or(&self.look.source);
        let page = self.chain.source(source).map_or("", String::as_str);
        let name = part.name.as_deref().unwrap_or("part");
        let text = format!("{}/{}/{name}: {page}", self.table.look, self.control.kind);
        style
            .into_iter()
            .map(|(name, value)| StyleDeclaration {
                property: name,
                value,
                important: None,
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: StyleSource {
                    syntax: StyleSyntax::Theme,
                    text: text.clone(),
                    location: self.location.clone(),
                },
            })
            .collect()
    }

    fn element(
        &self,
        id: &str,
        tag: &str,
        style: Vec<StyleDeclaration>,
        children: Vec<Node>,
    ) -> Node {
        Node::Element(self.bare(id, tag, style, children))
    }

    fn bare(
        &self,
        id: &str,
        tag: &str,
        style: Vec<StyleDeclaration>,
        children: Vec<Node>,
    ) -> Element {
        Element {
            prop_sources: Vec::new(),
            id: id.to_owned(),
            tag: tag.to_owned(),
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style,
            unresolved_style: Vec::new(),
            unmodeled_style: Vec::new(),
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            embedded_document: None,
            children,
            shadow_root: None,
            location: self.location.clone(),
        }
    }
}

fn keyword(value: &str) -> V {
    V::Keyword {
        value: value.to_owned(),
    }
}

fn literal(value: &str) -> Expr {
    Expr::Literal {
        value: Value::String(value.to_owned()),
    }
}
