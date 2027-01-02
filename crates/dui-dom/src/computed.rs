//! Computed styles (CSS Cascade 5 and CSSOM §9). One property is worked out when it is read. A
//! layout-dependent size asks the worker for its measured box after the document borrow ends.
use super::sheet::{Condition, Registered, Rule, Rules};
use super::tree::{HTML, MATHML, SVG};
use super::value::Answer;
use super::{DOCUMENT, Dom, media, missing};
use dui_core::source_model as m;
use dui_css::legacy::{LegacyValue, standard_declaration};
use dui_css::supports::declaration_property_name;
use dui_css::syntax::{is_css_ident, split_declaration_importance};
use dui_css::{grammar, property_values, ua_text, value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// What a declaration gives one property.
#[derive(Debug)]
pub enum Part {
    /// The value, and its text if the declaration is for this property only.
    Value(m::StyleValue, Option<String>),
    /// The text of a custom property, or a keyword that all properties take.
    Text(String),
    /// The value is known once `var()` is replaced.
    Pending,
    /// Nothing here reads this part of a shorthand.
    Unread,
}

const WIDE: &[&str] = &["inherit", "initial", "unset", "revert", "revert-layer"];
pub(super) fn wide(value: &str) -> Option<&'static str> {
    WIDE.iter()
        .find(|own| own.eq_ignore_ascii_case(value))
        .copied()
}
const ANIMATION: &[&str] = &[
    "animation-name",
    "animation-duration",
    "animation-timing-function",
    "animation-delay",
    "animation-iteration-count",
    "animation-direction",
    "animation-fill-mode",
    "animation-play-state",
    "animation-timeline",
    "animation-range-start",
    "animation-range-end",
];
const TRANSITION: &[&str] = &[
    "transition-property",
    "transition-duration",
    "transition-timing-function",
    "transition-delay",
    "transition-behavior",
];

/// The properties that a declaration sets. None if a browser drops it.
pub fn parts(name: &str, text: &str) -> Option<Vec<(String, Part)>> {
    let name = declaration_property_name(name)?;
    if name.starts_with("--") {
        return Some(vec![(name, Part::Text(text.to_owned()))]);
    }
    if text.is_empty() {
        return None;
    }
    let (own, legacy) = standard_declaration(&name, text);
    let list = |names: &[&str], part: fn() -> Part| {
        let all = names.iter().map(|name| ((*name).to_owned(), part()));
        Some(all.collect::<Vec<_>>())
    };
    let pending = text.to_ascii_lowercase().contains("var(");
    let group = match own {
        "animation" => ANIMATION,
        "transition" => TRANSITION,
        _ => &[],
    };
    if own == "all" {
        return Some(vec![(name, Part::Text(wide(text)?.to_owned()))]);
    }
    if !group.is_empty() {
        if pending {
            return list(group, || Part::Pending);
        }
        if let Some(word) = wide(text) {
            let all = group
                .iter()
                .map(|name| ((*name).to_owned(), Part::Text(word.into())));
            return Some(all.collect());
        }
        if grammar::invalid_at_parse_time(own, text) {
            return None;
        }
        let mut all = list(group, || Part::Unread)?;
        if own == "animation" {
            all[0].1 = Part::Text(animations(text)?);
        } else if let Ok(items) =
            dui_css::transition::listed_transitions(&BTreeMap::from([("transition", text)]))
        {
            // The first and second times in a transition are the duration and delay.
            let times = |get: fn(&dui_css::transition::ListedTransition) -> f64| {
                let list = items
                    .iter()
                    .map(|item| format!("{}s", number(get(item) / 1000.0)));
                Part::Text(list.collect::<Vec<_>>().join(", "))
            };
            if !items.is_empty() {
                all[1].1 = times(|item| item.duration_ms);
                all[3].1 = times(|item| item.delay_ms);
            } else if text.eq_ignore_ascii_case("none") {
                all[1].1 = Part::Text("0s".into());
                all[3].1 = Part::Text("0s".into());
            }
        }
        return Some(all);
    }
    if !pending
        && (matches!(legacy, LegacyValue::Invalid) || grammar::invalid_at_parse_time(own, text))
    {
        return None;
    }
    let from = m::StyleSource {
        syntax: m::StyleSyntax::Stylesheet,
        text: text.to_owned(),
        location: m::Location {
            file: String::new(),
            start: 0,
            end: 0,
            line: 0,
            column: 0,
        },
    };
    let all = dui_css::expand_declaration(&name, text, false, from);
    let alone = all.longhands.len() == 1 && all.longhands[0].css_property == own;
    let all = all.longhands.into_iter().chain(all.omitted_longhand_resets);
    Some(
        all.map(|own| {
            let part = if pending {
                Part::Pending
            } else if let Some(word) = wide(text) {
                Part::Text(word.to_owned())
            } else if !alone && own.css_property.ends_with("color") && has_modern_color(text) {
                Part::Unread
            } else {
                Part::Value(own.value, alone.then(|| text.to_owned()))
            };
            (own.css_property, part)
        })
        .collect(),
    )
}
/// These became shorthands later. The rules for values still take them as one value.
const WHOLE: &[&str] = &["text-align", "white-space", "vertical-align"];

/// Chromium keeps the color space of these. The value of the model does not have it.
fn has_modern_color(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    let all = ["oklch(", "oklab(", "lch(", "lab(", "color(", "color-mix("];
    all.iter().any(|own| text.contains(own))
}
/// `oklch()` and `oklab()` with plain numbers, as Chromium writes them.
pub(super) fn perceptual(text: &str) -> Option<String> {
    let text = text.trim_ascii().to_ascii_lowercase();
    let (space, inner) = text.strip_suffix(')')?.split_once('(')?;
    let polar = match space {
        "oklch" => true,
        "oklab" => false,
        _ => return None,
    };
    let (parts, alpha) = inner.split_once('/').unwrap_or((inner, "1"));
    let read = |part: &str, whole: f64| match part.strip_suffix('%') {
        Some(part) => part.parse::<f64>().ok().map(|part| part / 100.0 * whole),
        None => part.parse::<f64>().ok(),
    };
    let parts: Vec<_> = parts.split_ascii_whitespace().collect();
    let [light, a, b] = parts.try_into().ok()?;
    let light = read(light, 1.0)?.clamp(0.0, 1.0);
    let (a, b) = if polar {
        let hue = b.strip_suffix("deg").unwrap_or(b).parse::<f64>().ok()?;
        (read(a, 0.4)?.max(0.0), hue.rem_euclid(360.0))
    } else {
        (read(a, 0.4)?, read(b, 0.4)?)
    };
    let alpha = read(alpha.trim_ascii(), 1.0)?.clamp(0.0, 1.0);
    let end = if alpha < 1.0 {
        format!(" / {}", number(alpha))
    } else {
        String::new()
    };
    Some(format!(
        "{space}({} {} {}{end})",
        number(light),
        number(a),
        number(b)
    ))
}
/// The names of an `animation`, in their order.
fn animations(text: &str) -> Option<String> {
    use dui_css::animation::{AnimationNames, animation_names};
    let list = dui_css::css_text::split_top_level_commas(text)?;
    let names = list
        .into_iter()
        .map(|one| match animation_names("animation", one) {
            AnimationNames::None => Some("none".to_owned()),
            AnimationNames::Names(names) => names.into_iter().next(),
            AnimationNames::Unknown => None,
        });
    names
        .collect::<Option<Vec<_>>>()
        .map(|names| names.join(", "))
}

/// The order of the cascade, from the weakest declaration to the strongest one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    /// The browser, an attribute, the page, and then the important ones of the page and of the
    /// browser.
    origin: u8,
    /// Whether the rule wins over one of the other tree. A shadow tree has rules for its host.
    tree: bool,
    inline: bool,
    layer: Vec<usize>,
    strength: [u32; 3],
    /// The place of the rule, and of the declaration in it.
    order: [usize; 2],
}
impl Rank {
    fn is_built_in(&self) -> bool {
        matches!(self.origin, 0 | 4)
    }
}
#[derive(Debug)]
struct Candidate {
    rank: Rank,
    /// The declaration as it is written.
    name: String,
    text: String,
    part: Part,
    /// Why nothing here can tell whether it applies.
    unknown: Option<String>,
}
type Matched = BTreeMap<String, Vec<Rc<Candidate>>>;
/// An element or one of its pseudo-elements.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Styled {
    pub element: u32,
    pub pseudo: Option<String>,
}

/// The sheets and what is known from them, as long as the document stays the same.
#[derive(Default)]
pub struct Styles {
    /// Script registrations take precedence over sheet rules and survive sheet changes.
    pub registrations: BTreeMap<String, (super::css::Syntax, Registered)>,
    /// Constructed sheets have a constructor document instead of an owner element.
    pub constructed: BTreeMap<u32, super::rules::Constructed>,
    pub adopted: BTreeMap<u32, Vec<u32>>,
    /// A stylesheet from the markup can block scripts that follow it.
    pub initial_links: BTreeSet<u32>,
    /// The text of the sheet that came for a link. None if it failed.
    pub linked: BTreeMap<u32, Option<String>>,
    /// Absolute addresses the resource interceptor could not supply.
    pub failed_imports: BTreeSet<String>,
    /// The rules of each sheet that a script asked for, by the sheet.
    pub rules: BTreeMap<u32, Vec<u32>>,
    /// The sheets whose rules a script changed.
    pub changed: BTreeSet<u32>,
    /// What the selected state says about the reader. `media::Screen` has the same.
    pub chosen: Vec<(String, String, bool)>,
    built_in: RefCell<Option<Rc<Rules>>>,
    seen: RefCell<Seen>,
}
/// The version of the document, the size of the window and the focus.
type Moment = (u64, [u64; 2], Option<u32>);
struct Tree {
    at: Moment,
    /// The text of each sheet with its media queries.
    sheets: Vec<(String, String)>,
    rules: Rc<Rules>,
}
#[derive(Default)]
struct Seen {
    at: Option<Moment>,
    /// The rules of the document and of each shadow root.
    trees: BTreeMap<u32, Tree>,
    matched: BTreeMap<Styled, Rc<Matched>>,
    values: BTreeMap<(Styled, String), Answer<String>>,
}

impl Styles {
    pub fn forget(&mut self, lost: impl Fn(&u32) -> bool) {
        self.adopted.retain(|id, _| !lost(id));
        self.constructed.retain(|id, _| !lost(id));
        self.initial_links.retain(|id| !lost(id));
        self.linked.retain(|id, _| !lost(id));
        self.rules.retain(|id, _| !lost(id));
        self.changed.retain(|id| !lost(id));
        let mut seen = self.seen.borrow_mut();
        seen.trees.retain(|id, _| !lost(id));
        seen.matched.retain(|own, _| !lost(&own.element));
        seen.values.retain(|(own, _), _| !lost(&own.element));
    }
}

fn refuse<T>(property: &str, why: &str) -> Answer<T> {
    missing(&format!("computed {property} ({why})"))
}

/// CSS Transforms 1 §4.1. The model stores the first operation applied to a point first.
fn matrix(operations: &[m::TransformOperation]) -> Option<String> {
    use m::TransformOperation as Op;
    let (mut a, mut d, mut x, mut y) = (1.0, 1.0, 0.0, 0.0);
    for op in operations {
        match op {
            Op::Translate(t)
                if t.translate.z.is_none()
                    && t.translate.x.unit == m::LengthUnit::Px
                    && t.translate.y.unit == m::LengthUnit::Px =>
            {
                x += t.translate.x.value;
                y += t.translate.y.value;
            }
            Op::Scale(t) if t.scale.z.is_none() => {
                a *= t.scale.x;
                d *= t.scale.y;
                x *= t.scale.x;
                y *= t.scale.y;
            }
            Op::Translate(_)
            | Op::Scale(_)
            | Op::Rotate(_)
            | Op::Skew(_)
            | Op::Matrix(_)
            | Op::Matrix3d(_)
            | Op::Rotate3d(_)
            | Op::Perspective(_)
            | Op::Offset(_)
            | Op::TranslateInContainer(_) => return None,
        }
    }
    let values = [a, 0.0, 0.0, d, x, y];
    values
        .iter()
        .all(|v| v.is_finite())
        .then(|| format!("matrix({})", values.map(number).join(", ")))
}

/// Shorthands of two values, and of four sides.
pub const PAIRS: &[&str] = &["overflow", "gap", "overscroll-behavior"];
pub const SIDES: &[&str] = &[
    "margin",
    "padding",
    "inset",
    "border-width",
    "border-style",
    "border-color",
];
/// Leaves out what a browser leaves out of such a shorthand.
pub fn shorten(all: &mut Vec<String>) {
    while let Some(last) = all.len().checked_sub(1).filter(|last| *last > 0) {
        // top right bottom left: each may be the same as the one across.
        let other = if last == 1 { 0 } else { last - 2 };
        if all[last] != all[other] {
            break;
        }
        all.pop();
    }
}
/// A number as Chromium writes it, with six digits.
pub fn number(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return "0".into();
    }
    if value.fract() == 0.0 && value.abs() < 1_000_000.0 {
        return value.to_string();
    }
    // Choose the notation after rounding. Even 999999.9 becomes 1e+06.
    let scientific = format!("{value:.5e}");
    let (mantissa, power) = scientific.split_once('e').expect("finite exponential");
    let exponent = power.parse::<i32>().expect("decimal exponent");
    if !(-4..6).contains(&exponent) {
        let short = mantissa.trim_end_matches('0').trim_end_matches('.');
        return format!("{short}e{exponent:+03}");
    }
    let digits = (5 - exponent) as usize;
    let text = format!("{value:.digits$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}
fn pixels(text: &str) -> Option<f64> {
    text.strip_suffix("px")?.parse().ok()
}
/// `#rrggbbaa` as `rgba(…)`.
pub(super) fn rgb(hex: &str) -> Option<String> {
    let byte = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    let (r, g, b) = (byte(1)?, byte(3)?, byte(5)?);
    let Some(alpha) = byte(7).filter(|alpha| *alpha != 255) else {
        return Some(format!("rgb({r}, {g}, {b})"));
    };
    let short = (f64::from(alpha) / 2.55).round() / 100.0;
    let exact = (short * 255.0).round() == f64::from(alpha);
    let alpha = if exact {
        short
    } else {
        (f64::from(alpha) / 0.255).round() / 1000.0
    };
    Some(format!("rgba({r}, {g}, {b}, {})", number(alpha)))
}

pub enum Resolved {
    Text(String),
    Size {
        element: u32,
        name: String,
        border_box: bool,
        computed: String,
    },
}

impl Resolved {
    pub fn read(self) -> Answer<String> {
        match self {
            Self::Text(text) => Ok(text),
            Self::Size {
                element,
                name,
                border_box,
                computed,
            } => match super::host()?.used_size(element, &name, border_box)? {
                Some(size) if size.is_finite() && size >= 0.0 => Ok(format!("{}px", number(size))),
                Some(_) => refuse(&name, "invalid layout size"),
                None => Ok(computed),
            },
        }
    }
}

impl Dom {
    /// `getComputedStyle(element, pseudo).getPropertyValue(name)`.
    pub fn resolved(&self, own: &Styled, name: &str) -> Answer<Resolved> {
        // An element outside of the document has no style.
        if self.top(own.element) != DOCUMENT {
            return Ok(Resolved::Text(String::new()));
        }
        let Some(name) = declaration_property_name(name) else {
            return Ok(Resolved::Text(String::new()));
        };
        if name.starts_with("--") {
            if !self.styles.registrations.contains_key(&name)
                && self
                    .rules()?
                    .registered
                    .get(&name)
                    .is_some_and(|own| !own.any)
            {
                return refuse(&name, "a registered type");
            }
            return Ok(Resolved::Text(
                self.custom(own, &name, &mut Vec::new())?
                    .unwrap_or_default(),
            ));
        }
        let name = dui_css::legacy::canonical_property_name(&name).to_owned();
        let name = self.physical(own, &name)?;
        let longhands = property_values::facts(&name).map(|facts| facts.longhands.as_slice());
        if let Some(all @ [_, ..]) = longhands.filter(|_| !WHOLE.contains(&name.as_str())) {
            return self.shorthand(own, &name, all).map(Resolved::Text);
        }
        let value = self.computed(own, &name)?;
        if matches!(name.as_str(), "width" | "height") && self.has_box(own)? {
            return self.size_read(own, &name, value);
        }
        self.used(own, &name, value).map(Resolved::Text)
    }
    /// A shorthand of two or four sides. Others are not put together here.
    fn shorthand(&self, own: &Styled, name: &str, longhands: &[String]) -> Answer<String> {
        // The dashboard checks for a mask on an unmasked chart. Only the
        // initial layer can be serialized without resolving authored layers.
        if name == "mask" {
            let matched = self.matched(own)?;
            if longhands
                .iter()
                .all(|part| self.candidates(&matched, part).is_empty())
            {
                return Ok("none".into());
            }
        }
        if !PAIRS.contains(&name) && !SIDES.contains(&name) {
            return refuse(name, "a shorthand");
        }
        let mut all = Vec::new();
        for longhand in longhands {
            let Resolved::Text(value) = self.resolved(own, longhand)? else {
                return refuse(name, "a shorthand with a layout-dependent size");
            };
            all.push(value);
        }
        shorten(&mut all);
        Ok(all.join(" "))
    }

    /// The rules of the document. A property that it registers has its type in every tree.
    fn rules(&self) -> Answer<Rc<Rules>> {
        self.rules_of(DOCUMENT)
    }
    /// The rules of the sheets in one tree.
    fn rules_of(&self, root: u32) -> Answer<Rc<Rules>> {
        let at = (
            self.version,
            [self.width.to_bits(), self.height.to_bits()],
            self.focused,
        );
        if let Some(known) = self.styles.seen.borrow().trees.get(&root)
            && known.at == at
        {
            return Ok(known.rules.clone());
        }
        let mut sheets = Vec::new();
        for id in self.elements_below(root) {
            let element = self.element(id)?;
            let style = element.name == "style";
            if !(style || self.is(id, "link")) || element.sheet.is_some_and(|sheet| sheet.disabled)
            {
                continue;
            }
            let text = if style {
                let kind = self.attribute(id, "type")?.unwrap_or_default();
                if !(kind.is_empty() || kind.eq_ignore_ascii_case("text/css")) {
                    continue;
                }
                self.own_text(id)
            } else {
                let rel = self
                    .attribute(id, "rel")?
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let is = |name: &str| rel.split_ascii_whitespace().any(|own| own == name);
                let href = self.attribute(id, "href")?.unwrap_or_default();
                if !is("stylesheet") || is("alternate") || href.is_empty() {
                    continue;
                }
                match self.styles.linked.get(&id) {
                    Some(text) => text.clone().unwrap_or_default(),
                    // A link inserted by script joins the cascade only on load.
                    None if !self.styles.initial_links.contains(&id) => continue,
                    // A sheet from the markup could set everything.
                    None => "@import 'a sheet that has not come';".to_owned(),
                }
            };
            let changed = element.sheet.map(|sheet| self.changed_text(sheet.id));
            sheets.push((
                changed.transpose()?.flatten().unwrap_or(text),
                self.attribute(id, "media")?.unwrap_or_default().to_owned(),
            ));
        }
        for sheet in self.styles.adopted.get(&root).into_iter().flatten() {
            let own = &self.styles.constructed[sheet];
            if !own.state.disabled {
                sheets.push((
                    self.changed_text(*sheet)?.unwrap_or_default(),
                    own.media.clone(),
                ));
            }
        }
        let mut seen = self.styles.seen.borrow_mut();
        let known = seen.trees.remove(&root);
        let known = known.filter(|known| {
            known.sheets == sheets && known.rules.failed_imports == self.styles.failed_imports
        });
        let rules = known.map(|known| known.rules).unwrap_or_else(|| {
            let mut rules = Rules::default();
            rules.failed_imports.clone_from(&self.styles.failed_imports);
            for (text, media) in &sheets {
                let media =
                    (!media.trim_ascii().is_empty()).then(|| Condition::Media(media.clone()));
                rules.read(text, media.into_iter().collect());
            }
            Rc::new(rules)
        });
        if seen.at != Some(at) {
            seen.matched.clear();
            seen.values.clear();
            seen.at = Some(at);
        }
        let own = rules.clone();
        seen.trees.insert(root, Tree { at, sheets, rules });
        Ok(own)
    }
    fn built_in(&self) -> Rc<Rules> {
        let mut built_in = self.styles.built_in.borrow_mut();
        let read = || {
            let mut rules = Rules::default();
            rules.read_built_in(ua_text::HTML_USER_AGENT_CSS, HTML);
            rules.read_built_in(ua_text::SVG_USER_AGENT_CSS, SVG);
            rules.read_built_in(ua_text::MATHML_USER_AGENT_CSS, MATHML);
            Rc::new(rules)
        };
        built_in.get_or_insert_with(read).clone()
    }

    /// Every declaration for an element by its property, the strongest first.
    fn matched(&self, own: &Styled) -> Answer<Rc<Matched>> {
        self.rules()?;
        if let Some(known) = self.styles.seen.borrow().matched.get(own) {
            return Ok(known.clone());
        }
        let root = self.root(own.element);
        let shadow = self.shadow(own.element);
        let mut all = Matched::new();
        let mut order = 0;
        let mut trees = vec![(self.built_in(), None), (self.rules_of(root)?, Some(root))];
        if let Some(shadow) = shadow {
            trees.push((self.rules_of(shadow)?, Some(shadow)));
        }
        for (rules, tree) in trees {
            for rule in &rules.all {
                self.apply(own, rule, order, tree, &mut all)?;
                order += 1;
            }
        }
        if let Some(slot) = self.assigned_slot(own.element)
            && self.rules_of(self.root(slot))?.for_slotted()
        {
            return missing("::slotted() for an element in a slot");
        }
        let mut add = |origin, inline, order, name: &str, text: &str, parts: Option<Vec<_>>| {
            for (property, part) in parts.into_iter().flatten() {
                let layer = Vec::new();
                all.entry(property).or_default().push(Rc::new(Candidate {
                    rank: Rank {
                        origin,
                        tree: origin != 3,
                        inline,
                        layer,
                        strength: [0; 3],
                        order: [0, order],
                    },
                    name: name.to_owned(),
                    text: text.to_owned(),
                    part,
                    unknown: None,
                }));
            }
        };
        if own.pseudo.is_none() {
            let inline = self.declarations(own.element)?;
            for (order, (name, (text, important))) in inline.iter().enumerate() {
                add(
                    if *important { 3 } else { 2 },
                    true,
                    order,
                    name,
                    text,
                    parts(name, text),
                );
            }
            let element = self.element(own.element)?;
            // SVG 2 §6.6: an attribute with the name of a property is a weak declaration.
            for attribute in element
                .attributes
                .iter()
                .filter(|_| element.namespace == SVG)
            {
                let (name, text) = (attribute.local(), attribute.value.trim_ascii());
                if ["style", "class", "id"].contains(&name) || name.starts_with("--") {
                    continue;
                }
                // A length may have no unit here.
                let scaled = || {
                    text.parse::<f64>().ok()?;
                    parts(name, &format!("{text}px"))
                };
                add(1, false, 0, name, text, parts(name, text).or_else(scaled));
            }
        }
        for own in all.values_mut() {
            own.sort_by(|a, b| b.rank.cmp(&a.rank));
        }
        let all = Rc::new(all);
        self.styles
            .seen
            .borrow_mut()
            .matched
            .insert(own.clone(), all.clone());
        Ok(all)
    }
    /// `tree` has the sheet of the rule.
    fn apply(
        &self,
        own: &Styled,
        rule: &Rule,
        order: usize,
        tree: Option<u32>,
        all: &mut Matched,
    ) -> Answer<()> {
        let is_inside = tree.is_some() && tree == self.shadow(own.element);
        if rule.namespace.is_some_and(|name| {
            self.element(own.element)
                .is_ok_and(|element| element.namespace != name)
        }) {
            return Ok(());
        }
        let mut unknown = None;
        let strength = match &rule.selectors {
            Ok(list) => match list.strength(self, own.element, own.pseudo.as_deref(), tree) {
                Ok(Some(strength)) => strength,
                Ok(None) => return Ok(()),
                Err(error) => {
                    unknown = Some(error);
                    [u32::MAX; 3]
                }
            },
            Err(error) => {
                unknown = Some(error.clone());
                [u32::MAX; 3]
            }
        };
        let screen = media::Screen {
            width: self.width,
            height: self.height,
            chosen: &self.styles.chosen,
        };
        for condition in &rule.conditions {
            match condition {
                Condition::Media(query) => match media::matches(query, &screen) {
                    Ok((_, true)) => {}
                    Ok((_, false)) => return Ok(()),
                    Err(error) => unknown = Some(error),
                },
                Condition::Unknown(what) => unknown = Some(what.clone()),
            }
        }
        let mut add =
            |at, property: String, name: &str, text: &str, part: Part, important: bool| {
                let origin = match (rule.built_in, important) {
                    (true, false) => 0,
                    (false, false) => 2,
                    (false, true) => 3,
                    (true, true) => 4,
                };
                let turn = |place: &usize| {
                    if important {
                        usize::MAX - place
                    } else {
                        *place
                    }
                };
                all.entry(property).or_default().push(Rc::new(Candidate {
                    rank: Rank {
                        origin,
                        // The outer tree wins, but not over what is important inside.
                        tree: is_inside == important,
                        inline: false,
                        layer: rule.layer.iter().map(turn).collect(),
                        strength,
                        order: [order, at],
                    },
                    name: name.to_owned(),
                    text: text.to_owned(),
                    part,
                    unknown: unknown.clone(),
                }));
            };
        if rule.declarations.is_empty() {
            // A sheet that is not here can set everything.
            for important in [false, true] {
                add(0, "*".into(), "", "", Part::Unread, important);
            }
        }
        for (at, (name, text)) in rule.declarations.iter().enumerate() {
            let (text, important) = split_declaration_importance(text);
            let Some(parts) = parts(name, text) else {
                continue;
            };
            for (property, part) in parts {
                add(at, property, name, text, part, important == Some(true));
            }
        }
        Ok(())
    }

    fn above(&self, own: &Styled) -> Option<Styled> {
        let element = if own.pseudo.is_some() {
            Some(own.element)
        } else {
            self.around(own.element).filter(|id| self.is_element(*id))
        };
        element.map(|element| Styled {
            element,
            pseudo: None,
        })
    }
    /// The value of a custom property. None is the value that makes a declaration invalid.
    fn custom(&self, own: &Styled, name: &str, open: &mut Vec<String>) -> Answer<Option<String>> {
        if open.iter().any(|own| own == name) {
            return Ok(None);
        }
        let matched = self.matched(own)?;
        let rules = self.rules()?;
        let script = self.styles.registrations.get(name);
        let registered = script
            .map(|(_, rule)| rule)
            .or_else(|| rules.registered.get(name))
            .cloned();
        let registered = registered.unwrap_or(Registered {
            any: true,
            inherits: true,
            initial: None,
        });
        let from_above = |dom: &Self| match dom.above(own) {
            Some(above) => dom.custom(&above, name, &mut Vec::new()),
            None => Ok(registered.initial.clone()),
        };
        let mut limit: Option<(Rank, bool)> = None;
        for found in self.candidates(&matched, name) {
            if is_below(limit.as_ref(), &found.rank) {
                continue;
            }
            if let Some(why) = &found.unknown {
                return refuse(name, why);
            }
            match wide(&found.text) {
                Some("initial") => return Ok(registered.initial),
                Some("unset") if !registered.inherits => return Ok(registered.initial),
                Some("inherit" | "unset") => return from_above(self),
                Some(word) => {
                    limit = Some((found.rank.clone(), word == "revert"));
                    continue;
                }
                None => {}
            }
            open.push(name.to_owned());
            let text = self.replaced(own, &found.text, open)?;
            open.pop();
            if let Some((kind, _)) = script {
                if let Some(value) = text
                    && let Some(parsed) = kind.parse(&value)?
                {
                    return Ok(Some(parsed));
                }
                break;
            }
            return Ok(text.or(registered.initial));
        }
        if registered.inherits {
            from_above(self)
        } else {
            Ok(registered.initial)
        }
    }
    /// The text with its `var()` replaced. None if one of them has no value.
    fn replaced(&self, own: &Styled, text: &str, open: &mut Vec<String>) -> Answer<Option<String>> {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.to_ascii_lowercase().find("var(") {
            let is_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
            if rest[..at].ends_with(is_name) {
                let (before, after) = rest.split_at(at + 4);
                out.push_str(before);
                rest = after;
                continue;
            }
            out.push_str(&rest[..at]);
            let inner = &rest[at + 4..];
            let end = super::sheet::find(inner, ")");
            let (name, fallback) = match inner[..end].split_once(',') {
                Some((name, fallback)) => (name, Some(fallback)),
                None => (&inner[..end], None),
            };
            let value = match (self.custom(own, name.trim_ascii(), open)?, fallback) {
                (Some(value), _) => value,
                (None, Some(fallback)) => match self.replaced(own, fallback, open)? {
                    Some(value) => value,
                    None => return Ok(None),
                },
                (None, None) => return Ok(None),
            };
            out.push_str(value.trim_ascii());
            rest = inner.get(end + 1..).unwrap_or_default();
        }
        out.push_str(rest);
        Ok(Some(out.trim_ascii().to_owned()))
    }

    fn candidates<'a>(&self, matched: &'a Matched, name: &str) -> Vec<&'a Rc<Candidate>> {
        let whole = !name.starts_with("--") && !["direction", "unicode-bidi"].contains(&name);
        let all = [Some(name), Some("*"), whole.then_some("all")];
        let mut found: Vec<_> = (all.into_iter().flatten())
            .filter_map(|name| matched.get(name))
            .flatten()
            .collect();
        found.sort_by(|a, b| b.rank.cmp(&a.rank));
        found
    }
    /// The side that `margin-inline-start` and its like are for. Other names stay.
    fn physical(&self, own: &Styled, name: &str) -> Answer<String> {
        if side_of(name, false).is_none() {
            return Ok(name.to_owned());
        }
        if self.computed(own, "writing-mode")? != "horizontal-tb" {
            return refuse(name, "a vertical writing mode");
        }
        let right = self.computed(own, "direction")? == "rtl";
        Ok(side_of(name, right).unwrap_or_default())
    }
    /// The worker can decline an animation without changing the public CSSOM
    /// refusal for a property whose computed value is not available.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn animation_style(&self, element: u32) -> Option<String> {
        let own = Styled {
            element,
            pseudo: None,
        };
        let names = self.computed(&own, "animation-name").ok()?;
        if names == "none" || !self.has_box(&own).ok()? {
            return None;
        }
        let sheet = self.rules_of(self.root(element)).ok()?;
        let names = names
            .split(',')
            .map(|name| {
                let name = name.trim();
                if sheet.keyframes.contains_key(name) {
                    name
                } else {
                    "none"
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        let matched = self.matched(&own).ok()?;
        let mut values = vec![names];
        for name in [
            "animation-duration",
            "animation-delay",
            "animation-iteration-count",
            "animation-play-state",
        ] {
            let candidates = self.candidates(&matched, name);
            let Some(first) = candidates.first() else {
                values.push(String::new());
                continue;
            };
            if first.unknown.is_some() {
                return None;
            }
            let text = if matches!(first.part, Part::Pending) {
                self.replaced(&own, &first.text, &mut Vec::new()).ok()??
            } else {
                first.text.clone()
            };
            if first.name == name {
                values.push(text);
            } else if first.name == "animation" {
                use dui_css::animation::{
                    AnimationIterationCount, AnimationPlayState, AnimationTimings,
                    animation_shorthand_timings,
                };
                let AnimationTimings::Items(items) = animation_shorthand_timings(&text) else {
                    return None;
                };
                if items.iter().any(|item| !item.document_timeline) {
                    return None;
                }
                let parts = items.iter().map(|item| match name {
                    "animation-duration" => format!("{}ms", item.duration_ms),
                    "animation-delay" => format!("{}ms", item.delay_ms),
                    "animation-iteration-count" => match item.iteration_count {
                        AnimationIterationCount::Finite(n) => n.to_string(),
                        AnimationIterationCount::Infinite => "infinite".into(),
                    },
                    _ => match item.play_state {
                        AnimationPlayState::Running => "running".to_owned(),
                        AnimationPlayState::Paused => "paused".to_owned(),
                    },
                });
                values.push(parts.collect::<Vec<_>>().join(","));
            } else {
                return None;
            }
        }
        Some(values.join("\0"))
    }

    /// Fields of dui_client_covers before CSSOM replaces auto with used lengths.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn client_style(&self, element: u32) -> Answer<String> {
        let own = Styled {
            element,
            pseudo: None,
        };
        let fields = [
            "display", "position", "top", "right", "bottom", "left", "width", "height",
        ];
        let values = fields
            .map(|name| self.computed(&own, name))
            .into_iter()
            .collect::<Answer<Vec<_>>>()?;
        Ok(values.join("\0"))
    }

    /// The value that children inherit.
    fn computed(&self, own: &Styled, name: &str) -> Answer<String> {
        self.rules()?;
        let key = (own.clone(), name.to_owned());
        if let Some(known) = self.styles.seen.borrow().values.get(&key) {
            return known.clone();
        }
        let value = self.work_out(own, name, false).and_then(|value| {
            // CSS Overflow §3. Resolve both cascades before adjusting either
            // axis. Asking for the other computed value here would cycle.
            let other = match name {
                "overflow-x" => "overflow-y",
                "overflow-y" => "overflow-x",
                _ => return Ok(value),
            };
            let adjusted = match value.as_str() {
                "visible" => "auto",
                "clip" => "hidden",
                _ => return Ok(value),
            };
            match self.work_out(own, other, false)?.as_str() {
                "visible" | "clip" => Ok(value),
                _ => Ok(adjusted.into()),
            }
        });
        self.styles
            .seen
            .borrow_mut()
            .values
            .insert(key, value.clone());
        value
    }
    fn work_out(&self, own: &Styled, name: &str, for_offset: bool) -> Answer<String> {
        let matched = self.matched(own)?;
        let mut found = self.candidates(&matched, name);
        for logical in logical(name) {
            // Both names are for one value. The stronger declaration wins.
            if let Some(more) = matched.get(&logical)
                && self.physical(own, &logical)? == name
            {
                found.extend(more);
                found.sort_by(|a, b| b.rank.cmp(&a.rank));
            }
        }
        if WHOLE.contains(&name)
            && let Some(facts) = property_values::facts(name)
            && let Some(own) = facts
                .longhands
                .iter()
                .find(|own| matched.contains_key(*own))
        {
            return refuse(name, &format!("{own} sets a part of it"));
        }
        let mut limit: Option<(Rank, bool)> = None;
        for found in found {
            if is_below(limit.as_ref(), &found.rank) {
                continue;
            }
            if let Some(why) = &found.unknown {
                return refuse(name, why);
            }
            if found.rank.origin == 0 && self.has_hint(own, name)? {
                break;
            }
            let (part, text);
            let part = match &found.part {
                Part::Pending => {
                    text = self.replaced(own, &found.text, &mut Vec::new())?;
                    let parts = text.as_deref().and_then(|text| parts(&found.name, text));
                    let own = parts.into_iter().flatten().find(|(own, _)| {
                        own == name || logical(name).iter().any(|name| name == own)
                    });
                    // Invalid when it is worked out: as if it were `unset`.
                    part = own.map_or(Part::Text("unset".into()), |(_, part)| part);
                    &part
                }
                part => part,
            };
            let word = match part {
                Part::Text(text) => wide(text),
                Part::Value(..) | Part::Pending | Part::Unread => None,
            };
            match word {
                Some("initial") => return self.initial(own, name),
                Some("inherit") => return self.inherited(own, name),
                Some("unset") => return self.unset(own, name),
                Some(word) => {
                    limit = Some((found.rank.clone(), word == "revert"));
                    continue;
                }
                None => {}
            }
            if found.rank.origin < 3 {
                self.is_still(own, name, Some(&found.text))?;
            }
            return match part {
                // Offset parents depend on whether a transform is present, even
                // when its matrix is the identity. No used length is needed.
                Part::Value(_, Some(text)) if for_offset => {
                    Ok(text.trim_ascii().to_ascii_lowercase())
                }
                Part::Value(value, text) => self.value(own, name, value, text.as_deref()),
                Part::Text(text) => Ok(text.clone()),
                Part::Pending | Part::Unread => refuse(name, "a part of a shorthand"),
            };
        }
        if self.has_hint(own, name)? {
            return refuse(name, "an attribute that sets it");
        }
        self.is_still(own, name, None)?;
        self.unset(own, name)
    }
    /// Refuses a property that a running animation sets.
    fn is_still(&self, own: &Styled, name: &str, base: Option<&str>) -> Answer<()> {
        if name.starts_with("animation-") {
            return Ok(());
        }
        // `:host` names keyframes of the element's own shadow tree, and a tree also finds those of
        // the trees around it.
        let around = self.outside(own.element);
        let roots = around.filter(|id| self.parent(*id).is_none());
        let mut all = Vec::new();
        for root in self.shadow(own.element).into_iter().chain(roots) {
            all.push(self.rules_of(root)?);
        }
        all.retain(|rules| !rules.keyframes.is_empty());
        if all.is_empty() {
            return Ok(());
        }
        let running = self.computed(own, "animation-name")?;
        for one in running.split(", ") {
            let mut sets = all.iter().filter_map(|rules| rules.keyframes.get(one));
            if sets.any(|frames| {
                // A display value that agrees at every stop needs no animation clock.
                if name == "display"
                    && let Some(base) = base
                    && is_css_ident(base)
                    && frames.displays.iter().all(|v| v.eq_ignore_ascii_case(base))
                {
                    return false;
                }
                let names = &frames.properties;
                names.contains(name) || logical(name).iter().any(|name| names.contains(name))
            }) {
                return refuse(name, &format!("the animation {one}"));
            }
        }
        Ok(())
    }
    fn unset(&self, own: &Styled, name: &str) -> Answer<String> {
        match property_values::inherited(name) {
            Some(true) => self.inherited(own, name),
            Some(false) => self.initial(own, name),
            None => refuse(name, "no rule says whether it is inherited"),
        }
    }
    fn inherited(&self, own: &Styled, name: &str) -> Answer<String> {
        match self.above(own) {
            Some(above) => self.computed(&above, name),
            None => self.initial(own, name),
        }
    }
    fn initial(&self, own: &Styled, name: &str) -> Answer<String> {
        let text = match name {
            "color" => "CanvasText",
            "font-family" => "serif",
            "font-size" => "medium",
            "display" => "inline",
            "text-align" => "start",
            "animation-name" => return Ok("none".into()),
            "transition-duration" | "transition-delay" => return Ok("0s".into()),
            _ => match property_values::initial_value_text(name) {
                Some(text) => text,
                None => return refuse(name, "no rule for its first value"),
            },
        };
        let mut parts = parts(name, text).unwrap_or_default();
        match parts.pop() {
            Some((own_name, Part::Value(value, text))) if own_name == name && parts.is_empty() => {
                self.value(own, name, &value, text.as_deref())
            }
            _ => refuse(name, "no rule for its first value"),
        }
    }

    /// Whether an attribute of HTML sets the property (HTML §15). Its value is not read here.
    fn has_hint(&self, own: &Styled, name: &str) -> Answer<bool> {
        let element = self.element(own.element)?;
        if own.pseudo.is_some() || !element.is_html() {
            return Ok(false);
        }
        let of = |names: &[&str]| names.contains(&element.name.as_str());
        let table = [
            "table", "thead", "tbody", "tfoot", "tr", "td", "th", "col", "colgroup",
        ];
        let sized = [
            "img", "video", "iframe", "embed", "object", "table", "td", "th", "col", "hr", "input",
            "marquee",
        ];
        let is = |start: &str| name.starts_with(start);
        let attributes: &[&str] = match name {
            "width" if of(&sized) => &["width"],
            "height" if of(&sized) || of(&["tr"]) => &["height"],
            "color" if of(&["font", "body", "a", "hr"]) => &["color", "text", "link"],
            "color" => return Ok(false),
            "font-family" | "font-size" if of(&["font"]) => &["face", "size"],
            "background-color" if of(&table) || of(&["body", "marquee"]) => &["bgcolor"],
            "background-image" if of(&table) || of(&["body"]) => &["background"],
            "text-align" | "float" | "vertical-align" => &["align", "valign"],
            "white-space" | "white-space-collapse" | "text-wrap-mode" => &["nowrap"],
            "border-spacing" => &["cellspacing"],
            _ if is("margin") && of(&["body", "img", "iframe", "hr", "table", "object"]) => &[
                "align",
                "hspace",
                "vspace",
                "marginwidth",
                "marginheight",
                "topmargin",
                "leftmargin",
            ],
            _ if is("border-") && (of(&table) || of(&["img", "object"])) => {
                &["border", "rules", "frame", "bordercolor"]
            }
            _ if is("padding") && of(&["td", "th"]) => {
                let mut above = self.ancestors(own.element);
                return Ok(above.any(|id| self.is(id, "table") && self.has(id, "cellpadding")));
            }
            _ => return Ok(false),
        };
        Ok(attributes.iter().any(|name| self.has(own.element, name)))
    }

    fn font_size(&self, own: &Styled) -> Answer<f64> {
        let text = self.computed(own, "font-size")?;
        pixels(&text).map_or_else(|| refuse("font-size", &text), Ok)
    }
    /// A length in pixels. Lengths of the font take the size of `own`.
    fn length(&self, own: &Styled, name: &str, value: f64, unit: m::LengthUnit) -> Answer<f64> {
        use m::LengthUnit as U;
        let (width, height) = (self.width / 100.0, self.height / 100.0);
        let scale = if matches!(unit, U::Px) {
            1.0
        } else if matches!(unit, U::Em) {
            self.font_size(own)?
        } else if matches!(unit, U::Rem) {
            match self.root_element(DOCUMENT) {
                Some(root) if own.element != root || name != "font-size" => {
                    self.font_size(&Styled {
                        element: root,
                        pseudo: None,
                    })?
                }
                _ => 16.0,
            }
        } else if matches!(unit, U::Vw | U::Svw | U::Lvw | U::Dvw) {
            width
        } else if matches!(unit, U::Vh | U::Svh | U::Lvh | U::Dvh) {
            height
        } else if matches!(unit, U::Vmin) {
            width.min(height)
        } else if matches!(unit, U::Vmax) {
            width.max(height)
        } else if matches!(unit, U::Pt) {
            4.0 / 3.0
        } else {
            return refuse(name, &format!("a length in {unit:?}"));
        };
        Ok(value * scale)
    }
    /// A calculation in pixels. A percentage counts as a part of `whole`.
    fn calculation(
        &self,
        own: &Styled,
        name: &str,
        node: &m::LengthExpressionNode,
        whole: Option<f64>,
    ) -> Answer<f64> {
        use m::LengthExpressionNode as N;
        let ask = |node: &N| self.calculation(own, name, node, whole);
        let all = |nodes: &[N]| nodes.iter().map(ask).collect::<Answer<Vec<_>>>();
        Ok(match node {
            N::Dimension { value, unit } if *unit == m::LengthUnit::Percent => match whole {
                Some(whole) => value / 100.0 * whole,
                None => return refuse(name, "a percentage"),
            },
            N::Dimension { value, unit } => self.length(own, name, *value, *unit)?,
            N::Number { value } => *value,
            N::Sum { terms } => all(terms)?.into_iter().sum(),
            N::Negate { value } => -ask(value)?,
            N::Product { factors } => all(factors)?.into_iter().product(),
            N::Invert { value } => 1.0 / ask(value)?,
            N::Min { values } => all(values)?.into_iter().fold(f64::INFINITY, f64::min),
            N::Max { values } => all(values)?.into_iter().fold(f64::NEG_INFINITY, f64::max),
            N::Clamp {
                min,
                preferred,
                max,
            } => ask(preferred)?.min(ask(max)?).max(ask(min)?),
            N::Round {
                strategy,
                value,
                step,
            } => strategy.round(ask(value)?, ask(step)?),
            N::Anchor { .. } => return refuse(name, "a place beside another box"),
        })
    }

    /// The computed value of a declared one.
    fn value(
        &self,
        own: &Styled,
        name: &str,
        value: &m::StyleValue,
        text: Option<&str>,
    ) -> Answer<String> {
        if name == "aspect-ratio"
            && let Some(ratio) = text.and_then(super::style::ratio)
        {
            return Ok(ratio);
        }
        let keyword = match value {
            m::StyleValue::Keyword { value } => Some(value.as_str()),
            _ => None,
        };
        let word = text
            .filter(|text| is_css_ident(text))
            .or(keyword)
            .unwrap_or_default();
        let lower = word.to_ascii_lowercase();
        let of = |name: &str| self.computed(own, name);
        // In horizontal text the inline axis is the horizontal one.
        for (unit, other) in [("vi", "vw"), ("vb", "vh")] {
            if let Some(count) = text.and_then(|text| text.strip_suffix(unit))
                && count
                    .trim_end_matches(['s', 'l', 'd'])
                    .parse::<f64>()
                    .is_ok()
                && self.computed(own, "writing-mode")? == "horizontal-tb"
                && let Some((_, Part::Value(value, text))) = parts(name, &format!("{count}{other}"))
                    .unwrap_or_default()
                    .pop()
            {
                return self.value(own, name, &value, text.as_deref());
            }
        }
        match name {
            "color-scheme" => return Ok(text.unwrap_or(word).to_ascii_lowercase()),
            "font-size" => return self.sized(own, value, &lower),
            "font-family" => {
                let list = dui_css::css_text::split_top_level_commas(text.unwrap_or(word));
                let list = list.unwrap_or_default().into_iter();
                let list: Vec<_> = list
                    .map(|one| one.trim_ascii().replace('\'', "\""))
                    .collect();
                return Ok(list.join(", "));
            }
            "font-weight" => match lower.as_str() {
                "normal" => return Ok("400".into()),
                "bold" => return Ok("700".into()),
                "bolder" | "lighter" => {
                    let above = self.inherited(own, name)?.parse::<f64>().unwrap_or(400.0);
                    // CSS Fonts 4 §2.2.1.
                    let new = match (lower == "bolder", above) {
                        (true, ..350.0) => 400.0,
                        (true, ..550.0) => 700.0,
                        (true, _) => above.max(900.0),
                        (false, ..100.0) => above,
                        (false, ..550.0) => 100.0,
                        (false, ..750.0) => 400.0,
                        (false, _) => 700.0,
                    };
                    return Ok(number(new));
                }
                _ => {}
            },
            "animation-name" => return Ok(text.unwrap_or(word).to_owned()),
            "display" => return self.display(own, &lower),
            "float" if ["absolute", "fixed"].contains(&of("position")?.as_str()) => {
                return Ok("none".into());
            }
            "text-align" if lower == "match-parent" => {
                let right =
                    |own: &Styled| Ok::<_, String>(self.computed(own, "direction")? == "rtl");
                let Some(above) = self.above(own) else {
                    return Ok("start".into());
                };
                let value = self.computed(&above, name)?;
                return Ok(match (value.as_str(), right(&above)?) {
                    ("start", false) | ("end", true) => "left".into(),
                    ("start", true) | ("end", false) => "right".into(),
                    _ => value,
                });
            }
            "content" => {
                if ["normal", "none"].contains(&lower.as_str()) {
                    let hidden = own.pseudo.is_some();
                    return Ok(if hidden { "none".into() } else { lower });
                }
                let text = text.unwrap_or_default();
                let inner = text.get(1..text.len().max(2) - 1).unwrap_or_default();
                if text.starts_with(['"', '\'']) && !inner.contains(['"', '\'', '\\']) {
                    return Ok(format!("\"{inner}\""));
                }
                return refuse(name, text);
            }
            "word-spacing" if lower == "normal" => return Ok("0px".into()),
            _ if name.ends_with("-width") && name != "max-width" && name != "min-width" => {
                if let Some(width) = value::border_width_keyword_px(&lower) {
                    return self.line(own, name, width);
                }
            }
            _ => {}
        }
        if name.ends_with("color") || ["fill", "stroke"].contains(&name) {
            return self.color(own, name, value, text, word);
        }
        match value {
            m::StyleValue::Length { value, unit } if *unit == m::LengthUnit::Percent => {
                if name == "line-height" {
                    return Ok(format!(
                        "{}px",
                        number(value / 100.0 * self.font_size(own)?)
                    ));
                }
                Ok(format!("{}%", number(*value)))
            }
            m::StyleValue::Length { value, unit } => {
                let value = self.length(own, name, *value, *unit)?;
                if name.starts_with("border-") && name.ends_with("-width")
                    || name == "outline-width"
                {
                    return self.line(own, name, value);
                }
                Ok(format!("{}px", number(value)))
            }
            m::StyleValue::LengthExpression { expression } => {
                let whole = if name == "line-height" {
                    Some(self.font_size(own)?)
                } else {
                    None
                };
                let value = self.calculation(own, name, expression, whole)?;
                Ok(format!("{}px", number(value)))
            }
            m::StyleValue::Clamp {
                min,
                preferred,
                max,
            } => {
                let ask = |one: &m::Length| {
                    let (value, unit) = (one.value, one.unit);
                    self.calculation(
                        own,
                        name,
                        &m::LengthExpressionNode::Dimension { value, unit },
                        None,
                    )
                };
                let value = ask(preferred)?.min(ask(max)?).max(ask(min)?);
                Ok(format!("{}px", number(value)))
            }
            m::StyleValue::Transforms { operations } if name == "transform" => {
                matrix(operations).map_or_else(|| refuse(name, text.unwrap_or("matrix")), Ok)
            }
            m::StyleValue::Number { value } if name.ends_with("opacity") => {
                Ok(number(value.clamp(0.0, 1.0)))
            }
            m::StyleValue::Number { value } => Ok(number(*value)),
            _ if is_css_ident(word) => Ok(if name.ends_with("-name") {
                word.into()
            } else {
                lower
            }),
            _ => refuse(name, text.unwrap_or("a value without a rule")),
        }
    }
    /// The width of a border line: whole pixels, and at least one unless it is zero.
    fn line(&self, own: &Styled, name: &str, width: f64) -> Answer<String> {
        let style = self.computed(own, &name.replace("-width", "-style"))?;
        let is_border = name.starts_with("border-");
        if is_border && ["none", "hidden"].contains(&style.as_str()) {
            return Ok("0px".into());
        }
        let width = if width > 0.0 && width < 1.0 {
            1.0
        } else {
            width.floor()
        };
        Ok(format!("{}px", number(width)))
    }
    fn sized(&self, own: &Styled, value: &m::StyleValue, word: &str) -> Answer<String> {
        let above = || match self.above(own) {
            Some(above) => self.font_size(&above),
            None => Ok(16.0),
        };
        // The lengths of the font are those of the parent here.
        let parent = self.above(own);
        let base = parent.as_ref().unwrap_or(own);
        let is_root = parent.is_none();
        let size = match value {
            m::StyleValue::Length { value, unit } if *unit == m::LengthUnit::Percent => {
                value / 100.0 * above()?
            }
            m::StyleValue::Length { value, unit } if is_root && *unit == m::LengthUnit::Em => {
                value * 16.0
            }
            m::StyleValue::Length { value, unit } if *unit == m::LengthUnit::Rem => {
                self.length(own, "font-size", *value, *unit)?
            }
            m::StyleValue::Length { value, unit } => {
                self.length(base, "font-size", *value, *unit)?
            }
            m::StyleValue::LengthExpression { expression } if !is_root => {
                self.calculation(base, "font-size", expression, Some(above()?))?
            }
            _ => match word {
                "larger" => above()? * 1.2,
                "smaller" => above()? / 1.2,
                _ => {
                    // CSS Fonts 4 §2.5, with the sizes of Chromium.
                    let sizes = [
                        ("xx-small", 9.0),
                        ("x-small", 10.0),
                        ("small", 13.0),
                        ("medium", 16.0),
                        ("large", 18.0),
                        ("x-large", 24.0),
                        ("xx-large", 32.0),
                        ("xxx-large", 48.0),
                    ];
                    let size = sizes.iter().find(|(name, _)| *name == word);
                    let Some((_, size)) = size else {
                        return refuse("font-size", word);
                    };
                    if !is_root && self.computed(own, "font-family")? == "monospace" {
                        return refuse("font-size", "a keyword with the font monospace");
                    }
                    *size
                }
            },
        };
        Ok(format!("{}px", number(size.max(0.0))))
    }
    /// The display type, which some places turn into a block (CSS Display 3 §2.7).
    fn display(&self, own: &Styled, word: &str) -> Answer<String> {
        if ["none", "contents"].contains(&word) {
            let root = self.above(own).is_none();
            return Ok(if root && word == "contents" {
                "block"
            } else {
                word
            }
            .into());
        }
        let mut above = self.above(own);
        let mut container = String::new();
        while let Some(own) = above {
            container = self.computed(&own, "display")?;
            above = if container == "contents" {
                self.above(&own)
            } else {
                None
            };
        }
        let blocks = self.above(own).is_none()
            || container.ends_with("flex")
            || container.ends_with("grid")
            || ["absolute", "fixed"].contains(&self.computed(own, "position")?.as_str())
            || self.computed(own, "float")? != "none";
        if !blocks {
            return Ok(word.into());
        }
        Ok(match word {
            "inline" | "inline-block" | "ruby" | "ruby-text" => "block",
            _ if word.starts_with("table-") => "block",
            "inline-flex" => "flex",
            "inline-grid" => "grid",
            "inline-table" => "table",
            word => word,
        }
        .into())
    }
    fn is_dark(&self, own: &Styled) -> Answer<bool> {
        let mut scheme = self.computed(own, "color-scheme")?;
        if scheme == "normal" {
            // The page as a whole can name its schemes.
            let mut all = self
                .elements_below(DOCUMENT)
                .filter(|id| self.is(*id, "meta"));
            let named = all.find(|id| {
                let name = self.attribute(*id, "name").ok().flatten();
                name.is_some_and(|name| name.eq_ignore_ascii_case("color-scheme"))
            });
            if let Some(id) = named {
                scheme = self
                    .attribute(id, "content")?
                    .unwrap_or_default()
                    .to_ascii_lowercase();
            }
        }
        let has = |name: &str| scheme.split_ascii_whitespace().any(|own| own == name);
        let mut chosen = self.styles.chosen.iter();
        let prefers =
            chosen.any(|(name, word, _)| name == "prefers-color-scheme" && word == "dark");
        Ok(has("dark") && (prefers || !has("light")))
    }
    fn color(
        &self,
        own: &Styled,
        name: &str,
        value: &m::StyleValue,
        text: Option<&str>,
        word: &str,
    ) -> Answer<String> {
        if let m::StyleValue::Color { value, css } = value {
            if let Some(css) = css {
                return Ok(css.clone());
            }
            if let Some(text) = text.filter(|text| has_modern_color(text)) {
                return perceptual(text).map_or_else(|| refuse(name, text), Ok);
            }
            return rgb(value).map_or_else(|| refuse(name, value), Ok);
        }
        if word.eq_ignore_ascii_case("currentcolor") {
            return if name == "color" {
                self.inherited(own, name)
            } else {
                self.computed(own, "color")
            };
        }
        if ["auto", "none"].contains(&word) {
            return Ok(word.into());
        }
        let dark = self.is_dark(own)?;
        if let Some((light, night)) = value::light_dark(text.unwrap_or(word)) {
            let one = if dark { night } else { light };
            let mut parts = parts(name, &one).unwrap_or_default();
            if let Some((_, Part::Value(value, text))) = parts.pop() {
                return self.value(own, name, &value, text.as_deref());
            }
        }
        if let Some(color) = dui_css::system_colors::chromium_system_color(word, dark) {
            return rgb(color).map_or_else(|| refuse(name, color), Ok);
        }
        refuse(name, text.unwrap_or(word))
    }

    /// What the page sees: for some properties the size in the layout (CSSOM §9).
    fn used(&self, own: &Styled, name: &str, value: String) -> Answer<String> {
        let auto = value == "auto";
        let part = value.contains('%');
        let of = |name: &str| self.computed(own, name);
        if name == "line-height" {
            return match value.parse::<f64>() {
                Ok(times) => Ok(format!("{}px", number(times * self.font_size(own)?))),
                Err(_) => Ok(value),
            };
        }
        let sides = ["top", "right", "bottom", "left"];
        let edge = name.starts_with("margin-") || name.starts_with("padding-");
        if !(edge || sides.contains(&name)) || !self.has_box(own)? {
            return Ok(value);
        }
        if sides.contains(&name) {
            let position = of("position")?;
            if position == "static" || !auto && !part {
                return Ok(value);
            }
            let across = sides[(sides.iter().position(|own| *own == name).unwrap_or(0) + 2) % 4];
            if position == "relative" && auto {
                let other = of(across)?;
                return match pixels(&other) {
                    _ if other == "auto" => Ok("0px".into()),
                    Some(other) => Ok(format!("{}px", number(-other))),
                    None => refuse(name, "it depends on the layout"),
                };
            }
            return refuse(name, "it depends on the layout");
        }
        if auto || part {
            refuse(name, "it depends on the layout")
        } else {
            Ok(value)
        }
    }

    fn size_read(&self, own: &Styled, name: &str, value: String) -> Answer<Resolved> {
        let of = |name: &str| self.computed(own, name);
        let measure = |computed| {
            if own.pseudo.is_some() {
                return refuse(name, "it depends on the layout of a pseudo-element");
            }
            Ok(Resolved::Size {
                element: own.element,
                name: name.to_owned(),
                border_box: of("box-sizing")? == "border-box",
                computed,
            })
        };
        let display = of("display")?;
        let replaced = [
            "img", "video", "canvas", "iframe", "embed", "object", "svg", "audio", "input",
        ];
        let element = self.element(own.element)?;
        if display == "inline" && !replaced.contains(&element.name.as_str()) {
            return Ok(Resolved::Text(value));
        }
        let Some(declared) = pixels(&value) else {
            return match self.bare_canvas(own, name)? {
                Some(size) => Ok(Resolved::Text(format!("{}px", number(size)))),
                None => measure(value),
            };
        };
        let container = match self.above(own) {
            Some(above) => self.computed(&above, "display")?,
            None => String::new(),
        };
        let moves = ["flex", "grid", "contents"]
            .iter()
            .any(|own| container.ends_with(own));
        let (least, most) = (of(&format!("min-{name}"))?, of(&format!("max-{name}"))?);
        let least = if least == "auto" {
            Some(0.0)
        } else {
            pixels(&least)
        };
        let most = if most == "none" {
            Some(f64::INFINITY)
        } else {
            pixels(&most)
        };
        match (least, most) {
            (Some(least), Some(most)) if !moves && !display.starts_with("table") => Ok(
                Resolved::Text(format!("{}px", number(declared.min(most).max(least)))),
            ),
            _ => measure(value),
        }
    }
    /// The used size of a canvas that has no size in the style: the size of its picture (HTML
    /// §4.12.5, CSS 2 §10.3.2). `None` where the layout can change it.
    fn bare_canvas(&self, own: &Styled, name: &str) -> Answer<Option<f64>> {
        let element = self.element(own.element)?;
        if own.pseudo.is_some() || element.name != "canvas" || !element.is_html() {
            return Ok(None);
        }
        let plain = [
            ("width", "auto"),
            ("height", "auto"),
            ("min-width", "auto"),
            ("min-height", "auto"),
            ("max-width", "none"),
            ("max-height", "none"),
            ("aspect-ratio", "auto"),
            ("box-sizing", "content-box"),
        ];
        for (property, usual) in plain {
            let value = self.computed(own, property)?;
            let bare = property == "box-sizing" && self.has_no_edge(own)?;
            if value != usual && !bare {
                return Ok(None);
            }
        }
        // Those move or stretch what they hold.
        if let Some(above) = self.above(own) {
            let display = self.computed(&above, "display")?;
            if ["flex", "grid", "contents"]
                .iter()
                .any(|word| display.ends_with(word))
            {
                return Ok(None);
            }
        }
        let rule = crate::reflect::rule("HTMLCanvasElement", name);
        Ok(rule.and_then(|rule| rule.unsigned(self.attribute(own.element, name).ok()?)))
    }
    fn has_no_edge(&self, own: &Styled) -> Answer<bool> {
        for side in ["top", "right", "bottom", "left"] {
            for name in [format!("padding-{side}"), format!("border-{side}-width")] {
                if self.computed(own, &name)? != "0px" {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
    /// Resolve parents first so inherited visibility and display use cached values even
    /// in a deep menu. A descendant may restore visibility, but cannot undo display:none.
    pub fn shown_for_focus(&self, element: u32) -> Answer<bool> {
        let path: Vec<_> = self
            .ancestors(element)
            .take_while(|id| self.is_element(*id))
            .collect();
        for id in path.into_iter().rev() {
            let own = Styled {
                element: id,
                pseudo: None,
            };
            let display = self.computed(&own, "display")?;
            if display == "none" || id == element && display == "contents" {
                return Ok(false);
            }
            let visibility = self.computed(&own, "visibility")?;
            if id == element {
                return Ok(visibility == "visible");
            }
        }
        Ok(false)
    }
    /// CSSOM View: a hidden popup has no offset parent. Its absolutely
    /// positioned arrow uses the popup as soon as it has a box.
    pub fn offset_parent(&self, element: u32) -> Answer<Option<u32>> {
        let body = self.body(DOCUMENT);
        let own = Styled {
            element,
            pseudo: None,
        };
        if self.top(element) != DOCUMENT
            || body == Some(element)
            || self.root_element(DOCUMENT) == Some(element)
            || !self.has_box(&own)?
        {
            return Ok(None);
        }
        let position = self.computed(&own, "position")?;
        let mut next = self.above(&own);
        while let Some(parent) = next {
            let id = parent.element;
            next = self.above(&parent);
            if !self.is_open_to(id, element) || self.computed(&parent, "display")? == "contents" {
                continue;
            }
            if position != "fixed"
                && (Some(id) == body
                    || self.computed(&parent, "position")? != "static"
                    || position == "static"
                        && ["td", "th", "table"].iter().any(|tag| self.is(id, tag)))
            {
                return Ok(Some(id));
            }
            if self.holds_positioned(&parent, position == "fixed")? {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    /// These containing blocks apply to fixed descendants as well as absolute ones.
    fn holds_positioned(&self, parent: &Styled, fixed: bool) -> Answer<bool> {
        const EFFECTS: &[&str] = &[
            "transform",
            "translate",
            "rotate",
            "scale",
            "perspective",
            "filter",
            "backdrop-filter",
        ];
        for name in EFFECTS {
            if self.work_out(parent, name, true)? != "none" {
                return Ok(true);
            }
        }
        if self.work_out(parent, "transform-style", true)? == "preserve-3d"
            || self.work_out(parent, "content-visibility", true)? != "visible"
        {
            return Ok(true);
        }
        let contain = self.work_out(parent, "contain", true)?;
        for word in contain.split_ascii_whitespace() {
            match word {
                "layout" | "paint" | "strict" | "content" => return Ok(true),
                "none" | "size" | "style" | "inline-size" => {}
                _ => return refuse("offsetParent", &format!("contain: {word}")),
            }
        }
        let change = self.work_out(parent, "will-change", true)?;
        for word in change.split(',').map(str::trim_ascii) {
            match word {
                "position" if !fixed => return Ok(true),
                "position" | "auto" | "opacity" | "scroll-position" | "contents" | "top"
                | "width" => {}
                _ if EFFECTS.contains(&word) => return Ok(true),
                _ => return refuse("offsetParent", &format!("will-change: {word}")),
            }
        }
        Ok(false)
    }

    fn has_box(&self, own: &Styled) -> Answer<bool> {
        if self.computed(own, "display")? == "contents" {
            return Ok(false);
        }
        let mut next = Some(own.clone());
        while let Some(own) = next {
            if self.computed(&own, "display")? == "none" {
                return Ok(false);
            }
            next = self.above(&own);
        }
        Ok(true)
    }
}
/// Whether `revert` or `revert-layer` takes a declaration away.
fn is_below(limit: Option<&(Rank, bool)>, rank: &Rank) -> bool {
    limit.is_some_and(|(from, whole)| {
        if *whole {
            rank.is_built_in() == from.is_built_in()
        } else {
            (rank.origin, rank.tree, rank.inline, &rank.layer)
                == (from.origin, from.tree, from.inline, &from.layer)
        }
    })
}
/// The physical name for a logical one in horizontal text, which can go from right to left.
fn side_of(name: &str, right: bool) -> Option<String> {
    let across = |start: bool| if start == right { "right" } else { "left" };
    let down = |start: bool| if start { "top" } else { "bottom" };
    for (own, physical) in [
        ("inline-size", "width"),
        ("block-size", "height"),
        ("overflow-inline", "overflow-x"),
        ("overflow-block", "overflow-y"),
        ("overscroll-behavior-inline", "overscroll-behavior-x"),
        ("overscroll-behavior-block", "overscroll-behavior-y"),
    ] {
        if let Some(start) = name.strip_suffix(own) {
            return Some(format!("{start}{physical}"));
        }
    }
    if let Some(corner) = name
        .strip_prefix("border-")
        .and_then(|own| own.strip_suffix("-radius"))
    {
        let (block, inline) = corner.split_once('-')?;
        let known = |own: &str| ["start", "end"].contains(&own);
        return (known(block) && known(inline)).then(|| {
            format!(
                "border-{}-{}-radius",
                down(block == "start"),
                across(inline == "start")
            )
        });
    }
    for (axis, start) in [
        ("inline-start", true),
        ("inline-end", false),
        ("block-start", true),
        ("block-end", false),
    ] {
        if let Some((before, after)) = name.split_once(axis) {
            let side = if axis.starts_with("inline") {
                across(start)
            } else {
                down(start)
            };
            let before = before.strip_prefix("inset-").unwrap_or(before);
            return Some(format!("{before}{side}{after}"));
        }
    }
    None
}
/// The logical names that can be for a physical one.
fn logical(name: &str) -> Vec<String> {
    let mut all = Vec::new();
    for (physical, own) in [
        ("width", ["inline-size", "inline-size"]),
        ("height", ["block-size", "block-size"]),
        ("overflow-x", ["overflow-inline"; 2]),
        ("overflow-y", ["overflow-block"; 2]),
        ("overscroll-behavior-x", ["overscroll-behavior-inline"; 2]),
        ("overscroll-behavior-y", ["overscroll-behavior-block"; 2]),
        ("top-left", ["start-start", "start-end"]),
        ("top-right", ["start-start", "start-end"]),
        ("bottom-left", ["end-start", "end-end"]),
        ("bottom-right", ["end-start", "end-end"]),
        ("top", ["block-start", "block-end"]),
        ("bottom", ["block-start", "block-end"]),
        ("left", ["inline-start", "inline-end"]),
        ("right", ["inline-start", "inline-end"]),
    ] {
        let Some((before, after)) = name.split_once(physical) else {
            continue;
        };
        if own[0].ends_with("-size") && !["", "min-", "max-"].contains(&before) {
            continue;
        }
        let inset = if before.is_empty() && after.is_empty() && own[0].contains("-start") {
            "inset-"
        } else {
            ""
        };
        let names = own.iter().map(|own| format!("{inset}{before}{own}{after}"));
        all.extend(names.filter(|own| {
            [false, true]
                .iter()
                .any(|right| side_of(own, *right).as_deref() == Some(name))
        }));
        all.dedup();
        break;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_names_are_for_a_side() {
        for (name, own) in [
            ("margin-left", "margin-inline-start margin-inline-end"),
            ("top", "inset-block-start"),
            ("border-bottom-color", "border-block-end-color"),
            (
                "scroll-margin-right",
                "scroll-margin-inline-start scroll-margin-inline-end",
            ),
            ("min-width", "min-inline-size"),
            ("overflow-y", "overflow-block"),
            (
                "border-top-left-radius",
                "border-start-start-radius border-start-end-radius",
            ),
            ("border-top-width", "border-block-start-width"),
            ("color", ""),
        ] {
            assert_eq!(logical(name).join(" "), own, "{name}");
        }
    }

    #[test]
    fn values_are_written_like_in_chromium() {
        assert_eq!(
            [number(13.33333), number(0.1 + 0.2), number(1440.0)],
            ["13.3333", "0.3", "1440"]
        );
        assert_eq!(rgb("#01020380").as_deref(), Some("rgba(1, 2, 3, 0.5)"));
        assert_eq!(
            perceptual("oklch(14.5% 0 0 / 50%)").as_deref(),
            Some("oklch(0.145 0 0 / 0.5)")
        );
        assert_eq!(perceptual("oklch(from red l c h)"), None);
    }
}
