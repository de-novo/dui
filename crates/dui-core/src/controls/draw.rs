//! Builds the parts of one control from its look table.

use super::{
    Chain, Looks, app_size,
    repetition::Repetition,
    shapes,
    table::{Amount, Arc, Look, Morph, Part, Repeat, Table, Use},
    value::{Context, Style, amount, apply, color, property, rounded},
};
use crate::source_model::{
    ColorScheme, Control, ControlState, Element, Expr, LengthUnit, Location, Node, Placeholder,
    StyleDeclaration, StyleProperty as P, StyleSource, StyleSyntax, StyleValue as V, Text,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Controls inside controls, such as the buttons of a dialog.
const MAX_DEPTH: usize = 6;
/// Repeated parts of one control. A month has 42 days.
const MAX_REPEAT: usize = 200;

/// Draws one control. Returns why it stays a placeholder when it does.
pub(super) fn control(
    element: &mut Element,
    looks: &Looks,
    scheme: ColorScheme,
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
    match chain.control(&control.kind) {
        Some((table, look)) => {
            let mut scene = Scene {
                chain: &chain,
                table,
                look,
                control: &control,
                scheme,
                author: &element.style,
                location: &element.location,
                open: &mut open,
                depth: 0,
                item: None,
            };
            match scene.root(&element.id, &mut slots) {
                Ok((style, children)) => {
                    // The app's own declarations follow and win, and a side the app fixes
                    // drops the look's minimum of it.
                    let mut style = scene.declarations(style, &look.root);
                    app_size::yield_minimums(&mut style, &element.style);
                    style.append(&mut element.style);
                    element.style = style;
                    element.children = children;
                }
                // A number the look needs and the app does not state, such as the days
                // of a month.
                Err(reason) => {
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
struct Slots {
    nodes: BTreeMap<String, Vec<Node>>,
    /// Slots that had content at the start, for the conditions.
    present: BTreeSet<String>,
}

impl Slots {
    fn new(nodes: BTreeMap<String, Vec<Node>>) -> Self {
        let present = nodes
            .iter()
            .filter(|(_, nodes)| !nodes.is_empty())
            .map(|(name, _)| name.clone())
            .collect();
        Self { nodes, present }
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

    fn rest(self) -> impl Iterator<Item = (String, Vec<Node>)> {
        self.nodes
            .into_iter()
            .filter(|(_, nodes)| !nodes.is_empty())
    }
}

/// One control while its parts are built.
struct Scene<'a> {
    chain: &'a Chain<'a>,
    table: &'a Table,
    look: &'a Look,
    control: &'a Control,
    scheme: ColorScheme,
    author: &'a [StyleDeclaration],
    location: &'a Location,
    open: &'a mut Vec<String>,
    depth: usize,
    /// The repetition a part belongs to.
    item: Option<Repetition>,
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
        let raw = |name: &str| {
            self.control
                .numbers
                .get(name)
                .or_else(|| self.look.defaults.get(name))
                .copied()
        };
        let fraction = |name: &str| {
            let (low, high) = (raw("minimum").unwrap_or(0.0), raw("maximum").unwrap_or(1.0));
            raw(name).map(|value| {
                if high > low {
                    ((value - low) / (high - low)).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
        };
        let found = match name {
            "value" | "start" | "neutral" => fraction(name),
            "rest" => fraction("value").map(|value| 1.0 - value),
            "neutral-rest" => fraction("neutral").map(|neutral| 1.0 - neutral),
            "span" => fraction("value")
                .zip(fraction("start"))
                .map(|(value, start)| (value - start).max(0.0)),
            "item" => self.item.map(Repetition::place),
            _ => raw(name),
        };
        found.ok_or_else(|| format!("{} has no number {name}", self.control.kind))
    }

    fn author(&self, property: P) -> Option<V> {
        self.author
            .iter()
            .rev()
            .find(|declaration| declaration.property == property && declaration.when.is_none())
            .map(|declaration| declaration.value.clone())
    }

    fn text_unit(&self) -> LengthUnit {
        match self.table.text_unit.as_deref() {
            Some("sp") => LengthUnit::Sp,
            Some(_) | None => LengthUnit::Dp,
        }
    }
}

impl Scene<'_> {
    fn holds(&self, conditions: &[String], slots: &Slots) -> Result<bool, String> {
        for condition in conditions {
            let (wanted, condition) = match condition.strip_prefix('!') {
                Some(condition) => (false, condition),
                None => (true, condition.as_str()),
            };
            if self.condition(condition, slots)? != wanted {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// This repetition, or the place of a control that is itself one of several, which has
    /// an `index` in a `count`.
    fn place(&self) -> Option<Repetition> {
        let number = |name| self.control.numbers.get(name).map(|found| *found as usize);
        self.item.or_else(|| {
            let (index, count) = number("index").zip(number("count"))?;
            Some(Repetition { index, count })
        })
    }

    /// The repetition and a number of the control, when there are both.
    fn against(&self, name: &str) -> Option<(Repetition, f64)> {
        self.item.zip(self.number(name).ok())
    }

    /// Whether `index` names this repetition, or `index-2`, `index-3` and so on, which a
    /// control has when several are chosen.
    fn is_chosen(&self) -> bool {
        let names = (1_usize..).map(|at| match at {
            1 => "index".to_owned(),
            _ => format!("index-{at}"),
        });
        names
            .map_while(|name| self.number(&name).ok())
            .any(|number| self.item.is_some_and(|item| item.place() == number))
    }

    fn condition(&self, condition: &str, slots: &Slots) -> Result<bool, String> {
        let one_of = |value: &Option<String>, names: &str| {
            value
                .as_deref()
                .is_some_and(|value| names.split('|').any(|name| name == value))
        };
        let against = |name: &str, test: &dyn Fn(Repetition, f64) -> bool| {
            self.against(name)
                .is_some_and(|(item, number)| test(item, number))
        };
        Ok(match condition.split_once(':') {
            Some(("variant", names)) => one_of(&self.control.variant, names),
            Some(("size", names)) => one_of(&self.control.size, names),
            Some(("slot", names)) => names.split('|').any(|name| slots.present.contains(name)),
            // The app states the number, so a default of the look does not count.
            Some(("has", name)) => self.control.numbers.contains_key(name),
            Some(("scheme", "dark")) => self.scheme == ColorScheme::Dark,
            // The value lies above a fraction of the range, or above another number of it.
            Some(("above", limit)) => {
                let limit = limit.parse().or_else(|_| self.number(limit));
                let value = self.number("value");
                limit.is_ok_and(|limit| value.is_ok_and(|value| value > limit))
            }
            // `is:hour=7`: a number of the control has this value.
            Some(("is", test)) => {
                let (name, wanted) = test
                    .split_once('=')
                    .and_then(|(name, wanted)| Some((name, wanted.parse::<f64>().ok()?)))
                    .ok_or_else(|| format!("bad condition {condition}"))?;
                self.number(name).is_ok_and(|value| value == wanted)
            }
            // `below:value`: the step this repetition stands for lies below that number.
            Some(("below", name)) => against(name, &|item, number| item.step() < number),
            Some(("at", name)) => against(name, &|item, number| item.step() == rounded(number)),
            // The repetition a number names, and those on both sides of it.
            Some(("current", name)) => against(name, &|item, number| item.place() == number),
            Some(("before", name)) => against(name, &|item, number| item.place() < number),
            Some(("after", name)) => against(name, &|item, number| item.place() > number),
            // `weekday:0`: this repetition is a day of the month in the first column.
            Some(("weekday", column)) => {
                let column = column
                    .parse::<f64>()
                    .map_err(|_| format!("bad condition {condition}"))?;
                against("firstWeekday", &|item, first| item.weekday(first) == column)
            }
            None if condition == "first" => self.place().is_some_and(Repetition::is_first),
            None if condition == "last" => self.place().is_some_and(Repetition::is_last),
            // A repetition the control's `index` names, and those below its `value`.
            None if condition == "current" => self.is_chosen(),
            None if condition == "filled" => {
                let value = self.control.numbers.get("value").copied().unwrap_or(0.0);
                self.item.is_some_and(|item| item.place() < value)
            }
            None => match ControlState::named(condition) {
                Some(state) => self.control.state.contains(&state),
                None => return Err(format!("unknown condition {condition}")),
            },
            Some(_) => return Err(format!("unknown condition {condition}")),
        })
    }

    /// The control's own box and what is inside it.
    fn root(&mut self, id: &str, slots: &mut Slots) -> Result<(Style, Vec<Node>), String> {
        for open in &self.look.open {
            if self.holds(&open.conditions, slots)? {
                self.open.push(open.what.clone());
            }
        }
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
        Ok((style, children))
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
        if let Some(slot) = &part.slot {
            children = slots.take(slot);
            if part.stretch {
                children.iter_mut().for_each(widen);
            }
        }
        let text = match self.item {
            Some(item) if !part.texts.is_empty() => part.texts.get(item.index),
            Some(_) | None => part.text.as_ref(),
        };
        if children.is_empty()
            && let Some(text) = text
        {
            let number = self.item.map_or(0, |item| item.index + 1).to_string();
            children.push(self.text(&format!("{id}/text"), text.replace("{n}", &number)));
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
        for (position, child) in part.parts.iter().enumerate() {
            let name = child.name.as_deref().unwrap_or("part");
            let id = format!("{id}/{position}-{name}");
            children.append(&mut self.part(child, &id, slots)?);
        }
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
                let items = slots.take(name.trim_start_matches("slot:"));
                let count = items.len();
                for (index, item) in items.into_iter().enumerate() {
                    self.item = Some(Repetition { index, count });
                    let before = slots.nodes.insert("item".to_owned(), vec![item]);
                    nodes.extend(self.one(part, &format!("{id}.{index}"), slots)?);
                    slots.nodes.remove("item");
                    slots
                        .nodes
                        .extend(before.map(|nodes| ("item".to_owned(), nodes)));
                }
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
        let mut style = Style::new();
        let children = match &part.control {
            Some(inner) => {
                let (inner_style, children) = self.inner(inner, id, slots)?;
                style = inner_style;
                children
            }
            None => self.content(part, id, slots)?,
        };
        // A slot the app left empty leaves no box.
        if children.is_empty() && part.slot.is_some() {
            return Ok(None);
        }
        self.style(part, &mut style, slots)?;
        let style = self.declarations(style, part);
        Ok(Some(self.element(id, "div", style, children)))
    }

    /// Another control of the look, drawn as a part of this one.
    fn inner(
        &mut self,
        inner: &Use,
        id: &str,
        slots: &mut Slots,
    ) -> Result<(Style, Vec<Node>), String> {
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
            .map(|(name, amount)| Ok((name.clone(), self.amount(amount)?)));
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
            ..Control::default()
        };
        Scene {
            chain: self.chain,
            table,
            look,
            control: &control,
            scheme: self.scheme,
            author: &[],
            location: self.location,
            open: self.open,
            depth: self.depth + 1,
            item: None,
        }
        .root(id, &mut Slots::new(nodes))
    }

    fn amount(&self, value: &Amount) -> Result<f64, String> {
        Ok(match value {
            Amount::Fixed(value) => *value,
            Amount::Linear(linear) => amount(
                linear
                    .times
                    .as_deref()
                    .map_or(Ok(1.0), |name| self.number(name))?,
                linear,
            ),
        })
    }

    fn glyph(&self, name: &str, id: &str) -> Result<Node, String> {
        let glyph = self
            .chain
            .glyph(name)
            .ok_or_else(|| format!("unknown glyph {name}"))?;
        Ok(self.drawing(
            id,
            &glyph.view_box,
            glyph.d.clone(),
            glyph.stroke,
            true,
            "100%",
        ))
    }

    /// Nothing is left of an arc whose end a value moved past its start.
    fn arc(&self, arc: &Arc, id: &str) -> Result<Option<Node>, String> {
        let (from, to) = (self.amount(&arc.from)?, self.amount(&arc.to)?);
        if to < from {
            return Ok(None);
        }
        let view_box = format!("0 0 {0} {0}", arc.size);
        let d = shapes::arc(arc, from, to);
        Ok(Some(self.drawing(
            id,
            &view_box,
            d,
            Some(arc.stroke),
            arc.round,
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
        let d = shapes::between(&from.d, &to.d, self.amount(&morph.at)?)?;
        Ok(self.drawing(id, &from.view_box, d, from.stroke, true, "100%"))
    }

    fn drawing(
        &self,
        id: &str,
        view_box: &str,
        d: String,
        stroke: Option<f64>,
        round: bool,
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
            let (cap, join) = if round {
                ("round", "round")
            } else {
                ("butt", "miter")
            };
            paint.insert(P::StrokeLineCap, keyword(cap));
            paint.insert(P::StrokeLineJoin, keyword(join));
        } else {
            paint.insert(P::FillPaint, ink);
        }
        let whole = V::Length {
            value: 100.0,
            unit: LengthUnit::Percent,
        };
        let box_style = Style::from([
            (P::Display, keyword("block")),
            (P::Width, whole.clone()),
            (P::Height, whole),
        ]);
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
            self.declarations(box_style, &source),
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
    fn declarations(&self, style: Style, part: &Part) -> Vec<StyleDeclaration> {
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
            children,
            shadow_root: None,
            location: self.location.clone(),
        }
    }
}

/// Replaces the width a look gives its control. The app's own width follows and still wins.
fn widen(node: &mut Node) {
    if let Node::Element(element) = node
        && element.control.is_some()
        && let Some(width) = element.style.iter_mut().find(|declaration| {
            declaration.property == P::Width && declaration.from.syntax == StyleSyntax::Theme
        })
    {
        width.value = keyword("fill");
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
