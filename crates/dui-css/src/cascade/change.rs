//! What a changed stylesheet can change: the rules that were added or taken away, and the
//! documents that have an element for one of them. Every answer errs on the side of a change.

use super::stylesheet::parse_file;
use crate::property_effects::classify;
use crate::source::{Stylesheet as _, StylesheetFile, children};
use dui_core::source_model::{
    BuiltCssCascade, BuiltCssDeclaration, BuiltCssKeyframe, BuiltCssKeyframes,
    BuiltCssRegisteredProperty, BuiltCssRule, CssSelectorAst, CssSelectorCompound,
};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

/// A stylesheet read to be compared with another state of it.
pub struct SheetRules {
    table: BuiltCssCascade,
    /// The rules that style no element by a selector, such as `@font-face`, as they are written.
    others: Vec<String>,
    /// What names a file: `@import`, `@font-face`, and the addresses in declarations.
    fetched: BTreeSet<String>,
}

impl SheetRules {
    pub fn read(css: &str) -> Result<Self, String> {
        let file = StylesheetFile::parse("stylesheet.css", css.to_owned())?;
        let mut others = Vec::new();
        collect_others(&file, file.tree.root_node(), &mut others);
        Ok(Self {
            table: parse_file(&file).model,
            fetched: fetched(css, &others),
            others,
        })
    }

    /// Whether a page fetches the same files for both states: the same fonts and the same
    /// addresses. The change needs no request then.
    pub fn fetches_the_same(&self, after: &Self) -> bool {
        self.fetched == after.fetched
    }

    /// What the change from this state to `after` can reach.
    pub fn change(&self, after: &Self) -> CascadeChange {
        if self.others == after.others {
            cascade_change(&self.table, &after.table)
        } else {
            CascadeChange::Everything
        }
    }
}

fn fetched(css: &str, others: &[String]) -> BTreeSet<String> {
    let named = |rule: &&String| {
        ["@import", "@font-face"]
            .iter()
            .any(|keyword| rule.starts_with(keyword))
    };
    let mut found: BTreeSet<String> = others.iter().filter(named).cloned().collect();
    let lower = css.to_ascii_lowercase();
    for function in ["url(", "image-set(", "src("] {
        let uses = lower
            .match_indices(function)
            .map(|(place, _)| &css[place..]);
        found.extend(uses.filter_map(|text| text.split(')').next().map(str::to_owned)));
    }
    found
}

fn collect_others(file: &StylesheetFile, rules: Ast<'_>, others: &mut Vec<String>) {
    for rule in children(rules) {
        let text = file.text(rule);
        let holds_rules = match rule.kind() {
            "rule_set" | "keyframes_statement" => continue,
            "media_statement"
            | "supports_statement"
            | "scope_statement"
            | "container_statement" => true,
            "at_rule" => {
                let mut words = text.split(|c: char| c.is_ascii_whitespace() || c == '{');
                match words.next() {
                    // The table of the rules has it.
                    Some("@property") => continue,
                    keyword => matches!(keyword, Some("@layer" | "@container")),
                }
            }
            _ => false,
        };
        if holds_rules {
            let blocks = children(rule).into_iter();
            for block in blocks.filter(|child| child.kind() == "block") {
                collect_others(file, block, others);
            }
        } else {
            others.push(text.to_owned());
        }
    }
}

/// What the difference of two tables can reach.
#[derive(Clone, Debug, PartialEq)]
pub enum CascadeChange {
    /// Any element of any document.
    Everything,
    /// The elements that one of these rules matches.
    Rules(Vec<BuiltCssRule>),
}

impl CascadeChange {
    /// Whether an element of a document with these `elements` may look different.
    pub fn may_reach(&self, elements: &BTreeSet<ElementNames>) -> bool {
        match self {
            Self::Everything => true,
            Self::Rules(rules) => rules
                .iter()
                .any(|rule| may_match(&rule.selector_ast, elements)),
        }
    }

    /// Whether a box may get another size or place.
    pub fn may_move(&self) -> bool {
        match self {
            Self::Everything => true,
            Self::Rules(rules) => {
                rules
                    .iter()
                    .flat_map(|rule| &rule.declarations)
                    .any(|declaration| {
                        let longhands = declaration.longhands.iter();
                        longhands
                            .chain(&declaration.omitted_longhand_resets)
                            .map(|longhand| &longhand.css_property)
                            .chain([&declaration.css_property])
                            .any(|property| classify(property).affects_layout)
                    })
            }
        }
    }
}

/// Compares the tables of a stylesheet before and after a change. Where a rule stands in the
/// file does not count; its place among the other rules does.
fn cascade_change(before: &BuiltCssCascade, after: &BuiltCssCascade) -> CascadeChange {
    if !same_frame(before, after) {
        return CascadeChange::Everything;
    }
    let mut known: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, rule) in after.rules.iter().enumerate().rev() {
        known.entry(&rule.selector).or_default().push(index);
    }
    let mut kept = BTreeSet::new();
    let mut last = None;
    let mut changed = Vec::new();
    for rule in &before.rules {
        let same = known.get_mut(rule.selector.as_str()).and_then(|places| {
            let place = places
                .iter()
                .rposition(|index| same_rule(rule, &after.rules[*index]))?;
            Some(places.remove(place))
        });
        let Some(index) = same else {
            changed.push(rule);
            continue;
        };
        // Of two rules that changed places, the other one wins now.
        if last.is_some_and(|last| last > index) {
            return CascadeChange::Everything;
        }
        last = Some(index);
        kept.insert(index);
    }
    let added = after.rules.iter().enumerate();
    changed.extend(
        added
            .filter(|(index, _)| !kept.contains(index))
            .map(|(_, rule)| rule),
    );
    if changed.iter().any(|rule| sets_custom_property(rule)) {
        return CascadeChange::Everything;
    }
    CascadeChange::Rules(changed.into_iter().cloned().collect())
}

fn sets_custom_property(rule: &BuiltCssRule) -> bool {
    rule.declarations
        .iter()
        .any(|declaration| declaration.css_property.starts_with("--"))
}

/// Everything of the tables that no single selector limits.
fn same_frame(before: &BuiltCssCascade, after: &BuiltCssCascade) -> bool {
    before.version == after.version
        && before.support_baseline == after.support_baseline
        && before.layers == after.layers
        && before.match_limits == after.match_limits
        && before.unknown_sheets == after.unknown_sheets
        && all_same(
            &before.registered_properties,
            &after.registered_properties,
            same_registration,
        )
        && all_same(&before.keyframes, &after.keyframes, same_keyframes)
}

fn all_same<T>(before: &[T], after: &[T], same: fn(&T, &T) -> bool) -> bool {
    before.len() == after.len()
        && before
            .iter()
            .zip(after)
            .all(|(before, after)| same(before, after))
}

fn same_registration(a: &BuiltCssRegisteredProperty, b: &BuiltCssRegisteredProperty) -> bool {
    let BuiltCssRegisteredProperty {
        name,
        syntax,
        inherits,
        initial_value,
        location: _,
    } = a;
    *name == b.name
        && *syntax == b.syntax
        && *inherits == b.inherits
        && *initial_value == b.initial_value
}

fn same_keyframes(a: &BuiltCssKeyframes, b: &BuiltCssKeyframes) -> bool {
    let BuiltCssKeyframes {
        name,
        source_order: _,
        properties,
        properties_unknown,
        unconditional_start_translation,
        unconditional_end_translation,
        frames,
        webkit_prefixed,
        layer,
        when,
        location: _,
    } = a;
    *name == b.name
        && *properties == b.properties
        && *properties_unknown == b.properties_unknown
        && *unconditional_start_translation == b.unconditional_start_translation
        && *unconditional_end_translation == b.unconditional_end_translation
        && all_same(frames, &b.frames, same_frame_of_keyframes)
        && *webkit_prefixed == b.webkit_prefixed
        && *layer == b.layer
        && *when == b.when
}

fn same_frame_of_keyframes(a: &BuiltCssKeyframe, b: &BuiltCssKeyframe) -> bool {
    a.offsets == b.offsets && all_same(&a.declarations, &b.declarations, same_declaration)
}

fn same_rule(a: &BuiltCssRule, b: &BuiltCssRule) -> bool {
    let BuiltCssRule {
        id: _,
        selector,
        selector_ast,
        specificity,
        layer,
        source_order: _,
        important,
        when,
        containers,
        match_limits,
        declarations,
    } = a;
    *selector == b.selector
        && all_same(declarations, &b.declarations, same_declaration)
        && *specificity == b.specificity
        && *layer == b.layer
        && *important == b.important
        && *when == b.when
        && *containers == b.containers
        && *match_limits == b.match_limits
        && *selector_ast == b.selector_ast
}

fn same_declaration(a: &BuiltCssDeclaration, b: &BuiltCssDeclaration) -> bool {
    let BuiltCssDeclaration {
        css_property,
        important,
        longhands,
        omitted_longhand_resets,
        from: _,
    } = a;
    *css_property == b.css_property
        && *important == b.important
        && *longhands == b.longhands
        && *omitted_longhand_resets == b.omitted_longhand_resets
}

/// The name, ids and classes of an element, in lower case: a document in quirks mode compares
/// them so, and another one only has fewer matches.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ElementNames {
    tag: String,
    id: Option<String>,
    classes: BTreeSet<String>,
}

impl ElementNames {
    pub fn new(tag: &str, id: Option<&str>, class: &str) -> Self {
        Self {
            tag: tag.to_lowercase(),
            id: id.map(str::to_lowercase),
            classes: class.split_whitespace().map(str::to_lowercase).collect(),
        }
    }

    fn may_match(&self, compound: &CssSelectorCompound) -> bool {
        let same = |name: &String, own: &str| name.to_lowercase() == own;
        compound.tag.as_ref().is_none_or(|tag| same(tag, &self.tag))
            && compound
                .ids
                .iter()
                .all(|id| self.id.as_deref().is_some_and(|own| same(id, own)))
            && compound
                .classes
                .iter()
                .all(|class| self.classes.contains(&class.to_lowercase()))
    }
}

/// Whether `selector` may match in a document with these `elements`. Only names count: a state,
/// an attribute, and how the elements lie in the tree are taken as given.
fn may_match(selector: &CssSelectorAst, elements: &BTreeSet<ElementNames>) -> bool {
    selector.parse_error
        || selector
            .compounds
            .iter()
            .all(|compound| elements.iter().any(|element| element.may_match(compound)))
}
