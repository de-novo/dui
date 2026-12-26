//! The animation and transition lists each element ends up with.

use super::colors::ColorSyntax;
use super::definitions::definitions;
use super::nodes::Styled;
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_css::progress_timeline::{SCOPE, SCROLL, VIEW};
use std::collections::BTreeMap;

/// Whether the rule applies only while an element appears (CSS Transitions 2 §3.3). Such a
/// rule never takes part in the settled style.
pub(crate) fn is_starting_style(rule: &sm::BuiltCssRule) -> bool {
    rule.match_limits
        .iter()
        .any(|limit| limit == STARTING_STYLE)
}

/// The limit `dui_css` sets on the rules in a `@starting-style` block.
const STARTING_STYLE: &str = "@starting-style";

pub(super) struct Source {
    /// The model without keyframes, so that every value is the one without an animation.
    pub still: sm::SourceModel,
    /// One definition for each name.
    pub keyframes: Vec<sm::BuiltCssKeyframes>,
    pub colors: ColorSyntax,
}

impl Source {
    /// The source as the screen `viewport` sees it.
    pub fn new(model: &sm::SourceModel, viewport: Option<Viewport>) -> Self {
        let mut still = model.clone();
        let mut keyframes = Vec::new();
        if let Some(table) = &mut still.built_css_cascade {
            keyframes = definitions(table, viewport);
            table.keyframes.clear();
            for declaration in table
                .rules
                .iter_mut()
                .flat_map(|rule| &mut rule.declarations)
            {
                split_shorthand(declaration);
            }
        }
        let colors = ColorSyntax::of(&still, &keyframes);
        Self {
            still,
            keyframes,
            colors,
        }
    }

    /// What a name stands for.
    pub fn definition(&self, name: &str) -> Option<&sm::BuiltCssKeyframes> {
        (self.keyframes.iter()).find(|definition| definition.name == name)
    }

    /// The source in which the `@starting-style` rules apply, when there are any.
    pub fn starting_style(&self) -> Option<Self> {
        let table = self.still.built_css_cascade.as_ref()?;
        if !table.rules.iter().any(is_starting_style) {
            return None;
        }
        let mut model = self.still.clone();
        for rule in &mut model.built_css_cascade.as_mut()?.rules {
            rule.match_limits.retain(|limit| limit != STARTING_STYLE);
        }
        Some(Self {
            still: model,
            keyframes: Vec::new(),
            colors: self.colors.clone(),
        })
    }
}

/// The names under which the longhands take part in the cascade of a still screen, where
/// `animation` itself would leave every value it may change unproven.
const PREFIX: &str = "-dui-";

pub(crate) fn is_list_property(css_property: &str) -> bool {
    css_property.starts_with(PREFIX)
}

pub(super) fn timeline_property(property: &str) -> bool {
    let name = property.strip_prefix(PREFIX).unwrap_or(property);
    matches!(name, "scroll-timeline" | "view-timeline" | SCOPE)
        || SCROLL.contains(&name)
        || VIEW.contains(&name)
}

/// Whether a reason in the report names one of the lists.
pub(super) fn is_about_lists(reason: &str) -> bool {
    reason.split_whitespace().any(is_list_property)
}

/// The still screen says nothing about the lists: `model.animations` holds what they do.
pub(super) fn forget_lists(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node {
        let is_list = |property: &str| {
            let name = unprefixed(property);
            name.starts_with("animation")
                || name.starts_with("transition")
                || timeline_property(property)
        };
        (element.unmodeled_style).retain(|style| !is_list(&style.css_property));
        (element.unresolved_style)
            .retain(|style| !style.css_property.as_deref().is_some_and(is_list));
        if let Some(boxes) = &mut element.generated_boxes {
            for node in boxes.before.iter_mut().chain(&mut boxes.after) {
                forget_lists(node);
            }
        }
        let shadow = element
            .shadow_root
            .as_mut()
            .and_then(|root| root.children.as_mut());
        for node in shadow.into_iter().flatten() {
            forget_lists(node);
        }
    }
    for child in node.children_mut() {
        forget_lists(child);
    }
}

/// A shorthand of its own beside `animation`, which only resets it.
const RANGE: &str = "animation-range";

/// `animation` and `transition` compete longhand by longhand in the cascade. Each longhand
/// keeps the text of the whole shorthand, which `Lists` reads.
fn split_shorthand(declaration: &mut sm::BuiltCssDeclaration) {
    let property = unprefixed(&declaration.css_property).to_owned();
    let all = (dui_css::animation_list::LONGHANDS.iter()).chain(&dui_css::transition::LONGHANDS);
    let longhands: Vec<&str> = match property.as_str() {
        "animation" => (dui_css::animation_list::LONGHANDS.into_iter())
            .filter(|longhand| *longhand != "animation-composition")
            .collect(),
        "transition" => dui_css::transition::LONGHANDS.into(),
        "scroll-timeline" => SCROLL.into(),
        "view-timeline" => VIEW.into(),
        name if timeline_property(name) => SCROLL
            .iter()
            .chain(&VIEW)
            .copied()
            .chain([SCOPE])
            .filter(|key| *key == name)
            .collect(),
        RANGE => vec!["animation-range-start", "animation-range-end"],
        longhand => all.copied().filter(|name| *name == longhand).collect(),
    };
    let Some(whole) = declaration
        .longhands
        .first()
        .filter(|_| !longhands.is_empty())
    else {
        return;
    };
    let value = whole.value.clone();
    declaration.css_property = format!("{PREFIX}{property}");
    declaration.longhands = (longhands.iter())
        .map(|longhand| sm::BuiltCssLonghand {
            css_property: format!("{PREFIX}{longhand}"),
            value: value.clone(),
        })
        .collect();
}

fn unprefixed(css_property: &str) -> &str {
    let vendor = css_property.strip_prefix("-webkit-");
    let own = || css_property.strip_prefix(PREFIX);
    vendor.or_else(own).unwrap_or(css_property)
}

/// The winning declarations of one list-valued feature of an element.
pub(super) struct Lists {
    shorthand: &'static str,
    longhands: &'static [&'static str],
    /// By longhand: the text of its own value, or of the shorthand that set it.
    winners: BTreeMap<&'static str, (bool, String)>,
}

impl Lists {
    pub fn animation(node: &Styled) -> Self {
        Self::read(node, "animation", &dui_css::animation_list::LONGHANDS)
    }

    pub fn transition(node: &Styled) -> Self {
        Self::read(node, "transition", &dui_css::transition::LONGHANDS)
    }

    pub(super) fn read(
        node: &Styled,
        shorthand: &'static str,
        longhands: &'static [&'static str],
    ) -> Self {
        let mut lists = Self {
            shorthand,
            longhands,
            winners: BTreeMap::new(),
        };
        // Declarations on the element itself stand above those of style sheets.
        let inline = |style: &&sm::UnmodeledStyle| style.syntax == sm::StyleSyntax::Inline;
        let (own, sheet): (Vec<_>, Vec<_>) = node.unmodeled.iter().partition(inline);
        for style in sheet.into_iter().chain(own) {
            lists.add(style);
        }
        lists
    }

    fn add(&mut self, style: &sm::UnmodeledStyle) {
        let Some((written, value)) = style.text.split_once(':') else {
            return;
        };
        let written = unprefixed(written.trim());
        let is_shorthand = written == self.shorthand;
        let value = style.substituted_value.as_deref().unwrap_or(value);
        let (value, _) = dui_css::syntax::split_declaration_importance(value.trim_end_matches(';'));
        let property = unprefixed(&style.css_property);
        let sets = |longhand: &&str| *longhand == property || property == self.shorthand;
        for longhand in self.longhands.iter().copied().filter(sets) {
            let own = (written == RANGE).then(|| dui_css::timeline_range::side(value, longhand));
            let value = own.flatten().unwrap_or_else(|| value.trim().to_owned());
            let winner = (is_shorthand, value);
            self.winners.insert(longhand, winner);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.winners.is_empty()
    }

    /// The values as `dui_css` reads lists: longhands with their own value, and the
    /// shorthand for the others. Longhands set by two shorthands have no such form.
    pub fn values(&self) -> Option<BTreeMap<&str, &str>> {
        let mut values = BTreeMap::new();
        for (longhand, (is_shorthand, value)) in &self.winners {
            let key = if *is_shorthand {
                self.shorthand
            } else {
                longhand
            };
            if values
                .insert(key, value.as_str())
                .is_some_and(|other| other != value)
            {
                return None;
            }
        }
        Some(values)
    }
}
