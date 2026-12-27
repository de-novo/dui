//! Computed counter declarations are inherited only by explicit request.
//! The mutable counter values seen in tree order are a separate state.
use super::{ElementCascadeCtx, ElementTree, sm};
use crate::cascade::{line_clamp, substitution, unmodeled::UnmodeledDecisions};
use dui_css::content::{CounterEntry, CounterValue, counter_value};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

type Entries = Rc<[CounterEntry]>;
type Winner = Result<Entries, String>;

#[derive(Default)]
pub(in crate::cascade) struct Inputs {
    declarations: BTreeMap<usize, BTreeMap<&'static str, Winner>>,
    reads: BTreeMap<(usize, &'static str), BTreeSet<String>>,
    boxes: BTreeSet<usize>,
    incomplete: bool,
}

impl Inputs {
    pub(super) fn property(
        &mut self,
        ctx: ElementCascadeCtx<'_>,
        inline: &[sm::UnmodeledStyle],
        property: &'static str,
    ) -> Option<Winner> {
        let result = match specified(ctx, inline, property) {
            Ok(None) => return None,
            Ok(Some(CounterValue::List(entries))) => Ok(entries.into()),
            Ok(Some(CounterValue::Inherit)) => ctx
                .tree
                .element(ctx.element)
                .parent
                .and_then(|parent| self.declarations.get(&parent)?.get(property))
                .cloned()
                .unwrap_or_else(|| Ok(Entries::default())),
            Err(reason) => Err(reason),
        };
        self.declarations
            .entry(ctx.element)
            .or_default()
            .insert(property, result.clone());
        Some(result)
    }

    pub(super) fn read(
        &mut self,
        element: usize,
        name: &str,
        operations: impl Iterator<Item = (usize, &'static str)>,
    ) {
        for operation in operations {
            self.reads
                .entry(operation)
                .or_default()
                .insert(name.to_owned());
        }
        self.boxes.insert(element);
    }

    pub(super) fn incomplete(&mut self) {
        self.incomplete = true;
    }

    // Keep the declaration and its original source as evidence. Only a
    // completed read can account for its effect in the generated box.
    pub(in crate::cascade) fn settle(self, tree: &ElementTree, decisions: &mut UnmodeledDecisions) {
        if self.incomplete || self.boxes.is_empty() {
            return;
        }
        for (id, winners) in &mut decisions.winners {
            let Some(&element) = tree.by_id.get(id) else {
                continue;
            };
            for winner in winners {
                let property = winner.css_property.as_str();
                let consumed = match property {
                    "content" => self.boxes.contains(&element),
                    "counter-increment" | "counter-set" | "counter-reset" => {
                        // A list container or item also has UA marker effects.
                        !matches!(tree.element(element).tag.as_str(), "ol" | "ul" | "li")
                            && self
                                .declarations
                                .get(&element)
                                .and_then(|values| values.get(property))
                                .is_some_and(|list| {
                                    list.as_ref().is_ok_and(|entries| {
                                        entries.iter().all(|item| {
                                            self.reads
                                                .get(&(element, property))
                                                .is_some_and(|names| names.contains(&item.name))
                                                && (!item.reversed || item.value.is_some())
                                        })
                                    })
                                })
                    }
                    _ => false,
                };
                if consumed && winner.syntax == sm::StyleSyntax::Stylesheet {
                    winner.affects_paint = false;
                    winner.affects_layout = false;
                }
            }
        }
    }
}

fn specified(
    ctx: ElementCascadeCtx<'_>,
    inline: &[sm::UnmodeledStyle],
    property: &str,
) -> Result<Option<CounterValue>, String> {
    let unproven = || format!("the {property} value is not proven");
    let mut written = inline
        .iter()
        .filter(|style| style.css_property == property && style.syntax == sm::StyleSyntax::Inline);
    let text = match (substitution::property_text(ctx, property)?, written.next()) {
        (None, None) => return Ok(None),
        (Some(text), None) => text,
        (None, Some(entry)) if written.next().is_none() => {
            line_clamp::declaration_text(&entry.text).to_owned()
        }
        // Importance and order between competing inline and sheet values are not established.
        _ => return Err(unproven()),
    };
    counter_value(&text, property == "counter-reset")
        .map(Some)
        .ok_or_else(unproven)
}
